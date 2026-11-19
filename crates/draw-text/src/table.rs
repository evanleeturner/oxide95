// SPDX-License-Identifier: MIT
//! The text rows: each call's name as the counter labels it. A file the seam
//! serves is a row, kept in its game's rows crate, and nothing else.

/// Each call's name, the line's `c`: the import as the counter spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calls {
    pub create_font: &'static str,
    pub set_text_color: &'static str,
    pub set_bk_color: &'static str,
    pub set_bk_mode: &'static str,
    pub set_text_character_extra: &'static str,
    pub get_text_extent_point: &'static str,
    pub ext_text_out: &'static str,
    pub draw_text: &'static str,
}

/// One file's text calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub file: &'static str,
    pub calls: &'static Calls,
}
