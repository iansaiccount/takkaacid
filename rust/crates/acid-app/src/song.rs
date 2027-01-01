//! The song runtime: the playback source, the compiled arrangement snapshot and the sync that
//! republishes it when the arrangement or a live pattern changes.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

use acid_core::pattern::Pattern;
use arc_swap::{ArcSwap, Guard};

use crate::arrangement::CompiledSong;
use crate::device::Rack;
use crate::song_key::SongKey;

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
    song_key: AtomicU8,
    finished: AtomicBool,
    record_extend: AtomicBool,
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
            song_key: AtomicU8::new(0),
            finished: AtomicBool::new(false),
            record_extend: AtomicBool::new(false),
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

    /// The song's key, shared by every device's `SharedState` and the MIDI thread; `None` is `OFF`.
    pub fn song_key(&self) -> Option<SongKey> {
        SongKey::from_byte(self.song_key.load(Ordering::Relaxed))
    }

    /// Set the song's key; `None` is `OFF`.
    pub fn set_song_key(&self, key: Option<SongKey>) {
        self.song_key
            .store(SongKey::to_byte(key), Ordering::Relaxed);
    }

    pub fn finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }

    pub fn set_finished(&self, value: bool) {
        self.finished.store(value, Ordering::Relaxed);
    }

    /// Whether an active song record pass should keep an unlooped song rolling past its current end.
    pub fn record_extend(&self) -> bool {
        self.record_extend.load(Ordering::Relaxed)
    }

    pub fn set_record_extend(&self, value: bool) {
        self.record_extend.store(value, Ordering::Relaxed);
    }
}

/// Clear the song arrangement and every device's clip-envelope storage and published envelopes, and return playback to the
/// selected patterns. Used by New when it resets the rack to the single-303 starter, so no clip automation from the
/// previous song survives and PLAY sounds the pattern rather than a silent empty arrangement.
pub fn clear_song_data(rack: &mut Rack) {
    for index in 0..rack.devices().len() {
        let device = rack.device_mut_at(index).expect("index in range");
        device.clip_automation.clear();
        device.state.set_clip_envelopes(Vec::new());
    }
    *rack.arrangement_mut() = crate::arrangement::Arrangement::default();
    rack.song_runtime().set_source(PlaybackSource::Pattern);
}

/// Settle the session after loading a document or starting a New/demo song: stop the transport,
/// drop record state and undo, compile the new arrangement, clear `finished`, and move the song
/// playhead to the compiled start bar.
pub fn reset_after_document_load(
    rack: &mut Rack,
    panel: &mut crate::ui::PanelState,
    record: &mut crate::record::Controller,
    sync: &mut SongSync,
) {
    rack.set_record_fill(None);
    record.reset(panel);
    rack.set_transport(crate::device::Transport::Stopped);
    sync.mark_dirty();
    sync.sync(rack);
    let runtime = rack.song_runtime_arc();
    runtime.set_finished(false);
    runtime.set_record_extend(false);
    let tick = u64::from(runtime.compiled_snapshot().start_bar())
        * u64::from(crate::arrangement::TICKS_PER_BAR);
    runtime.request_seek(tick);
    runtime.publish_playhead(tick);
}

/// Step the song playhead one bar back or forward (clamped at bar zero), clearing the finished latch and asking readers
/// to seek. Works stopped or playing and leaves Pattern-source playback alone.
pub fn step_playhead(rack: &mut Rack, direction: i8) -> u64 {
    let runtime = rack.song_runtime();
    let bar = u64::from(crate::arrangement::TICKS_PER_BAR);
    let current = runtime.playhead_tick();
    let next = if direction < 0 {
        current.saturating_sub(bar)
    } else if direction > 0 {
        current.saturating_add(bar)
    } else {
        current
    };
    runtime.set_finished(false);
    runtime.request_seek(next);
    runtime.publish_playhead(next);
    next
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
        let mut live_changed = rack.devices().len() != self.last_patterns.len();
        for device in rack.devices() {
            let pattern = device.state.pattern();
            if self
                .last_patterns
                .get(&device.number)
                .is_none_or(|last| !Arc::ptr_eq(last, &pattern))
            {
                live_changed = true;
            }
            let envelopes = device.clip_envelopes(device.bank.current());
            if self
                .last_envelopes
                .get(&device.number)
                .is_none_or(|last| last.as_slice() != envelopes)
            {
                live_changed = true;
                device.state.set_clip_envelopes(envelopes.to_vec());
            }
        }
        if !(self.dirty || live_changed) {
            return false;
        }
        rack.compile_song();
        self.dirty = false;
        self.last_patterns = rack
            .devices()
            .iter()
            .map(|device| (device.number, device.state.pattern()))
            .collect();
        self.last_envelopes = rack
            .devices()
            .iter()
            .map(|device| {
                (
                    device.number,
                    Arc::new(device.clip_envelopes(device.bank.current()).to_vec()),
                )
            })
            .collect();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_key::{KeyMode, SongKey};
    use acid_core::pitch::Pitch;

    #[test]
    fn a_new_song_has_no_key_and_the_key_is_shared_by_the_runtime() {
        let runtime = SongRuntime::new();
        assert_eq!(runtime.song_key(), None);

        let key = SongKey::ALL[7];
        runtime.set_song_key(Some(key));
        assert_eq!(key.root, Pitch::DSharp);
        assert_eq!(key.mode, KeyMode::Minor);
        let shared = Arc::clone(&runtime);
        assert_eq!(
            shared.song_key(),
            Some(key),
            "a clone of the runtime reads the same atomic"
        );

        runtime.set_song_key(None);
        assert_eq!(runtime.song_key(), None, "clearing the key reads back OFF");
    }
}
