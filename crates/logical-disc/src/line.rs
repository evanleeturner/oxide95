// SPDX-License-Identifier: MIT
//! The crate's one `disc.call` line, written by the disc's folder calls, its
//! track reads and the drive list alike: `c` the call, `a` the number it was
//! given, `p` the name, `v` its answer, `n` the bytes moved, `e` its failure
//! or `ok`; numbers in hex. It needs no allocator, so the drive list writes
//! it with the feature `disc` off.
use core::fmt;

use kernel_files::{Error, Text};

/// One call's `disc.call` line.
pub(crate) fn line(
    call: &'static str,
    given: u32,
    name: &[u8],
    answer: Result<u32, Error>,
    moved: u32,
) {
    let (value, failed) = match answer {
        Ok(value) => (value, None),
        Err(error) => (0, Some(error)),
    };
    log::debug!(
        c = call, a:% = Hex(given), p:% = Text(name), v:% = Hex(value),
        n:% = Hex(moved), e:% = Outcome(failed); "disc.call"
    );
}

/// A number as the line shows it, in hex.
struct Hex(u32);

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:x}", self.0)
    }
}

/// A call's failure as the line shows it: its name, or `ok`.
struct Outcome(Option<Error>);

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            None => f.write_str("ok"),
            Some(error) => write!(f, "{error:?}"),
        }
    }
}
