//! The ten voices a sampler-family machine plays, and everything re-stated into them every block.
//!
//! `SamplerMachine` and `ChopperMachine` differ only in how a note resolves to a sample, a region, a pitch and a
//! level. The pool of voices, the note bookkeeping that decides which voice a note takes, the two LFOs, the amp
//! envelope and the performance transpose are the same machine in both, so they live here once: the voice-stealing
//! rules have one home.

use std::sync::Arc;

use crate::adsr::AmpEnvSettings;
use crate::lfo::{Dest, Lfo, RETRIGGER_OFF, Setting, clamp_retrigger};
use crate::sampler::{
    COUNTDOWN_ARMED, LFOS, NoteId, Owner, Region, Tone, VOICES, lfo2_rate_offset, modulation,
};
use crate::voice::Voice;

/// The pitch a voice is born at, before its first note points it at a sample: never heard.
const SILENT_ROOT_HZ: f32 = 440.0;

/// Ten voices, the note bookkeeping over them, and the tone and two LFOs that drive them.
///
/// A machine holds one of these and adds only what makes it that machine: a sampler's zone map and `ZONE` knob, a
/// chopper's break, slice table and `SPEED`. Everything here is shared verbatim between the two.
pub(crate) struct VoicePool {
    voices: [Voice; VOICES],
    /// The MIDI note each voice is playing, so a `note_off` finds its voice and a repeat takes it back.
    notes: [Option<u8>; VOICES],
    /// Why each voice sounds: a keyboard key, or a sequence note's token.
    owners: [Option<Owner>; VOICES],
    next_note_id: NoteId,
    /// When each voice was struck: a full pool takes the lowest level, and the oldest when the levels tie.
    ages: [u64; VOICES],
    next_age: u64,
    lfos: [Lfo; LFOS],
    /// The LFO settings last told to the machine, re-stated into the LFOs every block.
    lfo_settings: [Setting; LFOS],
    /// Steps left until each LFO's next phase reset; [`COUNTDOWN_ARMED`] arms the next delivered step. Ignored while
    /// the LFO's retrigger is off.
    retrigger_countdown: [u8; LFOS],
    /// The six tone knobs, in knob domain.
    tone: Tone,
    /// The rack's performance transpose, in semitones, on top of the TUNING knob. Never saved.
    transpose: i32,
    /// The machine's ADSR amp envelope, in knob positions.
    amp_env: AmpEnvSettings,
    /// True once a caller supplied the envelope explicitly; until then the legacy sampler path keeps the amp decay tied
    /// to the tone `DECAY`, which is what the older sampler tests and direct engine callers expect.
    amp_env_explicit: bool,
    /// The live stretch toggle last given, re-stated into every voice; new notes sample it.
    stretch: bool,
    /// The stretch quality (`true` = `LIVE` WSOLA, `false` = `HI-Q` spectral) last given, re-stated
    /// into every voice; new notes sample it.
    live: bool,
    /// The session tempo speed last given, re-stated into every voice; sounding stretched notes follow it.
    tempo_speed: f32,
}

impl VoicePool {
    /// Ten voices pointed at silence, both LFOs at rest, and the tone and envelope the machine launches on.
    ///
    /// A voice is born pointed at silence: a note re-points it at its sample before anything is heard, so the pool is
    /// allocated once, here, and never again.
    pub(crate) fn new(sample_rate: f32, tone: Tone, amp_env: AmpEnvSettings, hi_q: bool) -> Self {
        let empty: Arc<[f32]> = Arc::from(Vec::new());
        let mut pool = Self {
            voices: std::array::from_fn(|_| {
                if hi_q {
                    Voice::sample_with_hi_q(
                        sample_rate,
                        Arc::clone(&empty),
                        SILENT_ROOT_HZ,
                        Region::whole(0),
                    )
                } else {
                    Voice::sample(
                        sample_rate,
                        Arc::clone(&empty),
                        SILENT_ROOT_HZ,
                        Region::whole(0),
                    )
                }
            }),
            notes: [None; VOICES],
            owners: [None; VOICES],
            next_note_id: 0,
            ages: [0; VOICES],
            next_age: 0,
            lfos: std::array::from_fn(|_| Lfo::new(sample_rate)),
            lfo_settings: [Setting::default(); LFOS],
            retrigger_countdown: [COUNTDOWN_ARMED; LFOS],
            tone,
            transpose: 0,
            amp_env,
            amp_env_explicit: false,
            stretch: false,
            live: true,
            tempo_speed: 1.0,
        };
        pool.apply_settings();
        pool
    }

