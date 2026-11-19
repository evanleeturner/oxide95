// SPDX-License-Identifier: MIT
//! KERNEL32's drive list: `GetLogicalDriveStringsA` and `GetDriveTypeA`,
//! answered from drives handed in, each a letter and a [`DriveType`], and
//! the current drive's letter. The crate holds no letter of its own: the
//! disc's comes from whoever builds the list, a game's row or the host's
//! setup. It needs no allocator, so no feature `disc`. Each call writes one
//! `disc.call` line: `c` the import, `a` the buffer's length (0 for
//! `GetDriveTypeA`, which takes a name), `p` the root asked (empty for NULL
//! and for the strings), `v` the answer, `n` the bytes written, `e` `ok`,
//! since neither call fails here.
//!
//! | Call | Answer |
//! | --- | --- |
//! | `GetLogicalDriveStringsA(out)` | each drive as `X:\` and a null, then a final null; the length written, the final null not counted; too small a buffer writes nothing and answers the size it needs |
//! | `GetDriveTypeA(root)` | `X:\` in either case, the listed drive's type; NULL, the current drive's; anything else `DRIVE_NO_ROOT_DIR` (1) |
//!
//! The rules, from Microsoft Learn's `GetLogicalDriveStringsW` page (Learn
//! has no `A` page: a 404 on 11-18) and `GetDriveTypeA`'s, read 11-18 for
//! meaning only:
//!
//! - **The buffer's length counts the final null:** "This value includes
//!   space for the terminating null character." Two drives need 9 bytes
//!   and answer 8, "not including the terminating null character".
//! - **Too small a buffer** answers "the size of the buffer required to
//!   hold the drive strings", the final null counted, so the answer is
//!   "greater than nBufferLength". Learn does not say whether anything is
//!   written; the stand-in writes nothing.
//! - **A root needs its backslash:** "A trailing backslash is required."
//!   `X:` alone, a letter not in the list and any other name answer
//!   `DRIVE_NO_ROOT_DIR`: "there is no volume mounted at the specified
//!   path". NULL "uses the root of the current directory": the current
//!   drive's type, or `DRIVE_NO_ROOT_DIR` when the list lacks its letter.
//! - **No last error is written:** neither answer is a failure ("If the
//!   function fails, the return value is zero"), and the stand-in has none.
//! - **A letter is written uppercase,** whatever case the list holds, and a
//!   root matches its letter in either case: the stand-in's reading.
use core::ffi::CStr;

use crate::line::line;

const STRINGS: &str = "KERNEL32!GetLogicalDriveStringsA";
const DRIVE_TYPE: &str = "KERNEL32!GetDriveTypeA";

/// One drive's string, `X:\` and its null.
const EACH: usize = 4;

/// A drive's type, as `GetDriveTypeA` answers it: Microsoft's `DRIVE_*`
/// values, as `windows` 0.62.2 gives them (`System/WindowsProgramming`).
/// Not named `Kind`: `kernel_files::Kind` is a file's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum DriveType {
    /// `DRIVE_UNKNOWN`
    Unknown = 0,
    /// `DRIVE_NO_ROOT_DIR`
    NoRootDir = 1,
    /// `DRIVE_REMOVABLE`
    Removable = 2,
    /// `DRIVE_FIXED`
    Fixed = 3,
    /// `DRIVE_REMOTE`
    Remote = 4,
    /// `DRIVE_CDROM`
    CdRom = 5,
    /// `DRIVE_RAMDISK`
    RamDisk = 6,
}

/// The drives the calls answer: each a letter and its type, in the order
/// `GetLogicalDriveStringsA` lists them, and the current drive's letter.
#[derive(Clone, Copy, Debug)]
pub struct Drives<'a> {
    list: &'a [(u8, DriveType)],
    current: u8,
}

impl<'a> Drives<'a> {
    /// The drives in `list`; `current` is the current drive's letter.
    #[must_use]
    pub const fn new(list: &'a [(u8, DriveType)], current: u8) -> Self {
        Self { list, current }
    }

    /// `GetLogicalDriveStringsA`, `out` the buffer and its length
    /// `nBufferLength`: each drive as `X:\` and a null, then a final null;
    /// the length written, the final null not counted. Too small an `out`
    /// is left as it was, and the answer is the size it needs.
    pub fn logical_drive_strings(&self, out: &mut [u8]) -> u32 {
        let needed = self.list.len().saturating_mul(EACH).saturating_add(1);
        let fits = out.len() >= needed;
        if fits {
            for (room, &(letter, _)) in out.chunks_exact_mut(EACH).zip(self.list) {
                room.copy_from_slice(&[letter.to_ascii_uppercase(), b':', b'\\', 0]);
            }
            out[needed - 1] = 0;
        }
        let (answer, written) = if fits {
            (needed - 1, needed)
        } else {
            (needed, 0)
        };
        let answer = number(answer);
        line(STRINGS, number(out.len()), b"", Ok(answer), number(written));
        answer
    }

    /// `GetDriveTypeA`: the type of `root`'s drive, as a `UINT`; NULL asks
    /// for the current drive's.
    pub fn drive_type(&self, root: Option<&CStr>) -> u32 {
        let asked = root.map(CStr::to_bytes);
        let letter = match asked {
            None => Some(self.current),
            Some(&[letter, b':', b'\\']) => Some(letter),
            Some(_) => None,
        };
        let found = letter
            .and_then(|letter| {
                self.list
                    .iter()
                    .find(|(listed, _)| listed.eq_ignore_ascii_case(&letter))
            })
            .map_or(DriveType::NoRootDir, |&(_, drive_type)| drive_type);
        let answer = found as u32;
        line(DRIVE_TYPE, 0, asked.unwrap_or_default(), Ok(answer), 0);
        answer
    }
}

/// A count as the line and the `DWORD` answer take it.
fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
