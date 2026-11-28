// SPDX-License-Identifier: MIT
//! The session object's `Open`, `Close` and `GetCaps`, and what a front hears
//! from other copies between calls ([`Front::poll`]).
//!
//! The answers are by Microsoft's DirectX reference (1998): `IDirectPlay3`'s
//! `Open`, `Close` and `GetCaps` pages, `DPSESSIONDESC2`'s and `DPCAPS`'
//! pages, and the return values page for what each answer means.
//!
//! - **`Open` (create):** the host's back opens the copy to others and makes
//!   the session's GUID, as "`DirectPlay` generates `guidInstance`". The front
//!   keeps the description; the caller's is not written.
//! - **`Open` (join):** the front sends a join for the GUID asked to the copy
//!   that hosts, and waits up to [`WAIT_MS`] for its answer, polling the back.
//!   The host takes the copy in when its session is that GUID, all 16 bytes,
//!   and hands it a block of [`ID_BLOCK`] IDs, so the copy makes its players
//!   without waiting on the host. A host whose session is another GUID does
//!   not answer: "if it ignores it, Open times out", `DPERR_TIMEOUT`. A session
//!   with joining or new players disabled, or full, answers
//!   `DPERR_NONEWPLAYERS`, as `Open`'s remarks have it.
//! - **`Close`:** the session ends here; each copy it was joined to is told,
//!   and let go. The page says the local players are destroyed and the others
//!   told by `DPMSG_DESTROYPLAYERORGROUP`: players are the next row's, so their
//!   messages are. With no host migration, a host's close leaves its joiners'
//!   copies open with no host, and no `DPMSG_SESSIONLOST`: a close is not a lost
//!   connection.
//! - **`GetCaps`:** the record's numbers are this crate's, named below; the
//!   page fixes only what each means.
//!
//! Chosen here, as the pages say nothing: a call on an object released
//! answers `DPERR_INVALIDOBJECT`, as every method of this crate's does; a host
//! whose back cannot open answers `DPERR_NOCONNECTION`, the one answer in
//! `Open`'s list for a link not made; a join whose host turns it away by no
//! answer it names, or which no back reaches, the same; `GetCaps` answers with
//! no session open, `DPCAPS_ISHOST` clear.
//!
//! Not served yet, each answered `DPERR_UNSUPPORTED`, "not available in this
//! implementation": `DPOPEN_RETURNSTATUS`; a create with a password, or with
//! `DPSESSION_MIGRATEHOST`, `SECURESERVER`, `PRIVATE`, `MULTICASTSERVER` or
//! `CLIENTSERVER`. A join's password is not read: no session here has one.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::fmt;

use oxide_trace::{__shown, Args};

use crate::sdk::{
    CAPS_BYTES, DP_OK, DPCAPS_GUARANTEEDSUPPORTED, DPCAPS_ISHOST, DPERR_ALREADYINITIALIZED,
    DPERR_INVALIDFLAGS, DPERR_INVALIDOBJECT, DPERR_INVALIDPARAMS, DPERR_NOCONNECTION,
    DPERR_NONEWPLAYERS, DPERR_NOSESSIONS, DPERR_TIMEOUT, DPERR_UNSUPPORTED, DPGETCAPS_GUARANTEED,
    DPOPEN_CREATE, DPOPEN_JOIN, DPOPEN_RETURNSTATUS, DPSESSION_CLIENTSERVER,
    DPSESSION_JOINDISABLED, DPSESSION_MIGRATEHOST, DPSESSION_MULTICASTSERVER,
    DPSESSION_NEWPLAYERSDISABLED, DPSESSION_PASSWORDREQUIRED, DPSESSION_PRIVATE,
    DPSESSION_SECURESERVER, SESSION_DESC_BYTES,
};
use crate::wire::{self, Described, Frame, HEADER, Handed, MAX_BODY, NAME_MAX, Says};
use crate::{Back, Braced, Called, Front, Kind, Link};

