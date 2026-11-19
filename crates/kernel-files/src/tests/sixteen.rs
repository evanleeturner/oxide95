// SPDX-License-Identifier: MIT
//! The 16-bit trio over the memory folder. Each fence is a relationship
//! the trio's Microsoft Learn pages state; each want is a value the
//! fronts' own DEBUG lines showed (`scene`, read by `trio_lines`), never a
//! target's: no Windows run stands behind these, as one stands behind
//! `want.rs`. The line shows numbers in hex: `e=57` is 87.

use std::ffi::CStr;

use super::walk::ROW;
use crate::memory::MemoryFolder;
use crate::test_log::debug_lines;
use crate::{Files, Folder, HFILE_ERROR};

const OF_READ: i32 = 0x0;
const OF_WRITE: i32 = 0x1;
const OF_SHARE_DENY_WRITE: i32 = 0x20;
/// Both access bits, a mode `_lopen` does not list.
const BOTH_ACCESS: i32 = 0x3;
/// Past `OF_SHARE_DENY_NONE` (0x40), a share mode `_lopen` does not list.
const PAST_SHARE: i32 = 0x50;
/// A bit outside both modes.
const OUTSIDE: i32 = 0x100;
/// `HFILE_ERROR` as `_lread`'s `UINT`.
const READ_ERROR: u32 = 0xffff_ffff;
/// The one given file's bytes: 10, so 8-byte reads answer 8, then 2.
const TEXT: &[u8] = b"0123456789";
const NAME: &CStr = c"k1.txt";

/// The lines `scene` wrote, as the run showed them.
const TRIO_LINES: [&str; 13] = [
    "imp.call c=KERNEL32!_lopen a=20 v=4 p=k1.txt e=0 by=kernel-files",
    "imp.call c=KERNEL32!_lread a=4,8 v=8 n=8 e=0 by=kernel-files",
    "imp.call c=KERNEL32!_lread a=4,8 v=2 n=2 e=0 by=kernel-files",
    "imp.call c=KERNEL32!_lclose a=4 v=0 e=0 by=kernel-files",
    "imp.call c=KERNEL32!_lread a=4,8 v=ffffffff n=0 e=6 by=kernel-files",
    "imp.call c=KERNEL32!_lclose a=4 v=ffffffff e=6 by=kernel-files",
    "imp.call c=KERNEL32!_lopen a=0 v=ffffffff p=no-such.txt e=2 by=kernel-files",
    "imp.call c=KERNEL32!_lopen a=100 v=ffffffff p=k1.txt e=57 by=kernel-files",
    "imp.call c=KERNEL32!_lopen a=3 v=ffffffff p=k1.txt e=57 by=kernel-files",
    "imp.call c=KERNEL32!_lopen a=50 v=ffffffff p=k1.txt e=57 by=kernel-files",
    "imp.call c=KERNEL32!_lopen a=1 v=8 p=k1.txt e=0 by=kernel-files",
    "imp.call c=KERNEL32!_lread a=8,8 v=ffffffff n=0 e=5 by=kernel-files",
    "imp.call c=KERNEL32!_lclose a=8 v=0 e=0 by=kernel-files",
];

type Trio = Files<MemoryFolder>;

fn given() -> Trio {
    Files::new(&ROW, MemoryFolder::default().give("k1.txt", TEXT))
}

/// The answer and the error it left, the error cleared first.
fn both<T>(files: &Trio, call: impl FnOnce(&Trio) -> T) -> (T, u32) {
    files.folder().fail(0);
    let value = call(files);
    (value, files.folder().last_error())
}

/// An `HFILE`'s 32 bits as `Files`' handle, and back.
fn word(file: i32) -> u32 {
    u32::from_ne_bytes(file.to_ne_bytes())
}

fn hfile(handle: u32) -> i32 {
    i32::from_ne_bytes(handle.to_ne_bytes())
}

