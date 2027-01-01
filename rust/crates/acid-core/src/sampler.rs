//! The sampler: ten voices over a patch's zones, each a 303 with a recording in place of its oscillator.
//!
//! The machine is the drum machine's shape and the 303's sound. [`Sequencer`] is the same clock the other two machines run
//! on, so a sampler bar and a 303 bar started on the same frame are the same bar; the pool is ten
//! [`Voice`](crate::voice::Voice)s, each with the
//! tone section this crate already had and a sample for a source; and the two [`Lfo`]s are the machine's, not a voice's, so
//! a chord is modulated by one phase the way a rack is.
//!
//! What is new here is *allocation*: a drum machine has one voice per drum, while a sampler has ten voices and no idea which
//! note is coming, so a note takes a voice — a free one, the one already playing it, the quietest, or the oldest — and a
//! released voice returns to the pool once its release has run out.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::lfo::{Dest, Lfo, Setting};
use crate::live_stretch::tempo_speed;
use crate::midi_fx::{
    self, EventBuffer, MAX_HELD_NOTES, MAX_PENDING_EVENTS, NoteEvent, Token, TrackFx,
};
use crate::pattern::{Note, Pattern};
use crate::pitch::{midi_to_hz, step_midi};
use crate::sequencer::{Performer, Sequencer};
use crate::voice::velocity_to_gain;
use crate::voice_pool::VoicePool;

/// Voices in the pool. Ten is what a player's two hands plus a sequence need, and one block of ten 303s is cheap: a voice
/// that is idle costs one branch.
pub const VOICES: usize = 10;

/// LFOs on the machine. Two: one is usually enough, and a third would be a second page on a face that has one row.
pub const LFOS: usize = 2;

/// The countdown value that arms a phase reset on the next delivered step.
pub(crate) const COUNTDOWN_ARMED: u8 = 0;

/// A zone's sustain loop: the span a held note wraps inside, in sample indices into the zone's file. It is independent
/// of the playback region and may lie anywhere in the file, including past the playback end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub start: f32,
    pub end: f32,
}

/// The part of a zone's file the voice plays: the start and end of the trimmed playback region, and an optional sustain
/// loop anywhere in the file. Sample indices into the zone's file, resolved at compile time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub start: f32,
    pub end: f32,
    pub sustain: Option<Loop>,
}

impl Region {
    /// The whole file, one-shot: what a factory zone and a v16 document both mean.
    pub fn whole(len: usize) -> Self {
        Self {
            start: 0.0,
            end: len as f32,
            sustain: None,
        }
    }

    /// The region's length in samples.
    pub fn span(&self) -> f32 {
        (self.end - self.start).max(0.0)
    }

    /// Whether the region has a usable sustain loop: finite bounds with `start < end`. A malformed
    /// loop is treated as a one-shot everywhere a region is read or finished.
    pub fn is_looped(&self) -> bool {
        match self.sustain {
            Some(sustain) => {
                sustain.start.is_finite() && sustain.end.is_finite() && sustain.end > sustain.start
            }
            None => false,
        }
    }

    /// The one place every region invariant is decided: `0 <= start < end <= len`, and when a sustain loop is present
    /// `0 <= sustain.start < sustain.end <= len` — the loop is independent of the playback start and end and may start at
    /// the playback end and run to the end of the file. Load, import and the card all go through it, so a hand-edited
    /// document or a drag can never hand the voice a region it would read backwards.
    pub fn clamped(self, len: usize) -> Self {
        let max = len as f32;
        if len == 0 {
            return Self::whole(0);
        }
        let mut start = if self.start.is_finite() {
            self.start
        } else {
            0.0
        };
        let mut end = if self.end.is_finite() { self.end } else { max };
        start = start.clamp(0.0, max);
        end = end.clamp(0.0, max);
        if start > end {
            std::mem::swap(&mut start, &mut end);
        }
        if start == end {
            return Self::whole(len);
        }
        let sustain = self.sustain.and_then(|sustain| {
            if !sustain.start.is_finite() || !sustain.end.is_finite() {
                return None;
            }
            let mut loop_start = sustain.start.clamp(0.0, max);
            let mut loop_end = sustain.end.clamp(0.0, max);
            if loop_start > loop_end {
                std::mem::swap(&mut loop_start, &mut loop_end);
            }
            (loop_start < loop_end).then_some(Loop {
                start: loop_start,
                end: loop_end,
            })
        });
        Self {
            start,
            end,
            sustain,
        }
    }
}

/// One key range of a patch: a recording, the note it was recorded at, and the keys that reach for it.
#[derive(Clone, Debug)]
pub struct Zone {
    /// The file, mono, at the engine's rate — already decoded and resampled, because decoding on the audio path is the one
    /// thing this machine must never do.
    pub sample: Arc<[f32]>,
    /// The frequency the recording was made at. A note at this pitch plays the file at its own speed.
    pub root_hz: f32,
    /// The lowest and highest MIDI note that reaches this zone, inclusive.
    pub key_low: u8,
    pub key_high: u8,
    /// This zone's level in the patch, `0.0..=1.0`: the balance between a choir and a string bed under one hand.
    pub level: f32,
    /// The part of the file this zone plays, and the loop it sustains into.
    pub region: Region,
}

impl Zone {
    /// Whether a key reaches this zone.
    pub fn covers(&self, midi: u8) -> bool {
        midi >= self.key_low && midi <= self.key_high
    }

    /// Whether a held note wraps inside the region's sustain loop. Derived from the region, so the two cannot disagree.
    pub fn looped(&self) -> bool {
        self.region.is_looped()
    }
}

/// The six tone knobs of the machine, in knob domain — the same six the 303's face has, minus its waveform.
///
/// Named fields rather than an array because the sampler's face draws a seven-entry catalogue including `ZONE`, which is not
/// a tone at all; a positional array here would be a second hand-kept list agreeing with that catalogue by luck.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tone {
    pub tuning: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub env_mod: f32,
    pub decay: f32,
    pub accent: f32,
}

impl Tone {
    /// The six knobs a sampler arrives on: the 303's own launch patch.
    ///
    /// The tone here *is* the 303's tone — one filter, one envelope, one accent — so a sampler that opened on a different
    /// filter would be a second sound rather than the same one with a recording in it. The four numbers live in `voice` and
    /// `engine` beside the knobs they are, and this is the one place they are gathered into a sampler's launch.
    pub const LAUNCH: Tone = Tone {
        tuning: crate::engine::DEFAULT_TUNING_KNOB,
        cutoff: crate::voice::DEFAULT_CUTOFF_KNOB,
        resonance: crate::voice::DEFAULT_RESONANCE_KNOB,
        env_mod: crate::voice::DEFAULT_ENV_MOD_KNOB,
        decay: crate::voice::DEFAULT_DECAY_KNOB,
        accent: crate::voice::DEFAULT_ACCENT_KNOB,
    };
}

/// A patch: a name, the zones of its map, and the tone it launches with.
#[derive(Clone, Debug)]
pub struct Patch {
    /// The word a document stores and the card prints. Owned because a patch the player brought in has a name that
    /// exists only at runtime — the sixteen factory names are literals that arrive here as `String`s.
    pub name: String,
    pub zones: Vec<Zone>,
    /// What choosing this patch does to the six tone knobs. A patch is a sound, not only a sample set.
    pub launch: Tone,
}

impl Patch {
    /// The zone a key reaches, if any.
    ///
    /// A gap in a hand-built map is not the machine's business: what a key no range covers plays is the `ZONE` knob's zone,
    /// which `SamplerMachine::strike` asks for when this answers `None`. A neighbour's file would make a mistake in the map
    /// sound like a feature, and the factory patches cover the keyboard end to end, so the question does not arise for them.
    pub fn zone_for(&self, midi: u8) -> Option<&Zone> {
        self.zones.iter().find(|zone| zone.covers(midi))
    }

