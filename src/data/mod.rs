//! Static tables: the surahs and where each mushaf page starts.

mod pages;
mod surahs;

pub use pages::{PAGE_START, PAGES};
pub use surahs::SURAHS;

/// One surah of the mushaf.
#[derive(Debug, Clone, Copy)]
pub struct Surah {
    pub number: u16,
    /// Arabic name with its diacritics, "سُورَةُ ..." included.
    pub arabic: &'static str,
    /// Transliterated name, e.g. "Al-Baqara".
    pub name: &'static str,
    /// English meaning of the name.
    pub meaning: &'static str,
    /// Number of ayat.
    pub ayat: u16,
    pub meccan: bool,
}

/// The surah numbered `n` (1–114). Panics on anything else: callers clamp first.
pub fn surah(n: u16) -> &'static Surah {
    &SURAHS[usize::from(n.clamp(1, 114)) - 1]
}
