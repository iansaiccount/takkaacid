//! The audio callback's brain: one block, every parameter, no allocation.
//!
//! `apply` is the only place a parameter reaches the 303's engine, so the mapping is unit-testable without a sound card.
//! `AudioRenderer` owns one [`Machine`] — the 303's engine or the drum machine, chosen once from the device's kind — reads
//! the shared state once per block, swaps the sequencer's pattern only when the UI actually published a new one, and copies
//! the mono result to every channel.
//!
//! **Known exception to "no allocation here":** retiring a pattern drops the previous `Arc<Pattern>` on the audio thread
//! (`self.pattern = latest`). It normally frees nothing, because the UI's bank holds the same pattern, but it is a freed
//! `Arc` in principle and the allocator is not async-signal-safe. The clean fix is to hand the retired `Arc` back to the
//! UI to drop, or to stop holding an `Arc` here at all and copy the sixteen steps; both are larger changes than the risk
//! warrants today, so the exception is named rather than hidden.
//!
//! A kit swapped mid-block is the same shape and a worse case: the panel publishes a kit on every frame a hand is on a dial,
//! so the retired `Arc<Kit>` really is freed on the audio thread (`Machine::Drums`'s `kit`), and `tests/no_alloc.rs` cannot
//! see it — that counter counts allocations, and a free is not one.

use acid_core::ceazy::{Ceazy, CeazyPatch};
use acid_core::chopper::Chopper;
use acid_core::corgy::{Corgy, CorgyBank, CorgyPatch};
use acid_core::fm::{Fm, FmPatch};
use acid_core::junior::{Junior, JuniorPatch};
use acid_core::texzy::{Texzy, TexzyPatch};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_core::adsr::AmpEnvSettings;
use acid_core::drums::{Drums, Kit};
use acid_core::engine::Engine;
use acid_core::lfo::Setting;
use acid_core::pattern::{Grid, Pattern};
use acid_core::replayer::RePlayer;
use acid_core::sampler::{Patch, PolySampler, Sampler, Tone};

use crate::arrangement::{TICKS_PER_BAR, cell_of_tick, tick_of_step};
use crate::device::DeviceKind;
use crate::song::{PlaybackSource, SongRuntime};
use crate::state::{ChopperBreak, NOTE_SLOTS, Parameters, RePlayerSound, SharedState};

#[derive(Copy, Clone)]
struct LiveNote {
    note: u8,
    velocity: u8,
    accent: bool,
}

const EMPTY_LIVE_NOTE: LiveNote = LiveNote {
    note: 0,
    velocity: 0,
    accent: false,
};

/// Push a parameter snapshot into the engine's knobs and transport.
pub fn apply(params: &Parameters, engine: &mut Engine) {
    engine.set_waveform(params.waveform);
    engine.set_tuning(params.tuning);
    engine.set_cutoff(params.cutoff);
    engine.set_resonance(params.resonance);
    engine.set_env_mod(params.env_mod);
    engine.set_decay(params.decay);
    engine.set_accent(params.accent);
    engine.set_bpm(params.tempo_bpm);
    engine.set_swing(params.swing);
}

/// Push what a drum machine takes from the same snapshot.
///
/// The seven 303 knobs and the master volume are deliberately absent. On a drum device the seven are the selected voice's and
/// live in the kit — task 4's ruling, and the face writes them there — so pushing them into the machine would be a second
/// source of truth for one dial. The master volume is the mixer's strip gain, for either kind, because the fader is the
/// machine's own `VOLUME` and the strip is where a pre-fader send has to tap it. What is left is the rack's and the device's —
/// tempo, swing, the transport, the direction and the device's own transpose — and those a drum machine takes exactly as the
/// 303 does.
pub fn apply_drums(params: &Parameters, drums: &mut Drums) {
    drums.set_bpm(params.tempo_bpm);
    drums.set_swing(params.swing);
}

/// The machine one device runs.
///
/// A device is one machine for its lifetime — the kind is chosen when it is made and never changed — so this is decided once,
/// at open, from the state's own `kind`. Every decision that differs between the machines is written out below, once per
/// kind, and a new kind would fail to compile at each of them rather than silently render the bass.
///
/// **Every arm is boxed** so a `Machine` is a pointer or two rather than a kilobyte and a half: the drum machine is sixteen
/// voices and a kit, the samplers ten voices and a patch, and an enum is as large as its largest arm, so leaving one inline
/// would put all of that inside every value of a type whose only job is to say which machine this is. Each is built once, at
/// open, where the mixer already allocates the slot that holds it.
enum Machine {
    Acid(Box<Engine>),
    /// The drum machine and the kit last handed to it.
    ///
    /// `kit` is the last `Arc` given to `drums`: an unchanged kit costs one refcount compare per block instead of a `set_kit`
    /// that would drop an `Arc` on the audio thread every block. `Drums` holds its own clone, so a kit the panel swaps out
    /// mid-block stays alive for the block that is still playing it.
    Drums {
        drums: Box<Drums>,
        kit: Arc<Kit>,
    },
    /// The sampler and the patch last handed to it.
    ///
    /// `patch` is the last `Arc` given to `sampler`, for the same reason `Drums` keeps its kit: an unchanged patch costs one
    /// refcount compare per block. `None` until the frame that knows the sample rate publishes one — a `SharedState` cannot
    /// decode a WAV — so the machine is built on a patch with no zones and stays silent until it arrives.
    Sampler {
        sampler: Box<Sampler>,
        patch: Option<Arc<Patch>>,
    },
    /// The polyphonic sampler and the patch last handed to it.
    PolySampler {
        sampler: Box<PolySampler>,
        patch: Option<Arc<Patch>>,
    },
    /// The FM machine and the voice/patch last handed to it.
    Fm {
        fm: Box<Fm>,
        patch: Arc<FmPatch>,
    },
    /// The JUNIOR poly machine and the patch last handed to it.
    Junior {
        junior: Box<Junior>,
        patch: Arc<JuniorPatch>,
    },
    /// The TEXZY four-operator FM machine and the patch last handed to it.
    Texzy {
        texzy: Box<Texzy>,
        patch: Arc<TexzyPatch>,
    },
    /// The CEAZY two-line phase-distortion machine and the patch last handed to it.
    Ceazy {
        ceazy: Box<Ceazy>,
        patch: Arc<CeazyPatch>,
    },
    /// The CORGY PCM workstation machine, its patch and its sample bank.
    Corgy {
        corgy: Box<Corgy>,
        patch: Arc<CorgyPatch>,
        bank: Option<Arc<CorgyBank>>,
    },
    /// The RE-PLAYER and the sound last handed to it.
    ///
    /// `sound` is the last `Arc<RePlayerSound>` given to `replayer`: an unchanged sound costs one refcount compare per
    /// block instead of a `set_sample` every block, and a sample swap reaches the machine as one pointer change.
    RePlayer {
        replayer: Box<RePlayer>,
        sound: Option<Arc<RePlayerSound>>,
    },
    /// The CHOPPER and the break last handed to it.
    ///
    /// `break_held` is the last `Arc<ChopperBreak>` given to `chopper`: an unchanged break costs one refcount compare
    /// per block, and a marker move or break swap reaches the machine as one pointer change, re-slicing it.
    Chopper {
        chopper: Box<Chopper>,
        break_held: Option<Arc<ChopperBreak>>,
    },
}

impl Machine {
    /// The machine this device runs, at `sample_rate`, on `pattern`.
    ///
    /// The kind comes from the state and nowhere else, so this function cannot be handed a machine that disagrees with the
    /// device it is built for.
    fn of(sample_rate: f32, state: &SharedState, pattern: Arc<Pattern>) -> Self {
        match state.kind {
            DeviceKind::Acid => {
                let mut engine = Engine::new(sample_rate);
                engine.set_pattern(pattern);
                Machine::Acid(Box::new(engine))
            }
            DeviceKind::Drums => {
                let kit = state.kit();
                let mut drums = Drums::new(sample_rate, Arc::clone(&kit));
                drums.set_pattern(pattern);
                Machine::Drums {
                    drums: Box::new(drums),
                    kit,
                }
            }
            DeviceKind::Sampler => {
                let patch = initial_patch(state);
                let mut sampler = Sampler::new(sample_rate, Arc::clone(&patch));
                sampler.set_pattern(pattern);
                Machine::Sampler {
                    sampler: Box::new(sampler),
                    patch: Some(patch),
                }
            }
            DeviceKind::PolySampler => {
                let patch = initial_patch(state);
                let mut sampler = PolySampler::new(sample_rate, Arc::clone(&patch));
                sampler.set_pattern(pattern);
                Machine::PolySampler {
                    sampler: Box::new(sampler),
                    patch: Some(patch),
                }
            }
            DeviceKind::Fm => {
                let patch = state
                    .fm_patch()
                    .unwrap_or_else(crate::fm_patches::takka_first);
                let mut fm = Fm::new(sample_rate, Arc::clone(&patch));
                fm.set_pattern(pattern);
                Machine::Fm {
                    fm: Box::new(fm),
                    patch,
                }
            }
            DeviceKind::Junior => {
                let patch = state
                    .junior_patch()
                    .unwrap_or_else(|| Arc::new(acid_core::junior::default_patch()));
                let mut junior = Junior::new(sample_rate, Arc::clone(&patch));
                junior.set_pattern(pattern);
                Machine::Junior {
                    junior: Box::new(junior),
                    patch,
                }
            }
            DeviceKind::Texzy => {
                let patch = state
                    .texzy_patch()
                    .unwrap_or_else(|| Arc::new(acid_core::texzy::default_patch()));
                let mut texzy = Texzy::new(sample_rate, Arc::clone(&patch));
                texzy.set_pattern(pattern);
                Machine::Texzy {
                    texzy: Box::new(texzy),
                    patch,
                }
            }
            DeviceKind::RePlayer => {
                let mut replayer = RePlayer::new(sample_rate);
                replayer.set_pattern(pattern);
                Machine::RePlayer {
                    replayer: Box::new(replayer),
                    sound: None,
                }
            }
            DeviceKind::Chopper => {
                let mut chopper = Chopper::new(sample_rate);
                chopper.set_pattern(pattern);
                Machine::Chopper {
                    chopper: Box::new(chopper),
                    break_held: None,
                }
            }
            DeviceKind::Ceazy => {
                let patch = state
                    .ceazy_patch()
                    .unwrap_or_else(crate::ceazy_patches::takka_first);
                let mut ceazy = Ceazy::new(sample_rate, Arc::clone(&patch));
                ceazy.set_pattern(pattern);
                Machine::Ceazy {
                    ceazy: Box::new(ceazy),
                    patch,
                }
            }
            DeviceKind::Corgy => {
                let patch = state
                    .corgy_patch()
                    .unwrap_or_else(crate::corgy_patches::takka_first);
                let bank = state.corgy_bank();
                let mut corgy = Corgy::new(
                    sample_rate,
                    Arc::clone(&patch),
                    bank.clone().unwrap_or_else(empty_corgy_bank),
                );
                corgy.set_pattern(pattern);
                Machine::Corgy {
                    corgy: Box::new(corgy),
                    patch,
                    bank,
                }
            }
        }
    }

