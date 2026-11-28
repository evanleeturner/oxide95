// SPDX-License-Identifier: MIT
//! The C runtime library a 1990s Windows program carried inside its own
//! `.exe`: Microsoft Visual C++'s static library (LIBC or LIBCMT), linked
//! into the game file at build time, so the game never asked Windows for
//! it. A rewritten game still calls it, and each answer here keeps the
//! answer that library gave: `rand`'s sequence, `qsort`'s order of equal
//! items, the float-to-integer helper's truncation, the C locale's
//! character classes.
//!
//! The crate is the library's behavior only: plain functions over the
//! caller's numbers and memory, no OS call, no logging and no game's
//! names, so it builds for any target. The program's own fronts give each
//! answer its 32-bit name and calling convention, and log the call.
//!
//! Written from the library's documented behavior and measured answers,
//! never from Microsoft's source text.
#![cfg_attr(not(test), no_std)]

pub mod float;
pub mod random;
pub mod sort;
pub mod strings;
pub mod time;
