// SPDX-License-Identifier: MIT
//! The text stand-in: the GDI32 names a program asks to set its text's
//! colours and spacing, written once over `draw`'s easel. A front answers what
//! the program reads back of a call, its return and what it wrote, as
//! Microsoft describes the call; no caller was read.
//!
//! The 4 fronts, in [`front::Front`]: `SetTextColor`, `SetBkColor`,
//! `SetBkMode` and `SetTextCharacterExtra`. A game's rows crate names its
//! files and their calls, [`table::Row`]; [`state::TextState`] keeps each
//! context's settings beside the easel, by the context's handle.
//!
//! Each call writes one `imp.call` line, as the layer's without the caller; a
//! front reached while the easel's state is lent out changes nothing and
//! writes one `draw.frozen` line.
#![cfg_attr(not(test), no_std)]

#[cfg(any(test, feature = "desk"))]
extern crate alloc;

#[cfg(any(test, feature = "desk"))]
pub mod front;
#[cfg(any(test, feature = "desk"))]
pub mod state;
pub mod table;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
