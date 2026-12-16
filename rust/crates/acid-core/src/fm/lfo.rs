//! DX7 LFO (port of the Apache-2.0 `dx7lfo.c`).

use super::tables::k_sin_q24;

/// One DX7 LFO.
#[derive(Clone, Debug, Default)]
pub struct FmLfo {
    phase: u32,
    delta: u32,
    waveform: u8,
    randstate: u8,
    sync: bool,
    delaystate: u32,
    delayinc: u32,
    delayinc2: u32,
}

impl FmLfo {
    /// Configure from the 6 global LFO bytes: speed, delay, pmd, amd, sync, waveform.
    pub fn reset(&mut self, params: &[u8; 6], sample_rate: u32, samples: u32) {
        let fs = sample_rate.max(1) as u64;
        let lfo_unit = ((samples as u64 * 25_190_424) / fs) as u32;
        let rate = params[0] as u32;
        let mut sr = if rate == 0 { 1 } else { (165 * rate) >> 6 };
        sr *= if sr < 160 { 11 } else { 11 + ((sr - 160) >> 4) };
        self.delta = lfo_unit.wrapping_mul(sr);
        let mut a = 99 - params[1] as u32;
        if a == 99 {
            self.delayinc = u32::MAX;
            self.delayinc2 = u32::MAX;
        } else {
            a = (16 + (a & 15)) << (1 + (a >> 4));
            self.delayinc = lfo_unit.wrapping_mul(a);
            a &= 0xff80;
            a = a.max(0x80);
            self.delayinc2 = lfo_unit.wrapping_mul(a);
        }
        self.waveform = params[5];
        self.sync = params[4] != 0;
    }

    /// Advance one 64-sample control block and return the LFO value.
    pub fn sample_block(&mut self) -> i32 {
        self.phase = self.phase.wrapping_add(self.delta);
        let phase = self.phase;
        match self.waveform {
            0 => {
                let mut x = (phase >> 7) as i32;
                x ^= -((phase >> 31) as i32);
                x & ((1 << 24) - 1)
            }
            1 => (((!phase) ^ (1 << 31)) >> 8) as i32,
            2 => ((phase ^ (1 << 31)) >> 8) as i32,
            3 => (((!phase) >> 7) & (1 << 24)) as i32,
            4 => (1 << 23) + (k_sin_q24((phase >> 8) as i32) >> 1),
            5 => {
                if phase < self.delta {
                    self.randstate = self.randstate.wrapping_mul(179).wrapping_add(17);
                }
                let x = self.randstate ^ 0x80;
                ((x as u32 + 1) << 16) as i32
            }
            _ => 1 << 23,
        }
    }

    /// Advance the LFO delay and return its current multiplier (Q24).
    pub fn delay(&mut self) -> i32 {
        let delta = if self.delaystate < (1u32 << 31) {
            self.delayinc
        } else {
            self.delayinc2
        };
        let d = self.delaystate.wrapping_add(delta);
        if d < self.delayinc {
            return 1 << 24;
        }
        self.delaystate = d;
        if d < (1u32 << 31) {
            0
        } else {
            ((d >> 7) & ((1 << 24) - 1)) as i32
        }
    }

    pub fn keydown(&mut self) {
        if self.sync {
            self.phase = (1u32 << 31) - 1;
        }
        self.delaystate = 0;
    }
}