    /// Every zone whose root key cannot play it, in document order.
    ///
    /// A root outside the keyboard warns [`RootKeyWarning::OutsideKeyboard`]; a zone whose range does not cover its own
    /// clamped root key warns [`RootKeyWarning::NotInRange`]; a zone later in document order than the first zone covering
    /// its clamped root key warns [`RootKeyWarning::Shared`], naming that first zone (duplicate roots share a slot and
    /// range; a hand-built overlapping map is reported the same way). Distinct roots in a well-formed map yield no
    /// warnings.
    pub fn root_key_warnings(&self) -> Vec<ZoneRootWarning> {
        let mut warnings = Vec::new();
        for (zone_index, zone) in self.zones.iter().enumerate() {
            let raw = crate::pitch::hz_to_midi(zone.root_hz).round();
            if !(0.0..=127.0).contains(&raw) {
                warnings.push(ZoneRootWarning {
                    zone: zone_index,
                    warning: RootKeyWarning::OutsideKeyboard { note: raw as i32 },
                });
                continue;
            }
            let key = raw as u8;
            if !zone.covers(key) {
                warnings.push(ZoneRootWarning {
                    zone: zone_index,
                    warning: RootKeyWarning::NotInRange { key },
                });
                continue;
            }
            if let Some(first_zone) = self.zones.iter().position(|other| other.covers(key))
                && first_zone != zone_index
            {
                warnings.push(ZoneRootWarning {
                    zone: zone_index,
                    warning: RootKeyWarning::Shared { key, first_zone },
                });
            }
        }
        warnings
    }
}

/// Why a zone's root key cannot play it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RootKeyWarning {
    /// The zone's root frequency rounds to a MIDI note outside `0..=127`.
    OutsideKeyboard { note: i32 },
    /// The zone's own key range does not contain its clamped root key.
    NotInRange { key: u8 },
    /// An earlier zone in document order covers this root key first, so this zone never plays it.
    Shared { key: u8, first_zone: usize },
}

/// A zone index paired with the root-key warning it carries.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ZoneRootWarning {
    pub zone: usize,
    pub warning: RootKeyWarning,
}

/// The key ranges a set of roots lays out, one per root, in the order the roots were given.
///
/// A patch the player brought in has no hand-set ranges: its roots are the only input, and the map follows from them.
/// The boundary between two neighbours sits at the midpoint **in pitch** — the geometric mean of the two frequencies,
/// which between 32 Hz and 261 Hz is 92 Hz and not the 146 Hz an arithmetic midpoint would give — so a zone reaches
/// exactly as far as its ratio to each neighbour says it should. The lowest zone starts at key 0 and the highest ends at
/// 127, which is what makes "no gap" a property of the arithmetic rather than a rule to remember.
///
/// Every distinct-root slot's range contains its own [`root_key`]: the boundary between two neighbours is clamped between
/// the lower slot's root key and one below the higher slot's root key. Two zones rooted on the same note share one range:
/// a repeated root cannot split the map, so [`Patch::zone_for`] gives those keys to the first and the later duplicate is
/// reachable only with the `ZONE` knob.
pub fn lay_out(roots_hz: &[f32]) -> Vec<(u8, u8)> {
    let none = vec![None; roots_hz.len()];
    lay_out_with_overrides(roots_hz, &none)
}

/// The pitch slot of each root in `roots_hz`, in document order: roots that round to the same note share one slot, and
/// the slots themselves are numbered in increasing pitch.
///
/// The same grouping [`lay_out`] uses, exposed so a range edit can find the slot a zone belongs to and its neighbour's
/// slot without a second copy of the arithmetic.
pub fn pitch_slots(roots_hz: &[f32]) -> Vec<usize> {
    let distinct = distinct_pitches(roots_hz);
    roots_hz
        .iter()
        .map(|root| {
            distinct
                .iter()
                .position(|other| root_key(*other) == root_key(*root))
                .expect("every root is one of the distinct pitches")
        })
        .collect()
}

/// The key ranges a set of roots lays out, one per root, with an optional `key_high` split override per zone (`None` is
/// the auto map).
///
/// [`lay_out`] is the all-`None` case: a boundary between two pitch slots sits at the midpoint in pitch, the lowest slot
/// starts at key 0 and the highest ends at key 127. An override moves one slot's upper boundary, clamped to
/// `[root_key(lower slot), root_key(upper slot) - 1]` so every distinct-root slot keeps its own root key and the map
/// remains a gapless partition of `0..=127`. Zones sharing a root share one slot and one range; the first `Some`
/// override among that slot's zones in document order wins, and an override on the highest slot is ignored because the
/// top of the keyboard is fixed.
pub fn lay_out_with_overrides(roots_hz: &[f32], key_high: &[Option<u8>]) -> Vec<(u8, u8)> {
    const LOW: u8 = 0;
    const HIGH: u8 = 127;
    if roots_hz.is_empty() {
        return Vec::new();
    }
    let distinct = distinct_pitches(roots_hz);
    let slots = pitch_slots(roots_hz);
    let count = distinct.len();
    // The first Some in document order within each pitch slot; the slot owns the override, not the zone.
    let mut overrides: Vec<Option<u8>> = vec![None; count];
    for (index, slot) in slots.iter().enumerate() {
        if overrides[*slot].is_none()
            && let Some(Some(key)) = key_high.get(index)
        {
            overrides[*slot] = Some(*key);
        }
    }
    let mut slot_ranges: Vec<(u8, u8)> = Vec::with_capacity(count);
    let mut previous_high: i32 = -1;
    for slot in 0..count {
        let low = if slot == 0 {
            LOW
        } else {
            (previous_high + 1) as u8
        };
        let high = if slot + 1 == count {
            HIGH
        } else {
            let auto = boundary_of(distinct[slot], distinct[slot + 1]);
            let wanted = i32::from(overrides[slot].unwrap_or(auto));
            let minimum = i32::from(root_key(distinct[slot]));
            let maximum = i32::from(root_key(distinct[slot + 1])) - 1;
            wanted.clamp(minimum, maximum) as u8
        };
        slot_ranges.push((low, high));
        previous_high = i32::from(high);
    }
    slots.iter().map(|slot| slot_ranges[*slot]).collect()
}

/// The nearest MIDI key to `hz`, clamped to the keyboard `0..=127`: the root key a zone's range must contain and the
/// pitch slot its root belongs to.
pub fn root_key(hz: f32) -> u8 {
    crate::pitch::hz_to_midi(hz).round().clamp(0.0, 127.0) as u8
}

/// The last key of the lower of two zones: the midpoint in pitch, floored, so the cut between two keys sits within half a
/// semitone of it. Clamped below 127 because a boundary at the top would leave the upper zone no keys.
fn boundary_of(low_hz: f32, high_hz: f32) -> u8 {
    let middle = (low_hz * high_hz).sqrt();
    (crate::pitch::hz_to_midi(middle).floor() as i32).clamp(0, 126) as u8
}

/// Every distinct pitch in order, by frequency rather than by the note it rounds to: the boundary is a midpoint in pitch,
/// so rounding the roots first would move it. Two roots that round to the same note are one pitch here.
fn distinct_pitches(roots_hz: &[f32]) -> Vec<f32> {
    let mut distinct: Vec<f32> = roots_hz.to_vec();
    distinct.sort_by(f32::total_cmp);
    distinct.dedup_by(|a, b| root_key(*a) == root_key(*b));
    distinct
}

/// The token a sequence note carries: a monotonically issued number so a release can match only its own voice.
pub type NoteId = u64;

/// The source-agnostic pitched-voice operations shared by the sample players
/// and the FM machine. `PolyPlayer`, `PolyPatternFx` and `FxBridge` run over
/// this seam so a second pitched machine reuses the pattern and MIDI-effect
/// scheduling instead of copying it.
pub trait PolySurface {
    fn step_lfos(&mut self);
    fn arm_lfos(&mut self);
    fn note_on(&mut self, midi: u8, velocity: f32);
    fn note_off(&mut self, midi: u8);
    fn note_off_all(&mut self);
    /// Cut every voice to silence immediately, for panic.
    fn panic(&mut self);
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId>;
    fn release_note(&mut self, id: NoteId);
    fn token_active(&self, id: NoteId) -> bool;
    fn render(&mut self, out: &mut [f32]);
    fn sounding(&self) -> usize;
}

/// Why a voice sounds: the keyboard/MIDI key set, or a sequence note's token. Ownership decides what a release may
/// close; it does not protect a voice from being stolen when the pool is full.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Key,
    Seq(NoteId),
}

/// Ten voices, the patch they play, and the two LFOs over them. The pool and the sound, without a clock or a pattern
/// player: [`Sampler`] and [`PolySampler`] both drive this same base.
pub struct SamplerMachine {
    patch: Arc<Patch>,
    /// The ten voices, the note bookkeeping that allocates them, the tone, the amp envelope and the two LFOs — the half
    /// a chopper plays too.
    pool: VoicePool,
    /// The `ZONE` knob: which zone a key outside the map falls back to.
    zone: u8,
}

/// One sample of LFO routing, in the units the voices and the mixer take.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Modulation {
    /// Pitch multiplier, `2^(semitones / 12)`.
    pub(crate) pitch: f32,
    /// Cutoff offset in octaves.
    pub(crate) cutoff: f32,
    /// Amp gain offset around unity.
    pub(crate) amp: f32,
    /// Resonance knob-travel offset.
    pub(crate) resonance: f32,
    /// Envelope-amount knob-travel offset.
    pub(crate) env_mod: f32,
    /// Decay knob-travel offset.
    pub(crate) decay: f32,
}