    /// What every voice and both LFOs are told: the six tone knobs and the two LFOs' routing.
    ///
    /// Re-stated every block, like the drum machine's kit, so a dial turn is heard at once and nothing is retriggered.
    pub(crate) fn set_tone_and_lfos(&mut self, tone: Tone, mut lfos: [Setting; LFOS]) {
        for setting in &mut lfos {
            setting.retrigger = clamp_retrigger(setting.retrigger);
        }
        for (index, setting) in lfos.iter().enumerate() {
            if self.lfo_settings[index].retrigger != setting.retrigger {
                self.retrigger_countdown[index] = COUNTDOWN_ARMED;
            }
        }
        self.tone = tone;
        self.lfo_settings = lfos;
        self.apply_settings();
    }

    /// Set the machine's ADSR amp envelope. Re-stating unchanged settings costs no work, so the renderer can call this
    /// every block alongside the tone and LFO settings.
    pub(crate) fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        let settings = settings.clamped();
        if self.amp_env_explicit && self.amp_env == settings {
            return;
        }
        self.amp_env = settings;
        self.amp_env_explicit = true;
        for voice in &mut self.voices {
            voice.set_amp_env(settings);
        }
    }

    /// The rack's performance transpose, in semitones: every note bends, and nothing is saved.
    pub(crate) fn set_transpose(&mut self, semitones: i32) {
        self.transpose = semitones.clamp(-12, 12);
        self.apply_settings();
    }

    /// Live `STRETCH` request, stored and re-stated into all ten voices by [`Self::apply_settings`].
    pub(crate) fn set_stretch(&mut self, on: bool) {
        self.stretch = on;
        self.apply_settings();
    }

    /// Live stretch quality, stored and re-stated into all ten voices; new notes sample it.
    pub(crate) fn set_live(&mut self, live: bool) {
        self.live = live;
        self.apply_settings();
    }

    /// Session tempo speed for live stretch, stored and re-stated into all ten voices by [`Self::apply_settings`].
    pub(crate) fn set_tempo_speed(&mut self, tempo_speed: f32) {
        self.tempo_speed = tempo_speed;
        self.apply_settings();
    }

    /// A fresh start or resume re-arms both LFO retriggers for the first delivered step.
    pub(crate) fn arm_lfos(&mut self) {
        self.retrigger_countdown = [COUNTDOWN_ARMED; LFOS];
    }

    /// Advance the LFO retrigger schedule by one clock step. Called once per delivered step, independent of the
    /// pattern's length, so an interval longer than the bar carries into the next pattern.
    pub(crate) fn step_lfos(&mut self) {
        for index in 0..LFOS {
            let steps = self.lfo_settings[index].retrigger;
            if steps == RETRIGGER_OFF {
                self.retrigger_countdown[index] = COUNTDOWN_ARMED;
                continue;
            }
            if self.retrigger_countdown[index] == COUNTDOWN_ARMED {
                self.lfos[index].retrigger();
                self.retrigger_countdown[index] = steps;
            }
            self.retrigger_countdown[index] = self.retrigger_countdown[index].saturating_sub(1);
        }
    }

    /// The steps left until each LFO's next phase reset — the schedule the retrigger tests read.
    #[cfg(test)]
    pub(crate) fn retrigger_countdown(&self) -> [u8; LFOS] {
        self.retrigger_countdown
    }

    /// The token the next sequence strike takes: a monotonically issued number so a release can match only its own
    /// voice.
    pub(crate) fn next_note_id(&mut self) -> NoteId {
        self.next_note_id = self.next_note_id.wrapping_add(1);
        self.next_note_id
    }

    /// Record `midi` and `owner` on the voice a note takes, stamped with a fresh age, and return its index.
    ///
    /// Ownership decides which voice is taken: a keyboard key takes a free voice, the newest keyboard voice already
    /// playing that note, the quietest, then the oldest; a sequence strike never reuses a sounding same-pitch voice,
    /// so two overlapping notes on one pitch each get their own token.
    pub(crate) fn claim(&mut self, midi: u8, owner: Owner) -> usize {
        let index = match owner {
            Owner::Key => self.take_key_voice(midi),
            Owner::Seq(_) => self.take_sequence_voice(),
        };
        self.next_age += 1;
        let age = self.next_age;
        self.ages[index] = age;
        self.notes[index] = Some(midi);
        self.owners[index] = Some(owner);
        index
    }

    /// The voice at `index`, for the machine to point at its own sample and start.
    pub(crate) fn voice_mut(&mut self, index: usize) -> &mut Voice {
        &mut self.voices[index]
    }

    /// Release `midi`: the newest keyboard voice holding it starts its release. A sequence voice on the same pitch is
    /// untouched — only its own token can close it.
    pub(crate) fn note_off(&mut self, midi: u8) {
        if let Some(index) = self.newest_key_playing(midi) {
            self.voices[index].note_off();
            self.notes[index] = None;
            self.owners[index] = None;
        }
    }

    /// Silence everything, releasing each voice rather than cutting it: a stop fades the tails out.
    pub(crate) fn note_off_all(&mut self) {
        for ((voice, note), owner) in self
            .voices
            .iter_mut()
            .zip(self.notes.iter_mut())
            .zip(self.owners.iter_mut())
        {
            voice.note_off();
            *note = None;
            *owner = None;
        }
    }

    /// Cut every voice to silence immediately, for panic.
    pub(crate) fn panic(&mut self) {
        for ((voice, note), owner) in self
            .voices
            .iter_mut()
            .zip(self.notes.iter_mut())
            .zip(self.owners.iter_mut())
        {
            voice.panic();
            *note = None;
            *owner = None;
        }
    }

    /// How many voices are still sounding — what a face shows and what a test can see the pool by.
    pub(crate) fn sounding(&self) -> usize {
        self.voices.iter().filter(|voice| voice.is_active()).count()
    }

    /// How many voices preallocated the spectral `HI-Q` engine (tests only).
    #[cfg(test)]
    pub(crate) fn hi_q_engine_count(&self) -> usize {
        self.voices
            .iter()
            .filter(|voice| voice.has_hi_q_engine())
            .count()
    }

    /// Whether a keyboard key holds `midi`: a sequence note is not a keyboard key.
    pub(crate) fn is_held(&self, midi: u8) -> bool {
        self.voices
            .iter()
            .zip(self.notes.iter())
            .zip(self.owners.iter())
            .any(|((voice, note), owner)| {
                *note == Some(midi) && matches!(owner, Some(Owner::Key)) && voice.is_active()
            })
    }

    /// Every MIDI note a keyboard key is still holding — the set a reader compares a keyboard against, so a key let go
    /// releases exactly its own note and nothing else. A sequence note is not here.
    pub(crate) fn held(&self) -> impl Iterator<Item = u8> + '_ {
        self.owners
            .iter()
            .zip(self.notes.iter())
            .filter_map(|(owner, note)| match (owner, note) {
                (Some(Owner::Key), Some(midi)) => Some(*midi),
                _ => None,
            })
    }

    /// Release the sequence note `id`: its voice starts its release only if that token still holds it.
    pub(crate) fn release_note(&mut self, id: NoteId) {
        if let Some(index) = self.token_voice(id) {
            self.voices[index].note_off();
            self.notes[index] = None;
            self.owners[index] = None;
        }
    }

    /// Whether sequence token `id` still sounds in a voice of its own.
    pub(crate) fn token_active(&self, id: NoteId) -> bool {
        self.token_voice(id).is_some()
    }

    /// Retune the voice of token `id` to `midi` at `hz` without retriggering. False when the token no longer holds a
    /// voice — the voice was stolen or already released.
    pub(crate) fn glide(&mut self, id: NoteId, midi: u8, hz: f32) -> bool {
        if let Some(index) = self.token_voice(id) {
            self.notes[index] = Some(midi);
            self.voices[index].glide_to(hz);
            true
        } else {
            false
        }
    }

    /// The voice holding sequence token `id`, if it is still active.
    fn token_voice(&self, id: NoteId) -> Option<usize> {
        (0..VOICES).find(|index| {
            self.owners[*index] == Some(Owner::Seq(id)) && self.voices[*index].is_active()
        })
    }

    /// Choose the voice a keyboard note takes: a free one, the newest keyboard voice already playing that note, the
    /// quietest, then the oldest.
    fn take_key_voice(&self, midi: u8) -> usize {
        if let Some(index) = self.free_voice() {
            return index;
        }
        if let Some(index) = self.newest_key_playing(midi) {
            return index;
        }
        self.quietest_or_oldest()
    }

    /// Choose the voice a sequence strike takes: a free one, the quietest, then the oldest. A sequence strike never
    /// reuses a sounding same-pitch voice, so two overlapping notes on one pitch each get their own token.
    fn take_sequence_voice(&self) -> usize {
        if let Some(index) = self.free_voice() {
            return index;
        }
        self.quietest_or_oldest()
    }

    /// The first idle voice in the pool.
    fn free_voice(&self) -> Option<usize> {
        self.voices.iter().position(|voice| !voice.is_active())
    }

    /// The quietest voice, the oldest when levels tie.
    fn quietest_or_oldest(&self) -> usize {
        let mut chosen = 0;
        for index in 1..VOICES {
            let quieter = self.voices[index].level() < self.voices[chosen].level();
            let tied_and_older = self.voices[index].level() == self.voices[chosen].level()
                && self.ages[index] < self.ages[chosen];
            if quieter || tied_and_older {
                chosen = index;
            }
        }
        chosen
    }

    /// The newest keyboard voice holding `midi`.
    fn newest_key_playing(&self, midi: u8) -> Option<usize> {
        (0..VOICES)
            .filter(|index| {
                self.notes[*index] == Some(midi)
                    && matches!(self.owners[*index], Some(Owner::Key))
                    && self.voices[*index].is_active()
            })
            .max_by_key(|index| self.ages[*index])
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`, for the rack to apply where it applies a strip's pan.
    pub(crate) fn pan(&self) -> f32 {
        let mut pan = 0.0;
        for lfo in &self.lfos {
            if let Dest::Pan = lfo.dest() {
                pan += lfo.value() * lfo.amount();
            }
        }
        pan.clamp(-1.0, 1.0)
    }

    /// Re-state the tone knobs, the transpose, the amp envelope and the live stretch request into every voice, and both
    /// LFO settings into the LFOs.
    fn apply_settings(&mut self) {
        let Tone {
            tuning,
            cutoff,
            resonance,
            env_mod,
            decay,
            accent,
        } = self.tone;
        if !self.amp_env_explicit {
            self.amp_env.decay = decay.clamp(0.0, 1.0);
        }
        let amp_env = self.amp_env;
        let stretch = self.stretch;
        let live = self.live;
        let tempo_speed = self.tempo_speed;
        for voice in &mut self.voices {
            // The rack's transpose is on top of the TUNING knob, so both land in one place: the voice's own tuning.
            let semitones = crate::param::pitch_semitones(tuning, self.transpose);
            voice.set_tuning_semitones(semitones);
            voice.set_cutoff_knob(cutoff);
            voice.set_resonance_knob(resonance);
            voice.set_env_mod_knob(env_mod);
            voice.set_filter_decay_knob(decay);
            voice.set_amp_env(amp_env);
            voice.set_accent_knob(accent);
            voice.set_stretch(stretch);
            voice.set_live(live);
            voice.set_tempo_speed(tempo_speed);
        }
        for (lfo, setting) in self.lfos.iter_mut().zip(self.lfo_settings) {
            setting.apply_to(lfo);
        }
    }

    /// Render the next `out.len()` samples from the pool and both LFOs, allocating nothing.
    pub(crate) fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        for slot in out.iter_mut() {
            // LFO 1 ticks first; if it is routed at LFO 2's rate, its current value offsets LFO 2 for this very sample.
            let lfo1_value = self.lfos[0].tick();
            let lfo2_offset = lfo2_rate_offset(&self.lfos[0], lfo1_value);
            let lfo2_value = self.lfos[1].tick_with_rate_offset(lfo2_offset);
            let modulation = modulation(&self.lfos, [lfo1_value, lfo2_value]);
            let mut sum = 0.0;
            for voice in &mut self.voices {
                if !voice.is_active() {
                    continue;
                }
                // Pitch, cutoff and the three voice-knob offsets are set on every voice before its sample is rendered. An
                // LFO no voice is routed at leaves every one at its rest value, which is a bit-exact no-op.
                voice.set_pitch_mod(modulation.pitch);
                voice.set_cutoff_mod_octaves(modulation.cutoff);
                voice.set_resonance_mod(modulation.resonance);
                voice.set_env_mod_mod(modulation.env_mod);
                voice.set_decay_mod(modulation.decay);
                sum += voice.tick();
            }
            // `Amp` swings around unity, so a tremolo at full depth dips to half rather than cutting the note.
            *slot = sum * (1.0 + modulation.amp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_pool_builds_hi_q_engines_only_when_asked() {
        let sampler = VoicePool::new(
            48_000.0,
            Tone::LAUNCH,
            AmpEnvSettings::sampler_launch(),
            true,
        );
        assert_eq!(sampler.hi_q_engine_count(), VOICES);
        let wsola_only = VoicePool::new(
            48_000.0,
            Tone::LAUNCH,
            AmpEnvSettings::sampler_launch(),
            false,
        );
        assert_eq!(wsola_only.hi_q_engine_count(), 0);
    }
}
