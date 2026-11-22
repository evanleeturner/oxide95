// SPDX-License-Identifier: MIT
//! `GetFileAttributesA` over the memory folder. Each fence is a relationship
//! the call's Microsoft Learn page states: a name there answers its
//! attributes, `FILE_ATTRIBUTE_NORMAL` when it has no other; a failure
//! answers `INVALID_FILE_ATTRIBUTES` and leaves its reason for
//! `GetLastError`. Each want is a value the front's own DEBUG lines showed,
//! never a target's: no Windows run stands behind these. The memory folder
//! holds nothing read only, so the read-only answer is reached by no test
//! here; the disc's tests hold its folder's answer.

use super::walk::ROW;
use crate::memory::MemoryFolder;
use crate::test_log::debug_lines;
use crate::{Files, Folder};

/// The lines the four asks wrote, as the run showed them.
const ATTRIBUTE_LINES: [&str; 4] = [
    "imp.call c=GetFileAttributesA v=80 p=k1.txt e=0 by=kernel-files",
    "imp.call c=GetFileAttributesA v=80 p=K1.TXT e=0 by=kernel-files",
    "imp.call c=GetFileAttributesA v=ffffffff p=none.txt e=2 by=kernel-files",
    "imp.call c=GetFileAttributesA v=ffffffff p=none\\k1.txt e=3 by=kernel-files",
];

/// A given file, asked in capitals, answers the plain attributes and
/// leaves the last error as it was; a name not there answers invalid and
/// leaves `ERROR_FILE_NOT_FOUND`, one in a folder never given
/// `ERROR_PATH_NOT_FOUND`. One line a call.
#[test]
fn a_name_answers_its_attributes_or_invalid_and_the_reason() {
    let files = Files::new(&ROW, MemoryFolder::default().give("k1.txt", b"x"));
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        for name in [c"k1.txt", c"K1.TXT", c"none.txt", c"none\\k1.txt"] {
            files.folder().fail(0);
            let value = files.attributes(name);
            answers.push((value, files.folder().last_error()));
        }
    });
    for line in &lines {
        println!("{line}");
    }
    let plain = (ROW.plain, 0);
    let invalid = |reason| (ROW.invalid, reason);
    assert_eq!(answers, [plain, plain, invalid(2), invalid(3)]);
    assert_eq!(lines, ATTRIBUTE_LINES);
}