    fn set_pattern(&mut self, pattern: Arc<Pattern>) {
        match self {
            Machine::Acid(engine) => engine.set_pattern(pattern),
            Machine::Drums { drums, .. } => drums.set_pattern(pattern),
            Machine::Sampler { sampler, .. } => sampler.set_pattern(pattern),
            Machine::PolySampler { sampler, .. } => sampler.set_pattern(pattern),
            Machine::Fm { fm, .. } => fm.set_pattern(pattern),
            Machine::Junior { junior, .. } => junior.set_pattern(pattern),
            Machine::Texzy { texzy, .. } => texzy.set_pattern(pattern),
            Machine::RePlayer { replayer, .. } => replayer.set_pattern(pattern),
            Machine::Chopper { chopper, .. } => chopper.set_pattern(pattern),
            Machine::Ceazy { ceazy, .. } => ceazy.set_pattern(pattern),
            Machine::Corgy { corgy, .. } => corgy.set_pattern(pattern),
        }
    }
    fn set_pattern_at_bar(&mut self, pattern: Arc<Pattern>) {
        match self {
            Machine::Acid(engine) => engine.set_pattern_at_bar(pattern),
            Machine::Drums { drums, .. } => drums.set_pattern_at_bar(pattern),
            Machine::Sampler { sampler, .. } => sampler.set_pattern_at_bar(pattern),
            Machine::PolySampler { sampler, .. } => sampler.set_pattern_at_bar(pattern),
            Machine::Fm { fm, .. } => fm.set_pattern_at_bar(pattern),
            Machine::Junior { junior, .. } => junior.set_pattern_at_bar(pattern),
            Machine::Texzy { texzy, .. } => texzy.set_pattern_at_bar(pattern),
            Machine::RePlayer { replayer, .. } => replayer.set_pattern_at_bar(pattern),
            Machine::Chopper { chopper, .. } => chopper.set_pattern_at_bar(pattern),
            Machine::Ceazy { ceazy, .. } => ceazy.set_pattern_at_bar(pattern),
            Machine::Corgy { corgy, .. } => corgy.set_pattern_at_bar(pattern),
        }
    }

    /// A direction the clock applies at the bar line.
    fn set_reverse(&mut self, reversed: bool) {
        match self {
            Machine::Acid(engine) => engine.set_reverse(reversed),
            Machine::Drums { drums, .. } => drums.set_reverse(reversed),
            Machine::Sampler { sampler, .. } => sampler.set_reverse(reversed),
            Machine::PolySampler { sampler, .. } => sampler.set_reverse(reversed),
            Machine::Fm { fm, .. } => fm.set_reverse(reversed),
            Machine::Junior { junior, .. } => junior.set_reverse(reversed),
            Machine::Texzy { texzy, .. } => texzy.set_reverse(reversed),
            Machine::RePlayer { replayer, .. } => replayer.set_reverse(reversed),
            Machine::Chopper { chopper, .. } => chopper.set_reverse(reversed),
            Machine::Ceazy { ceazy, .. } => ceazy.set_reverse(reversed),
            Machine::Corgy { corgy, .. } => corgy.set_reverse(reversed),
        }
    }

    /// The device's performance transpose, heard at once.
    fn set_transpose(&mut self, semitones: i32) {
        match self {
            Machine::Acid(engine) => engine.set_transpose(semitones),
            Machine::Drums { drums, .. } => drums.set_transpose(semitones),
            Machine::Sampler { sampler, .. } => sampler.set_transpose(semitones),
            Machine::PolySampler { sampler, .. } => sampler.set_transpose(semitones),
            Machine::Fm { fm, .. } => fm.set_transpose(semitones),
            Machine::Junior { junior, .. } => junior.set_transpose(semitones),
            Machine::Texzy { texzy, .. } => texzy.set_transpose(semitones),
            Machine::RePlayer { replayer, .. } => replayer.set_transpose(semitones),
            Machine::Chopper { chopper, .. } => chopper.set_transpose(semitones),
            Machine::Ceazy { ceazy, .. } => ceazy.set_transpose(semitones),
            Machine::Corgy { corgy, .. } => corgy.set_transpose(semitones),
        }
    }

    /// The bar again, from step 0.
    fn start(&mut self) {
        match self {
            Machine::Acid(engine) => engine.start(),
            Machine::Drums { drums, .. } => drums.start(),
            Machine::Sampler { sampler, .. } => sampler.start(),
            Machine::PolySampler { sampler, .. } => sampler.start(),
            Machine::Fm { fm, .. } => fm.start(),
            Machine::Junior { junior, .. } => junior.start(),
            Machine::Texzy { texzy, .. } => texzy.start(),
            Machine::RePlayer { replayer, .. } => replayer.start(),
            Machine::Chopper { chopper, .. } => chopper.start(),
            Machine::Ceazy { ceazy, .. } => ceazy.start(),
            Machine::Corgy { corgy, .. } => corgy.start(),
        }
    }

    /// On `step` after `silence` samples of the next block.
    fn start_later(&mut self, step: usize, silence: usize) {
        match self {
            Machine::Acid(engine) => engine.start_later(step, silence),
            Machine::Drums { drums, .. } => drums.start_later(step, silence),
            Machine::Sampler { sampler, .. } => sampler.start_later(step, silence),
            Machine::PolySampler { sampler, .. } => sampler.start_later(step, silence),
            Machine::Fm { fm, .. } => fm.start_later(step, silence),
            Machine::Junior { junior, .. } => junior.start_later(step, silence),
            Machine::Texzy { texzy, .. } => texzy.start_later(step, silence),
            Machine::RePlayer { replayer, .. } => replayer.start_later(step, silence),
            Machine::Chopper { chopper, .. } => chopper.start_later(step, silence),
            Machine::Ceazy { ceazy, .. } => ceazy.start_later(step, silence),
            Machine::Corgy { corgy, .. } => corgy.start_later(step, silence),
        }
    }

    /// Silence from here, and the step kept for [`Machine::resume`].
    fn pause(&mut self) {
        match self {
            Machine::Acid(engine) => engine.pause(),
            Machine::Drums { drums, .. } => drums.pause(),
            Machine::Sampler { sampler, .. } => sampler.pause(),
            Machine::PolySampler { sampler, .. } => sampler.pause(),
            Machine::Fm { fm, .. } => fm.pause(),
            Machine::Junior { junior, .. } => junior.pause(),
            Machine::Texzy { texzy, .. } => texzy.pause(),
            Machine::RePlayer { replayer, .. } => replayer.pause(),
            Machine::Chopper { chopper, .. } => chopper.pause(),
            Machine::Ceazy { ceazy, .. } => ceazy.pause(),
            Machine::Corgy { corgy, .. } => corgy.pause(),
        }
    }

    /// Carry on from the step a pause kept.
    fn resume(&mut self) {
        match self {
            Machine::Acid(engine) => engine.resume(),
            Machine::Drums { drums, .. } => drums.resume(),
            Machine::Sampler { sampler, .. } => sampler.resume(),
            Machine::PolySampler { sampler, .. } => sampler.resume(),
            Machine::Fm { fm, .. } => fm.resume(),
            Machine::Junior { junior, .. } => junior.resume(),
            Machine::Texzy { texzy, .. } => texzy.resume(),
            Machine::RePlayer { replayer, .. } => replayer.resume(),
            Machine::Chopper { chopper, .. } => chopper.resume(),
            Machine::Ceazy { ceazy, .. } => ceazy.resume(),
            Machine::Corgy { corgy, .. } => corgy.resume(),
        }
    }

    /// Silence now, back to the bar next time.
    fn stop(&mut self) {
        match self {
            Machine::Acid(engine) => engine.stop(),
            Machine::Drums { drums, .. } => drums.stop(),
            Machine::Sampler { sampler, .. } => sampler.stop(),
            Machine::PolySampler { sampler, .. } => sampler.stop(),
            Machine::Fm { fm, .. } => fm.stop(),
            Machine::Junior { junior, .. } => junior.stop(),
            Machine::Texzy { texzy, .. } => texzy.stop(),
            Machine::RePlayer { replayer, .. } => replayer.stop(),
            Machine::Chopper { chopper, .. } => chopper.stop(),
            Machine::Ceazy { ceazy, .. } => ceazy.stop(),
            Machine::Corgy { corgy, .. } => corgy.stop(),
        }
    }

