//! DX7 4-rate/4-level operator envelope (port of the Apache-2.0 `dx7env.c`).

use super::tables::dx7_outlvl;

const REFERENCE_RATE: i64 = 44_100;

/// One operator's DX7 envelope.
#[derive(Copy, Clone, Debug, Default)]
pub struct FmEnvelope {
    rates: [u8; 4],
    lvls: [u8; 4],
    outlvl: i32,
    rate_scaling: i32,
    lvl: i32,
    targetlvl: i32,
    ix: usize,
    inc: i32,
    rising: bool,
    down: bool,
    sample_rate: u32,
    frac: i64,
}

impl FmEnvelope {
    /// Set the envelope from a DX7 voice's rates/levels and note-dependent
    /// output level and rate scaling. `sample_rate` scales the reference
    /// 44.1 kHz block increments so envelope timing in seconds is stable.
    pub fn set(
        &mut self,
        rates: [u8; 4],
        levels: [u8; 4],
        outlvl: i32,
        rate_scaling: i32,
        sample_rate: u32,
    ) {
        self.rates = rates;
        self.lvls = levels;
        self.outlvl = outlvl;
        self.rate_scaling = rate_scaling;
        self.sample_rate = sample_rate.max(1);
        self.frac = 0;
        self.lvl = 0;
        self.down = true;
        self.advance(0);
    }

    fn advance(&mut self, new_ix: usize) {
        self.ix = new_ix;
        if self.ix < 4 {
            let mut actuallevel = dx7_outlvl(self.lvls[self.ix]) >> 1;
            actuallevel = (actuallevel << 6) + self.outlvl - 4256;
            actuallevel = actuallevel.max(16);
            self.targetlvl = actuallevel << 16;
            self.rising = self.targetlvl > self.lvl;
            let mut qrate = (self.rates[self.ix] as i32 * 41) >> 6;
            qrate += self.rate_scaling;
            qrate = qrate.min(63);
            self.inc = (4 + (qrate & 3)) << (2 + (qrate >> 2));
        }
    }

    /// Scale a reference 44.1 kHz per-block increment by the host sample rate,
    /// carrying the fraction between blocks. At 44.1 kHz this is exact.
    fn scaled(&mut self, reference_step: i64) -> i64 {
        if self.sample_rate as i64 == REFERENCE_RATE {
            return reference_step;
        }
        let fs = self.sample_rate as i64;
        let num = reference_step * REFERENCE_RATE + self.frac;
        self.frac = num % fs;
        num / fs
    }

    /// Advance one 64-sample control block and return the envelope level.
    pub fn sample_block(&mut self) -> i32 {
        if self.ix < 3 || (self.ix < 4 && !self.down) {
            if self.rising {
                self.lvl = self.lvl.max(1716 << 16);
                let unit = (((17 << 24) - self.lvl) >> 24) as i64;
                let step = self.scaled(unit * self.inc as i64 * 64);
                self.lvl = (self.lvl as i64 + step) as i32;
                if self.lvl >= self.targetlvl {
                    self.lvl = self.targetlvl;
                    self.advance(self.ix + 1);
                }
            } else {
                let step = self.scaled(self.inc as i64 * 64);
                self.lvl = (self.lvl as i64 - step) as i32;
                if self.lvl <= self.targetlvl {
                    self.lvl = self.targetlvl;
                    self.advance(self.ix + 1);
                }
            }
        }
        self.lvl
    }

    pub fn keyup(&mut self) {
        if self.down {
            self.down = false;
            self.advance(3);
        }
    }

    /// Reference `note_finished` envelope test: released and below audibility.
    pub fn is_finished(&self) -> bool {
        !self.down && self.ix >= 4 && self.lvl < (100 << 14)
    }

    pub fn stage(&self) -> usize {
        self.ix
    }

    pub fn level(&self) -> i32 {
        self.lvl
    }

    pub fn is_down(&self) -> bool {
        self.down
    }

    /// Copy the envelope state (without host-rate bookkeeping) into `self`.
    pub fn transfer_from(&mut self, src: &FmEnvelope) {
        self.rates = src.rates;
        self.lvls = src.lvls;
        self.outlvl = src.outlvl;
        self.rate_scaling = src.rate_scaling;
        self.lvl = src.lvl;
        self.targetlvl = src.targetlvl;
        self.ix = src.ix;
        self.inc = src.inc;
        self.rising = src.rising;
        self.down = src.down;
        self.frac = src.frac;
    }
}