/// How long a call waits on another copy's answer, in milliseconds: `Open`'s
/// join, and `DPCAPS`' `dwTimeout`. Chosen here, not measured.
pub const WAIT_MS: u32 = 5_000;
/// The first ID a host hands: 0 is `DPID_SYSMSG` and `DPID_ALLPLAYERS`, 1
/// `DPID_SERVERPLAYER`.
pub const FIRST_ID: u32 = 2;
/// The IDs a host hands each copy that joins, players and groups together;
/// `DPCAPS`' `dwMaxLocalPlayers`. Chosen here.
pub const ID_BLOCK: u32 = 64;
/// `DPCAPS`' `dwMaxPlayers`. Chosen here.
pub const MAX_PLAYERS: u32 = 0x100;
/// `DPCAPS`' `dwHundredBaud`: 10 megabits a second. Chosen here, not measured.
pub const HUNDRED_BAUD: u32 = 100_000;

/// The session flags whose behaviour is not served.
const NOT_SERVED: u32 = DPSESSION_MIGRATEHOST
    | DPSESSION_SECURESERVER
    | DPSESSION_PRIVATE
    | DPSESSION_MULTICASTSERVER
    | DPSESSION_CLIENTSERVER;

/// What `Open` is handed: a `DPSESSIONDESC2`'s words as the program set them.
/// A target reads the rest only when `size` is a 32-bit description's, and
/// the name only for a create.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub size: u32,
    pub flags: u32,
    pub instance: [u8; 16],
    pub application: [u8; 16],
    pub max_players: u32,
    /// ANSI, no NUL; a front keeps at most [`NAME_MAX`] bytes.
    pub name: Vec<u8>,
    /// Whether the password's pointer is not null.
    pub password: bool,
    pub reserved: [u32; 2],
}

/// A session open on an object: its description, and this copy's part.
pub(crate) struct Session {
    pub(crate) desc: Described,
    pub(crate) role: Role,
}

/// This copy's part in a session.
pub(crate) enum Role {
    /// It hosts: the copies joined, the next ID to hand.
    Host { copies: BTreeSet<Link>, next: u32 },
    /// It joined: its host's link, `None` once the host left; its IDs.
    Joined {
        host: Option<Link>,
        #[cfg_attr(
            not(test),
            expect(
                dead_code,
                reason = "CreatePlayer, the next row, draws its IDs from it"
            )
        )]
        ids: Handed,
    },
}

/// A join waiting on its host: the link, then what the host said.
pub(crate) struct Joining {
    pub(crate) link: Link,
    pub(crate) heard: Option<Result<(Described, Handed), u32>>,
}

/// The text an `Open` line's `s` shows: a create's name, or the GUID a join
/// asked.
enum Said<'a> {
    Name(&'a [u8]),
    Guid([u8; 16]),
}

impl fmt::Display for Said<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name(bytes) => bytes.iter().try_for_each(|byte| match byte {
                b' '..=b'~' => fmt::Write::write_char(f, char::from(*byte)),
                _ => write!(f, "\\x{byte:02x}"),
            }),
            Self::Guid(guid) => Braced(Some(*guid)).fmt(f),
        }
    }
}

impl<B: Back> Front<B> {
    /// Hears every frame the back has waiting: a host answers each join, a
    /// joiner takes its host's answer, either side lets a copy that left go. A
    /// frame that does not read whole is dropped. Each served method calls it
    /// first; a target calls it too when a program waits on no call.
    pub fn poll(&self) {
        if !self.back.transport() {
            return;
        }
        while let Some((link, bytes)) = self.back.take() {
            if let Some(frame) = Frame::read(&bytes) {
                self.heard(link, &frame);
            }
        }
    }

    /// One frame from the copy at `link`.
    fn heard(&self, link: Link, frame: &Frame) {
        match frame.says {
            Says::Join => {
                if let Some(answer) =
                    wire::joined(&frame.body).and_then(|asked| self.take_in(link, &asked))
                {
                    self.send(link, &answer);
                }
            }
            Says::Welcome => self.answered(link, wire::welcomed(&frame.body).map(Ok)),
            Says::Refused => self.answered(
                link,
                wire::refused(&frame.body)
                    .filter(|&answer| answer != DP_OK)
                    .map(Err),
            ),
            Says::Leave => self.left(link),
        }
    }