/// Both LFOs' destinations, per sample, in each voice's own unit — the one `Dest` mapping both sampler-family
/// machines share.
pub(crate) fn modulation(lfos: &[Lfo; LFOS], values: [f32; LFOS]) -> Modulation {
    let mut pitch_semitones = 0.0;
    let mut modulation = Modulation::default();
    for (lfo, value) in lfos.iter().zip(values) {
        let depth = value * lfo.amount();
        // Written out in full: a new destination must fail to compile here rather than silently do nothing.
        match lfo.dest() {
            Dest::Pitch => pitch_semitones += depth,
            Dest::Cutoff => modulation.cutoff += depth,
            Dest::Amp => modulation.amp += depth,
            // The mixer's, not the machine's: `render_slot`'s pan stage is where this lands.
            Dest::Pan => {}
            Dest::Resonance => modulation.resonance += depth,
            Dest::EnvMod => modulation.env_mod += depth,
            Dest::Decay => modulation.decay += depth,
            // LFO 1's route is consumed before LFO 2 ticks; any other holder of it is ignored defensively.
            Dest::Lfo2Rate => {}
        }
    }
    modulation.pitch = 2f32.powf(pitch_semitones / 12.0);
    modulation
}

/// The offset LFO 1's value puts on LFO 2's rate knob, if LFO 1 is routed to `Lfo2Rate`.
pub(crate) fn lfo2_rate_offset(lfo: &Lfo, value: f32) -> f32 {
    match lfo.dest() {
        Dest::Lfo2Rate => value * lfo.amount(),
        Dest::Pitch
        | Dest::Cutoff
        | Dest::Amp
        | Dest::Pan
        | Dest::Resonance
        | Dest::EnvMod
        | Dest::Decay => 0.0,
    }
}
impl SamplerMachine {
    pub fn new(sample_rate: f32, patch: Arc<Patch>) -> Self {
        let amp_env = AmpEnvSettings::legacy_sampler(patch.launch.decay);
        Self {
            pool: VoicePool::new(sample_rate, patch.launch, amp_env, true),
            patch,
            zone: 0,
        }
    }

    /// Swap the patch: what a note will play. Notes already sounding keep the file they were struck with — the `Arc` in the
    /// voice is what keeps a swapped-out patch alive for the block that is still playing it.
    pub fn set_patch(&mut self, patch: Arc<Patch>) {
        self.patch = patch;
        // The ZONE knob cannot name a zone the new patch does not have.
        self.zone = self.clamp_zone(self.zone);
    }

    /// What every voice and both LFOs are told: the six tone knobs, the two LFOs' routing, and the `ZONE` knob.
    ///
    /// Re-stated every block, like the drum machine's kit, so a dial turn is heard at once and nothing is retriggered.
    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        self.zone = self.clamp_zone(zone);
        self.pool.set_tone_and_lfos(tone, lfos);
    }

    /// Live `STRETCH` request: new notes sample it, sounding notes keep the mode they were struck with.
    pub fn set_stretch(&mut self, on: bool) {
        self.pool.set_stretch(on);
    }

    /// Live stretch quality (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral): new notes sample it,
    /// sounding notes keep the quality they were struck with.
    pub fn set_live(&mut self, live: bool) {
        self.pool.set_live(live);
    }

    /// Session tempo in BPM for live stretch: the pool's voices follow it as a speed relative to the 130 BPM launch tempo.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.pool.set_tempo_speed(tempo_speed(bpm));
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings costs no work, so the renderer can call this
    /// every block alongside [`SamplerMachine::set_params`].
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        self.pool.set_amp_env(settings);
    }

    /// A fresh start or resume re-arms both LFO retriggers for the first delivered step.
    fn arm_lfos(&mut self) {
        self.pool.arm_lfos();
    }

    /// Advance the LFO retrigger schedule by one clock step. Called once per delivered step, independent of the pattern's
    /// length, so an interval longer than the bar carries into the next pattern.
    fn step_lfos(&mut self) {
        self.pool.step_lfos();
    }

    fn clamp_zone(&self, zone: u8) -> u8 {
        let last = self
            .patch
            .zones
            .len()
            .saturating_sub(1)
            .min(usize::from(u8::MAX)) as u8;
        zone.min(last)
    }

    /// The rack's performance transpose, in semitones: every note bends, and nothing is saved.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.pool.set_transpose(semitones);
    }

    /// Play `midi` at `velocity` in `0.0..=1.0` from the keyboard/MIDI key set. A key the map does not reach plays the
    /// `ZONE` knob's zone.
    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        self.start_voice(midi, velocity, false, Owner::Key);
    }

    /// Release `midi`: the newest keyboard voice holding it starts its release. A sequence voice on the same pitch is
    /// untouched — only its own token can close it.
    pub fn note_off(&mut self, midi: u8) {
        self.pool.note_off(midi);
    }

    /// Silence everything, releasing each voice rather than cutting it: a stop fades the tails out.
    pub fn note_off_all(&mut self) {
        self.pool.note_off_all();
    }

    /// Cut every voice to silence immediately, for panic.
    pub fn panic(&mut self) {
        self.pool.panic();
    }

    /// How many voices are still sounding — what a face shows and what a test can see the pool by.
    pub fn sounding(&self) -> usize {
        self.pool.sounding()
    }

    /// Whether a keyboard key holds `midi`: a sequence note is not a keyboard key.
    pub fn is_held(&self, midi: u8) -> bool {
        self.pool.is_held(midi)
    }

    /// Strike `midi` for the sequence, taking a voice and returning its token. `None` when the patch has no zone to play.
    pub fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        let id = self.pool.next_note_id();
        self.start_voice(midi, velocity, accent, Owner::Seq(id))?;
        Some(id)
    }

    /// Release the sequence note `id`: its voice starts its release only if that token still holds it.
    pub fn release_note(&mut self, id: NoteId) {
        self.pool.release_note(id);
    }

    /// Retune the voice of `id` without retriggering (the mono sampler's slide). False when the token no longer holds
    /// a voice — the voice was stolen or already released.
    pub fn glide_note(&mut self, id: NoteId, midi: u8) -> bool {
        self.pool.glide(id, midi, midi_to_hz(f32::from(midi)))
    }

    /// Strike `midi`, taking a voice for it according to `owner`, and return that voice's index.
    fn start_voice(
        &mut self,
        midi: u8,
        velocity: f32,
        accent: bool,
        owner: Owner,
    ) -> Option<usize> {
        // A key the map does not reach plays the `ZONE` knob's zone: a patch whose ranges leave a hole is not silent there, it
        // plays the sample a hand chose. What the voice needs is copied out first, so the borrow of the patch ends before the
        // pool does its own bookkeeping.
        let (sample, root_hz, region, level) = {
            let zone = self
                .patch
                .zone_for(midi)
                .or_else(|| self.patch.zones.get(usize::from(self.zone)))?;
            (
                Arc::clone(&zone.sample),
                zone.root_hz,
                zone.region,
                zone.level,
            )
        };
        let index = self.pool.claim(midi, owner);
        let hz = midi_to_hz(f32::from(midi));
        let level = level.clamp(0.0, 1.0);
        // The zone's own level and the note's velocity are the same gain as far as the voice is concerned, and the voice
        // speaks velocity in whole MIDI steps — so they are multiplied here rather than kept as a second field.
        let velocity = (velocity.clamp(0.0, 1.0) * level * 127.0).round() as u8;
        let voice = self.pool.voice_mut(index);
        voice.set_sample(sample, root_hz, region);
        voice.note_at(hz, accent, velocity);
        Some(index)
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the rack to apply where it applies a strip's pan.
    pub fn pan(&self) -> f32 {
        self.pool.pan()
    }

    /// Every MIDI note a keyboard key is still holding — the set a reader compares a keyboard against, so a key let go
    /// releases exactly its own note and nothing else. A sequence note is not here.
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.pool.held()
    }

    /// Render the next `out.len()` samples from the pool and both LFOs, allocating nothing.
    pub fn render(&mut self, out: &mut [f32]) {
        self.pool.render(out);
    }
}

pub(crate) const PATTERN_TOKEN_BASE: Token = 0x1000;

pub(crate) fn take_pattern_token(next: &mut Token) -> Token {
    let token = *next;
    *next = next.wrapping_add(1);
    if *next < PATTERN_TOKEN_BASE {
        *next = PATTERN_TOKEN_BASE;
    }
    token
}

