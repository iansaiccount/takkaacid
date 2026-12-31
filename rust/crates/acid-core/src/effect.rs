// acid-core/src/effect.rs
use crate::pump::Beat;

/// How many knobs a slot's `EffectParams` carries: the nine a three-page effect can use, fixed
/// rather than per-kind so the one shape serves every effect. A three-knob kind reads the first
/// three and ignores the rest.
pub const MAX_KNOBS: usize = 9;

/// A slot's controls, already resolved by the mixer. A delay's `knobs[0]` is seconds, not a knob
/// position; every other effect's `knobs` are the raw positions the column draws. `mode` is the
/// slot's own byte — the mutator's destination cycle — and is zero for every kind that has none.
#[derive(Copy, Clone, Default)]
pub struct EffectParams {
    pub on: bool,
    pub knobs: [f32; MAX_KNOBS],
    pub switches: [bool; 2],
    pub mode: u8,
}

/// The non-signal inputs a block's `process` may read.
pub struct EffectCtx<'a> {
    /// The sidechain signal — empty for every kind but a keyed compressor and a vocoder's device source.
    pub key: &'a [f32],
    /// The rack's beat clock — read only by a pump.
    pub beat: Beat,
}

/// The contract an insert/rack audio effect implements. The concrete structs keep their own
/// `set`/`process`/`is_silent`/`clear` methods; these impls delegate to them, so the existing
/// per-effect tests stay green.
pub trait Effect {
    fn set(&mut self, p: &EffectParams);
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx);
    fn is_silent(&self) -> bool;
    fn clear(&mut self);
}
