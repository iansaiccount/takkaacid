//! The TX81Z bank catalogue and voice resolution.

use crate::patch::PatchBank;

/// The bank key of the self-authored `TakkaTX81Z` starter bank.
pub const TX81Z_BANK: &str = "tx81z";
/// The title the self-authored bank shows in the picker.
pub const TAKKA_TITLE: &str = "TakkaTX81Z";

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

/// The self-authored `TakkaTX81Z` starter bank. Its voices are authored in Task 5; the card offers the bank meanwhile.
pub fn takka_bank() -> PatchBank {
    PatchBank {
        key: TX81Z_BANK.to_string(),
        title: TAKKA_TITLE.to_string(),
        voices: Vec::new(),
    }
}

/// Every bank on offer: the starter bank, then imported user banks in list order.
pub fn banks(imported: &[PatchBank]) -> Vec<PatchBank> {
    let mut out = Vec::with_capacity(1 + imported.len());
    out.push(takka_bank());
    out.extend(imported.iter().cloned());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_bank_comes_first() {
        let listed = banks(&[]);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].key, TX81Z_BANK);
        assert_eq!(listed[0].title, TAKKA_TITLE);
        assert_eq!(listed[0].title, "TakkaTX81Z");
    }
}
