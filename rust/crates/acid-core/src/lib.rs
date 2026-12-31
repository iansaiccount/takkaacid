pub mod adsr;
pub mod analysis;
pub mod bank;
pub mod cab;
pub mod ceazy;
pub mod chopper;
pub mod clock;
pub mod corgy;
pub mod drive;
pub mod drums;
pub mod effect;
pub mod effects;
pub mod engine;
pub mod envelope;
pub mod eq;
pub mod factory;
pub mod filter;
pub mod fm;
pub mod hi_q_stretch;
pub mod junior;
pub mod lfo;
pub mod limiter;
pub mod live_stretch;
pub mod midi_fx;
pub mod oscillator;
pub mod param;
pub mod pattern;
pub mod pitch;
pub mod replayer;
pub mod sampler;
pub mod sequencer;
pub mod stretch;
pub mod timing;
// TEXZY engine: fixed-point core follows the same Apache-2.0 MSFA reference as `fm` (see `NOTICE`).
pub mod texzy;
pub mod voice;
pub(crate) mod voice_pool;

// The slot effects live under `effects/`; re-export their modules at the crate root so the
// pre-existing `acid_core::reverb::Reverb` (and so on) paths keep resolving unchanged.
pub use effects::{
    chorus, compressor, crush, delay, mutator, phaser, pump, reverb, robot, shaper, vocoder,
};

pub fn crate_name() -> &'static str {
    "acid-core"
}