/// One straight run of the trio: an open, its reads to the end, its close,
/// a read and a close after the close, a missing file, the modes `_lopen`
/// does not list, and a read of a file opened to write.
fn scene() {
    let files = given();
    let file = files.lopen(NAME, OF_READ | OF_SHARE_DENY_WRITE);
    let mut into = [0u8; 8];
    files.lread(file, &mut into);
    files.lread(file, &mut into);
    files.lclose(file);
    files.lread(file, &mut into);
    files.lclose(file);
    files.lopen(c"no-such.txt", OF_READ);
    files.lopen(NAME, OUTSIDE);
    files.lopen(NAME, BOTH_ACCESS);
    files.lopen(NAME, PAST_SHARE);
    let written = files.lopen(NAME, OF_WRITE);
    files.lread(written, &mut into);
    files.lclose(written);
}

#[test]
fn trio_lines() {
    let lines = debug_lines(scene);
    for line in &lines {
        println!("{line}");
    }
    assert_eq!(lines, TRIO_LINES);
}

/// A file that exists opens; its reads answer its length in pieces, short
/// at the end; its close answers 0.
#[test]
fn an_existing_file_opens_reads_short_at_its_end_and_closes() {
    let files = given();
    let (file, opened) = both(&files, |front| {
        front.lopen(NAME, OF_READ | OF_SHARE_DENY_WRITE)
    });
    let mut into = [0u8; 8];
    let mut bytes = Vec::new();
    let mut counts = Vec::new();
    for _ in 0..2 {
        let count = files.lread(file, &mut into);
        counts.push(count);
        bytes.extend_from_slice(&into[..count as usize]);
    }
    let (closed, error) = both(&files, |front| front.lclose(file));
    let got = (file == HFILE_ERROR, opened, counts, bytes, closed, error);
    assert_eq!(got, (false, 0, vec![8, 2], TEXT.to_vec(), 0, 0));
}

/// A missing file answers `HFILE_ERROR`, the folder's error coming through.
#[test]
fn a_missing_file_answers_hfile_error() {
    let files = given();
    let got = both(&files, |front| front.lopen(c"no-such.txt", OF_READ));
    assert_eq!(got, (HFILE_ERROR, ROW.errors.not_found));
}

/// One handle space: `_lopen`'s handle reads and closes through `Files`,
/// and `Files::open`'s through `_lread` and `_lclose`.
#[test]
fn the_trio_and_the_modern_calls_share_one_handle_space() {
    let files = given();
    let mut into = [0u8; 8];
    let old = files.lopen(NAME, OF_READ);
    let mut count = 0u32;
    let modern_read = (files.read(word(old), &mut into, Some(&mut count)), count);
    let modern_close = files.close(word(old));
    let new = files.open(NAME, ROW.read, 0, ROW.creates[2], ROW.plain);
    let old_read = files.lread(hfile(new), &mut into);
    let old_close = files.lclose(hfile(new));
    let got = (modern_read, modern_close, old_read, old_close);
    assert_eq!(got, ((1, 8), 1, 8, 0));
}

/// After `_lclose`, the handle reads and closes `HFILE_ERROR`, with the
/// row's bad-handle error.
#[test]
fn a_closed_handle_answers_hfile_error() {
    let files = given();
    let file = files.lopen(NAME, OF_READ);
    files.lclose(file);
    let mut into = [0u8; 8];
    let read = both(&files, |front| front.lread(file, &mut into));
    let closed = both(&files, |front| front.lclose(file));
    let bad = ROW.errors.bad_handle;
    assert_eq!((read, closed), ((READ_ERROR, bad), (HFILE_ERROR, bad)));
}

/// The refusals: each mode `_lopen` does not list, with the row's
/// bad-argument error, and a read of a file opened to write, with `Files`'
/// own denial.
#[test]
fn a_mode_outside_lopens_two_and_a_write_opens_read_are_refused() {
    let files = given();
    let modes = [OUTSIDE, BOTH_ACCESS, PAST_SHARE, -1]
        .map(|mode| both(&files, |front| front.lopen(NAME, mode)));
    let written = files.lopen(NAME, OF_WRITE);
    let mut into = [0u8; 8];
    let read = both(&files, |front| front.lread(written, &mut into));
    let refused = (HFILE_ERROR, ROW.errors.bad_argument);
    assert_eq!(
        (modes, read),
        ([refused; 4], (READ_ERROR, ROW.errors.denied))
    );
}
