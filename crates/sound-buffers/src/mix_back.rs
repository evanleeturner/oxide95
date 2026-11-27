// SPDX-License-Identifier: MIT
//! The real [`Back`]: a buffer's frames through doors of `sound-mix`. The mixer
//! shows no clock of its own, so the clock is a function handed in, the same one
//! its host reads. A target that must keep something across a log line writes its
//! own [`Back`].
//!
//! What a host owes the pair, as `tests/through_the_mix.rs` reads it:
//!
//! - **The buffers' pump, on the program's thread.** A buffer moves only at a call or
//!   [`Buffers::pump`](crate::buffers::Buffers::pump), each handing its door the
//!   clock's frames plus [`LEAD_US`](crate::buffers::LEAD_US). A pump once a frame at
//!   30 a second is enough. Pumped less, the door goes quiet after its lead, even with
//!   the mix pumped by its own thread; the next pump passes over what the clock passed,
//!   so the sound comes back on time, never late.
//! - **One empty door, to keep a device open.** The mixer closes its output with its
//!   last door, and a buffer's new course (`Play` after its end, `SetFrequency` or
//!   `SetCurrentPosition` while it plays) is a new door opened after the old one
//!   closed. A host holding no door of its own sees its output closed and opened again
//!   there, a device dropping what it held; an empty door it holds keeps the output
//!   open and adds no sound.
use sound_mix::output::Output;
use sound_mix::{Front, Host};

use crate::buffers::Back;

/// The way into one mixer, and its clock.
pub struct MixBack<'a, H, O, C> {
    front: &'a Front<H, O>,
    clock: C,
}

impl<'a, H, O, C> MixBack<'a, H, O, C> {
    /// The way into `front`, its clock read by `clock`.
    #[must_use]
    pub const fn new(front: &'a Front<H, O>, clock: C) -> Self {
        Self { front, clock }
    }
}

impl<H: Host, O: Output, C: Fn() -> u64> Back for MixBack<'_, H, O, C> {
    fn now_us(&self) -> u64 {
        (self.clock)()
    }

    fn stream_open(&self, rate_hz: u32, channels: u32) -> u32 {
        self.front.stream_open(rate_hz, channels)
    }

    fn stream_push(&self, door: u32, samples: &[i16]) {
        self.front.stream_push(door, samples);
    }

    fn stream_close(&self, door: u32) {
        self.front.stream_close(door);
    }
}
