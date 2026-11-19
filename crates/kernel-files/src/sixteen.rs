// SPDX-License-Identifier: MIT
//! KERNEL32's 16-bit file trio: `_lopen`, `_lread` and `_lclose`, each
//! "provided for compatibility with 16-bit versions of Windows". Each
//! call's Learn page sends the reader to `CreateFile`, `ReadFile` and
//! `CloseHandle`, so each method rides the path [`Files::open`],
//! [`Files::read`] and [`Files::close`] already take: one folder and one
//! handle space, so a handle from either open works with either read. An
//! `HFILE` is the same 32 bits as the folder's handle. Each call writes one
//! `imp.call` line in `Files`' fields: `c` the import, `a` its arguments,
//! `v` its answer, `p` the name, `n` the bytes moved and `e` the error left
//! (0 on success). A file's bytes never show.
//!
//! | Call | Answer |
//! | --- | --- |
//! | `_lopen(name, read_write)` | the handle of a file that exists, or `HFILE_ERROR` (-1) |
//! | `_lread(file, into)` | the bytes read, short at the end of the file, or `HFILE_ERROR` as a `UINT` |
//! | `_lclose(file)` | 0, or `HFILE_ERROR` |
//!
//! The rules, from each call's Microsoft Learn page (read 11-18, for
//! meaning only):
//!
//! - **`read_write` is an access mode and an optional share mode.** The
//!   access mode is `OF_READ` (0), `OF_WRITE` (1) or `OF_READWRITE` (2);
//!   the share mode is `OF_SHARE_COMPAT` (0), `OF_SHARE_EXCLUSIVE` (0x10),
//!   `OF_SHARE_DENY_WRITE` (0x20), `OF_SHARE_DENY_READ` (0x30) or
//!   `OF_SHARE_DENY_NONE` (0x40), the values `windows` 0.62.2 gives. Any
//!   other bit, or a mode outside those, answers `HFILE_ERROR` with the
//!   row's bad-argument error: Learn documents only these for `_lopen`;
//!   the rest are `OpenFile`'s. The share mode reaches the folder no more
//!   than `Files::open`'s sharing does, since a [`Mode`] carries none; the
//!   line's `a` shows it.
//! - **Only a file that exists opens:** the open asks the folder for
//!   [`Create::Existing`].
//! - **The values Learn leaves out are the SDK's or the stand-in's.**
//!   `HFILE_ERROR` is `((HFILE)-1)`, from mingw-w64's `windef.h`, since
//!   `windows` 0.62.2 does not carry it. `_lclose`'s 0 on success is the
//!   stand-in's reading.
//! - **The last error is the row's,** kept through [`Folder::fail`], as
//!   every failure `Files` answers.

use core::ffi::CStr;

use oxide_trace::Args;

use crate::{Create, Error, Files, Folder, Mode, Text};

/// The trio's failure answer, `((HFILE)-1)` in mingw-w64's `windef.h`.
pub const HFILE_ERROR: i32 = -1;

const LOPEN: &str = "KERNEL32!_lopen";
const LREAD: &str = "KERNEL32!_lread";
const LCLOSE: &str = "KERNEL32!_lclose";

/// `OF_READ`, `OF_WRITE` and `OF_READWRITE`, the access mode's values.
const READ: i32 = 0x0;
const WRITE: i32 = 0x1;
const READ_WRITE: i32 = 0x2;
/// The bits the access mode takes.
const ACCESS: i32 = 0x3;
/// The bits the share mode takes, `OF_SHARE_COMPAT` (0) to
/// `OF_SHARE_DENY_NONE` (0x40) its only values.
const SHARE: i32 = 0x70;
const SHARE_DENY_NONE: i32 = 0x40;

impl<F: Folder> Files<F> {
    /// `_lopen`: a file that exists, opened for `read_write`'s access; its
    /// handle, or [`HFILE_ERROR`].
    pub fn lopen(&self, name: &CStr, read_write: i32) -> i32 {
        let answer =
            mode(read_write).map_or(Err(Error::BadArgument), |mode| self.folder.open(name, mode));
        let (handle, error) = self.settle(answer, word(HFILE_ERROR));
        let value = hfile(handle);
        let arguments = [oxide_trace::__shown!(read_write)];
        self.folder.quiet(|| {
            log::debug!(
                c = LOPEN, a:% = Args(arguments), v:% = oxide_trace::__shown!(value),
                p:% = Text(name.to_bytes()), e:% = oxide_trace::__shown!(error),
                by = "kernel-files"; "imp.call"
            );
        });
        value
    }

    /// `_lread`: bytes from the position on, into `into`; the count read,
    /// short at the end of the file, or [`HFILE_ERROR`] as a `UINT`.
    pub fn lread(&self, file: i32, into: &mut [u8]) -> u32 {
        let asked = into.len();
        let answer = self.folder.read(word(file), into);
        let moved = *answer.as_ref().unwrap_or(&0);
        let (value, error) = self.settle(answer, word(HFILE_ERROR));
        let arguments = [oxide_trace::__shown!(file), oxide_trace::__shown!(asked)];
        self.folder.quiet(|| {
            log::debug!(
                c = LREAD, a:% = Args(arguments), v:% = oxide_trace::__shown!(value),
                n:% = oxide_trace::__shown!(moved), e:% = oxide_trace::__shown!(error),
                by = "kernel-files"; "imp.call"
            );
        });
        value
    }

    /// `_lclose`: 0, or [`HFILE_ERROR`].
    pub fn lclose(&self, file: i32) -> i32 {
        let (value, error) = match self.folder.close(word(file)) {
            Ok(()) => (0, 0),
            Err(failed) => (HFILE_ERROR, self.failure(failed)),
        };
        self.handled(LCLOSE, [oxide_trace::__shown!(file)], &value, error);
        value
    }
}

/// The open `read_write` asks for, or `None` for a bit or a mode outside
/// `_lopen`'s two.
const fn mode(read_write: i32) -> Option<Mode> {
    if read_write & !(ACCESS | SHARE) != 0 || read_write & SHARE > SHARE_DENY_NONE {
        return None;
    }
    let (read, write) = match read_write & ACCESS {
        READ => (true, false),
        WRITE => (false, true),
        READ_WRITE => (true, true),
        _ => return None,
    };
    Some(Mode {
        read,
        write,
        create: Create::Existing,
    })
}

/// An `HFILE`'s 32 bits as the folder's handle.
const fn word(file: i32) -> u32 {
    u32::from_ne_bytes(file.to_ne_bytes())
}

/// The folder's handle as an `HFILE`.
const fn hfile(handle: u32) -> i32 {
    i32::from_ne_bytes(handle.to_ne_bytes())
}
