// SPDX-License-Identifier: MIT
//! A function the sink's writer reaches does not log mid-write: a write that
//! fails reaches a stand-in for a front over the host's last error (std reads
//! it when a file write fails), and the stand-in logs only while
//! [`oxide_logline::writing`] answers false. Unmarked, its line waits on the
//! lock its own thread holds and the test never ends: run it under a timeout
//! (LT1 WALL-6, hazard 1; ruling 1869 d).

use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use log::LevelFilter;
use oxide_logline::{Roots, install, writing};

/// The stand-in's calls, and the ones it logged.
static CALLS: AtomicU32 = AtomicU32::new(0);
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// The error the stand-in answers: Win32's `ERROR_ACCESS_DENIED`.
const DENIED: i32 = 5;

/// A stand-in for a `GetLastError` front: the host's last error, logged
/// unless the sink is mid-write.
fn last_error() -> i32 {
    CALLS.fetch_add(1, Ordering::SeqCst);
    if !writing() {
        LOGGED.fetch_add(1, Ordering::SeqCst);
        log::info!("logline.check.info");
    }
    DENIED
}

/// A writer that keeps every line but one holding `v=refused`, whose write
/// fails with the stand-in's error.
struct Refusing(Arc<Mutex<Vec<u8>>>);

impl Write for Refusing {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.windows(9).any(|run| run == b"v=refused") {
            return Err(io::Error::from_raw_os_error(last_error()));
        }
        self.0
            .lock()
            .expect("the kept lines' lock")
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failing_write_reaches_a_stand_in_that_drops_its_line_instead_of_waiting() {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let here = Path::new(".");
    let roots = Roots {
        job: here,
        base: here,
        cwd: here,
    };
    install(
        "mid-write",
        &roots,
        Refusing(Arc::clone(&kept)),
        LevelFilter::Info,
    )
    .expect("the test's one logger");
    log::info!(v = "before"; "logline.check.text");
    log::info!(v = "refused"; "logline.check.text");
    assert!(!writing(), "the mark ends with the write");
    assert_eq!(last_error(), DENIED);
    log::info!(v = "after"; "logline.check.text");

    let kept = kept.lock().expect("the kept lines' lock").clone();
    let kept = String::from_utf8(kept).expect("the lines are text");
    let events: Vec<&str> = kept
        .lines()
        .skip(2)
        .filter_map(|line| line.splitn(3, ' ').nth(2))
        .collect();
    assert_eq!(
        events,
        [
            "logline.check.text v=before",
            "logline.check.info",
            "logline.check.text v=after"
        ]
    );
    let calls = (CALLS.load(Ordering::SeqCst), LOGGED.load(Ordering::SeqCst));
    assert_eq!(calls, (2, 1), "two calls, the one outside the write logged");
}
