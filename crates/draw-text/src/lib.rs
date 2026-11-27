// SPDX-License-Identifier: MIT
//! The text stand-in: the GDI32 and USER32 names a program asks to make a
//! font, set its text's colours and spacing, measure a string and draw it,
//! written once over `draw`'s easel. A front answers what the program reads
//! back of a call, its return and what it wrote, as Microsoft describes the
//! call; no caller was read.
//!
//! The 8 fronts, in [`front::Front`]: the setters `SetTextColor`,
//! `SetBkColor`, `SetBkMode` and `SetTextCharacterExtra`; `CreateFontA`,
//! `GetTextExtentPoint32A`, `ExtTextOutA` and `DrawTextA`. A game's rows
//! crate names its files and their calls, [`table::Row`];
//! [`state::TextState`] keeps each context's settings and each font's numbers
//! beside the easel, by their handles.
//!
//! The walls: one face, [`face`], hand-drawn for this crate, takes every face
//! name; one advance a font, proportional widths a later face's; text drawn
//! level, escapement and orientation kept and never read; `DrawTextA`'s flags
//! not in [`format`] drawn as if absent; a colour drawn on a 16-bit picture
//! cut to 5-6-5, as `draw`'s pixels are.
//!
//! Each call writes one `imp.call` line, as the layer's without the caller,
//! the text it was given on `s` and never a glyph's pixels; a front reached
//! while the easel's state is lent out changes nothing and writes one
//! `draw.frozen` line.
#![cfg_attr(not(test), no_std)]

#[cfg(any(test, feature = "desk"))]
extern crate alloc;

pub mod face;
#[cfg(any(test, feature = "desk"))]
pub mod format;
#[cfg(any(test, feature = "desk"))]
pub mod front;
#[cfg(any(test, feature = "desk"))]
pub mod ink;
#[cfg(any(test, feature = "desk"))]
pub mod state;
pub mod table;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