    fn position(&self) -> usize {
        match self {
            Machine::Acid(engine) => engine.position(),
            Machine::Drums { drums, .. } => drums.position(),
            Machine::Sampler { sampler, .. } => sampler.position(),
            Machine::PolySampler { sampler, .. } => sampler.position(),
            Machine::Fm { fm, .. } => fm.position(),
            Machine::Junior { junior, .. } => junior.position(),
            Machine::Texzy { texzy, .. } => texzy.position(),
            Machine::RePlayer { replayer, .. } => replayer.position(),
            Machine::Chopper { chopper, .. } => chopper.position(),
            Machine::Ceazy { ceazy, .. } => ceazy.position(),
            Machine::Corgy { corgy, .. } => corgy.position(),
        }
    }

    fn bar_line(&self) -> Option<usize> {
        match self {
            Machine::Acid(engine) => engine.bar_line(),
            Machine::Drums { drums, .. } => drums.bar_line(),
            Machine::Sampler { sampler, .. } => sampler.bar_line(),
            Machine::PolySampler { sampler, .. } => sampler.bar_line(),
            Machine::Fm { fm, .. } => fm.bar_line(),
            Machine::Junior { junior, .. } => junior.bar_line(),
            Machine::Texzy { texzy, .. } => texzy.bar_line(),
            Machine::RePlayer { replayer, .. } => replayer.bar_line(),
            Machine::Chopper { chopper, .. } => chopper.bar_line(),
            Machine::Ceazy { ceazy, .. } => ceazy.bar_line(),
            Machine::Corgy { corgy, .. } => corgy.bar_line(),
        }
    }

    /// The direction the machine is actually playing. `AudioRenderer::reversed` is what was last *told* to it, and a
    /// running sequencer defers that to the bar line, so only the machine knows which way the bar is going.
    fn is_reverse(&self) -> bool {
        match self {
            Machine::Acid(engine) => engine.is_reverse(),
            Machine::Drums { drums, .. } => drums.is_reverse(),
            Machine::Sampler { sampler, .. } => sampler.is_reverse(),
            Machine::PolySampler { sampler, .. } => sampler.is_reverse(),
            Machine::Fm { fm, .. } => fm.is_reverse(),
            Machine::Junior { junior, .. } => junior.is_reverse(),
            Machine::Texzy { texzy, .. } => texzy.is_reverse(),
            Machine::RePlayer { replayer, .. } => replayer.is_reverse(),
            Machine::Chopper { chopper, .. } => chopper.is_reverse(),
            Machine::Ceazy { ceazy, .. } => ceazy.is_reverse(),
            Machine::Corgy { corgy, .. } => corgy.is_reverse(),
        }
    }

    /// The shared sampler surface of either sampler kind, for the two predicates below that ask it without caring which.
    fn surface(&self) -> Option<&dyn SamplerSurface> {
        match self {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => None,
            Machine::Sampler { sampler, .. } => Some(sampler.as_ref()),
            Machine::PolySampler { sampler, .. } => Some(sampler.as_ref()),
        }
    }

