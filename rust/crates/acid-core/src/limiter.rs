//! The limiter: the guarantee that nothing leaves the engine louder than the ceiling.
//!
//! The attack is instantaneous — the gain is computed from this sample's peak before the sample is scaled —
//! so the ceiling holds without lookahead. The release is a one-pole return to unity, so a loud burst ducks
//! the output and then recovers instead of pumping forever.

/// Nothing leaves above this.
pub const CEILING: f32 = 0.98;
/// Time constant for the gain coming back up after a burst.
pub const RELEASE_MS: f32 = 200.0;

/// Instant-attack, one-pole-release peak limiter.
#[derive(Copy, Clone, Debug)]
pub struct Limiter {
    ceiling: f32,
    release_coeff: f32,
    gain: f32,
    env: f32,
}

impl Limiter {
    pub fn new(sample_rate: f32) -> Self {
        let samples = (RELEASE_MS * 0.001 * sample_rate).max(1.0);
        Self {
            ceiling: CEILING,
            release_coeff: 1.0 - (-1.0 / samples).exp(),
            gain: 1.0,
            env: 0.0,
        }
    }

    /// The gain currently applied, for tests and for a future gain-reduction meter.
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Forget any previous peak and return to unity gain, for panic.
    pub fn clear(&mut self) {
        self.gain = 1.0;
        self.env = 0.0;
    }

    /// Limit one channel. Exactly `process_pair(x, x).0`: one envelope rule, one release rule, one place they are written.
    pub fn process(&mut self, x: f32) -> f32 {
        self.process_pair(x, x).0
    }

    /// Limit a stereo pair with **one** gain, taken from whichever channel is louder at this sample.
    ///
    /// Linked rather than two limiters, because two envelopes move the stereo image: a peak on the left would duck the left
    /// alone and walk the phantom centre towards the right. Linked, the ceiling holds both channels and the image holds still.
    /// Per sample rather than per block, because a block-wide gain would re-time the limiter — a burst that begins mid-block
    /// would duck the whole block — and that is a change to the level of every song that has not touched the mixer.
    pub fn process_pair(&mut self, left: f32, right: f32) -> (f32, f32) {
        // The envelope sees the louder side, so the gain that follows holds it and ducks the other by the same amount.
        let peak = left.abs().max(right.abs());
        // Instant attack on the envelope, one-pole release between peaks.
        if peak > self.env {
            self.env = peak;
        } else {
            self.env *= 1.0 - self.release_coeff;
        }
        let target = if self.env > self.ceiling {
            self.ceiling / self.env
        } else {
            1.0
        };
        if target < self.gain {
            // Instant attack: this sample is already scaled by the gain it needs.
            self.gain = target;
        } else {
            // Release upward only, one time constant at a time.
            self.gain += (target - self.gain) * self.release_coeff;
        }
        let clamp = |x: f32| (x * self.gain).clamp(-self.ceiling, self.ceiling);
        (clamp(left), clamp(right))
    }
}
