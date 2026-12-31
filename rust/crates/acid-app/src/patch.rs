//! The synth-agnostic patch browser's data model: one bank of voice names and what a click on the card answered.

/// One bank in the patch browser: stable key, displayed title and voices in bank order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchBank {
    pub key: String,
    pub title: String,
    pub voices: Vec<String>,
}

/// What a click on a patch card asked the synth's caller to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchAnswer {
    /// Play the named voice from the named bank.
    Play { bank: String, name: String },
    /// Edit the named voice from the named bank, through the pencil on an owned row.
    Edit { bank: String, name: String },
    /// Open the synth's own import path.
    Import,
}