impl PolySurface for SamplerMachine {
    fn step_lfos(&mut self) {
        SamplerMachine::step_lfos(self);
    }
    fn arm_lfos(&mut self) {
        SamplerMachine::arm_lfos(self);
    }
    fn note_on(&mut self, midi: u8, velocity: f32) {
        SamplerMachine::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        SamplerMachine::note_off(self, midi);
    }
    fn note_off_all(&mut self) {
        SamplerMachine::note_off_all(self);
    }
    fn panic(&mut self) {
        SamplerMachine::panic(self);
    }
    fn strike(&mut self, midi: u8, velocity: f32, accent: bool) -> Option<NoteId> {
        SamplerMachine::strike(self, midi, velocity, accent)
    }
    fn release_note(&mut self, id: NoteId) {
        SamplerMachine::release_note(self, id);
    }
    fn token_active(&self, id: NoteId) -> bool {
        self.pool.token_active(id)
    }
    fn render(&mut self, out: &mut [f32]) {
        SamplerMachine::render(self, out);
    }
    fn sounding(&self) -> usize {
        SamplerMachine::sounding(self)
    }
}

struct FxVoiceMap {
    entries: [(Token, NoteId); MAX_PENDING_EVENTS],
    len: usize,
}

impl FxVoiceMap {
    fn new() -> Self {
        Self {
            entries: [(0, 0); MAX_PENDING_EVENTS],
            len: 0,
        }
    }

    fn insert(&mut self, token: Token, id: NoteId) -> bool {
        if self.len >= MAX_PENDING_EVENTS {
            return false;
        }
        self.entries[self.len] = (token, id);
        self.len += 1;
        true
    }

    fn remove(&mut self, token: Token) -> Option<NoteId> {
        let pos = self.entries[..self.len]
            .iter()
            .position(|(entry_token, _)| *entry_token == token)?;
        let id = self.entries[pos].1;
        let last = self.len - 1;
        self.entries[pos] = self.entries[last];
        self.len = last;
        Some(id)
    }
}

/// The MIDI-effect bridge shared by both samplers: runs the two-slot chain and maps output events onto token-owned
/// sequence voices, leaving keyboard-owned voices untouched.
pub(crate) struct FxBridge {
    fx: TrackFx,
    slots: [Option<midi_fx::Setting>; 2],
    pub(crate) active: bool,
    voices: FxVoiceMap,
}

impl FxBridge {
    pub(crate) fn new() -> Self {
        Self {
            fx: TrackFx::new(),
            slots: [None, None],
            active: false,
            voices: FxVoiceMap::new(),
        }
    }

    pub(crate) fn set_midi_fx<M: PolySurface>(
        &mut self,
        slots: [Option<midi_fx::Setting>; 2],
        bpm: f32,
        sample_rate: f32,
        machine: &mut M,
    ) {
        let new_active = slots[0].is_some() || slots[1].is_some();
        if self.active && !new_active {
            self.flush(machine);
        }
        self.slots = slots;
        self.fx.configure(slots, bpm, sample_rate);
        self.active = new_active;
    }

    pub(crate) fn update_tempo(&mut self, bpm: f32, sample_rate: f32) {
        if self.active {
            self.fx.configure(self.slots, bpm, sample_rate);
        }
    }

    pub(crate) fn source_on(
        &mut self,
        token: Token,
        note: u8,
        velocity: u8,
        accent: bool,
        length: Option<u32>,
    ) {
        self.fx.source_on(token, note, velocity, accent, length);
    }

    pub(crate) fn source_off(&mut self, token: Token) {
        self.fx.source_off(token);
    }

    pub(crate) fn flush<M: PolySurface>(&mut self, machine: &mut M) {
        let mut buffer = EventBuffer::new();
        self.fx.flush(&mut buffer);
        for i in 0..self.voices.len {
            machine.release_note(self.voices.entries[i].1);
        }
        self.voices.len = 0;
    }

    fn apply_event<M: PolySurface>(&mut self, event: NoteEvent, machine: &mut M) {
        if event.on {
            if let Some(old) = self.voices.remove(event.token) {
                machine.release_note(old);
            }
            let gain = velocity_to_gain(event.velocity);
            if let Some(id) = machine.strike(event.note, gain, event.accent)
                && !self.voices.insert(event.token, id)
            {
                machine.release_note(id);
            }
        } else if let Some(id) = self.voices.remove(event.token) {
            machine.release_note(id);
        }
    }

    pub(crate) fn render<M: PolySurface>(&mut self, machine: &mut M, out: &mut [f32]) {
        if !self.active {
            machine.render(out);
            return;
        }
        if out.is_empty() {
            return;
        }
        let mut buffer = EventBuffer::new();
        self.fx.process(out.len() as u32, &mut buffer);
        let mut cursor = 0usize;
        for i in 0..buffer.len() {
            let Some(timed) = buffer.get(i) else {
                break;
            };
            let at = (timed.at as usize).min(out.len());
            if at > cursor {
                machine.render(&mut out[cursor..at]);
                cursor = at;
            }
            self.apply_event(timed.event, machine);
        }
        if cursor < out.len() {
            machine.render(&mut out[cursor..]);
        }
    }
}

/// What identifies a held roll note's own next start: the `Pattern.notes` table slot it came from, the cell it starts
/// at and the pitch it sounds. A different note at the same column has a different slot, and a live pattern edit that
/// moves or replaces the note sharing a slot is a new start rather than the held note's own restart.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(crate) struct NoteSource {
    slot: usize,
    start: u8,
    midi: i32,
}

impl NoteSource {
    pub(crate) fn of(slot: usize, note: &Note) -> Self {
        Self {
            slot,
            start: note.start,
            midi: note.midi(),
        }
    }
}

const EMPTY_NOTE_SOURCE: NoteSource = NoteSource {
    slot: 0,
    start: 0,
    midi: 0,
};

#[derive(Copy, Clone)]
struct PatternNoteFx {
    token: Token,
    remaining: u16,
    /// The note this start came from, so a still-held note can suppress only its own restart.
    source: NoteSource,
}

const EMPTY_PATTERN_NOTE_FX: PatternNoteFx = PatternNoteFx {
    token: 0,
    remaining: 0,
    source: EMPTY_NOTE_SOURCE,
};

struct MonoPatternFx {
    active: Option<PatternNoteFx>,
}

impl MonoPatternFx {
    fn new() -> Self {
        Self { active: None }
    }

    fn clear(&mut self, bridge: &mut FxBridge) {
        if let Some(note) = self.active.take() {
            bridge.source_off(note.token);
        }
    }

    fn step(
        &mut self,
        at: usize,
        pattern: &Pattern,
        machine: &mut SamplerMachine,
        bridge: &mut FxBridge,
        next_token: &mut Token,
    ) {
        machine.step_lfos();
        if let Some(mut note) = self.active {
            note.remaining = note.remaining.saturating_sub(1);
            if note.remaining == 0 {
                bridge.source_off(note.token);
                self.active = None;
            } else {
                self.active = Some(note);
            }
        }
        let step = &pattern.steps[at];
        if !(step.on && step.audible()) {
            return;
        }
        let cells_left = pattern.len().saturating_sub(at).max(1) as u8;
        let length = step.length.max(1).min(cells_left);
        if let Some(previous) = self.active.take() {
            bridge.source_off(previous.token);
        }
        let token = take_pattern_token(next_token);
        let note = step.midi().clamp(0, 127) as u8;
        bridge.source_on(token, note, step.velocity, step.accent, None);
        self.active = Some(PatternNoteFx {
            token,
            remaining: u16::from(length),
            source: EMPTY_NOTE_SOURCE,
        });
    }

    fn release(&mut self, machine: &mut SamplerMachine, bridge: &mut FxBridge) {
        self.clear(bridge);
        bridge.flush(machine);
    }

    fn arm(&mut self, machine: &mut SamplerMachine, bridge: &mut FxBridge) {
        self.clear(bridge);
        machine.arm_lfos();
    }
}

pub(crate) struct PolyPatternFx {
    notes: [PatternNoteFx; MAX_HELD_NOTES],
    pub(crate) len: usize,
}

impl PolyPatternFx {
    pub(crate) fn new() -> Self {
        Self {
            notes: [EMPTY_PATTERN_NOTE_FX; MAX_HELD_NOTES],
            len: 0,
        }
    }

    pub(crate) fn clear(&mut self, bridge: &mut FxBridge) {
        for i in 0..self.len {
            bridge.source_off(self.notes[i].token);
        }
        self.len = 0;
    }

