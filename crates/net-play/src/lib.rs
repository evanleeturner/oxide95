// SPDX-License-Identifier: MIT
//! `DirectPlay`'s two creators, as DPLAYX exports them by ordinal: `#1`
//! `DirectPlayCreate` and `#4` `DirectPlayLobbyCreateA`, and the objects the
//! first hands out, on any target.
//!
//! [`Front`] is the portable part, in a program's 32-bit numbers; [`com::Com`]
//! is the shape a program calls, the tables in `dplay.h`'s order; [`sdk`] is
//! `dplay.h`'s numbers, GUIDs and the session's description; [`wire`] is the
//! crate's own frames between copies.
//!
//! A creator makes an object only over a [`Back`] that carries frames to other
//! copies of a program ([`Back::transport`]). Over one that does not, each
//! creator judges what its published description lets it judge, writes a null
//! object to the word it is handed for one, and answers a failure, so a program
//! takes the path a `DirectPlay` program takes when no provider answers. Over one
//! that does, `DirectPlayCreate` binds the 4 service providers `DirectPlay`
//! shipped with ([`sdk::PROVIDERS`]), all over that one transport.
//!
//! The object is `IDirectPlay`, its `QueryInterface` answering `IDirectPlay2A`
//! and `IDirectPlay3A` with one session table; both interfaces share the
//! object's one count. The session table serves `Open` (create and join),
//! `Close` and `GetCaps`, the session module's page saying how; a copy hears
//! the others at each call ([`Front::poll`]). Each creator and method writes
//! one `imp.call` line where it is computed: `c` the export as `DPLAYX!NAME` or
//! the method as `INTERFACE::NAME`, `a` its numbers, `v` its answer, `by` that
//! this crate answered. Every other slot answers `DPERR_UNSUPPORTED` with one
//! `net.play.absent` line.
//!
//! The ordinals' names are read from the export tables of Wine's DPLAYX
//! builds, the 32-bit and the 64-bit agreeing; no Microsoft DLL was read.
//! The answers are by Microsoft's DirectX reference for the creators and for
//! `IUnknown`'s three methods.
//!
//! Chosen here, as the description says nothing: a create with no word for its
//! object makes none and answers `DPERR_UNAVAILABLE`; a `QueryInterface` with
//! no IID or no word answers `DPERR_INVALIDPARAMS`; a call on an object already
//! released answers `DPERR_INVALIDOBJECT`, and `AddRef` and `Release` 0, never
//! a crash.
//!
//! Not served yet: `GUID_NULL`, which the description says makes an object
//! with no provider for `InitializeConnection` to bind later, answers
//! `DPERR_UNAVAILABLE`, as every GUID but the 4 does; the wide interfaces,
//! `IDirectPlay2` and `IDirectPlay3`, answer `DPERR_NOINTERFACE`; the session
//! object's players, groups, lists and messages are the next rows, named on
//! the crate's page. One thread's calls, and no thread made: a named wall, as
//! `draw-surfaces`.
//!
//! The crate names no game and nothing of any one target, so it builds for
//! `wasm32-unknown-unknown`.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod com;
pub mod sdk;
mod session;
#[cfg(test)]
mod test_log;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_session;
pub mod wire;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::fmt;

use oxide_trace::{__shown, Args};
use sdk::{
    CLASS_E_NOAGGREGATION, DP_OK, DPERR_INVALIDOBJECT, DPERR_INVALIDPARAMS, DPERR_NOINTERFACE,
    DPERR_OUTOFMEMORY, DPERR_UNAVAILABLE, DPERR_UNSUPPORTED, IID_IDIRECTPLAY, IID_IDIRECTPLAY2A,
    IID_IDIRECTPLAY3A, PROVIDERS,
};
pub use session::{Asked, FIRST_ID, HUNDRED_BAUD, ID_BLOCK, MAX_PLAYERS, WAIT_MS};

/// The names this crate answers, each line's `c`: ordinal 1, then 4.
pub const FRONTS: [&str; 2] = ["DPLAYX!DirectPlayCreate", "DPLAYX!DirectPlayLobbyCreateA"];

/// A copy of a program a back carries frames to, by the back's own number.
pub type Link = u32;

/// What a target does for the front.
///
/// Past [`Back::transport`], each method is the transport's, and each default
/// is a target with none: nothing reached, nothing sent, nothing waiting. A
/// back that reaches a copy ([`Back::reach`] answers a link) runs a clock across
/// [`Back::wait`], or a join waits for good.
pub trait Back {
    /// Whether this target carries frames to other copies of a program. A
    /// creator makes an object only over one that does.
    fn transport(&self) -> bool {
        false
    }

    /// Opens this copy to others, as a session's host; false when it cannot.
    fn host(&self) -> bool {
        false
    }

    /// Takes no more copies: the host's session is closed.
    fn unhost(&self) {}

    /// Reaches the copy that hosts: its link, `None` when none answers.
    fn reach(&self) -> Option<Link> {
        None
    }

    /// Lets the copy at `link` go: nothing more is sent to it or taken from it.
    fn part(&self, link: Link) {
        let _ = link;
    }