    /// A host's answer to a join from `link` for `asked`; `None` when no
    /// session hosted here is `asked`, so the join is not answered.
    fn take_in(&self, link: Link, asked: &[u8; 16]) -> Option<Frame> {
        let mut state = self.state.borrow_mut();
        let Session { desc, role } = state.sessions.values_mut().find(|session| {
            matches!(session.role, Role::Host { .. }) && session.desc.instance == *asked
        })?;
        let Role::Host { copies, next } = role else {
            return None;
        };
        let refused = Frame::new(Says::Refused, wire::refuse(DPERR_NONEWPLAYERS));
        let full = desc.max_players != 0 && desc.current_players >= desc.max_players;
        if full || desc.flags & (DPSESSION_JOINDISABLED | DPSESSION_NEWPLAYERSDISABLED) != 0 {
            return Some(refused);
        }
        let ids = Handed {
            first: *next,
            count: ID_BLOCK,
        };
        let (Some(after), Some(body)) = (next.checked_add(ID_BLOCK), wire::welcome(desc, ids))
        else {
            return Some(refused);
        };
        *next = after;
        copies.insert(link);
        Some(Frame::new(Says::Welcome, body))
    }

    /// A host's answer from `link`, kept for the join waiting on it; one that
    /// did not read whole is not kept, so the join waits on.
    fn answered(&self, link: Link, heard: Option<Result<(Described, Handed), u32>>) {
        let mut state = self.state.borrow_mut();
        if let (Some(joining), Some(heard)) = (state.joining.as_mut(), heard) {
            if joining.link == link && joining.heard.is_none() {
                joining.heard = Some(heard);
            }
        }
    }

    /// The copy at `link` left: a host forgets it, a joiner its host.
    fn left(&self, link: Link) {
        let mut parted = false;
        for session in self.state.borrow_mut().sessions.values_mut() {
            match &mut session.role {
                Role::Host { copies, .. } => parted |= copies.remove(&link),
                Role::Joined { host, .. } if *host == Some(link) => {
                    *host = None;
                    parted = true;
                }
                Role::Joined { .. } => {}
            }
        }
        if parted {
            self.back.part(link);
        }
    }

    /// Sends `frame` to the copy at `link`: false when the back could not.
    fn send(&self, link: Link, frame: &Frame) -> bool {
        frame
            .bytes()
            .is_some_and(|bytes| self.back.send(link, &bytes))
    }

    /// Tells the copy at `link` this one leaves, and lets it go.
    fn leave(&self, link: Link) {
        self.send(link, &Frame::new(Says::Leave, Vec::new()));
        self.back.part(link);
    }

    /// `Open` on `object`, a session object: `desc` the description handed,
    /// `None` for null; `flags` `DPOPEN_CREATE` or `DPOPEN_JOIN`. In order:
    /// `DPERR_INVALIDOBJECT` for an object released; `DPERR_INVALIDPARAMS` for
    /// no description or a `dwSize` not 0x50; `DPERR_UNSUPPORTED` for
    /// `DPOPEN_RETURNSTATUS` with one of the two, `DPERR_INVALIDFLAGS` for any
    /// other flags; `DPERR_ALREADYINITIALIZED` for a session already open on
    /// the object; then the create's or the join's own, as the module's page
    /// says. The line's `s` is a create's name or the GUID a join asked; `o`,
    /// on `DP_OK`, the session's GUID.
    pub fn open(&self, object: u32, desc: Option<&Asked>, flags: u32) -> u32 {
        self.poll();
        let opened = self.opened(object, desc, flags);
        let answer = opened.err().unwrap_or(DP_OK);
        self.back.quiet(|| {
            let c = Called(Kind::Session, "Open");
            let v = __shown!(answer);
            let Some(desc) = desc else {
                let a = Args([__shown!(object), __shown!(flags)]);
                log::debug!(c:% = c, a:% = a, v:% = v, by = "net-play"; "imp.call");
                return;
            };
            let a = Args([
                __shown!(object),
                __shown!(flags),
                __shown!(desc.size),
                __shown!(desc.flags),
                __shown!(desc.max_players),
            ]);
            let s = if flags == DPOPEN_CREATE {
                Said::Name(&desc.name)
            } else {
                Said::Guid(desc.instance)
            };
            match opened {
                Ok(guid) => log::debug!(
                    c:% = c, a:% = a, s:% = s, v:% = v, o:% = Braced(Some(guid)),
                    by = "net-play"; "imp.call"
                ),
                Err(_) => {
                    log::debug!(c:% = c, a:% = a, s:% = s, v:% = v, by = "net-play"; "imp.call");
                }
            }
        });
        answer
    }