    pub(crate) fn step<M: PolySurface>(
        &mut self,
        at: usize,
        pattern: &Pattern,
        machine: &mut M,
        bridge: &mut FxBridge,
        next_token: &mut Token,
    ) {
        machine.step_lfos();
        let mut kept = 0;
        for i in 0..self.len {
            let mut note = self.notes[i];
            note.remaining = note.remaining.saturating_sub(1);
            if note.remaining == 0 {
                bridge.source_off(note.token);
            } else {
                self.notes[kept] = note;
                kept += 1;
            }
        }
        self.len = kept;

        // Notes whose start is outside the bar never match `at`, so a narrower grid holds them. A roll note's length
        // is whole cells and may run past the bar: the countdown, not the bar edge, decides when it ends.
        for (slot, note) in pattern
            .notes
            .iter()
            .enumerate()
            .filter_map(|(slot, note)| note.map(|note| (slot, note)))
        {
            if usize::from(note.start) != at || !note.audible() {
                continue;
            }
            let source = NoteSource::of(slot, &note);
            // A note still held from the same table slot suppresses its own restart at the next loop's start
            // column; a different note at the same column has a different slot and still starts.
            if self.notes[..self.len]
                .iter()
                .any(|held| held.source == source)
            {
                continue;
            }
            if self.len >= MAX_HELD_NOTES {
                continue;
            }
            let midi = note.midi().clamp(0, 127) as u8;
            let length = note.length.max(1);
            let token = take_pattern_token(next_token);
            bridge.source_on(token, midi, note.velocity, note.accent, None);
            self.notes[self.len] = PatternNoteFx {
                token,
                remaining: length,
                source,
            };
            self.len += 1;
        }
    }

    pub(crate) fn release<M: PolySurface>(&mut self, machine: &mut M, bridge: &mut FxBridge) {
        self.clear(bridge);
        bridge.flush(machine);
    }

    pub(crate) fn arm<M: PolySurface>(&mut self, machine: &mut M, bridge: &mut FxBridge) {
        self.clear(bridge);
        machine.arm_lfos();
    }
}

struct SamplerFxPerformer<'a> {
    machine: &'a mut SamplerMachine,
    bridge: &'a mut FxBridge,
    pattern: &'a mut MonoPatternFx,
    next_token: &'a mut Token,
}

impl Performer for SamplerFxPerformer<'_> {
    fn step(&mut self, at: usize, pattern: &Pattern) {
        let Self {
            machine,
            bridge,
            pattern: state,
            next_token,
        } = self;
        let machine: &mut SamplerMachine = machine;
        state.step(at, pattern, machine, bridge, next_token);
    }

    fn release(&mut self) {
        let Self {
            machine,
            bridge,
            pattern: state,
            ..
        } = self;
        let machine: &mut SamplerMachine = machine;
        state.release(machine, bridge);
    }

    fn render(&mut self, out: &mut [f32]) {
        let Self {
            machine, bridge, ..
        } = self;
        let machine: &mut SamplerMachine = machine;
        bridge.render(machine, out);
    }

    fn arm(&mut self) {
        let Self {
            machine,
            bridge,
            pattern: state,
            ..
        } = self;
        let machine: &mut SamplerMachine = machine;
        state.arm(machine, bridge);
    }
}

pub(crate) struct PolyFxPerformer<'a, M: PolySurface> {
    pub(crate) machine: &'a mut M,
    pub(crate) bridge: &'a mut FxBridge,
    pub(crate) pattern: &'a mut PolyPatternFx,
    pub(crate) next_token: &'a mut Token,
}

impl<M: PolySurface> Performer for PolyFxPerformer<'_, M> {
    fn step(&mut self, at: usize, pattern: &Pattern) {
        let Self {
            machine,
            bridge,
            pattern: state,
            next_token,
        } = self;
        let machine: &mut M = machine;
        state.step(at, pattern, machine, bridge, next_token);
    }

    fn release(&mut self) {
        let Self {
            machine,
            bridge,
            pattern: state,
            ..
        } = self;
        let machine: &mut M = machine;
        state.release(machine, bridge);
    }

    fn render(&mut self, out: &mut [f32]) {
        let Self {
            machine, bridge, ..
        } = self;
        let machine: &mut M = machine;
        bridge.render(machine, out);
    }

    fn arm(&mut self) {
        let Self {
            machine,
            bridge,
            pattern: state,
            ..
        } = self;
        let machine: &mut M = machine;
        state.arm(machine, bridge);
    }
}

/// The monophonic pattern player beneath [`Sampler`]: a step sounds one note, a slide retunes the one already sounding,
/// and a whole-cell length holds the note through following rests until its countdown reaches zero.
struct MonoPlayer {
    machine: SamplerMachine,
    /// The sequence note currently sounding, if any.
    note: Option<NoteId>,
    /// Its MIDI note.
    midi: Option<u8>,
    /// Whether the step just played asked to slide into the next.
    prev_slide: bool,
    /// Whole clock steps left before the note releases; counts down at each step boundary.
    remaining: u8,
}

impl MonoPlayer {
    fn new(sample_rate: f32, patch: Arc<Patch>) -> Self {
        Self {
            machine: SamplerMachine::new(sample_rate, patch),
            note: None,
            midi: None,
            prev_slide: false,
            remaining: 0,
        }
    }
}

impl Performer for MonoPlayer {
    /// One step of the mono line. Slide is checked before the previous note's countdown, so a length-1 slide glides and
    /// takes the slide step's own length; a rest clears slide while a note inside its length keeps holding.
    fn step(&mut self, at: usize, pattern: &Pattern) {
        self.machine.step_lfos();
        let step = &pattern.steps[at];
        let sounding = step.on && step.audible();
        let cells_left = pattern.len().saturating_sub(at).max(1) as u8;
        let length = step.length.max(1).min(cells_left);

        if sounding && self.prev_slide && self.midi.is_some() {
            let midi = step_midi(step.pitch, step.octave_offset).clamp(0, 127) as u8;
            if let Some(id) = self.note
                && self.machine.glide_note(id, midi)
            {
                self.midi = Some(midi);
                self.remaining = length;
                self.prev_slide = step.slide;
                return;
            }
        }

        if let Some(id) = self.note {
            if self.remaining > 0 {
                self.remaining -= 1;
            }
            if self.remaining == 0 {
                self.machine.release_note(id);
                self.note = None;
                self.midi = None;
            }
        }

        if !sounding {
            // A rest cannot glide out of anything, and a rest keeps its flags, so a slide on one is not passed on.
            self.prev_slide = false;
            return;
        }

        // A new note cuts whatever the sequence was holding, so a line is monophonic even on a polyphonic machine.
        if let Some(id) = self.note.take() {
            self.machine.release_note(id);
        }
        let midi = step_midi(step.pitch, step.octave_offset).clamp(0, 127) as u8;
        let velocity = velocity_to_gain(step.velocity);
        if let Some(id) = self.machine.strike(midi, velocity, step.accent) {
            self.note = Some(id);
            self.midi = Some(midi);
            self.remaining = length;
        }
        self.prev_slide = step.slide;
    }

    /// The sequence's note ends. The player's held keys are not the clock's to close.
    fn release(&mut self) {
        if let Some(id) = self.note.take() {
            self.machine.release_note(id);
        }
        self.midi = None;
        self.remaining = 0;
    }

    fn render(&mut self, out: &mut [f32]) {
        self.machine.render(out);
    }

    /// A start strikes its first note: the slide history belongs to the run, so the last step of the run before cannot
    /// retune it with the gate still shut.
    fn arm(&mut self) {
        if let Some(id) = self.note.take() {
            self.machine.release_note(id);
        }
        self.midi = None;
        self.remaining = 0;
        self.prev_slide = false;
        self.machine.arm_lfos();
    }
}

/// The monophonic sampler as the rack holds it: the 303's clock, and the shared pool under a [`MonoPlayer`].
pub struct Sampler {
    sample_rate: f32,
    sequencer: Sequencer,
    player: MonoPlayer,
    bridge: FxBridge,
    pattern: MonoPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl Sampler {
    pub fn new(sample_rate: f32, patch: Arc<Patch>) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: MonoPlayer::new(sample_rate, patch),
            bridge: FxBridge::new(),
            pattern: MonoPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    /// Swap the patch this machine plays: every note after this one uses it, and notes already sounding keep theirs.
    pub fn set_patch(&mut self, patch: Arc<Patch>) {
        self.player.machine.set_patch(patch);
    }

    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        self.player.machine.set_params(tone, lfos, zone);
    }

