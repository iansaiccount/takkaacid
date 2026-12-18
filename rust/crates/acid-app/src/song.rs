//! The song runtime: the playback source, the compiled arrangement snapshot and the sync that
//! republishes it when the arrangement or a live pattern changes.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use acid_core::pattern::Pattern;
use arc_swap::{ArcSwap, Guard};

use crate::arrangement::{CompiledSong, compile};
use crate::device::Rack;

/// Which time line the transport plays: the selected patterns, or the song arrangement.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum PlaybackSource {
    #[default]
    Pattern = 0,
    Song = 1,
}

impl PlaybackSource {
    pub const ALL: [PlaybackSource; 2] = [PlaybackSource::Pattern, PlaybackSource::Song];

    pub fn byte(self) -> u8 {
        match self {
            PlaybackSource::Pattern => 0,
            PlaybackSource::Song => 1,
        }
    }

    pub fn from_byte(byte: u8) -> Self {
        Self::ALL
            .iter()
            .copied()
            .find(|state| state.byte() == byte)
            .unwrap_or(PlaybackSource::Pattern)
    }

    pub fn label(self) -> &'static str {
        match self {
            PlaybackSource::Pattern => "PATTERN",
            PlaybackSource::Song => "SONG",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            PlaybackSource::Pattern => PlaybackSource::Song,
            PlaybackSource::Song => PlaybackSource::Pattern,
        }
    }
}

/// Shared between the UI, the MIDI thread and the audio thread: the compiled song snapshot, which
/// source is playing and the song playhead/seek handshake.
pub struct SongRuntime {
    compiled: ArcSwap<CompiledSong>,
    source: AtomicU8,
    playhead_tick: AtomicU64,
    seek_tick: AtomicU64,
    seek_gen: AtomicU64,
    seek_seen: AtomicU64,
    finished: AtomicBool,
}

impl std::fmt::Debug for SongRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SongRuntime")
            .field("source", &self.source())
            .field("playhead_tick", &self.playhead_tick())
            .field("finished", &self.finished())
            .finish()
    }
}

impl SongRuntime {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            compiled: ArcSwap::from_pointee(CompiledSong::default()),
            source: AtomicU8::new(PlaybackSource::Pattern.byte()),
            playhead_tick: AtomicU64::new(0),
            seek_tick: AtomicU64::new(0),
            seek_gen: AtomicU64::new(0),
            seek_seen: AtomicU64::new(0),
            finished: AtomicBool::new(false),
        })
    }

    pub fn publish_compiled(&self, song: CompiledSong) {
        self.compiled.store(Arc::new(song));
    }

    pub fn compiled_snapshot(&self) -> Arc<CompiledSong> {
        self.compiled.load_full()
    }

    pub fn compiled_guard(&self) -> Guard<Arc<CompiledSong>> {
        self.compiled.load()
    }

    pub fn source(&self) -> PlaybackSource {
        PlaybackSource::from_byte(self.source.load(Ordering::Relaxed))
    }

    pub fn set_source(&self, source: PlaybackSource) {
        self.source.store(source.byte(), Ordering::Relaxed);
    }

    pub fn playhead_tick(&self) -> u64 {
        self.playhead_tick.load(Ordering::Relaxed)
    }

    pub fn publish_playhead(&self, tick: u64) {
        self.playhead_tick.store(tick, Ordering::Relaxed);
    }

    /// Ask every reader to move the song playhead to `tick`; the mixer drains it once per block.
    pub fn request_seek(&self, tick: u64) {
        self.seek_tick.store(tick, Ordering::Relaxed);
        self.seek_gen.fetch_add(1, Ordering::Release);
    }

    /// The latest seek request since the last take, or `None` when there has been none.
    pub fn take_seek(&self) -> Option<u64> {
        let generation = self.seek_gen.load(Ordering::Acquire);
        if generation == self.seek_seen.load(Ordering::Relaxed) {
            return None;
        }
        let tick = self.seek_tick.load(Ordering::Acquire);
        self.seek_seen.store(generation, Ordering::Relaxed);
        Some(tick)
    }

    pub fn finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    pub fn set_finished(&self, value: bool) {
        self.finished.store(value, Ordering::Relaxed);
    }
}

/// Keeps the compiled song snapshot in step with the rack's arrangement and live patterns.
///
/// Owned by `main`; its `sync` runs once a frame before rendering. A bank load, paste or other bank
/// write that does not touch the live current pattern must call `mark_dirty`; a live pattern edit is
/// noticed by the pointer compare.
pub struct SongSync {
    last_patterns: BTreeMap<usize, Arc<Pattern>>,
    last_envelopes: BTreeMap<usize, Arc<Vec<crate::automation::ClipEnvelope>>>,
    dirty: bool,
}

impl Default for SongSync {
    fn default() -> Self {
        Self::new()
    }
}

impl SongSync {
    pub fn new() -> Self {
        Self {
            last_patterns: BTreeMap::new(),
            last_envelopes: BTreeMap::new(),
            dirty: true,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Publish a fresh compiled song when the arrangement changed, a live pattern changed or a writer
    /// marked the song dirty. Answers whether a publication happened.
    pub fn sync(&mut self, rack: &Rack) -> bool {
        let mut current = BTreeMap::new();
        let mut live_changed = false;
        let mut current_envelopes = BTreeMap::new();
        for device in rack.devices() {
            let pattern = device.state.pattern();
            if self
                .last_patterns
                .get(&device.number)
                .is_none_or(|last| !Arc::ptr_eq(last, &pattern))
            {
                live_changed = true;
            }
            current.insert(device.number, pattern);
            let envelopes = Arc::new(device.clip_envelopes(device.bank.current()).to_vec());
            if self
                .last_envelopes
                .get(&device.number)
                .is_none_or(|last| last != &envelopes)
            {
                live_changed = true;
                device.state.set_clip_envelopes(envelopes.as_ref().clone());
            }
            current_envelopes.insert(device.number, envelopes);
        }
        let removed_device = current.len() != self.last_patterns.len();
        if !(self.dirty || live_changed || removed_device) {
            return false;
        }
        let compiled = compile(rack.arrangement(), rack);
        rack.song_runtime().publish_compiled(compiled);
        self.dirty = false;
        self.last_patterns = current;
        self.last_envelopes = current_envelopes;
        true
    }
}