    /// `Open`'s answer: the session's GUID, or the failure.
    fn opened(&self, object: u32, desc: Option<&Asked>, flags: u32) -> Result<[u8; 16], u32> {
        if !self.live(object) {
            return Err(DPERR_INVALIDOBJECT);
        }
        let desc = desc
            .filter(|desc| desc.size == SESSION_DESC_BYTES)
            .ok_or(DPERR_INVALIDPARAMS)?;
        let create = match flags {
            DPOPEN_CREATE => true,
            DPOPEN_JOIN => false,
            _ if matches!(flags & !DPOPEN_RETURNSTATUS, DPOPEN_CREATE | DPOPEN_JOIN) => {
                return Err(DPERR_UNSUPPORTED);
            }
            _ => return Err(DPERR_INVALIDFLAGS),
        };
        if self.state.borrow().sessions.contains_key(&object) {
            return Err(DPERR_ALREADYINITIALIZED);
        }
        if create {
            self.create(object, desc)
        } else {
            self.join(object, &desc.instance)
        }
    }

    /// `Open` (create): `DPERR_INVALIDPARAMS` for a reserved word not 0, as the
    /// structure's page says each must be; `DPERR_UNSUPPORTED` for a password
    /// or a flag not served; `DPERR_NOCONNECTION` when the back cannot host;
    /// else the session, its GUID the back's, `DPSESSION_PASSWORDREQUIRED`
    /// dropped as `DirectPlay`'s own to set.
    fn create(&self, object: u32, desc: &Asked) -> Result<[u8; 16], u32> {
        if desc.reserved != [0, 0] {
            return Err(DPERR_INVALIDPARAMS);
        }
        if desc.password || desc.flags & NOT_SERVED != 0 {
            return Err(DPERR_UNSUPPORTED);
        }
        if !self.back.host() {
            return Err(DPERR_NOCONNECTION);
        }
        let instance = self.back.guid();
        let mut name = desc.name.clone();
        name.truncate(NAME_MAX as usize);
        let session = Session {
            desc: Described {
                flags: desc.flags & !DPSESSION_PASSWORDREQUIRED,
                instance,
                application: desc.application,
                max_players: desc.max_players,
                current_players: 0,
                name,
            },
            role: Role::Host {
                copies: BTreeSet::new(),
                next: FIRST_ID,
            },
        };
        self.state.borrow_mut().sessions.insert(object, session);
        Ok(instance)
    }

    /// `Open` (join): `DPERR_NOCONNECTION` when no host is reached or the join
    /// cannot be sent; the host's refusal; `DPERR_TIMEOUT` when it does not
    /// answer in [`WAIT_MS`], the host told this copy leaves; else the session,
    /// the host's copy of it, with the IDs it handed.
    fn join(&self, object: u32, asked: &[u8; 16]) -> Result<[u8; 16], u32> {
        let link = self.back.reach().ok_or(DPERR_NOCONNECTION)?;
        if !self.send(link, &Frame::new(Says::Join, wire::join(asked))) {
            self.back.part(link);
            return Err(DPERR_NOCONNECTION);
        }
        self.state.borrow_mut().joining = Some(Joining { link, heard: None });
        let start = self.back.now();
        let heard = loop {
            self.poll();
            let heard = self
                .state
                .borrow_mut()
                .joining
                .as_mut()
                .and_then(|joining| joining.heard.take());
            if heard.is_some() || self.back.now().wrapping_sub(start) >= WAIT_MS {
                break heard;
            }
            self.back.wait();
        };
        self.state.borrow_mut().joining = None;
        match heard {
            Some(Ok((desc, ids))) => {
                let instance = desc.instance;
                let role = Role::Joined {
                    host: Some(link),
                    ids,
                };
                let session = Session { desc, role };
                self.state.borrow_mut().sessions.insert(object, session);
                Ok(instance)
            }
            Some(Err(answer)) => {
                self.back.part(link);
                Err(answer)
            }
            None => {
                self.leave(link);
                Err(DPERR_TIMEOUT)
            }
        }
    }

