//! The CHOPPER's break-bank picker: the shared synth-bank card over the break catalogue, and the load path a picked
//! break takes.
//!
//! The card itself is [`super::patch_card`] — a bank dropdown over a paged list — with the chopper's own title, tips and
//! `IMPORT BREAK` key. `main` refreshes [`PanelState::patch_card`]'s bank list with the player's breaks from
//! `<data>/breaks/` when the picker opens, the way the synth adapters refresh theirs; a pick answers
//! [`CardAnswer::Play`], which the panel routes as a [`crate::device::Request::SetChopperBreak`] for `main` to land
//! through [`land_break`].

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{Rect, Ui};

use crate::break_banks;
use crate::persist::{self, SoundError};
use crate::state::SharedState;

use super::{PanelState, tips};

/// What a click on the break-bank picker asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAnswer {
    /// Play the named break from the named bank (a factory genre key, or [`break_banks::USER_BANK_KEY`]).
    Play { bank: String, name: String },
    /// `IMPORT BREAK` asked for the sample browser on the chopper's break door.
    Import,
}

/// Draw the break-bank picker, if it is open, and answer a click.
///
/// The card shares [`PanelState::patch_card`] with the synth pickers, so a bank list another adapter left behind is
/// rebuilt from the factory banks; `main` replaces it with the player's breaks on the frame the card opens.
#[must_use]
pub fn patch_card(
    ui: &mut Ui,
    state: &mut PanelState,
    shared: &SharedState,
    panel: Rect,
    s: f32,
) -> Option<CardAnswer> {
    if !state.patch_card.open {
        return None;
    }
    let break_list = state
        .patch_card
        .banks
        .first()
        .is_some_and(|bank| break_banks::is_bank_key(&bank.key));
    if !break_list {
        state.patch_card.banks = break_banks::banks(&[]);
    }
    if !state
        .patch_card
        .banks
        .iter()
        .any(|bank| bank.key == state.patch_card.bank)
    {
        state.patch_card.bank = break_banks::default_bank_key().to_string();
    }
    let current = shared.chopper_break();
    let playing_bank = break_banks::bank_of(&current.name).unwrap_or(break_banks::USER_BANK_KEY);
    let playing = (!current.name.is_empty()).then_some((playing_bank, current.name.as_str()));
    let tooltips = state.tooltips;
    let answer = super::patch_card::patch_card(
        ui,
        &mut state.patch_card,
        "BREAK BANKS",
        playing,
        super::patch_card::PatchTips {
            bank: tips::Control::BreakBank,
            voice: tips::Control::BreakChoice,
            import: tips::Control::BreakImport,
        },
        "IMPORT BREAK",
        tooltips,
        panel,
        s,
    );
    answer.map(|answer| match answer {
        crate::patch::PatchAnswer::Play { bank, name } => CardAnswer::Play { bank, name },
        crate::patch::PatchAnswer::Import => CardAnswer::Import,
    })
}

/// Land a picked bank break on a CHOPPER state: a factory break decodes its bundled WAV whole to mono at `rate` and
/// normalises it to [`CEILING`](crate::normalise::CEILING), taking its bar markers and default grid from the table; a
/// user break decodes its stored WAV and spans the whole sample. Either way the break is published, the wait cleared,
/// the session marked unsaved, and the break's name answered.
///
/// A factory break is read-only: nothing is written into the player's breaks store, and its saved name resolves back to
/// the bundled bytes through [`persist::load_break`].
pub fn land_break(
    panel: &mut PanelState,
    shared: &SharedState,
    bank: &str,
    name: &str,
    rate: f32,
    data_dir: &Path,
) -> Result<String, SoundError> {
    if bank == break_banks::USER_BANK_KEY {
        let sample = persist::load_break(name, rate, data_dir)?;
        let duration = sample.len() as f32 / rate;
        let (start, end) = persist::resolve_chopper_markers(0.0, 0.0, duration);
        shared.set_chopper_break(name.to_string(), sample, start, end);
        shared.set_want_chopper_break(None);
        panel.dirty = true;
        return Ok(name.to_string());
    }
    let (meta, bytes) = match break_banks::find_factory_break(name) {
        Some(found) if break_banks::bank_of(name) == Some(bank) => found,
        Some(_) => return Err(SoundError::Name),
        None if break_banks::is_factory_break_name(name) => {
            return Err(SoundError::Read(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "this factory break has no bundled WAV yet",
            )));
        }
        None => return Err(SoundError::Name),
    };
    let sample: Arc<[f32]> = Arc::from(persist::decode_break(bytes, rate)?);
    let duration = sample.len() as f32 / rate;
    let (start, end) = persist::resolve_chopper_markers(meta.bar_start, meta.bar_end, duration);
    shared.set_chopper_break(meta.name.to_string(), sample, start, end);
    shared.set_grid(meta.default_grid);
    shared.set_want_chopper_break(None);
    panel.dirty = true;
    Ok(meta.name.to_string())
}
