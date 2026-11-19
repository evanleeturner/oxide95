// SPDX-License-Identifier: MIT
//! What `draw-text` keeps beside the easel: each context's text settings, by
//! the context's handle, and each font's numbers, by the font's. The front
//! asks the easel whether a context is one, and which font it holds, before it
//! reads here; the easel never reuses a handle, so a record that outlives its
//! context or its font is never read again.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cell::RefCell;

/// `SetBkMode`'s `TRANSPARENT`: the background is left as it is.
pub const TRANSPARENT: u32 = 1;
/// `SetBkMode`'s `OPAQUE`: the text's cells are filled with the background.
pub const OPAQUE: u32 = 2;

/// One context's text settings, each as the program gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `SetTextColor`'s `COLORREF`.
    pub color: u32,
    /// `SetBkColor`'s `COLORREF`.
    pub background: u32,
    /// `SetBkMode`'s mode, [`TRANSPARENT`] or [`OPAQUE`].
    pub mode: u32,
    /// `SetTextCharacterExtra`'s pixels after each character, read signed.
    pub extra: u32,
}

/// A fresh context's text: black on white, [`OPAQUE`], no extra.
impl Default for Settings {
    fn default() -> Self {
        Self {
            color: 0,
            background: 0x00ff_ffff,
            mode: OPAQUE,
            extra: 0,
        }
    }
}

/// One font `CreateFontA` made, as the program gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    /// Its 13 numbers in order, `nHeight` to `fdwPitchAndFamily`.
    pub numbers: [u32; 13],
    /// Its face name's bytes to the NUL, at most 31: every name takes the one
    /// face, so it is kept and never read.
    pub face: Vec<u8>,
}

/// The settings of every context a front has set, and every font made, each
/// by its handle.
#[derive(Debug, Default)]
pub struct TextState {
    settings: RefCell<BTreeMap<u32, Settings>>,
    fonts: RefCell<BTreeMap<u32, Font>>,
}

impl TextState {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `dc`'s settings, a fresh context's when none was set.
    #[must_use]
    pub fn settings(&self, dc: u32) -> Settings {
        self.settings.borrow().get(&dc).copied().unwrap_or_default()
    }

    /// Changes `dc`'s settings by `change`, from a fresh context's when none
    /// was set.
    pub fn change(&self, dc: u32, change: impl FnOnce(&mut Settings)) {
        change(self.settings.borrow_mut().entry(dc).or_default());
    }

    /// Keeps `font` by the handle the easel made for it.
    pub fn keep_font(&self, handle: u32, font: Font) {
        self.fonts.borrow_mut().insert(handle, font);
    }

    /// The font made with `handle`; `None` for a stock font, or one never
    /// made here.
    #[must_use]
    pub fn font(&self, handle: u32) -> Option<Font> {
        self.fonts.borrow().get(&handle).cloned()
    }
}
