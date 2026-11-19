// SPDX-License-Identifier: MIT
//! The drive list over C: fixed and D: a CD, the current drive C:. Each
//! fence is a relationship the two calls' Microsoft Learn pages state; each
//! want is a value the front's own DEBUG lines showed (`scene`, read by
//! `drive_lines`), never a target's: no Windows run stands behind these.
//! The line shows numbers in hex.
use super::test_log::debug_lines;
use crate::{DriveType, Drives};

const LIST: [(u8, DriveType); 2] = [(b'C', DriveType::Fixed), (b'D', DriveType::CdRom)];

/// What a buffer holds before a call: a byte no answer writes.
const UNTOUCHED: u8 = 0xaa;

/// The lines `scene` wrote, as the run showed them.
const DRIVE_LINES: [&str; 8] = [
    "disc.call c=KERNEL32!GetLogicalDriveStringsA a=10 p= v=8 n=9 e=ok",
    "disc.call c=KERNEL32!GetLogicalDriveStringsA a=4 p= v=9 n=0 e=ok",
    "disc.call c=KERNEL32!GetDriveTypeA a=0 p=d:\\ v=5 n=0 e=ok",
    "disc.call c=KERNEL32!GetDriveTypeA a=0 p=C:\\ v=3 n=0 e=ok",
    "disc.call c=KERNEL32!GetDriveTypeA a=0 p=D: v=1 n=0 e=ok",
    "disc.call c=KERNEL32!GetDriveTypeA a=0 p=E:\\ v=1 n=0 e=ok",
    "disc.call c=KERNEL32!GetDriveTypeA a=0 p=x v=1 n=0 e=ok",
    "disc.call c=KERNEL32!GetDriveTypeA a=0 p= v=3 n=0 e=ok",
];

fn given() -> Drives<'static> {
    Drives::new(&LIST, b'C')
}

/// One straight run: the strings into room enough, then into 4 bytes;
/// each root the fences ask, then NULL.
fn scene() {
    let drives = given();
    drives.logical_drive_strings(&mut [UNTOUCHED; 16]);
    drives.logical_drive_strings(&mut [UNTOUCHED; 4]);
    for root in [c"d:\\", c"C:\\", c"D:", c"E:\\", c"x"] {
        drives.drive_type(Some(root));
    }
    drives.drive_type(None);
}

#[test]
fn drive_lines() {
    let lines = debug_lines(scene);
    for line in &lines {
        println!("{line}");
    }
    assert_eq!(lines, DRIVE_LINES);
}

/// The strings read back as `C:\`, null, `D:\`, null, null; the answer is
/// their length, the final null not counted; past them nothing is written.
#[test]
fn the_strings_list_each_drive_then_a_final_null() {
    let mut out = [UNTOUCHED; 16];
    assert_eq!(given().logical_drive_strings(&mut out), 8);
    assert_eq!(out[..9], *b"C:\\\0D:\\\0\0");
    assert_eq!(out[9..], [UNTOUCHED; 7]);
}

/// Too small a buffer is left as it was, and the answer is the size it
/// needs, greater than its length: 4 bytes, and 8, one short of the final
/// null. 9 bytes fit.
#[test]
fn too_small_a_buffer_writes_nothing_and_answers_the_size_needed() {
    let mut four = [UNTOUCHED; 4];
    assert_eq!(given().logical_drive_strings(&mut four), 9);
    assert_eq!(four, [UNTOUCHED; 4]);
    let mut eight = [UNTOUCHED; 8];
    assert_eq!(given().logical_drive_strings(&mut eight), 9);
    assert_eq!(eight, [UNTOUCHED; 8]);
    let mut nine = [UNTOUCHED; 9];
    assert_eq!(given().logical_drive_strings(&mut nine), 8);
    assert_eq!(nine, *b"C:\\\0D:\\\0\0");
}

/// A root with its backslash answers its drive's type, in either case;
/// `D:`, a letter not listed and any other name answer `DRIVE_NO_ROOT_DIR`;
/// NULL answers the current drive's type, and `DRIVE_NO_ROOT_DIR` when the
/// list lacks the current letter.
#[test]
fn a_root_answers_its_drives_type_and_anything_else_no_root() {
    let drives = given();
    assert_eq!(drives.drive_type(Some(c"d:\\")), 5);
    assert_eq!(drives.drive_type(Some(c"C:\\")), 3);
    assert_eq!(drives.drive_type(Some(c"D:")), 1);
    assert_eq!(drives.drive_type(Some(c"E:\\")), 1);
    assert_eq!(drives.drive_type(Some(c"x")), 1);
    assert_eq!(drives.drive_type(None), 3);
    assert_eq!(Drives::new(&LIST, b'E').drive_type(None), 1);
}
