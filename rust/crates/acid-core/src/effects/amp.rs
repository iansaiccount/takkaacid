//! The amp: a guitar amp built from three existing atoms — `drive → tone → cab` — the first composite [`Effect`].
//!
//! A guitar amp is one mono signal through a drive, a tone stack and a speaker. This is that chain, composed by value:
//!
//! - **`GAIN`** is the [`Shaper`]'s drive, with its own `TONE` and `BIAS` pinned (tone open, bias 0 → a symmetric clip that
//!   makes odd harmonics only).
//! - **`BASS`/`MID`/`TREBLE`** are the [`Eq`]'s low shelf, bell and high shelf.
//! - **`PRESENCE`** is the [`Cab`]'s high shelf, reaching into the speaker's own top; **`MASTER`** is the cab's output gain.
//!
//! Three promises the mixer relies on: the output is mono widened to two sides (`out_l == out_r`), off is exact silence, and
//! nothing allocates after [`Amp::new`] — each atom owns its buffers, laid out once.

use crate::cab::Cab;
use crate::effect::{Effect, EffectCtx, EffectParams};
use crate::effects::shaper::Shaper;
use crate::eq::Eq;

/// A guitar amp. See the module documentation for what it composes and what it promises.
pub struct Amp {
    drive: Shaper,
    tone: Eq,
    cab: Cab,
}

impl Amp {
    /// An amp at `sample_rate`, switched off, with each of its three stages laid out once.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            drive: Shaper::new(sample_rate),
            tone: Eq::new(sample_rate),
            cab: Cab::new(sample_rate),
        }
    }

    /// The six controls the panel draws, once a block: `gain`, `bass`, `mid`, `treble`, `presence` and `master` are `0…1`
    /// positions, and `on == false` clears what the three stages were holding so switching it back on cannot resume a shape
    /// from before. The drive's own `TONE` and `BIAS` are pinned: `TONE` bright (open) and `BIAS` at the centre, so the clip
    /// is symmetric and its harmonics odd.
    #[allow(clippy::too_many_arguments)]
    pub fn set(
        &mut self,
        on: bool,
        gain: f32,
        bass: f32,
        mid: f32,
        treble: f32,
        presence: f32,
        master: f32,
    ) {
        self.drive.set(on, gain, 1.0, 0.0);
        self.tone.set(on, [bass, mid, treble]);
        self.cab.set(on, presence, master);
    }

    /// Mono in, stereo out: the one signal is driven, toned and cabbed, then copied to both sides. `out_l` and `out_r` are
    /// overwritten with the wet signal; the three slices are read to the shortest of them, as the drive reads them.
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        self.drive.process(input, out_l, out_r);
        self.tone.process(out_l);
        self.cab.process(out_l);
        out_r.copy_from_slice(out_l);
    }

    /// Whether the next block would be exact silence: the drive and the cab have both died, which is true of an untouched amp
    /// and of one switched off. The tone stack is a wire and has no tail of its own to speak of.
    pub fn is_silent(&self) -> bool {
        self.drive.is_silent() && self.cab.is_silent()
    }

    /// Empty all three stages. The controls are left alone: this is "what the amp was holding", not "what it is set to".
    pub fn clear(&mut self) {
        self.drive.clear();
        self.tone.clear();
        self.cab.clear();
    }
}

// The trait methods delegate to the inherent ones above, as `Shaper` does: `self.set(..)`, `self.process(..)` and
// `self.is_silent()` resolve to the inherent methods, which win over the trait by precedence (the shared names differ in arg
// count, so the call is unambiguous) — these delegate, they do not recurse.
impl Effect for Amp {
    fn set(&mut self, p: &EffectParams) {
        self.set(
            p.on, p.knobs[0], p.knobs[1], p.knobs[2], p.knobs[3], p.knobs[4], p.knobs[5],
        );
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], _ctx: &EffectCtx) {
        self.process(input, out_l, out_r);
    }
    fn is_silent(&self) -> bool {
        self.is_silent()
    }
    fn clear(&mut self) {
        self.clear()
    }
}