    /// Live `STRETCH` request: new notes sample it, sounding notes keep the mode they were struck with.
    pub fn set_stretch(&mut self, on: bool) {
        self.player.machine.set_stretch(on);
    }

    /// Live stretch quality (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral): new notes sample it,
    /// sounding notes keep the quality they were struck with.
    pub fn set_live(&mut self, live: bool) {
        self.player.machine.set_live(live);
    }

    /// Set the machine's ADSR amp envelope.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        self.player.machine.set_amp_env(settings);
    }

    /// Set the two track slots' MIDI effects; `None` is bypassed or an audio kind.
    pub fn set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2]) {
        let new_active = slots[0].is_some() || slots[1].is_some();
        let was_active = self.bridge.active;
        let bpm = self.sequencer.clock().bpm();
        if was_active != new_active {
            if was_active {
                self.pattern.clear(&mut self.bridge);
            } else {
                self.player.release();
                self.player.machine.note_off_all();
                self.player.midi = None;
                self.player.remaining = 0;
                self.player.prev_slide = false;
            }
        }
        self.bridge
            .set_midi_fx(slots, bpm, self.sample_rate, &mut self.player.machine);
    }

    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        if self.bridge.active {
            if self.paused {
                return;
            }
            let velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
            self.bridge
                .source_on(u32::from(midi), midi, velocity, false, None);
        } else {
            self.player.machine.note_on(midi, velocity);
        }
    }

    /// Play a MIDI note with velocity and accent through the active MIDI-effect chain.
    pub fn midi_note_on(&mut self, midi: u8, velocity: u8, accent: bool) {
        if self.paused {
            return;
        }
        if self.bridge.active {
            self.bridge
                .source_on(u32::from(midi), midi, velocity, accent, None);
        } else {
            self.player
                .machine
                .note_on(midi, velocity_to_gain(velocity));
        }
    }

    pub fn note_off(&mut self, midi: u8) {
        if self.bridge.active {
            if self.paused {
                return;
            }
            self.bridge.source_off(u32::from(midi));
        } else {
            self.player.machine.note_off(midi);
        }
    }

    /// Release a MIDI note started with [`Sampler::midi_note_on`].
    pub fn midi_note_off(&mut self, midi: u8) {
        if self.paused {
            return;
        }
        if self.bridge.active {
            self.bridge.source_off(u32::from(midi));
        } else {
            self.player.machine.note_off(midi);
        }
    }

    pub fn note_off_all(&mut self) {
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
    }

    pub fn sounding(&self) -> usize {
        self.player.machine.sounding()
    }

    pub fn is_held(&self, midi: u8) -> bool {
        self.player.machine.is_held(midi)
    }

    /// Every note a keyboard key is still holding — see [`SamplerMachine::held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.player.machine.held()
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the mixer's pan stage.
    pub fn pan(&self) -> f32 {
        self.player.machine.pan()
    }

    /// Fill `out` with the next block.
    pub fn render(&mut self, out: &mut [f32]) {
        let active = self.bridge.active;
        if active {
            let mut performer = SamplerFxPerformer {
                machine: &mut self.player.machine,
                bridge: &mut self.bridge,
                pattern: &mut self.pattern,
                next_token: &mut self.next_pattern_token,
            };
            self.sequencer.render(&mut performer, out);
        } else {
            let Self {
                sequencer, player, ..
            } = self;
            sequencer.render(player, out);
        }
    }

    pub fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern(pattern);
    }

    pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern_at_bar(pattern);
    }

    /// TEMPO, in BPM; the clock clamps it to the panel's range.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.sequencer.set_bpm(bpm);
        let bpm = self.sequencer.clock().bpm();
        self.player.machine.set_bpm(bpm);
        self.bridge.update_tempo(bpm, self.sample_rate);
    }

    /// SWING, `0.0` straight to `1.0` full shuffle — the same clock control the 303 and the drums have.
    pub fn set_swing(&mut self, swing: f32) {
        self.sequencer.set_swing(swing);
    }

    /// The step being played, `0..pattern.len()`.
    pub fn position(&self) -> usize {
        self.sequencer.position()
    }

    pub fn start(&mut self) {
        self.paused = false;
        self.sequencer.start();
    }

    pub fn start_at(&mut self, step: usize) {
        self.paused = false;
        self.sequencer.start_at(step);
    }

    pub fn start_later(&mut self, step: usize, silence: usize) {
        self.paused = false;
        self.sequencer.start_later(step, silence);
    }

    /// Stop the transport: every voice releases, so a long sample is cut where the stop says.
    pub fn stop(&mut self) {
        self.paused = false;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    /// Panic: stop the clock, flush MIDI effects and cut every voice to silence now.
    pub fn panic(&mut self) {
        self.paused = false;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.panic();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    /// Stop the clock and keep the step, so [`Sampler::resume`] carries on from it.
    pub fn pause(&mut self) {
        self.paused = true;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
        self.sequencer.stop();
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.sequencer.resume();
    }

    pub fn set_reverse(&mut self, on: bool) {
        self.sequencer.set_reverse(on);
    }

    /// The direction this machine is actually playing.
    pub fn is_reverse(&self) -> bool {
        self.sequencer.is_reverse()
    }

    pub fn bar_line(&self) -> Option<usize> {
        self.sequencer.bar_line()
    }

    /// The rack's performance transpose, in semitones: every note bends, and nothing is saved.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.player.machine.set_transpose(semitones);
    }
}

/// The polyphonic pattern player beneath [`PolySampler`]: a fixed table of active sequence notes, each counting down its
/// whole-cell length over the shared ten-voice pool.
pub(crate) struct PolyPlayer<M: PolySurface = SamplerMachine> {
    pub(crate) machine: M,
    /// The live sequence notes, how many clock steps they still hold and which note each came from, compact in
    /// `0..count`.
    active: [(NoteId, u16, NoteSource); VOICES],
    count: usize,
}

impl<M: PolySurface> PolyPlayer<M> {
    pub(crate) fn new(machine: M) -> Self {
        Self {
            machine,
            active: [(0, 0, EMPTY_NOTE_SOURCE); VOICES],
            count: 0,
        }
    }

    /// Drop entries whose voice was stolen, keeping the live ones compact.
    fn prune(&mut self) {
        let mut kept = 0;
        for index in 0..self.count {
            let entry = self.active[index];
            if self.machine.token_active(entry.0) {
                self.active[kept] = entry;
                kept += 1;
            }
        }
        self.count = kept;
    }

    /// Release every sequence note still in the table.
    fn release_all(&mut self) {
        for index in 0..self.count {
            self.machine.release_note(self.active[index].0);
        }
        self.count = 0;
    }

    /// Cut every voice and forget the sequence table immediately, for panic.
    pub(crate) fn panic(&mut self) {
        self.count = 0;
        self.machine.panic();
    }
}

impl<M: PolySurface> Performer for PolyPlayer<M> {
    fn step(&mut self, at: usize, pattern: &Pattern) {
        self.machine.step_lfos();
        // Every held note counts down at this boundary; at zero it releases, and a voice stolen from under a token is
        // dropped from the table rather than leaking a slot.
        let mut kept = 0;
        for index in 0..self.count {
            let (id, remaining, source) = self.active[index];
            let remaining = remaining.saturating_sub(1);
            if remaining == 0 || !self.machine.token_active(id) {
                self.machine.release_note(id);
            } else {
                self.active[kept] = (id, remaining, source);
                kept += 1;
            }
        }
        self.count = kept;

        // Notes whose start is outside the bar never match `at`, so a narrower grid holds them. A roll note's length
        // is whole cells and may run past the bar: the countdown, not the bar edge, decides when it ends.
        for (slot, note) in pattern
            .notes
            .iter()
            .enumerate()
            .filter_map(|(slot, note)| note.map(|note| (slot, note)))
        {
            if usize::from(note.start) != at || !note.audible() {
                continue;
            }
            let source = NoteSource::of(slot, &note);
            // A still-held note suppresses only its own restart; a different note at the same column still starts.
            if self.active[..self.count]
                .iter()
                .any(|&(id, _, held)| held == source && self.machine.token_active(id))
            {
                continue;
            }
            let midi = note.midi().clamp(0, 127) as u8;
            let length = note.length.max(1);
            let velocity = velocity_to_gain(note.velocity);
            if let Some(id) = self.machine.strike(midi, velocity, note.accent) {
                // A strike may steal a voice that was already tracked; prune so the table never leaks a slot.
                self.prune();
                if self.count < VOICES {
                    self.active[self.count] = (id, length, source);
                    self.count += 1;
                } else {
                    self.machine.release_note(id);
                }
            }
        }
    }

    fn release(&mut self) {
        self.release_all();
    }

