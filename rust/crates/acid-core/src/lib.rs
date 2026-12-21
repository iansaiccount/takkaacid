pub mod adsr;
pub mod analysis;
pub mod bank;
pub mod chorus;
pub mod clock;
pub mod compressor;
pub mod crush;
pub mod delay;
pub mod drive;
pub mod drums;
pub mod effect;
pub mod engine;
pub mod envelope;
pub mod eq;
pub mod factory;
pub mod filter;
pub mod fm;
pub mod lfo;
pub mod limiter;
pub mod midi_fx;
pub mod oscillator;
pub mod param;
pub mod pattern;
pub mod phaser;
pub mod pitch;
pub mod pump;
pub mod reverb;
pub mod sampler;
pub mod sequencer;
pub mod shaper;
pub mod timing;
pub mod voice;

pub fn crate_name() -> &'static str {
    "acid-core"
}
