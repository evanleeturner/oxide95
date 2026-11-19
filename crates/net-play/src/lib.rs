// SPDX-License-Identifier: MIT
//! `DirectPlay`'s two creators, as DPLAYX exports them by ordinal: `#1`
//! `DirectPlayCreate` and `#4` `DirectPlayLobbyCreateA`, answered with no
//! network, on any target.
//!
//! [`Front`] says no object could be made. Each creator judges what its
//! published description lets it judge, writes a null object to the word it
//! is handed for one, and answers a failure, so a program takes the path a
//! `DirectPlay` program takes when no provider answers. A made-up object whose
//! methods were stops would end the run at its first method; a failed create
//! ends nothing.
//!
//! The ordinals' names are read from the export tables of Wine's DPLAYX
//! builds, the 32-bit and the 64-bit agreeing; no Microsoft DLL was read.
//! The answers are by Microsoft's DirectX reference for the two creators.
//!
//! Each answer writes one `imp.call` line where it is computed: `c` the
//! export as `DPLAYX!NAME`, `a` its numbers but the object's word, `v` its
//! answer, `by` that this crate answered. No `o`: every answer is a failure,
//! and a failure hands back no object.
//!
//! Not built: the objects and their methods. A program handed one asks it
//! for a second interface and calls that one's methods; the objects, their
//! methods and the transport that reaches another player are the next step,
//! named on the crate's page.
//!
//! The crate names no game, nothing of any one target and no allocator, so
//! it builds for `wasm32-unknown-unknown`.
#![cfg_attr(not(test), no_std)]

pub mod sdk;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;

use oxide_trace::{__shown, Args};
use sdk::{CLASS_E_NOAGGREGATION, DPERR_INVALIDPARAMS, DPERR_OUTOFMEMORY, DPERR_UNAVAILABLE};

/// The names this crate answers, each line's `c`: ordinal 1, then 4.
pub const FRONTS: [&str; 2] = ["DPLAYX!DirectPlayCreate", "DPLAYX!DirectPlayLobbyCreateA"];

/// What a target does for the front.
pub trait Back {
    /// Writes one line around whatever the target must keep across it.
    fn quiet(&self, line: impl FnOnce()) {
        line();
    }
}

/// The two creators, over a target.
pub struct Front<B> {
    back: B,
}

impl<B: Back> Front<B> {
    pub const fn new(back: B) -> Self {
        Self { back }
    }

    /// `DirectPlayCreate`, ordinal 1: `CLASS_E_NOAGGREGATION` for an `outer`
    /// that is not null, as the description refuses any; else
    /// `DPERR_UNAVAILABLE`, its answer when no object could be made, as none
    /// is made here. `guid`, the service provider's GUID's address, is shown
    /// and not read: no provider is here to bind, and no object is made for
    /// `GUID_NULL` either. `out`, the caller's word for the object, gets 0 on
    /// either answer when it is handed. Callers: the game file.
    #[must_use]
    pub fn direct_play_create(&self, guid: u32, out: Option<&mut u32>, outer: u32) -> u32 {
        let answer = if outer == 0 {
            DPERR_UNAVAILABLE
        } else {
            CLASS_E_NOAGGREGATION
        };
        if let Some(out) = out {
            *out = 0;
        }
        self.back.quiet(|| {
            log::debug!(
                c = FRONTS[0],
                a:% = Args([__shown!(guid), __shown!(outer)]),
                v:% = __shown!(answer),
                by = "net-play"; "imp.call"
            );
        });
        answer
    }

    /// `DirectPlayLobbyCreateA`, ordinal 4: `CLASS_E_NOAGGREGATION` for an
    /// `outer` that is not null; `DPERR_INVALIDPARAMS` when `guid`, `data` or
    /// `size` is not 0, as the description says each reserved one must be;
    /// else `DPERR_OUTOFMEMORY`, as no lobby object is made here. The
    /// description names no failure for a lobby that is not there, so the one
    /// it lists for a call made rightly stands in. `out`, the caller's word for
    /// the object, gets 0 on any answer when it is handed. Callers: the game
    /// file.
    #[must_use]
    pub fn direct_play_lobby_create(
        &self,
        guid: u32,
        out: Option<&mut u32>,
        outer: u32,
        data: u32,
        size: u32,
    ) -> u32 {
        let answer = if outer != 0 {
            CLASS_E_NOAGGREGATION
        } else if guid != 0 || data != 0 || size != 0 {
            DPERR_INVALIDPARAMS
        } else {
            DPERR_OUTOFMEMORY
        };
        if let Some(out) = out {
            *out = 0;
        }
        self.back.quiet(|| {
            log::debug!(
                c = FRONTS[1],
                a:% = Args([__shown!(guid), __shown!(outer), __shown!(data), __shown!(size)]),
                v:% = __shown!(answer),
                by = "net-play"; "imp.call"
            );
        });
        answer
    }
}