    /// Sends one frame's bytes to the copy at `link`, whole and in order;
    /// false when it could not.
    fn send(&self, link: Link, frame: &[u8]) -> bool {
        let _ = (link, frame);
        false
    }

    /// The next frame waiting, whole, and the link it came from.
    fn take(&self) -> Option<(Link, Vec<u8>)> {
        None
    }

    /// 16 bytes for a new session's GUID, none another session has.
    fn guid(&self) -> [u8; 16] {
        [0; 16]
    }

    /// Milliseconds, from any start.
    fn now(&self) -> u32 {
        0
    }

    /// Lets time pass while a call waits on another copy.
    fn wait(&self) {}

    /// Writes one line around whatever the target must keep across it.
    fn quiet(&self, line: impl FnOnce()) {
        line();
    }
}

/// An interface an object hands out, each its own table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// `IDirectPlay`, the creator's.
    Play,
    /// `IDirectPlay3A`, the session's, answered for `IDirectPlay2A` too.
    Session,
}

impl Kind {
    /// The interface's SDK name, each line's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Play => "IDirectPlay",
            Self::Session => "IDirectPlay3A",
        }
    }
}

/// A method's name as a line shows it: `INTERFACE::NAME`.
#[derive(Clone, Copy)]
struct Called(Kind, &'static str);

impl fmt::Display for Called {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}::{}", self.0.name(), self.1)
    }
}

/// A GUID as its braced text, `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`; empty
/// for none.
struct Braced(Option<[u8; 16]>);

impl fmt::Display for Braced {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(b) = self.0 else {
            return Ok(());
        };
        write!(
            f,
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-",
            u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            u16::from_le_bytes([b[4], b[5]]),
            u16::from_le_bytes([b[6], b[7]]),
            b[8],
            b[9],
        )?;
        for byte in &b[10..] {
            write!(f, "{byte:02X}")?;
        }
        f.write_str("}")
    }
}

