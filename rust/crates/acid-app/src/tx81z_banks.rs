//! The TX81Z bank catalogue and voice resolution.

/// The bank key of the self-authored `TakkaTX81Z` starter bank.
pub const TX81Z_BANK: &str = "tx81z";

/// One TX81Z voice, identified by its bank and voice name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tx81zVoice {
    pub bank: String,
    pub name: String,
}

impl Tx81zVoice {
    /// A voice in the self-authored `TakkaTX81Z` bank.
    pub fn takka(name: impl Into<String>) -> Self {
        Self {
            bank: TX81Z_BANK.to_string(),
            name: name.into(),
        }
    }
}
