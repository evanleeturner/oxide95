// SPDX-License-Identifier: MIT
//! The rows, run natively: each printed, every one compared. The rows live
//! in their own file, as a page's probe runs the same ones.
use crate as kernel_memory;
use crate::test_log::debug_lines;

mod rows;

#[test]
fn every_row_holds() {
    let lines = rows::all();
    for line in &lines {
        println!("{}", line.text());
    }
    for line in rows::standing() {
        println!("{}", line.text());
    }
    let red: Vec<_> = lines
        .iter()
        .filter(|line| !line.holds())
        .map(|line| line.name)
        .collect();
    assert!(red.is_empty(), "red rows: {red:?}");
}

#[test]
#[ignore = "the crate keeps a game's rule where today's documents differ: told, not fixed"]
fn the_documents_rules_where_the_crate_differs() {
    let red: Vec<_> = rows::standing()
        .into_iter()
        .filter(|line| !line.holds())
        .map(|line| line.name)
        .collect();
    assert!(red.is_empty(), "standing: {red:?}");
}

/// The memory objects' lines, as the front wrote them for `scene`: one
/// `imp.call` a call, `e` on each line whose call wrote a last error.
const OBJECT_LINES: [&str; 13] = [
    "imp.call c=KERNEL32!LocalAlloc a=40,8 h=50 v=1000 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalAlloc a=2,10 h=50 v=4000 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalLock a=4000 h=50 v=2000 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalLock a=4000 h=50 v=2000 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalUnlock a=4000 h=50 v=1 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalUnlock a=4000 h=50 v=0 e=0 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalUnlock a=4000 h=50 v=0 e=9e by=kernel-memory",
    "imp.call c=KERNEL32!GlobalHandle a=2000 h=50 v=4000 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalLock a=7000 h=50 v=0 e=6 by=kernel-memory",
    "imp.call c=KERNEL32!LocalFree a=1000 h=50 v=0 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalFree a=4000 h=50 v=0 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalFree a=4000 h=50 v=4000 e=6 by=kernel-memory",
    "imp.call c=KERNEL32!GlobalAlloc a=0,8 h=50 v=0 e=8 by=kernel-memory",
];

#[test]
fn memory_objects_lines() {
    let lines = debug_lines(rows::objects::scene);
    for line in &lines {
        println!("{line}");
    }
    assert_eq!(lines, OBJECT_LINES);
}