/// A GUID's 4 words, as a line shows a record it is handed.
fn words(guid: &[u8; 16]) -> [u32; 4] {
    let mut words = [0; 4];
    for (word, bytes) in words.iter_mut().zip(guid.chunks_exact(4)) {
        *word = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    words
}

/// The objects made, by number, each with its count; the sessions open, by
/// object; a join waiting on its host.
struct State {
    next: u32,
    counts: BTreeMap<u32, u32>,
    sessions: BTreeMap<u32, session::Session>,
    joining: Option<session::Joining>,
}

/// The two creators and the objects the first makes, over a target.
pub struct Front<B> {
    back: B,
    state: RefCell<State>,
}

impl<B: Back> Front<B> {
    pub const fn new(back: B) -> Self {
        Self {
            back,
            state: RefCell::new(State {
                next: 1,
                counts: BTreeMap::new(),
                sessions: BTreeMap::new(),
                joining: None,
            }),
        }
    }

    /// `DirectPlayCreate`, ordinal 1: `CLASS_E_NOAGGREGATION` for an `outer`
    /// that is not null, as the description refuses any. Over a target with no
    /// transport, `DPERR_UNAVAILABLE`, its answer when no object could be made,
    /// `guid` shown and `provider` not read, as built before the objects. Over
    /// one: `DPERR_INVALIDPARAMS` for a null `guid`, as "the GUID provided is
    /// invalid"; `DPERR_UNAVAILABLE` with no `out`, as no object can be handed,
    /// and for a `provider` not among [`PROVIDERS`]; else `DP_OK` and a new
    /// object, its count 1. `guid` is the GUID's address and `provider` its
    /// bytes, read by the target. `out`, the caller's word for the object, gets
    /// the object's number, never 0, on `DP_OK` and 0 on any other answer.
    /// Callers: [`com::Com::direct_play_create`] and a target's own front.
    #[must_use]
    pub fn direct_play_create(
        &self,
        guid: u32,
        provider: Option<&[u8; 16]>,
        out: Option<&mut u32>,
        outer: u32,
    ) -> u32 {
        let transport = self.back.transport();
        let has_out = out.is_some();
        let (answer, object) = if outer != 0 {
            (CLASS_E_NOAGGREGATION, 0)
        } else if !transport {
            (DPERR_UNAVAILABLE, 0)
        } else if guid == 0 || provider.is_none() {
            (DPERR_INVALIDPARAMS, 0)
        } else if !has_out || !provider.is_some_and(|asked| PROVIDERS.contains(asked)) {
            (DPERR_UNAVAILABLE, 0)
        } else {
            (DP_OK, self.make())
        };
        if let Some(out) = out {
            *out = object;
        }
        self.back.quiet(|| {
            let a = Args([__shown!(guid), __shown!(outer)]);
            let v = __shown!(answer);
            if !transport {
                log::debug!(c = FRONTS[0], a:% = a, v:% = v, by = "net-play"; "imp.call");
            } else if answer == DP_OK {
                log::debug!(
                    c = FRONTS[0], a:% = a, s:% = Braced(provider.copied()), v:% = v,
                    o:% = __shown!(object), by = "net-play"; "imp.call"
                );
            } else {
                log::debug!(
                    c = FRONTS[0], a:% = a, s:% = Braced(provider.copied()), v:% = v,
                    by = "net-play"; "imp.call"
                );
            }
        });
        answer
    }

    /// A new object's number, never 0, its count 1.
    fn make(&self) -> u32 {
        let mut state = self.state.borrow_mut();
        let object = state.next;
        state.next = state.next.checked_add(1).unwrap_or(1);
        state.counts.insert(object, 1);
        object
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

    /// `QueryInterface` on `object`'s `asked_on`: `DPERR_INVALIDOBJECT` for an
    /// object released; `DPERR_INVALIDPARAMS` with no `iid` or no word for the
    /// answer; for `IID_IDirectPlay` the creator's interface, for
    /// `IID_IDirectPlay2A` or `IID_IDirectPlay3A` the session's, the count one
    /// more, as the description says a good answer adds one; any other IID
    /// `DPERR_NOINTERFACE`. The line's `o` is the count after.
    pub fn query_interface(
        &self,
        asked_on: Kind,
        object: u32,
        iid: Option<&[u8; 16]>,
        has_out: bool,
    ) -> Result<Kind, u32> {
        self.poll();
        let mut count = 0;
        let answer = {
            let mut state = self.state.borrow_mut();
            match (state.counts.get_mut(&object), iid) {
                (None, _) => Err(DPERR_INVALIDOBJECT),
                (Some(_), None) => Err(DPERR_INVALIDPARAMS),
                (Some(_), Some(_)) if !has_out => Err(DPERR_INVALIDPARAMS),
                (Some(held), Some(iid)) => {
                    let kind = if *iid == IID_IDIRECTPLAY {
                        Some(Kind::Play)
                    } else if *iid == IID_IDIRECTPLAY2A || *iid == IID_IDIRECTPLAY3A {
                        Some(Kind::Session)
                    } else {
                        None
                    };
                    kind.map_or(Err(DPERR_NOINTERFACE), |kind| {
                        *held = held.saturating_add(1);
                        count = *held;
                        Ok(kind)
                    })
                }
            }
        };
        let v = answer.map_or_else(|code| code, |_| DP_OK);
        self.back.quiet(|| {
            let c = Called(asked_on, "QueryInterface");
            let good = v == DP_OK;
            let v = __shown!(v);
            match iid {
                None => log::debug!(c:% = c, a:% = __shown!(object), v:% = v, by = "net-play"; "imp.call"),
                Some(iid) => {
                    let [w0, w1, w2, w3] = words(iid);
                    let a = Args([
                        __shown!(object),
                        __shown!(w0),
                        __shown!(w1),
                        __shown!(w2),
                        __shown!(w3),
                    ]);
                    if good {
                        log::debug!(c:% = c, a:% = a, v:% = v, o:% = __shown!(count), by = "net-play"; "imp.call");
                    } else {
                        log::debug!(c:% = c, a:% = a, v:% = v, by = "net-play"; "imp.call");
                    }
                }
            }
        });
        answer
    }

    /// `AddRef` on `object`'s `asked_on`: its count one more, as the
    /// description says, and that count; 0 for an object released.
    pub fn add_ref(&self, asked_on: Kind, object: u32) -> u32 {
        self.poll();
        let count = {
            let mut state = self.state.borrow_mut();
            state.counts.get_mut(&object).map_or(0, |held| {
                *held = held.saturating_add(1);
                *held
            })
        };
        self.counted(Called(asked_on, "AddRef"), object, count);
        count
    }

    /// `Release` on `object`'s `asked_on`: its count one less, and that count;
    /// at 0 the object goes, as the description says, and its session with it,
    /// closed as [`Front::close`] closes one. 0 for an object already released.
    pub fn release(&self, asked_on: Kind, object: u32) -> u32 {
        self.poll();
        let mut ended = false;
        let count = {
            let mut state = self.state.borrow_mut();
            let count = state.counts.get_mut(&object).map_or(0, |held| {
                *held -= 1;
                *held
            });
            if count == 0 {
                ended = state.counts.remove(&object).is_some();
            }
            count
        };
        if ended {
            self.end(object);
        }
        self.counted(Called(asked_on, "Release"), object, count);
        count
    }

    /// Whether `object` is made and not yet released.
    fn live(&self, object: u32) -> bool {
        self.state.borrow().counts.contains_key(&object)
    }

    /// The line of `AddRef` or `Release`: the object, the count after.
    fn counted(&self, c: Called, object: u32, count: u32) {
        self.back.quiet(|| {
            log::debug!(
                c:% = c, a:% = __shown!(object), v:% = __shown!(count), by = "net-play"; "imp.call"
            );
        });
    }

    /// A slot of `kind`'s table at offset `slot` with no front:
    /// `DPERR_UNSUPPORTED` and one `net.play.absent` line.
    pub fn absent(&self, kind: Kind, slot: u32) -> u32 {
        self.poll();
        self.back.quiet(|| {
            log::debug!(c = kind.name(), i:% = __shown!(slot), by = "net-play"; "net.play.absent");
        });
        DPERR_UNSUPPORTED
    }
}