    /// Whether nothing would sound if this machine rendered now: the 303's own answer, `false` for a drum machine, which
    /// has no such predicate yet, and "no voice is sounding" for the sampler, which knows exactly that.
    ///
    /// A drum device's gain therefore keeps today's ramp-only behaviour — a fader moved on a stopped drum machine ramps
    /// over its 10 ms, which a `HIT` pressed straight after hears as a fade-in. That is the wishlist line *The drum
    /// machine's gain, and the snap it cannot take*, and closing it is a one-function change here rather than a second
    /// path in the mixer.
    fn is_quiet(&self) -> bool {
        match self {
            Machine::Acid(engine) => engine.is_quiet(),
            Machine::Drums { .. } => false,
            // A sampler is quiet exactly when its pool is: a key held from the keyboard is sounding even with the transport
            // stopped, which is what makes a fader moved under it ramp rather than snap.
            Machine::Sampler { .. } | Machine::PolySampler { .. } => self
                .surface()
                .is_some_and(|surface| surface.sounding() == 0),
            Machine::Fm { fm, .. } => fm.sounding() == 0,
            Machine::Junior { junior, .. } => junior.sounding() == 0,
            Machine::Texzy { texzy, .. } => texzy.sounding() == 0,
            Machine::Ceazy { ceazy, .. } => ceazy.sounding() == 0,
            Machine::Corgy { corgy, .. } => corgy.sounding() == 0,
            Machine::RePlayer { replayer, .. } => replayer.sounding() == 0,
            Machine::Chopper { chopper, .. } => chopper.sounding() == 0,
        }
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0`.
    ///
    /// Only machines whose LFOs can route `PAN` have one: the destination the machine cannot apply — pan is the mixer's
    /// stage — is read here by the strip that owns it, once per block. Every other machine answers centre.
    fn pan(&self) -> f32 {
        match self {
            Machine::Acid(_) | Machine::Drums { .. } => 0.0,
            Machine::Sampler { .. } | Machine::PolySampler { .. } => {
                self.surface().map_or(0.0, |surface| surface.pan())
            }
            Machine::Fm { fm, .. } => fm.pan(),
            Machine::Junior { junior, .. } => junior.pan(),
            Machine::Texzy { texzy, .. } => texzy.pan(),
            Machine::Ceazy { ceazy, .. } => ceazy.pan(),
            Machine::Corgy { corgy, .. } => corgy.pan(),
            Machine::RePlayer { replayer, .. } => replayer.pan(),
            Machine::Chopper { chopper, .. } => chopper.pan(),
        }
    }

    fn set_midi_fx(&mut self, slots: [Option<acid_core::midi_fx::Setting>; 2]) {
        match self {
            Machine::Acid(engine) => engine.set_midi_fx(slots),
            Machine::Drums { .. } => {}
            Machine::Sampler { sampler, .. } => sampler.set_midi_fx(slots),
            Machine::PolySampler { sampler, .. } => sampler.set_midi_fx(slots),
            Machine::Fm { fm, .. } => fm.set_midi_fx(slots),
            Machine::Junior { junior, .. } => junior.set_midi_fx(slots),
            Machine::Texzy { texzy, .. } => texzy.set_midi_fx(slots),
            Machine::RePlayer { replayer, .. } => replayer.set_midi_fx(slots),
            Machine::Chopper { chopper, .. } => chopper.set_midi_fx(slots),
            Machine::Ceazy { ceazy, .. } => ceazy.set_midi_fx(slots),
            Machine::Corgy { corgy, .. } => corgy.set_midi_fx(slots),
        }
    }

    fn midi_note_on(&mut self, note: u8, velocity: u8, accent: bool) {
        match self {
            Machine::Acid(engine) => engine.midi_note_on(note, velocity, accent),
            Machine::Drums { drums, .. } => {
                drums.midi_note_on(note, accent);
            }
            Machine::Sampler { sampler, .. } => sampler.midi_note_on(note, velocity, accent),
            Machine::PolySampler { sampler, .. } => {
                sampler.midi_note_on(note, velocity, accent);
            }
            Machine::Fm { fm, .. } => fm.midi_note_on(note, velocity, accent),
            Machine::Junior { junior, .. } => junior.midi_note_on(note, velocity, accent),
            Machine::Texzy { texzy, .. } => texzy.midi_note_on(note, velocity, accent),
            Machine::Ceazy { ceazy, .. } => ceazy.midi_note_on(note, velocity, accent),
            Machine::Corgy { corgy, .. } => corgy.midi_note_on(note, velocity, accent),
            Machine::RePlayer { replayer, .. } => replayer.midi_note_on(note, velocity, accent),
            Machine::Chopper { chopper, .. } => chopper.midi_note_on(note, velocity, accent),
        }
    }

    /// The trigger rows struck since the last take, for a drum machine; nothing for any other kind.
    fn take_drum_hits(&mut self) -> u16 {
        match self {
            Machine::Drums { drums, .. } => drums.take_hit_mask(),
            Machine::Acid(_)
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => 0,
        }
    }

    /// Cut every source and effect inside this machine to exact silence, for panic.
    fn panic(&mut self) {
        match self {
            Machine::Acid(engine) => engine.panic(),
            Machine::Drums { drums, .. } => drums.panic(),
            Machine::Sampler { sampler, .. } => sampler.panic(),
            Machine::PolySampler { sampler, .. } => sampler.panic(),
            Machine::Fm { fm, .. } => fm.panic(),
            Machine::Junior { junior, .. } => junior.panic(),
            Machine::Texzy { texzy, .. } => texzy.panic(),
            Machine::Ceazy { ceazy, .. } => ceazy.panic(),
            Machine::Corgy { corgy, .. } => corgy.panic(),
            Machine::RePlayer { replayer, .. } => replayer.panic(),
            Machine::Chopper { chopper, .. } => chopper.panic(),
        }
    }

    fn midi_note_off(&mut self, note: u8) {
        match self {
            Machine::Acid(engine) => engine.midi_note_off(note),
            Machine::Drums { .. } => {}
            Machine::Sampler { sampler, .. } => sampler.midi_note_off(note),
            Machine::PolySampler { sampler, .. } => sampler.midi_note_off(note),
            Machine::Fm { fm, .. } => fm.midi_note_off(note),
            Machine::Junior { junior, .. } => junior.midi_note_off(note),
            Machine::Texzy { texzy, .. } => texzy.midi_note_off(note),
            Machine::Ceazy { ceazy, .. } => ceazy.midi_note_off(note),
            Machine::Corgy { corgy, .. } => corgy.midi_note_off(note),
            Machine::RePlayer { replayer, .. } => replayer.midi_note_off(note),
            Machine::Chopper { chopper, .. } => chopper.midi_note_off(note),
        }
    }
}

/// Owns a device's machine for the audio thread's lifetime and keeps it in step with the UI.
pub struct AudioRenderer {
    /// The device's machine, chosen at open from [`SharedState::kind`].
    machine: Machine,
    /// The transport the machine was last told about. The machine cannot tell a stop from a pause — both silence it and keep
    /// its step — so what a *change* means is decided here, where the previous state is still known.
    transport: crate::device::Transport,
    /// What the machine was last told about the two performers, so a block that changes nothing costs nothing.
    reversed: bool,
    transpose: i32,
    state: Arc<SharedState>,
    /// Interleaving scratch, sized once at open so a block never allocates.
    mono: Vec<f32>,
    /// The pattern last handed to the machine, so an unchanged one costs a refcount compare.
    pattern: Arc<Pattern>,
    channels: usize,
    max_block: usize,
    /// The note set's version at the last block, and the note that block left sounding: only a change the set actually
    /// made reaches the machine, so a held note is not retriggered every block.
    note_version: u32,
    note_playing: Option<u8>,
    /// A key set worth reading again even though it has not changed: a sampler's patch arrived while keys were held, and a
    /// key held across that had no zone to be struck into. Cleared by the block that re-reads the set.
    notes_stale: bool,
    /// A start this device should make on the next block: `(step, samples of silence first)`. A device joining a running
    /// rack waits for the bar line, which can fall inside a block, and begins its first step on that sample.
    pending_start: Option<(usize, usize)>,
    /// The MIDI-effect settings last pushed, and their variant shapes so a kind change re-seeds held keys.
    midi_fx: [Option<acid_core::midi_fx::Setting>; 2],
    midi_fx_kinds: [acid_core::midi_fx::SlotKind; 2],
    fx_active: bool,
    /// The live notes last sent into the active MIDI-effect chain, for press/release edge diffing.
    fx_prev: [LiveNote; NOTE_SLOTS],
    fx_prev_len: usize,
    /// The held note set at the last block, for edge-triggering the drum machine.
    drum_notes: [u8; NOTE_SLOTS],
    drum_notes_len: usize,
    fx_live_stale: bool,
    /// Song playback state: the shared runtime, this device's number, the current bar and the pending
    /// seek/start/next-bar values.
    song: Arc<SongRuntime>,
    device_number: Option<usize>,
    empty_pattern: Arc<Pattern>,
    song_bar: u32,
    song_pending_seek: Option<u64>,
    song_pending_start: Option<u64>,
    song_next: Option<(Option<u32>, Arc<Pattern>)>,
    song_finished: bool,
}

impl AudioRenderer {
    pub fn new(
        sample_rate: f32,
        channels: usize,
        state: Arc<SharedState>,
        max_block: usize,
    ) -> Self {
        let pattern = state.pattern();
        let song = Arc::clone(&state.song);
        let empty_pattern = Arc::new(Pattern::empty_in(Grid::Sixteenth));
        let machine = Machine::of(sample_rate, &state, Arc::clone(&pattern));
        Self {
            machine,
            transport: crate::device::Transport::Stopped,
            reversed: false,
            transpose: 0,
            state,
            mono: vec![0.0; max_block.max(1)],
            pattern,
            channels: channels.max(1),
            max_block: max_block.max(1),
            note_version: 0,
            note_playing: None,
            notes_stale: false,
            pending_start: None,
            midi_fx: [None, None],
            midi_fx_kinds: [
                acid_core::midi_fx::SlotKind::None,
                acid_core::midi_fx::SlotKind::None,
            ],
            fx_active: false,
            fx_prev: [EMPTY_LIVE_NOTE; NOTE_SLOTS],
            fx_prev_len: 0,
            drum_notes: [0; NOTE_SLOTS],
            drum_notes_len: 0,
            fx_live_stale: false,
            song,
            device_number: None,
            empty_pattern,
            song_bar: 0,
            song_pending_seek: None,
            song_pending_start: None,
            song_next: None,
            song_finished: false,
        }
    }

    /// Start this device's clock on `step` at the next block, instead of on the downbeat.
    ///
    /// This is the **paused** rack's path: the mixer hands it the step the rack is holding, so the next play starts it with
    /// everyone else rather than at zero. A device joining a rack that is *playing* waits for the bar line instead — see
    /// [`AudioRenderer::start_later`]. Harmless while stopped: a start that lands before the transport begins is dropped.
    pub fn seek(&mut self, step: usize) {
        self.start_later(step, 0);
    }

    /// Start on `step` after `silence` samples of the next block: the bar line's own sample, not the block's.
    pub fn start_later(&mut self, step: usize, silence: usize) {
        self.pending_start = Some((step, silence));
    }

    /// Where step 0 began in the last block, in samples from its start. This device's bar line is the rack's, so it is what
    /// the mixer releases every device waiting to join on.
    pub fn bar_line(&self) -> Option<usize> {
        self.machine.bar_line()
    }

    /// Whether a start is still waiting for its block. A start issued for a device whose own transport has just stopped is
    /// put back rather than dropped, and the mixer re-marks that slot `waiting` when it sees this.
    pub fn has_pending_start(&self) -> bool {
        self.pending_start.is_some()
    }

    /// The device's stable number, used to find its track in the compiled song.
    pub fn set_device_number(&mut self, number: usize) {
        self.device_number = Some(number);
    }

    /// The song bar this renderer is currently on.
    pub fn song_bar(&self) -> u32 {
        self.song_bar
    }

    /// Start this renderer on `bar` of the song at a sample offset inside this block, for a device
    /// joining a playing song rack at the reference device's bar line.
    pub fn start_song_bar(&mut self, step: usize, silence: usize, bar: u32) {
        let pattern = {
            let compiled = self.song.compiled_guard();
            self.song_pattern_for(&compiled, bar)
        };
        self.song_bar = bar;
        self.pattern = Arc::clone(&pattern);
        self.machine.set_pattern(pattern);
        self.machine.start_later(step, silence);
        self.song_pending_seek = None;
        self.song_pending_start = None;
        self.song_next = None;
        self.song_finished = false;
        self.transport = crate::device::Transport::Playing;
    }

    /// Ask this renderer to move the song playhead to `tick` at its next block.
    pub fn song_seek(&mut self, tick: u64) {
        self.song_pending_seek = Some(tick);
    }

    /// The song tick this device last rendered to, while it is playing the song.
    pub fn song_tick(&self) -> Option<u64> {
        if !matches!(self.song.source(), PlaybackSource::Song)
            || self.transport != crate::device::Transport::Playing
        {
            return None;
        }
        Some(
            u64::from(self.song_bar) * u64::from(TICKS_PER_BAR)
                + u64::from(tick_of_step(self.machine.position(), self.pattern.grid)),
        )
    }

    /// Whether an unlooped song reached its end.
    pub fn song_finished(&self) -> bool {
        self.song_finished && matches!(self.song.source(), PlaybackSource::Song)
    }

    fn song_pattern_for(
        &self,
        compiled: &crate::arrangement::CompiledSong,
        bar: u32,
    ) -> Arc<Pattern> {
        if let Some(number) = self.device_number
            && let Some(placement) = compiled.placement_at(number, bar)
        {
            return Arc::clone(&placement.pattern);
        }
        Arc::clone(&self.empty_pattern)
    }

    fn apply_song_seek(&mut self, tick: u64, transport: crate::device::Transport) {
        let bar = (tick / u64::from(TICKS_PER_BAR)) as u32;
        let in_bar = (tick % u64::from(TICKS_PER_BAR)) as u32;
        self.song_finished = false;
        if transport == crate::device::Transport::Playing
            && self.transport == crate::device::Transport::Playing
        {
            let pattern = {
                let compiled = self.song.compiled_guard();
                self.song_pattern_for(&compiled, bar)
            };
            let step = cell_of_tick(in_bar, pattern.grid);
            self.song_bar = bar;
            self.pattern = Arc::clone(&pattern);
            self.machine.set_pattern(pattern);
            self.machine.start_later(step, 0);
            self.song_next = None;
        } else {
            self.song_bar = bar;
            self.song_pending_start = Some(tick);
        }
    }

    fn settle_transport_song(&mut self, transport: crate::device::Transport) {
        if transport == self.transport {
            return;
        }
        match transport {
            crate::device::Transport::Playing => match self.transport {
                crate::device::Transport::Paused => {
                    if let Some(tick) = self.song_pending_start.take() {
                        let bar = (tick / u64::from(TICKS_PER_BAR)) as u32;
                        let in_bar = (tick % u64::from(TICKS_PER_BAR)) as u32;
                        let pattern = {
                            let compiled = self.song.compiled_guard();
                            self.song_pattern_for(&compiled, bar)
                        };
                        let step = cell_of_tick(in_bar, pattern.grid);
                        self.song_bar = bar;
                        self.pattern = Arc::clone(&pattern);
                        self.machine.set_pattern(pattern);
                        self.machine.start_later(step, 0);
                    } else {
                        self.machine.resume();
                    }
                    self.song_next = None;
                }
                crate::device::Transport::Stopped | crate::device::Transport::Playing => {
                    let tick = self
                        .song_pending_start
                        .take()
                        .unwrap_or_else(|| self.song.playhead_tick());
                    let bar = (tick / u64::from(TICKS_PER_BAR)) as u32;
                    let in_bar = (tick % u64::from(TICKS_PER_BAR)) as u32;
                    let pattern = {
                        let compiled = self.song.compiled_guard();
                        self.song_pattern_for(&compiled, bar)
                    };
                    let step = cell_of_tick(in_bar, pattern.grid);
                    self.song_bar = bar;
                    self.pattern = Arc::clone(&pattern);
                    self.machine.set_pattern(pattern);
                    self.machine.start_later(step, 0);
                    self.song_finished = false;
                    self.song_next = None;
                }
            },
            crate::device::Transport::Paused => self.machine.pause(),
            crate::device::Transport::Stopped => {
                self.machine.stop();
                self.song_next = None;
            }
        }
        if self.fx_active {
            self.fx_prev_len = 0;
            self.fx_live_stale = true;
            self.note_playing = None;
        }
        self.transport = transport;
    }

    /// Whether nothing would sound if this device rendered now — see [`Machine::is_quiet`].
    ///
    /// The mixer asks this **before** the block's render, not after: a block that starts the transport is already playing
    /// by the time `render_mono` returns, so the fader's snap would never be taken on the one block it is needed.
    pub fn is_quiet(&self) -> bool {
        self.machine.is_quiet()
    }

    /// Panic: cut the machine to silence immediately and reset the note/effect edges so a later key starts clean.
    pub fn panic(&mut self) {
        self.machine.panic();
        self.pending_start = None;
        self.note_playing = None;
        self.note_version = self.state.notes.version();
        self.notes_stale = false;
        self.fx_prev_len = 0;
        self.fx_live_stale = false;
        self.transport = crate::device::Transport::Stopped;
        self.state
            .position
            .store(0, std::sync::atomic::Ordering::Relaxed);
        self.state.reverse_active.store(
            self.machine.is_reverse(),
            std::sync::atomic::Ordering::Relaxed,
        );
        self.state.drum_hits.store(0, Ordering::Relaxed);
    }

    /// Render one mono block: parameters first, then the pattern if it changed, then the machine.
    pub fn render_mono(&mut self, out: &mut [f32]) {
        self.render_mono_at(out, None);
    }

    /// The same block with an optional tempo override from the song's Tempo lane. The override replaces the
    /// snapshot's `tempo_bpm` for this block only and never writes the manual atomic.
    pub fn render_mono_at(&mut self, out: &mut [f32], tempo_bpm: Option<f32>) {
        let source = self.song.source();
        let mut params = self.state.snapshot();
        if params.transport == crate::device::Transport::Playing
            && let Some(number) = self.device_number
        {
            match source {
                PlaybackSource::Song => {
                    let tick = u64::from(self.song_bar) * u64::from(TICKS_PER_BAR)
                        + u64::from(tick_of_step(self.machine.position(), self.pattern.grid));
                    let compiled = self.song.compiled_guard();
                    let envelopes = compiled
                        .placement_at(number, self.song_bar)
                        .map(|placement| placement.envelopes.as_slice())
                        .unwrap_or(&[]);
                    let clip = crate::automation::ClipContext {
                        envelopes,
                        tick: (tick % u64::from(TICKS_PER_BAR)) as u32,
                    };
                    let song_ref: &crate::arrangement::CompiledSong = &compiled;
                    let overrides = crate::automation::device_overrides(
                        Some(song_ref),
                        &clip,
                        number,
                        tick as u32,
                    );
                    params.apply_overrides(&overrides);
                }
                PlaybackSource::Pattern => {
                    let envelopes = self.state.clip_envelopes.load();
                    if !envelopes.is_empty() {
                        let clip_tick = tick_of_step(self.machine.position(), self.pattern.grid);
                        let clip = crate::automation::ClipContext {
                            envelopes: &envelopes[..],
                            tick: clip_tick,
                        };
                        let overrides =
                            crate::automation::device_overrides(None, &clip, number, clip_tick);
                        params.apply_overrides(&overrides);
                    }
                }
            }
        }
        if let Some(bpm) = tempo_bpm {
            params.tempo_bpm = bpm;
        }
        self.push(&params);
        if matches!(source, PlaybackSource::Song) {
            if let Some(tick) = self.song_pending_seek.take() {
                self.apply_song_seek(tick, params.transport);
            }
            self.settle_transport_song(params.transport);
            self.pending_start = None;
        } else {
            self.settle_transport(params.transport);
        }
        self.service_midi_fx(&params);
        // The performers: a direction the sequencer applies at the bar line, and a transpose the voice hears at once.
        if params.reversed != self.reversed {
            self.machine.set_reverse(params.reversed);
            self.reversed = params.reversed;
        }
        if params.transpose != self.transpose {
            self.machine.set_transpose(params.transpose);
            self.transpose = params.transpose;
        }
        // The drum machine's own wiring, once a block: the kit the panel swapped in, the mask it holds, and a `HIT` waiting.
        self.service_drums();
        // And the sampler's: the patch it plays and the six tone knobs, both LFOs and the `ZONE` knob over it.
        self.service_sampler(&params);
        self.service_fm(&params);
        self.service_junior(&params);
        self.service_texzy(&params);
        self.service_ceazy(&params);
        self.service_corgy(&params);
        self.service_replayer(&params);
        self.service_chopper(&params);

        // A device that joined a running rack starts where it was told to. After the parameters, because those are what start
        // a machine whose transport has just begun.
        if matches!(source, PlaybackSource::Pattern)
            && let Some((step, silence)) = self.pending_start.take()
        {
            if params.transport == crate::device::Transport::Stopped {
                // A release that arrives as the rack stops is not dropped: it goes back, so the mixer can keep the slot
                // waiting and it joins on the next bar line. Dropped, the device would play from step 0 under a rack that
                // resumed mid-bar — the out-of-phase bug this whole path exists to prevent.
                self.pending_start = Some((step, silence));
            } else {
                // A seek arms the clock, which is what a joining device wants on a *running* rack and exactly what it must
                // not do on a paused one: it would run while the rack — and its own mirror — said paused. Take the step,
                // then put the silence back.
                self.machine.start_later(step, silence);
                if params.transport != crate::device::Transport::Playing {
                    self.machine.pause();
                }
            }
        }

        self.service_note();

        let position_before = self.machine.position();
        if matches!(source, PlaybackSource::Pattern) {
            let latest = self.state.pattern();
            if !Arc::ptr_eq(&latest, &self.pattern) {
                self.pattern = latest;
                self.machine.set_pattern(Arc::clone(&self.pattern));
            }
        } else if params.transport == crate::device::Transport::Playing {
            let next_and_pattern = {
                let compiled = self.song.compiled_guard();
                let next = compiled.advance_bar(self.song_bar).or_else(|| {
                    (self.song.record_extend()
                        && params.transport == crate::device::Transport::Playing)
                        .then(|| self.song_bar.saturating_add(1))
                });
                let pattern = match next {
                    Some(bar) => self.song_pattern_for(&compiled, bar),
                    None => Arc::clone(&self.empty_pattern),
                };
                (next, pattern)
            };
            self.machine
                .set_pattern_at_bar(Arc::clone(&next_and_pattern.1));
            self.song_next = Some(next_and_pattern);
        }

        let mut offset = 0;
        while offset < out.len() {
            let take = (out.len() - offset).min(self.max_block);
            let chunk = &mut out[offset..offset + take];
            match &mut self.machine {
                Machine::Acid(engine) => engine.render(chunk),
                Machine::Drums { drums, .. } => drums.render(chunk),
                Machine::Sampler { sampler, .. } => sampler.render(chunk),
                Machine::PolySampler { sampler, .. } => sampler.render(chunk),
                Machine::Fm { fm, .. } => fm.render(chunk),
                Machine::Junior { junior, .. } => junior.render(chunk),
                Machine::Texzy { texzy, .. } => texzy.render(chunk),
                Machine::Ceazy { ceazy, .. } => ceazy.render(chunk),
                Machine::Corgy { corgy, .. } => corgy.render(chunk),
                Machine::RePlayer { replayer, .. } => replayer.render(chunk),
                Machine::Chopper { chopper, .. } => chopper.render(chunk),
            }
            offset += take;
        }
        if matches!(source, PlaybackSource::Song)
            && params.transport == crate::device::Transport::Playing
            && self.machine.bar_line().is_some()
            && position_before != 0
            && self.machine.position() == 0
            && let Some((next, pattern)) = self.song_next.take()
        {
            self.pattern = pattern;
            match next {
                Some(bar) => self.song_bar = bar,
                None => self.song_finished = true,
            }
        }
        // Publish the trigger rows the block struck for the grid's flash: one relaxed fetch-or per block that hit
        // something, and none at all when nothing did.
        let hits = self.machine.take_drum_hits();
        if hits != 0 {
            self.state.note_drum_hits(hits);
        }
        // Publish the step so the panel's LEDs can chase the audio rather than the wall clock.
        self.state
            .position
            .store(self.machine.position(), Ordering::Relaxed);
        // And the direction, with it. The panel draws its playhead on the step that *sounds*, and `reversed` is only what the
        // player asked for: a running line takes it at the bar line, so this is the answer the machine has actually given.
        self.state
            .reverse_active
            .store(self.machine.is_reverse(), Ordering::Relaxed);
    }

    /// Render one interleaved block, duplicating each mono frame to every channel.
    pub fn render_into(&mut self, out: &mut [f32]) {
        let frames = out.len() / self.channels;
        if frames == 0 {
            return;
        }
        // `mono` is borrowed out of `self` so the loop can call `&mut self` methods while it writes here.
        let mut mono = std::mem::take(&mut self.mono);
        let mut done = 0;
        while done < frames {
            let take = (frames - done).min(self.max_block);
            let buf = &mut mono[..take];
            self.render_mono(buf);
            for (frame, sample) in buf.iter().enumerate() {
                let base = (done + frame) * self.channels;
                out[base..base + self.channels].fill(*sample);
            }
            done += take;
        }
        self.mono = mono;
    }

    /// Take the transport where the rack put it, and tell the machine what that means.
    ///
    /// The three states are not three calls in every direction: a resume out of a pause keeps the step, a start out of a
    /// stop returns to the bar, and both silences are the same call to the machine. Which one a change is depends on where it
    /// came from, and that is the one thing this struct knows and the machine does not.
    fn settle_transport(&mut self, transport: crate::device::Transport) {
        if transport == self.transport {
            return;
        }
        match transport {
            crate::device::Transport::Playing => match self.transport {
                // Out of a pause: carry on from the step the pause kept.
                crate::device::Transport::Paused => self.machine.resume(),
                // Out of a stop (or asked to play while already playing, which cannot reach here): the bar again.
                crate::device::Transport::Stopped | crate::device::Transport::Playing => {
                    self.machine.start()
                }
            },
            crate::device::Transport::Paused => self.machine.pause(),
            crate::device::Transport::Stopped => self.machine.stop(),
        }
        if self.fx_active {
            self.fx_prev_len = 0;
            self.fx_live_stale = true;
            self.note_playing = None;
        }
        self.transport = transport;
    }

    /// Hand the parameters a machine takes to that machine.
    fn push(&mut self, params: &Parameters) {
        match &mut self.machine {
            Machine::Acid(engine) => apply(params, engine),
            Machine::Drums { drums, .. } => apply_drums(params, drums),
            // The roll machines' patch, tone, LFOs, zone and algorithm arrive in `service_sampler`/`service_fm`;
            // tempo and swing belong to their shared sequencer clocks and must be pushed before a start.
            Machine::Sampler { sampler, .. } => {
                sampler.set_bpm(params.tempo_bpm);
                sampler.set_swing(params.swing);
            }
            Machine::PolySampler { sampler, .. } => {
                sampler.set_bpm(params.tempo_bpm);
                sampler.set_swing(params.swing);
            }
            Machine::Fm { fm, .. } => {
                fm.set_bpm(params.tempo_bpm);
                fm.set_swing(params.swing);
            }
            Machine::Junior { junior, .. } => {
                junior.set_bpm(params.tempo_bpm);
                junior.set_swing(params.swing);
            }
            Machine::Texzy { texzy, .. } => {
                texzy.set_bpm(params.tempo_bpm);
                texzy.set_swing(params.swing);
            }
            Machine::Ceazy { ceazy, .. } => {
                ceazy.set_bpm(params.tempo_bpm);
                ceazy.set_swing(params.swing);
            }
            Machine::Corgy { corgy, .. } => {
                corgy.set_bpm(params.tempo_bpm);
                corgy.set_swing(params.swing);
            }
            Machine::RePlayer { replayer, .. } => {
                replayer.set_bpm(params.tempo_bpm);
                replayer.set_swing(params.swing);
            }
            Machine::Chopper { chopper, .. } => {
                chopper.set_bpm(params.tempo_bpm);
                chopper.set_swing(params.swing);
            }
        }
    }

    /// The drum machine's own state, read once per block: the kit the panel swapped in, the mask it holds, the SWAP
    /// mapping and any `HIT` waiting to be heard.
    ///
    /// One `Arc` compare, one `u32` load, one `u64` load and one swap — nothing that allocates, and nothing held across
    /// the block: `Drums` keeps its own clone of the kit, which is what keeps a kit swapped out mid-block alive. A 303
    /// device pays nothing.
    fn service_drums(&mut self) {
        // Written as an exhaustive match rather than a `let … else`, like every other decision on a machine here: a third
        // kind has to say what its per-block wiring is instead of falling into nothing.
        let (drums, kit) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => return,
            Machine::Drums { drums, kit, .. } => (drums, kit),
        };
        let latest = self.state.kit();
        if !Arc::ptr_eq(&latest, kit) {
            drums.set_kit(Arc::clone(&latest));
            *kit = latest;
        }
        // The live mask is the state's, not the kit's flags: the kit's are the starting mask a load seeds
        // (`SharedState::adopt_kit`), and the panel's shift-clicks write the state's. Sixteen voices fit a `u16`.
        drums.set_mute_mask(self.state.drum_mute.load(Ordering::Relaxed) as u16);
        drums.set_mapping(self.state.drum_mapping());
        if let Some(drum) = self.state.take_audition() {
            drums.audition(drum);
        }
    }

    /// MIDI: a rising gate starts a note, a falling one releases it. Only edges act, so a held note is not retriggered every
    /// block. The sequencer keeps running underneath — this plays over the pattern.
    ///
    /// A drum device's notes are a later round (the spec's non-goal: no MIDI pads this phase), so a drum device takes no note
    /// at all — the arm below is where that decision is written. The 303 reads the newest note in the set and the sampler
    /// reads all of them, which is the whole difference between one voice and ten.
    fn service_note(&mut self) {
        // `Acquire` pairs with the `Release` in `Notes::press_with_velocity`, so the notes and velocities written before
        // the version are visible here. A `Relaxed` load could start the previous note's pitch for one block.
        let version = self.state.notes.version();
        if self.fx_active {
            if self.transport == crate::device::Transport::Paused {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
                self.note_version = version;
                self.notes_stale = false;
                return;
            }
            if version == self.note_version && !self.notes_stale && !self.fx_live_stale {
                return;
            }
            self.note_version = version;
            self.notes_stale = false;
            self.fx_live_stale = false;
            self.service_live_midi_fx();
            return;
        }
        if version == self.note_version && !self.notes_stale && !self.fx_live_stale {
            return;
        }
        self.note_version = version;
        self.notes_stale = false;
        self.fx_live_stale = false;

        // Exhaustive, as `service_drums` is: a fourth kind has to answer for the note gate too.
        match &mut self.machine {
            Machine::Acid(engine) => {
                // A machine that plays one note reads the newest held one with its own velocity and accent; last-note
                // priority is what the 303 has always had, now without a special case in the seam.
                let wanted = self.state.notes.last_with_velocity();
                let wanted_note = wanted.map(|(note, _)| note);
                if wanted_note == self.note_playing {
                    return;
                }
                match wanted {
                    Some((note, velocity)) => engine.note_at(
                        crate::midi::message::note_hz(note),
                        self.state.notes.accent(note),
                        velocity,
                    ),
                    None => engine.note_off(),
                }
                self.note_playing = wanted_note;
            }
            Machine::Drums { drums, .. } => {
                let mut current = [0u8; NOTE_SLOTS];
                let mut len = 0;
                for (note, _velocity) in self.state.notes.iter_with_velocity() {
                    if !self.drum_notes[..self.drum_notes_len].contains(&note) {
                        drums.midi_note_on(note, self.state.notes.accent(note));
                    }
                    current[len] = note;
                    len += 1;
                }
                self.drum_notes = current;
                self.drum_notes_len = len;
            }
            // Every held key is a voice — that is what polyphonic means here — so the same fixed-size key set and the
            // same wiring serve both sampler kinds.
            Machine::Sampler { sampler, .. } => {
                follow_state_keys(sampler.as_mut(), &self.state);
            }
            Machine::PolySampler { sampler, .. } => {
                follow_state_keys(sampler.as_mut(), &self.state);
            }
            Machine::Fm { fm, .. } => {
                follow_state_keys_poly(fm.as_mut(), &self.state);
            }
            Machine::Junior { junior, .. } => {
                follow_state_keys_poly(junior.as_mut(), &self.state);
            }
            Machine::Texzy { texzy, .. } => {
                follow_state_keys_poly(texzy.as_mut(), &self.state);
            }
            Machine::Ceazy { ceazy, .. } => {
                follow_state_keys_poly(ceazy.as_mut(), &self.state);
            }
            Machine::Corgy { corgy, .. } => {
                follow_state_keys_poly(corgy.as_mut(), &self.state);
            }
            Machine::RePlayer { replayer, .. } => {
                follow_state_keys_poly(replayer.as_mut(), &self.state);
            }
            Machine::Chopper { chopper, .. } => {
                follow_state_keys_poly(chopper.as_mut(), &self.state);
            }
        }
    }

    /// Push a changed MIDI-effect configuration onto the machine; a slot-shape change re-seeds held keys.
    fn service_midi_fx(&mut self, params: &Parameters) {
        if params.midi_fx == self.midi_fx {
            return;
        }
        let kinds = [
            acid_core::midi_fx::SlotKind::of(params.midi_fx[0]),
            acid_core::midi_fx::SlotKind::of(params.midi_fx[1]),
        ];
        let shape_changed = kinds != self.midi_fx_kinds;
        self.machine.set_midi_fx(params.midi_fx);
        self.midi_fx = params.midi_fx;
        self.midi_fx_kinds = kinds;
        let pitched = match self.machine {
            Machine::Acid(_)
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. } => true,
            // The CHOPPER's notes are slice triggers, not pitches: nothing for a MIDI effect to transform.
            Machine::Drums { .. } | Machine::Chopper { .. } => false,
        };
        self.fx_active = pitched && params.midi_fx.iter().any(Option::is_some);
        if shape_changed {
            self.fx_prev_len = 0;
            self.fx_live_stale = true;
            self.note_playing = None;
        }
    }

    /// Diff the live held-note set into press/release edges for the active MIDI-effect chain.
    fn service_live_midi_fx(&mut self) {
        let mut now = [EMPTY_LIVE_NOTE; NOTE_SLOTS];
        let mut now_len = 0usize;
        for (note, velocity) in self.state.notes.iter_with_velocity() {
            if now_len == NOTE_SLOTS {
                break;
            }
            now[now_len] = LiveNote {
                note,
                velocity,
                accent: self.state.notes.accent(note),
            };
            now_len += 1;
        }
        let previous = self.fx_prev;
        let previous_len = self.fx_prev_len;
        for &held in &previous[..previous_len] {
            if !now[..now_len].iter().any(|live| live.note == held.note) {
                self.machine.midi_note_off(held.note);
            }
        }
        for &live in &now[..now_len] {
            if !previous[..previous_len]
                .iter()
                .any(|held| held.note == live.note)
            {
                self.machine
                    .midi_note_on(live.note, live.velocity, live.accent);
            }
        }
        self.fx_prev = now;
        self.fx_prev_len = now_len;
    }

    /// The sampler's own state, read once per block: the patch the panel published, the six tone knobs, both LFOs, the
    /// `ZONE` knob over it and the shared `STRETCH` toggle.
    ///
    /// One `Arc` compare for the patch, then five atomics and two LFO structs — nothing that allocates, and nothing held
    /// across the block: `Sampler` keeps its own clone of the patch, which is what keeps a swapped-out patch alive for the
    /// block still playing it. Every other kind pays nothing.
    fn service_sampler(&mut self, params: &Parameters) {
        // Exhaustive, like every other decision on a machine here. Both sampler kinds share the same surface, so the
        // wiring below is one path rather than one per kind.
        let (sampler, patch): (&mut dyn SamplerSurface, &mut Option<Arc<Patch>>) =
            match &mut self.machine {
                Machine::Acid(_)
                | Machine::Drums { .. }
                | Machine::Fm { .. }
                | Machine::Junior { .. }
                | Machine::Texzy { .. }
                | Machine::Ceazy { .. }
                | Machine::Corgy { .. }
                | Machine::RePlayer { .. }
                | Machine::Chopper { .. } => {
                    return;
                }
                Machine::Sampler { sampler, patch } => (sampler.as_mut(), patch),
                Machine::PolySampler { sampler, patch } => (sampler.as_mut(), patch),
            };
        if let Some(latest) = self.state.patch() {
            let unchanged = patch
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, &latest));
            if !unchanged {
                sampler.set_patch(Arc::clone(&latest));
                *patch = Some(latest);
                // A key held across the swap had no zone to be struck into — a machine opened on silence has none — so the
                // key set is worth reading again even though it has not moved.
                self.notes_stale = true;
                if self.fx_active {
                    self.fx_prev_len = 0;
                    self.fx_live_stale = true;
                }
            }
        }
        sampler.set_amp_env(params.amp_env);
        sampler.set_params(tone_of(params), params.lfos, params.zone);
        // Sampled at note-on, so a sounding note keeps the mode and quality it was struck with.
        sampler.set_stretch(self.state.stretch());
        sampler.set_live(self.state.stretch_live());
    }

    /// The FM machine's own per-block state: published voice patch, `ALGO` override and shared params.
    fn service_fm(&mut self, params: &Parameters) {
        let (fm, patch) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => return,
            Machine::Fm { fm, patch } => (fm, patch),
        };
        if let Some(latest) = self.state.fm_patch()
            && !Arc::ptr_eq(patch, &latest)
        {
            fm.set_patch(Arc::clone(&latest));
            *patch = latest;
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        fm.set_amp_env(params.amp_env);
        fm.set_params(tone_of(params), params.lfos, params.fm_algo);
    }

    /// The Junior machine's own per-block state: the patch the panel published and the shared ADSR.
    fn service_junior(&mut self, params: &Parameters) {
        let (junior, patch) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => return,
            Machine::Junior { junior, patch } => (junior, patch),
        };
        if let Some(latest) = self.state.junior_patch()
            && !Arc::ptr_eq(patch, &latest)
        {
            junior.set_patch(Arc::clone(&latest));
            *patch = latest;
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        junior.set_amp_env(params.amp_env);
    }

    /// The TEXZY machine's own per-block state: published voice patch, `ALGO` override and shared params.
    fn service_texzy(&mut self, params: &Parameters) {
        let (texzy, patch) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => return,
            Machine::Texzy { texzy, patch } => (texzy, patch),
        };
        if let Some(latest) = self.state.texzy_patch()
            && !Arc::ptr_eq(patch, &latest)
        {
            texzy.set_patch(Arc::clone(&latest));
            *patch = latest;
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        texzy.set_amp_env(params.amp_env);
        texzy.set_params(tone_of(params), params.lfos, params.texzy_algo);
    }

    /// The CEAZY machine's own per-block state: the patch the panel published and the shared ADSR.
    ///
    /// Like `service_junior` it pushes `set_patch` and `set_amp_env` only: the CEAZY machine has no 303 tone stage or rack
    /// LFOs, so there is no `set_params` to call.
    fn service_ceazy(&mut self, params: &Parameters) {
        let (ceazy, patch) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => return,
            Machine::Ceazy { ceazy, patch } => (ceazy, patch),
        };
        if let Some(latest) = self.state.ceazy_patch()
            && !Arc::ptr_eq(patch, &latest)
        {
            ceazy.set_patch(Arc::clone(&latest));
            *patch = latest;
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        ceazy.set_amp_env(params.amp_env);
    }

    /// The CORGY machine's own per-block state: the patch the panel published, the decoded sample bank and the shared
    /// ADSR.
    ///
    /// The bank is swapped only when its `Arc` pointer changes — a fresh rate compiles a new bank, and a same-rate frame is
    /// one compare — and the machine keeps its own clone so a bank swapped mid-block stays alive for the block playing it.
    fn service_corgy(&mut self, params: &Parameters) {
        let (corgy, patch, bank) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::RePlayer { .. }
            | Machine::Chopper { .. } => return,
            Machine::Corgy { corgy, patch, bank } => (corgy, patch, bank),
        };
        if let Some(latest) = self.state.corgy_patch()
            && !Arc::ptr_eq(patch, &latest)
        {
            corgy.set_patch(Arc::clone(&latest));
            *patch = latest;
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        if let Some(latest) = self.state.corgy_bank() {
            let changed = bank.as_ref().is_none_or(|held| !Arc::ptr_eq(held, &latest));
            if changed {
                corgy.set_bank(Arc::clone(&latest));
                *bank = Some(latest);
                self.notes_stale = true;
                if self.fx_active {
                    self.fx_prev_len = 0;
                    self.fx_live_stale = true;
                }
            }
        }
        corgy.set_amp_env(params.amp_env);
    }

    /// The RE-PLAYER's own per-block state: the published sound, `START`, `REPITCH`, `RESTART`, `STRETCH` and the shared
    /// tone/LFO/ADSR.
    ///
    /// One `Arc` compare per block, then only a changed sound calls `set_sample`; the machine keeps its own clone, so a
    /// sample swapped mid-block stays alive for the block still playing it, and the audio thread never decodes a file.
    fn service_replayer(&mut self, params: &Parameters) {
        let (replayer, held_sound) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::Chopper { .. } => return,
            Machine::RePlayer { replayer, sound } => (replayer, sound),
        };
        let latest = self.state.replayer_sound();
        let changed = match (&latest, held_sound.as_ref()) {
            (Some(latest), Some(held)) => !Arc::ptr_eq(latest, held),
            (Some(_), None) | (None, Some(_)) => true,
            (None, None) => false,
        };
        if changed {
            let sample: Arc<[f32]> = latest
                .as_ref()
                .map(|sound| Arc::clone(&sound.sample))
                .unwrap_or_else(|| Arc::from(Vec::new()));
            replayer.set_sample(sample);
            *held_sound = latest;
            // A key held across a sample swap had nothing to play before, so the key set is worth reading again.
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        replayer.set_amp_env(params.amp_env);
        replayer.set_params(
            tone_of(params),
            params.lfos,
            self.state.replayer_start(),
            self.state.replayer_repitch(),
            self.state.replayer_restart(),
        );
        // Sampled at note-on, so a sounding note keeps the mode and quality it was struck with.
        replayer.set_stretch(self.state.stretch());
        replayer.set_live(self.state.stretch_live());
    }

    /// The CHOPPER's own per-block state: the published break and its bar markers, the `SPEED` detent, the `STRETCH`
    /// mode and quality, and the shared tone/LFO/ADSR.
    ///
    /// One `Arc` compare per block, then only a changed break calls `set_break` (which re-slices); the machine keeps its
    /// own clone, so a break or marker pair swapped mid-block stays alive for the block still playing it, and the audio
    /// thread never decodes a file.
    fn service_chopper(&mut self, params: &Parameters) {
        let (chopper, held_break) = match &mut self.machine {
            Machine::Acid(_)
            | Machine::Drums { .. }
            | Machine::Sampler { .. }
            | Machine::PolySampler { .. }
            | Machine::Fm { .. }
            | Machine::Junior { .. }
            | Machine::Texzy { .. }
            | Machine::Ceazy { .. }
            | Machine::Corgy { .. }
            | Machine::RePlayer { .. } => return,
            Machine::Chopper {
                chopper,
                break_held,
            } => (chopper, break_held),
        };
        let latest = self.state.chopper_break();
        let changed = held_break
            .as_ref()
            .is_none_or(|held| !Arc::ptr_eq(held, &latest));
        if changed {
            chopper.set_break(Arc::clone(&latest.sample), latest.bar_start, latest.bar_end);
            // `set_break` clears the machine's rendition; re-attach the one published with this break in the same
            // service call, so a marker edit or a fresh preparation is live on the block the new `Arc` lands.
            chopper.set_stretched(latest.stretch.clone());
            *held_break = Some(latest);
            // A held key across a break swap had no slice to play before, so the key set is worth reading again.
            self.notes_stale = true;
            if self.fx_active {
                self.fx_prev_len = 0;
                self.fx_live_stale = true;
            }
        }
        chopper.set_amp_env(params.amp_env);
        chopper.set_params(tone_of(params), params.lfos, self.state.chopper_speed());
        // Sampled at note-on, so a sounding slice keeps the mode, quality and (in HI-Q) tempo it was struck with.
        chopper.set_stretch(self.state.chopper_stretch());
        chopper.set_live(self.state.chopper_live());
    }

    /// The pan an `PAN`-routed LFO asks for, `-1.0..=1.0` — see [`Machine::pan`]. The strip adds it to the `PAN` control
    /// it already applies, so a sampler panned by hand and swept by an LFO does both.
    pub fn pan(&self) -> f32 {
        self.machine.pan()
    }
}

/// The placeholder bank a CORGY machine opens on until the frame that knows the rate publishes the real one; no zones
/// means silence, and `service_corgy` swaps the real bank in the block it appears.
fn empty_corgy_bank() -> Arc<CorgyBank> {
    Arc::new(CorgyBank::new(std::array::from_fn(|_| Vec::new())))
}

/// The patch a sampler opens on: the published one, or the silent placeholder until `fill_if_silent` publishes the real
/// one. The fallback is the machine's own, not the state's — a patch that has not been published is silence, and
/// `service_sampler` swaps the real one in on the block it appears. An empty name costs no heap: `String::new` has no
/// buffer, so this fallback still allocates nothing but the `Arc` a slot is built with once.
fn initial_patch(state: &SharedState) -> Arc<Patch> {
    state
        .patch()
        .unwrap_or_else(|| crate::sampler_patches::silent(""))
}

/// What the two sampler kinds share on the audio path: patch, params, keyboard notes and the pan LFO. One trait so the
/// fourth kind adds an arm and an implementation, not a second copy of the per-block wiring.
trait SamplerSurface {
    fn set_patch(&mut self, patch: Arc<Patch>);
    fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8);
    fn set_amp_env(&mut self, settings: AmpEnvSettings);
    fn set_stretch(&mut self, on: bool);
    fn set_live(&mut self, live: bool);
    fn note_on(&mut self, midi: u8, velocity: f32);
    fn note_off(&mut self, midi: u8);
    fn is_held(&self, midi: u8) -> bool;
    fn held_into(&self, out: &mut [u8]) -> usize;
    fn sounding(&self) -> usize;
    fn pan(&self) -> f32;
}

impl SamplerSurface for Sampler {
    fn set_patch(&mut self, patch: Arc<Patch>) {
        Sampler::set_patch(self, patch);
    }

    fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        Sampler::set_params(self, tone, lfos, zone);
    }

    fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        Sampler::set_amp_env(self, settings);
    }

    fn set_stretch(&mut self, on: bool) {
        Sampler::set_stretch(self, on);
    }

    fn set_live(&mut self, live: bool) {
        Sampler::set_live(self, live);
    }

    fn note_on(&mut self, midi: u8, velocity: f32) {
        Sampler::note_on(self, midi, velocity);
    }

    fn note_off(&mut self, midi: u8) {
        Sampler::note_off(self, midi);
    }

    fn is_held(&self, midi: u8) -> bool {
        Sampler::is_held(self, midi)
    }

    fn held_into(&self, out: &mut [u8]) -> usize {
        fill_held(self.held(), out)
    }

    fn sounding(&self) -> usize {
        Sampler::sounding(self)
    }

    fn pan(&self) -> f32 {
        Sampler::pan(self)
    }
}

impl SamplerSurface for PolySampler {
    fn set_patch(&mut self, patch: Arc<Patch>) {
        PolySampler::set_patch(self, patch);
    }

    fn set_params(&mut self, tone: Tone, lfos: [Setting; 2], zone: u8) {
        PolySampler::set_params(self, tone, lfos, zone);
    }

    fn set_amp_env(&mut self, settings: AmpEnvSettings) {
        PolySampler::set_amp_env(self, settings);
    }

    fn set_stretch(&mut self, on: bool) {
        PolySampler::set_stretch(self, on);
    }

    fn set_live(&mut self, live: bool) {
        PolySampler::set_live(self, live);
    }

    fn note_on(&mut self, midi: u8, velocity: f32) {
        PolySampler::note_on(self, midi, velocity);
    }

    fn note_off(&mut self, midi: u8) {
        PolySampler::note_off(self, midi);
    }

    fn is_held(&self, midi: u8) -> bool {
        PolySampler::is_held(self, midi)
    }

    fn held_into(&self, out: &mut [u8]) -> usize {
        fill_held(self.held(), out)
    }

    fn sounding(&self) -> usize {
        PolySampler::sounding(self)
    }

    fn pan(&self) -> f32 {
        PolySampler::pan(self)
    }
}

/// Copy the keyboard-held notes into a fixed scratch, there being no allocation on this path.
fn fill_held(held: impl Iterator<Item = u8>, out: &mut [u8]) -> usize {
    let mut count = 0;
    for note in held {
        if count == out.len() {
            break;
        }
        out[count] = note;
        count += 1;
    }
    count
}

/// The sampler's six tone knobs, out of the same six atomics the 303's face draws.
///
/// A device is one machine, so the six knobs in its state are its own whichever kind it is — and the sampler's tone *is* the
/// 303's tone, which is the whole point of `Voice`'s source. This is the one place those six numbers become a sampler's
/// `Tone`, so the face, the file and the audio path cannot disagree about which knob is which.
fn tone_of(params: &Parameters) -> Tone {
    Tone {
        tuning: params.tuning,
        cutoff: params.cutoff,
        resonance: params.resonance,
        env_mod: params.env_mod,
        decay: params.decay,
        accent: params.accent,
    }
}

/// Let the sampler follow a key set: strike every held note it is not playing, and release every note it holds that the set
/// no longer has.
///
/// The set is a slice rather than the `Notes` it came from, so the audio path holds a fixed-size copy and this function
/// needs no lock, no allocation and no knowledge of where a key came from.
fn follow_keys<S: SamplerSurface>(sampler: &mut S, wanted: &[(u8, u8)]) {
    // A note the machine is not yet playing is a key just pressed. `is_held` is "holding", not "sounding", so a note whose
    // release has begun is struck again rather than left with a release tail it cannot stop — the same retrigger the 303's
    // gate makes.
    let mut sounding = [0u8; acid_core::sampler::VOICES];
    let holding = sampler.held_into(&mut sounding);
    for &(note, velocity) in wanted {
        if !sampler.is_held(note) {
            sampler.note_on(note, f32::from(velocity) / 127.0);
        }
    }
    for &note in &sounding[..holding] {
        if !wanted.iter().any(|(held, _)| *held == note) {
            sampler.note_off(note);
        }
    }
}

/// Read the shared key set once per block into a fixed scratch and hand it to `follow_keys`, the wiring both sampler
/// kinds share.
fn follow_state_keys<S: SamplerSurface>(sampler: &mut S, state: &SharedState) {
    let mut wanted = [(0u8, 0u8); NOTE_SLOTS];
    let mut count = 0;
    for (note, velocity) in state.notes.iter_with_velocity() {
        if count == NOTE_SLOTS {
            break;
        }
        wanted[count] = (note, velocity);
        count += 1;
    }
    follow_keys(sampler, &wanted[..count]);
}

/// The key set both polyphonic wrappers expose to the note gate — the FM machine and the Junior share one diff, as the
/// two sampler kinds share one.
trait PolyKeys {
    fn note_on(&mut self, midi: u8, velocity: f32);
    fn note_off(&mut self, midi: u8);
    fn is_held(&self, midi: u8) -> bool;
    fn held_into(&self, out: &mut [u8]) -> usize;
}

impl PolyKeys for Fm {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        Fm::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        Fm::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        Fm::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        Fm::held_into(self, out)
    }
}

impl PolyKeys for Junior {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        Junior::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        Junior::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        Junior::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        Junior::held_into(self, out)
    }
}

impl PolyKeys for Texzy {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        Texzy::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        Texzy::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        Texzy::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        Texzy::held_into(self, out)
    }
}

impl PolyKeys for Ceazy {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        Ceazy::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        Ceazy::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        Ceazy::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        Ceazy::held_into(self, out)
    }
}

impl PolyKeys for Corgy {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        Corgy::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        Corgy::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        Corgy::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        Corgy::held_into(self, out)
    }
}

impl PolyKeys for RePlayer {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        RePlayer::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        RePlayer::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        RePlayer::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        fill_held(self.held(), out)
    }
}

impl PolyKeys for Chopper {
    fn note_on(&mut self, midi: u8, velocity: f32) {
        Chopper::note_on(self, midi, velocity);
    }
    fn note_off(&mut self, midi: u8) {
        Chopper::note_off(self, midi);
    }
    fn is_held(&self, midi: u8) -> bool {
        Chopper::is_held(self, midi)
    }
    fn held_into(&self, out: &mut [u8]) -> usize {
        fill_held(self.held(), out)
    }
}

fn follow_state_keys_poly<P: PolyKeys>(poly: &mut P, state: &SharedState) {
    let mut sounding = [0u8; NOTE_SLOTS];
    let holding = poly.held_into(&mut sounding);
    let mut wanted = [(0u8, 0u8); NOTE_SLOTS];
    let mut count = 0;
    for (note, velocity) in state.notes.iter_with_velocity() {
        if count == NOTE_SLOTS {
            break;
        }
        wanted[count] = (note, velocity);
        count += 1;
    }
    for &(note, velocity) in &wanted[..count] {
        if !poly.is_held(note) {
            poly.note_on(note, f32::from(velocity) / 127.0);
        }
    }
    for &note in &sounding[..holding] {
        if !wanted[..count].iter().any(|(held, _)| *held == note) {
            poly.note_off(note);
        }
    }
}