    fn render(&mut self, out: &mut [f32]) {
        self.machine.render(out);
    }

    fn arm(&mut self) {
        self.release_all();
        self.machine.arm_lfos();
    }
}

/// The polyphonic sampler as the rack holds it: the 303's clock, the shared pool, and a fixed table of active notes.
pub struct PolySampler {
    sample_rate: f32,
    sequencer: Sequencer,
    player: PolyPlayer,
    bridge: FxBridge,
    pattern: PolyPatternFx,
    next_pattern_token: Token,
    paused: bool,
}

impl PolySampler {
    pub fn new(sample_rate: f32, patch: Arc<Patch>) -> Self {
        Self {
            sample_rate,
            sequencer: Sequencer::new(sample_rate),
            player: PolyPlayer::new(SamplerMachine::new(sample_rate, patch)),
            bridge: FxBridge::new(),
            pattern: PolyPatternFx::new(),
            next_pattern_token: PATTERN_TOKEN_BASE,
            paused: false,
        }
    }

    /// Swap the patch this machine plays: every note after this one uses it, and notes already sounding keep theirs.
    pub fn set_patch(&mut self, patch: Arc<Patch>) {
        self.player.machine.set_patch(patch);
    }

    pub fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        self.player.machine.set_params(tone, lfos, zone);
    }

    /// Live `STRETCH` request: new notes sample it, sounding notes keep the mode they were struck with.
    pub fn set_stretch(&mut self, on: bool) {
        self.player.machine.set_stretch(on);
    }

    /// Live stretch quality (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral): new notes sample it,
    /// sounding notes keep the quality they were struck with.
    pub fn set_live(&mut self, live: bool) {
        self.player.machine.set_live(live);
    }

    /// Set the machine's ADSR amp envelope.
    pub fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        self.player.machine.set_amp_env(settings);
    }

    /// Set the two track slots' MIDI effects; `None` is bypassed or an audio kind.
    pub fn set_midi_fx(&mut self, slots: [Option<midi_fx::Setting>; 2]) {
        let new_active = slots[0].is_some() || slots[1].is_some();
        let was_active = self.bridge.active;
        let bpm = self.sequencer.clock().bpm();
        if was_active != new_active {
            if was_active {
                self.pattern.clear(&mut self.bridge);
            } else {
                self.player.release();
                self.player.machine.note_off_all();
            }
        }
        self.bridge
            .set_midi_fx(slots, bpm, self.sample_rate, &mut self.player.machine);
    }

    pub fn note_on(&mut self, midi: u8, velocity: f32) {
        if self.bridge.active {
            if self.paused {
                return;
            }
            let velocity = (velocity.clamp(0.0, 1.0) * 127.0).round() as u8;
            self.bridge
                .source_on(u32::from(midi), midi, velocity, false, None);
        } else {
            self.player.machine.note_on(midi, velocity);
        }
    }

    /// Play a MIDI note with velocity and accent through the active MIDI-effect chain.
    pub fn midi_note_on(&mut self, midi: u8, velocity: u8, accent: bool) {
        if self.paused {
            return;
        }
        if self.bridge.active {
            self.bridge
                .source_on(u32::from(midi), midi, velocity, accent, None);
        } else {
            self.player
                .machine
                .note_on(midi, velocity_to_gain(velocity));
        }
    }

    pub fn note_off(&mut self, midi: u8) {
        if self.bridge.active {
            if self.paused {
                return;
            }
            self.bridge.source_off(u32::from(midi));
        } else {
            self.player.machine.note_off(midi);
        }
    }

    /// Release a MIDI note started with [`PolySampler::midi_note_on`].
    pub fn midi_note_off(&mut self, midi: u8) {
        if self.paused {
            return;
        }
        if self.bridge.active {
            self.bridge.source_off(u32::from(midi));
        } else {
            self.player.machine.note_off(midi);
        }
    }

    pub fn note_off_all(&mut self) {
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
    }

    pub fn sounding(&self) -> usize {
        self.player.machine.sounding()
    }

    pub fn is_held(&self, midi: u8) -> bool {
        self.player.machine.is_held(midi)
    }

    /// Every note a keyboard key is still holding — see [`SamplerMachine::held`].
    pub fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.player.machine.held()
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the mixer's pan stage.
    pub fn pan(&self) -> f32 {
        self.player.machine.pan()
    }

    /// Fill `out` with the next block.
    pub fn render(&mut self, out: &mut [f32]) {
        let active = self.bridge.active;
        if active {
            let mut performer = PolyFxPerformer {
                machine: &mut self.player.machine,
                bridge: &mut self.bridge,
                pattern: &mut self.pattern,
                next_token: &mut self.next_pattern_token,
            };
            self.sequencer.render(&mut performer, out);
        } else {
            let Self {
                sequencer, player, ..
            } = self;
            sequencer.render(player, out);
        }
    }

    pub fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern(pattern);
    }

    pub fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>) {
        self.sequencer.set_pattern_at_bar(pattern);
    }

    /// TEMPO, in BPM; the clock clamps it to the panel's range.
    pub fn set_bpm(&mut self, bpm: f32) {
        self.sequencer.set_bpm(bpm);
        let bpm = self.sequencer.clock().bpm();
        self.player.machine.set_bpm(bpm);
        self.bridge.update_tempo(bpm, self.sample_rate);
    }

    /// SWING, `0.0` straight to `1.0` full shuffle — the same clock control the 303 and the drums have.
    pub fn set_swing(&mut self, swing: f32) {
        self.sequencer.set_swing(swing);
    }

    /// The step being played, `0..pattern.len()`.
    pub fn position(&self) -> usize {
        self.sequencer.position()
    }

    pub fn start(&mut self) {
        self.paused = false;
        self.sequencer.start();
    }

    pub fn start_at(&mut self, step: usize) {
        self.paused = false;
        self.sequencer.start_at(step);
    }

    pub fn start_later(&mut self, step: usize, silence: usize) {
        self.paused = false;
        self.sequencer.start_later(step, silence);
    }

    /// Stop the transport: every voice releases, so a long sample is cut where the stop says.
    pub fn stop(&mut self) {
        self.paused = false;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    /// Panic: stop the clock, flush MIDI effects and cut every voice to silence now.
    pub fn panic(&mut self) {
        self.paused = false;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.panic();
        self.sequencer.stop();
        self.sequencer.settle_direction();
    }

    /// Stop the clock and keep the step, so [`PolySampler::resume`] carries on from it.
    pub fn pause(&mut self) {
        self.paused = true;
        if self.bridge.active {
            self.pattern.clear(&mut self.bridge);
            self.bridge.flush(&mut self.player.machine);
        }
        self.player.machine.note_off_all();
        self.sequencer.stop();
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.sequencer.resume();
    }

    pub fn set_reverse(&mut self, on: bool) {
        self.sequencer.set_reverse(on);
    }

    /// The direction this machine is actually playing.
    pub fn is_reverse(&self) -> bool {
        self.sequencer.is_reverse()
    }

    pub fn bar_line(&self) -> Option<usize> {
        self.sequencer.bar_line()
    }

    /// The rack's performance transpose, in semitones: every note bends, and nothing is saved.
    pub fn set_transpose(&mut self, semitones: i32) {
        self.player.machine.set_transpose(semitones);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Note;
    use crate::pitch::Pitch;

    fn test_patch() -> Arc<Patch> {
        let sample: Arc<[f32]> = Arc::from(vec![0.0f32; 4_800]);
        Arc::new(Patch {
            name: "TEST".to_string(),
            zones: vec![Zone {
                sample,
                root_hz: 440.0,
                key_low: 0,
                key_high: 127,
                level: 1.0,
                region: Region::whole(4_800),
            }],
            launch: Tone::LAUNCH,
        })
    }

    fn retriggering(steps: u8) -> Setting {
        Setting {
            rate: 0.5,
            shape: crate::lfo::Shape::Saw,
            dest: Dest::Pan,
            depth: 1.0,
            retrigger: steps,
            on: true,
        }
    }

    #[test]
    fn retrigger_counts_are_per_lfo() {
        let mut player = PolyPlayer::new(SamplerMachine::new(48_000.0, test_patch()));
        let pattern = Pattern::empty();
        player
            .machine
            .set_params(Tone::LAUNCH, [retriggering(4), retriggering(2)], 0);
        player.arm();
        player.step(0, &pattern);
        assert_eq!(player.machine.pool.retrigger_countdown(), [3, 1]);
        player.step(1, &pattern);
        assert_eq!(player.machine.pool.retrigger_countdown(), [2, 0]);
        player.step(2, &pattern);
        assert_eq!(player.machine.pool.retrigger_countdown(), [1, 1]);
        player.step(3, &pattern);
        assert_eq!(player.machine.pool.retrigger_countdown(), [0, 0]);
        player.step(4, &pattern);
        assert_eq!(
            player.machine.pool.retrigger_countdown(),
            [3, 1],
            "LFO 1 resets every four steps and LFO 2 every two"
        );
    }

    #[test]
    fn changing_the_retrigger_setting_resets_its_countdown() {
        let mut player = PolyPlayer::new(SamplerMachine::new(48_000.0, test_patch()));
        let pattern = Pattern::empty();
        player
            .machine
            .set_params(Tone::LAUNCH, [retriggering(4), retriggering(8)], 0);
        player.arm();
        player.step(0, &pattern);
        assert_eq!(player.machine.pool.retrigger_countdown(), [3, 7]);
        player
            .machine
            .set_params(Tone::LAUNCH, [retriggering(8), retriggering(8)], 0);
        assert_eq!(
            player.machine.pool.retrigger_countdown(),
            [0, 7],
            "only the changed LFO's countdown is reset"
        );
    }

    #[test]
    fn arm_lfos_zeros_the_countdowns() {
        let mut player = PolyPlayer::new(SamplerMachine::new(48_000.0, test_patch()));
        let pattern = Pattern::empty();
        player
            .machine
            .set_params(Tone::LAUNCH, [retriggering(4), retriggering(2)], 0);
        player.step(0, &pattern);
        player.arm();
        assert_eq!(
            player.machine.pool.retrigger_countdown(),
            [0, 0],
            "a fresh start re-arms both LFOs"
        );
    }

    #[test]
    fn poly_player_release_closes_only_sequence_tokens() {
        let mut player = PolyPlayer::new(SamplerMachine::new(48_000.0, test_patch()));
        let mut pattern = Pattern::empty();
        assert!(
            pattern
                .add_note(Note::new(Pitch::C, 4, 127, false, 0, 1))
                .is_some()
        );
        player.machine.note_on(60, 1.0); // a keyboard note on the same pitch as the sequence note
        player.step(0, &pattern);
        assert_eq!(player.machine.sounding(), 2);

        player.release();
        assert!(
            player.machine.is_held(60),
            "the held key survives the sequence release"
        );
        assert_eq!(player.machine.held().count(), 1);
        player.render(&mut vec![0.0f32; 4_800]);
        assert_eq!(player.machine.sounding(), 1, "only the held key remains");

        player.machine.note_off_all();
        player.render(&mut vec![0.0f32; 4_800]);
        assert_eq!(player.machine.sounding(), 0);
        assert_eq!(player.machine.held().count(), 0);
    }

    fn audible_patch() -> Arc<Patch> {
        let sample: Arc<[f32]> = Arc::from(
            (0..4_800)
                .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 48_000.0).sin() * 0.5)
                .collect::<Vec<f32>>(),
        );
        Arc::new(Patch {
            name: "AUDIBLE".to_string(),
            zones: vec![Zone {
                sample,
                root_hz: 440.0,
                key_low: 0,
                key_high: 127,
                level: 1.0,
                region: Region::whole(4_800),
            }],
            launch: Tone::LAUNCH,
        })
    }

    fn render_sampler_lfo(setting: Setting) -> Vec<f32> {
        let mut machine = SamplerMachine::new(48_000.0, audible_patch());
        machine.set_params(Tone::LAUNCH, [setting, Setting::default()], 0);
        machine.note_on(69, 1.0);
        let mut out = vec![0.0f32; 2_048];
        machine.render(&mut out);
        out
    }

    #[test]
    fn an_off_lfo_leaves_the_sampler_unmodulated_and_turning_it_on_restores_modulation() {
        for dest in [Dest::Pitch, Dest::Cutoff] {
            let off = Setting {
                rate: 0.8,
                shape: crate::lfo::Shape::Saw,
                dest,
                depth: 1.0,
                retrigger: 0,
                on: false,
            };
            let baseline = Setting { depth: 0.0, ..off };

            let mut machine = SamplerMachine::new(48_000.0, audible_patch());
            machine.set_params(Tone::LAUNCH, [off, Setting::default()], 0);
            machine.note_on(69, 1.0);
            let mut first = vec![0.0f32; 2_048];
            machine.render(&mut first);
            assert_eq!(
                first,
                render_sampler_lfo(baseline),
                "{dest:?}: an off LFO renders exactly the unmodulated sound"
            );

            machine.set_params(
                Tone::LAUNCH,
                [Setting { on: true, ..off }, Setting::default()],
                0,
            );
            let mut second = vec![0.0f32; 2_048];
            machine.render(&mut second);

            let mut unmodulated = SamplerMachine::new(48_000.0, audible_patch());
            unmodulated.set_params(Tone::LAUNCH, [baseline, Setting::default()], 0);
            unmodulated.note_on(69, 1.0);
            let mut reference = vec![0.0f32; 4_096];
            unmodulated.render(&mut reference);
            assert!(
                second
                    .iter()
                    .zip(&reference[2_048..])
                    .any(|(a, b)| (a - b).abs() > 1e-4),
                "{dest:?}: turning the LFO on restores modulation"
            );
        }

        // PAN is the mixer's destination, not part of the mono voice sum: read the machine's pan request instead.
        let pan_off = Setting {
            rate: 0.8,
            shape: crate::lfo::Shape::Saw,
            dest: Dest::Pan,
            depth: 1.0,
            retrigger: 0,
            on: false,
        };
        let pan_baseline = Setting {
            depth: 0.0,
            ..pan_off
        };
        let mut panned = SamplerMachine::new(48_000.0, audible_patch());
        let mut buf = vec![0.0f32; 2_048];
        panned.set_params(Tone::LAUNCH, [pan_baseline, Setting::default()], 0);
        panned.note_on(69, 1.0);
        panned.render(&mut buf);
        let baseline_pan = panned.pan();
        let mut panned_off = SamplerMachine::new(48_000.0, audible_patch());
        panned_off.set_params(Tone::LAUNCH, [pan_off, Setting::default()], 0);
        panned_off.note_on(69, 1.0);
        panned_off.render(&mut buf);
        assert_eq!(
            panned_off.pan(),
            baseline_pan,
            "an off PAN LFO matches the depth-zero pan baseline"
        );
        panned_off.set_params(
            Tone::LAUNCH,
            [
                Setting {
                    on: true,
                    ..pan_off
                },
                Setting::default(),
            ],
            0,
        );
        panned_off.render(&mut buf);
        assert!(
            (panned_off.pan() - baseline_pan).abs() > 1e-4,
            "turning the PAN LFO on restores pan modulation"
        );
    }

    #[test]
    fn an_off_lfo_one_puts_no_offset_on_lfo_two_rate() {
        let routed = Setting {
            rate: 0.8,
            shape: crate::lfo::Shape::Saw,
            dest: Dest::Lfo2Rate,
            depth: 1.0,
            retrigger: 0,
            on: false,
        };
        let not_routed = Setting {
            dest: Dest::Pitch,
            ..routed
        };
        let lfo2 = Setting {
            rate: 0.5,
            shape: crate::lfo::Shape::Sine,
            dest: Dest::Amp,
            depth: 1.0,
            retrigger: 0,
            on: true,
        };
        let mut routed_machine = SamplerMachine::new(48_000.0, audible_patch());
        routed_machine.set_params(Tone::LAUNCH, [routed, lfo2], 0);
        routed_machine.note_on(69, 1.0);
        let mut routed_out = vec![0.0f32; 2_048];
        routed_machine.render(&mut routed_out);

        let mut plain_machine = SamplerMachine::new(48_000.0, audible_patch());
        plain_machine.set_params(Tone::LAUNCH, [not_routed, lfo2], 0);
        plain_machine.note_on(69, 1.0);
        let mut plain_out = vec![0.0f32; 2_048];
        plain_machine.render(&mut plain_out);

        assert_eq!(
            routed_out, plain_out,
            "with LFO 1 off, routing it at LFO 2's rate must not offset LFO 2"
        );
    }

    #[test]
    fn poly_surface_delegates_ownership_and_release() {
        let mut machine = SamplerMachine::new(48_000.0, test_patch());
        let id = PolySurface::strike(&mut machine, 60, 0.8, false).expect("voice");
        assert!(PolySurface::token_active(&machine, id));
        PolySurface::release_note(&mut machine, id);
        let mut out = vec![0.0f32; 48_000];
        PolySurface::render(&mut machine, &mut out);
        assert_eq!(PolySurface::sounding(&machine), 0);
    }
}
