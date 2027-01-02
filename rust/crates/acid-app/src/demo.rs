//! The demo songs: all seventeen are full-rack arranged songs, built into the binary.
//!
//! This module is the facade: [`Demo`], [`songs`], [`seed`] and [`NEW_SONG`]. Each song is built in its own file
//! `src/demo/<song>.rs`, and the pattern, chord, device, mix, effect, automation and form builders they share live in
//! `src/demo/authoring.rs`. Each song's tests live beside it; cross-song contracts are in
//! `src/demo/contract_tests.rs` and shared test helpers in `src/demo/test_support.rs`.
//!
//! Each demo is a whole document — its machines, mix, effects, banks, timeline and automation — and
//! loading one replaces the rack and timeline from any face. Nothing here touches the disk: the
//! demos cannot be overwritten, and the card never lists them among the player's own files.
//!
//! Two of the acid lines are transcriptions of the published one-bar TB-303 references at
//! `acidvoice.com/midi_pattern_tb_303_x0xb0x.htm` (patterns 07 and 19), moved into this pitch model; the blues, rock and
//! funk lines are written here. They are in the spirit of those records, not copies of them.

use crate::persist::SavedState;

mod acid_jazz;
mod authoring;
mod blues;
mod bookem;
mod bristol_rain;
mod canon_in_d;
mod fast_acid;
mod feeling_love;
mod funk;
mod hard_techno;
mod italo_rave;
mod made_to_love;
mod rock;
mod slow_acid;
mod stay;
mod tabla_trance;
mod velvet_soul;
mod xote_da_lua;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod test_support;

/// One demo: the name the card shows and the whole song it loads.
pub struct Demo {
    pub name: &'static str,
    pub state: SavedState,
}

impl Demo {
    /// Load this demo's document into `rack` and select the timeline source, so PLAY runs the arrangement this song
    /// was written for rather than each device's selected bank slot.
    pub fn load_into(&self, rack: &mut crate::device::Rack) {
        rack.replace_from_saved(&self.state);
        rack.song_runtime()
            .set_source(crate::song::PlaybackSource::Song);
    }
}

/// Every demo, in the order the card lists them.
pub fn songs() -> Vec<Demo> {
    vec![
        slow_acid::song(),
        hard_techno::song(),
        blues::song(),
        rock::song(),
        funk::song(),
        acid_jazz::song(),
        fast_acid::song(),
        feeling_love::song(),
        stay::song(),
        bookem::song(),
        tabla_trance::song(),
        italo_rave::song(),
        canon_in_d::song(),
        bristol_rain::song(),
        velvet_soul::song(),
        made_to_love::song(),
        xote_da_lua::song(),
    ]
}

/// What a first run opens on: the single-303 starter, already carrying the name a new song starts with.
pub fn seed() -> SavedState {
    let mut state = crate::persist::new_song();
    state.song = Some(NEW_SONG.to_string());
    state
}

/// The name a demo carries once it has been adopted: it is not saved anywhere until the player renames it.
pub const NEW_SONG: &str = "New song";
