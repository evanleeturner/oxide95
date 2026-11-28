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
//! The modules:
//!
//! - `float`: `_ftol`, the compiler's float-to-integer helper. FSIN, FCOS
//!   and FSQRT are instructions, not library calls, so a program's fronts
//!   answer them, not this crate.
//! - `random`: `rand` and `srand` over a seed the caller holds (a front
//!   keeps one per thread, as LIBCMT did).
//! - `sort`: `qsort` step for step, over an index-based `Items` or a byte
//!   slice.
//! - `strings`: the C locale's `strncpy`, `_strcmpi`, `_strnicmp`,
//!   `_isctype` (the class table), `tolower` and the overlap-safe `memcpy`.
//! - `time`: `time`'s arithmetic, `_tzset`'s zone and `_isindst`'s test;
//!   the host's clock and zone are the front's to read.
//!
//! Written from the library's documented behavior and measured answers,
//! never from Microsoft's source text.
#![cfg_attr(not(test), no_std)]

pub mod float;
pub mod random;
pub mod sort;
pub mod strings;
pub mod time;
