// SPDX-License-Identifier: MIT
//! What `draw-text` keeps beside the easel: each context's text settings, by
//! the context's handle. The front asks the easel whether a context is one
//! before it reads here; the easel never reuses a handle, so a record that
//! outlives its context is never read again.

use alloc::collections::BTreeMap;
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

/// The settings of every context a front has set, by its handle.
#[derive(Debug, Default)]
pub struct TextState {
    settings: RefCell<BTreeMap<u32, Settings>>,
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
}
