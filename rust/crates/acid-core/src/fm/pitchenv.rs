//! DX7 pitch envelope (port of the Apache-2.0 `dx7pitchenv.c`).

const RATE_TAB: [u8; 100] = [
    1, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 16,
    16, 17, 18, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 30, 31, 33, 34, 36, 37, 38, 39, 41, 42,
    44, 46, 47, 49, 51, 53, 54, 56, 58, 60, 62, 64, 66, 68, 70, 72, 74, 76, 79, 82, 85, 88, 91, 94,
    98, 102, 106, 110, 115, 120, 125, 130, 135, 141, 147, 153, 159, 165, 171, 178, 185, 193, 202,
    211, 232, 243, 254, 255,
];

const PITCH_TAB: [i8; 100] = [
    -128, -116, -104, -95, -85, -76, -68, -61, -56, -52, -49, -46, -43, -41, -39, -37, -35, -33,
    -32, -31, -30, -29, -28, -27, -26, -25, -24, -23, -22, -21, -20, -19, -18, -17, -16, -15, -14,
    -13, -12, -11, -10, -9, -8, -7, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11,
    12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
    38, 40, 43, 46, 49, 53, 58, 65, 73, 82, 92, 103, 115, 127,
];

/// One pitch envelope.
#[derive(Copy, Clone, Debug, Default)]
pub struct FmPitchEnvelope {
    rates: [u8; 4],
    lvls: [u8; 4],
    lvl: i32,
    targetlvl: i32,
    ix: usize,
    inc: i32,
    rising: bool,
    down: bool,
    unit: i32,
}

impl FmPitchEnvelope {
    pub fn new(sample_rate: u32) -> Self {
        let fs = sample_rate.max(1) as u64;
        let unit = ((64u64 * (1u64 << 24) * 10 + 213u64 * fs / 2) / (213u64 * fs)) as i32;
        Self {
            unit,
            ..Self::default()
        }
    }

    pub fn set(&mut self, rates: [u8; 4], levels: [u8; 4]) {
        self.rates = rates;
        self.lvls = levels;
        self.lvl = PITCH_TAB[levels[3].min(99) as usize] as i32 * 524_288;
        self.down = true;
        self.advance(0);
    }

    fn advance(&mut self, new_ix: usize) {
        self.ix = new_ix;
        if self.ix < 4 {
            self.targetlvl = PITCH_TAB[self.lvls[self.ix].min(99) as usize] as i32 * 524_288;
            self.rising = self.targetlvl > self.lvl;
            self.inc = RATE_TAB[self.rates[self.ix].min(99) as usize] as i32 * self.unit;
        }
    }

    pub fn sample_block(&mut self) -> i32 {
        if self.ix < 3 || (self.ix < 4 && !self.down) {
            if self.rising {
                self.lvl += self.inc;
                if self.lvl >= self.targetlvl {
                    self.lvl = self.targetlvl;
                    self.advance(self.ix + 1);
                }
            } else {
                self.lvl -= self.inc;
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

    pub fn stage(&self) -> usize {
        self.ix
    }

    pub fn level(&self) -> i32 {
        self.lvl
    }
}
