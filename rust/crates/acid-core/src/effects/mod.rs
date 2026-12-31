//! The twelve insert/rack slot effects, one file each, each implementing [`crate::effect::Effect`].
//!
//! These are the audio effects a track or the rack can hold in a slot. The shared contract is
//! [`crate::effect::Effect`]; each struct below implements it by delegating to its own inherent
//! `set`/`process`/`is_silent`/`clear` methods. The non-slot processors that are not "effects" in
//! that sense — `eq`, `drive`, `limiter`, `filter`, `midi_fx` — live at the crate root, not here.

pub mod amp;
pub mod chorus;
pub mod compressor;
pub mod crush;
pub mod delay;
pub mod mutator;
pub mod phaser;
pub mod pump;
pub mod reverb;
pub mod robot;
pub mod shaper;
pub mod vocoder;
