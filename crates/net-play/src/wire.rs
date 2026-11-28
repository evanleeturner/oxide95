// SPDX-License-Identifier: MIT
//! The crate's own frames between copies of a program, not `DirectPlay`'s: a
//! copy over a [`crate::Back`] meets only another copy over one.
//!
//! A frame is a header of 5 little-endian words, then its body: the frame's
//! whole length in bytes, what it says ([`Says`]), the ID it is from, the ID it
//! is to, its flags. The length comes first, so a back over a stream reads one
//! word and knows the rest. A frame that does not read whole is `None`, never a
//! guess at what it meant.
//!
//! The bodies, each in the same little-endian words:
//!
//! | Says | Body |
//! | --- | --- |
//! | `Join` | the session GUID asked, 16 bytes |
//! | `Welcome` | the session's description (flags, GUID, application's GUID, most players, players, the name's length, the name), then the first ID handed and their count |
//! | `Refused` | the answer the host gives the join |
//! | `Leave` | none |

use alloc::vec::Vec;

/// A frame's header: 5 words.
pub const HEADER: u32 = 20;
/// The most bytes a frame's body carries.
pub const MAX_BODY: u32 = 0x2000;
/// The longest session name a frame carries, and a front reads.
pub const NAME_MAX: u32 = 0x100;

/// What a frame says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    /// A copy asks to join the session its body names.
    Join,
    /// The host takes the copy in: its copy of the session and its IDs.
    Welcome,
    /// The host turns the copy away, with the answer its `Open` gives.
    Refused,
    /// The copy, or the host, leaves the session.
    Leave,
}

impl Says {
    const fn word(self) -> u32 {
        match self {
            Self::Join => 1,
            Self::Welcome => 2,
            Self::Refused => 3,
            Self::Leave => 4,
        }
    }

    const fn of(word: u32) -> Option<Self> {
        match word {
            1 => Some(Self::Join),
            2 => Some(Self::Welcome),
            3 => Some(Self::Refused),
            4 => Some(Self::Leave),
            _ => None,
        }
    }
}

/// One frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub says: Says,
    pub from: u32,
    pub to: u32,
    pub flags: u32,
    pub body: Vec<u8>,
}

impl Frame {
    /// A frame from and to no ID, with no flags.
    #[must_use]
    pub const fn new(says: Says, body: Vec<u8>) -> Self {
        Self {
            says,
            from: 0,
            to: 0,
            flags: 0,
            body,
        }
    }

    /// The frame's bytes, its header first. `None` for a body past
    /// [`MAX_BODY`].
    #[must_use]
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let body = u32::try_from(self.body.len())
            .ok()
            .filter(|&n| n <= MAX_BODY)?;
        let mut bytes = Vec::with_capacity((HEADER + body) as usize);
        for word in [
            HEADER + body,
            self.says.word(),
            self.from,
            self.to,
            self.flags,
        ] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes.extend_from_slice(&self.body);
        Some(bytes)
    }

    /// The frame `bytes` holds whole: its length word the count of `bytes`,
    /// its body no more than [`MAX_BODY`], what it says known.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut at = Reader(bytes);
        let length = at.word()?;
        let says = Says::of(at.word()?)?;
        let (from, to, flags) = (at.word()?, at.word()?, at.word()?);
        let whole = u32::try_from(bytes.len()).ok()?;
        if length != whole || whole - HEADER > MAX_BODY {
            return None;
        }
        Some(Self {
            says,
            from,
            to,
            flags,
            body: at.0.to_vec(),
        })
    }
}

/// A session as a host describes it to a copy that joins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub flags: u32,
    pub instance: [u8; 16],
    pub application: [u8; 16],
    pub max_players: u32,
    pub current_players: u32,
    /// ANSI, no NUL, at most [`NAME_MAX`] bytes.
    pub name: Vec<u8>,
}

/// The IDs a host hands a copy: from `first`, `count` of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handed {
    pub first: u32,
    pub count: u32,
}

/// A `Join`'s body: the session GUID asked.
#[must_use]
pub fn join(instance: &[u8; 16]) -> Vec<u8> {
    instance.to_vec()
}

/// The session GUID a `Join`'s body asks.
#[must_use]
pub fn joined(body: &[u8]) -> Option<[u8; 16]> {
    body.try_into().ok()
}

/// A `Welcome`'s body. `None` for a name past [`NAME_MAX`].
#[must_use]
pub fn welcome(session: &Described, ids: Handed) -> Option<Vec<u8>> {
    let name = u32::try_from(session.name.len())
        .ok()
        .filter(|&n| n <= NAME_MAX)?;
    let mut body = Vec::new();
    body.extend_from_slice(&session.flags.to_le_bytes());
    body.extend_from_slice(&session.instance);
    body.extend_from_slice(&session.application);
    for word in [session.max_players, session.current_players, name] {
        body.extend_from_slice(&word.to_le_bytes());
    }
    body.extend_from_slice(&session.name);
    for word in [ids.first, ids.count] {
        body.extend_from_slice(&word.to_le_bytes());
    }
    Some(body)
}

/// What a `Welcome`'s body holds, read whole.
#[must_use]
pub fn welcomed(body: &[u8]) -> Option<(Described, Handed)> {
    let mut at = Reader(body);
    let flags = at.word()?;
    let instance = at.guid()?;
    let application = at.guid()?;
    let (max_players, current_players, name) = (at.word()?, at.word()?, at.word()?);
    if name > NAME_MAX {
        return None;
    }
    let name = at.take(name as usize)?.to_vec();
    let ids = Handed {
        first: at.word()?,
        count: at.word()?,
    };
    at.0.is_empty().then_some((
        Described {
            flags,
            instance,
            application,
            max_players,
            current_players,
            name,
        },
        ids,
    ))
}

/// A `Refused`'s body: the answer.
#[must_use]
pub fn refuse(answer: u32) -> Vec<u8> {
    answer.to_le_bytes().to_vec()
}

/// The answer a `Refused`'s body holds.
#[must_use]
pub fn refused(body: &[u8]) -> Option<u32> {
    body.try_into().ok().map(u32::from_le_bytes)
}

/// The bytes not yet read.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(taken)
    }

    fn word(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    fn guid(&mut self) -> Option<[u8; 16]> {
        self.take(16)?.try_into().ok()
    }
}