    /// `Close` on `object`, a session object: `DPERR_INVALIDOBJECT` for an
    /// object released; `DPERR_NOSESSIONS` with no session open on it; else
    /// `DP_OK`, the session ended as [`Front::end`] ends one.
    pub fn close(&self, object: u32) -> u32 {
        self.poll();
        let answer = if !self.live(object) {
            DPERR_INVALIDOBJECT
        } else if self.end(object) {
            DP_OK
        } else {
            DPERR_NOSESSIONS
        };
        self.back.quiet(|| {
            log::debug!(
                c:% = Called(Kind::Session, "Close"), a:% = __shown!(object),
                v:% = __shown!(answer), by = "net-play"; "imp.call"
            );
        });
        answer
    }

    /// Ends `object`'s session: each copy it was joined to is told and let go,
    /// and a host takes no more. False when it had none.
    pub(crate) fn end(&self, object: u32) -> bool {
        let session = self.state.borrow_mut().sessions.remove(&object);
        let Some(session) = session else {
            return false;
        };
        match session.role {
            Role::Host { copies, .. } => {
                for link in copies {
                    self.leave(link);
                }
                self.back.unhost();
            }
            Role::Joined { host, .. } => {
                if let Some(link) = host {
                    self.leave(link);
                }
            }
        }
        true
    }

    /// `GetCaps` on `object`, a session object: `caps` the program's `DPCAPS`
    /// as 10 words, `None` for null. `DPERR_INVALIDOBJECT` for an object
    /// released; `DPERR_INVALIDPARAMS` for no record, a `dwSize` not 0x28, or a
    /// flag past `DPGETCAPS_GUARANTEED`; else `DP_OK` and the record written,
    /// the same for both kinds of message: every frame a back carries arrives,
    /// in order. The line's `a` is the object, the record's size (0 for none)
    /// and the flags; `o`, on `DP_OK`, the 10 words.
    pub fn get_caps(&self, object: u32, caps: Option<&mut [u32; 10]>, flags: u32) -> u32 {
        self.poll();
        let size = caps.as_ref().map(|caps| caps[0]);
        let written = if self.live(object) {
            match caps {
                Some(caps) if caps[0] == CAPS_BYTES && flags & !DPGETCAPS_GUARANTEED == 0 => {
                    *caps = self.caps(object);
                    Ok(*caps)
                }
                _ => Err(DPERR_INVALIDPARAMS),
            }
        } else {
            Err(DPERR_INVALIDOBJECT)
        };
        let answer = written.err().unwrap_or(DP_OK);
        let written = written.ok();
        self.back.quiet(|| {
            let c = Called(Kind::Session, "GetCaps");
            let a = Args([__shown!(object), __shown!(size), __shown!(flags)]);
            let v = __shown!(answer);
            match written {
                Some(caps) => log::debug!(c:% = c, a:% = a, v:% = v, o:% = __shown!(caps), by = "net-play"; "imp.call"),
                None => log::debug!(c:% = c, a:% = a, v:% = v, by = "net-play"; "imp.call"),
            }
        });
        answer
    }

    /// The `DPCAPS` this crate answers for `object`, in the record's order.
    fn caps(&self, object: u32) -> [u32; 10] {
        let host = matches!(
            self.state.borrow().sessions.get(&object),
            Some(Session {
                role: Role::Host { .. },
                ..
            })
        );
        let flags = DPCAPS_GUARANTEEDSUPPORTED | if host { DPCAPS_ISHOST } else { 0 };
        [
            CAPS_BYTES,
            flags,
            MAX_BODY,
            0,
            MAX_PLAYERS,
            HUNDRED_BAUD,
            0,
            ID_BLOCK,
            HEADER,
            WAIT_MS,
        ]
    }
}
