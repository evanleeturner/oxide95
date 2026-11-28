// SPDX-License-Identifier: MIT
//! The session object's `Open`, `Close` and `GetCaps`: copies over an
//! in-memory net of this file's own, each copy's front polled while another
//! waits, and the session's table as a program calls it. Each line read back
//! as the front wrote it.
#![expect(
    unsafe_code,
    reason = "a program's raw calls, made by hand through the tables"
)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ptr::null;
use std::rc::{Rc, Weak};

use crate::com::{Com, PlayTable, SessionTable, This};
use crate::sdk::{
    DP_OK, DPERR_ALREADYINITIALIZED, DPERR_INVALIDFLAGS, DPERR_INVALIDOBJECT, DPERR_INVALIDPARAMS,
    DPERR_NOCONNECTION, DPERR_NONEWPLAYERS, DPERR_NOSESSIONS, DPERR_TIMEOUT, DPERR_UNSUPPORTED,
    DPOPEN_CREATE, DPOPEN_JOIN, DPOPEN_RETURNSTATUS, DPSESSION_JOINDISABLED, DPSESSION_KEEPALIVE,
    DPSESSION_MIGRATEHOST, DPSESSION_PASSWORDREQUIRED, DPSPGUID_TCPIP, IID_IDIRECTPLAY3A,
    SessionDesc,
};
use crate::session::{Role, Session};
use crate::test_log::debug_lines;
use crate::wire::{self, Described, Frame, Handed, MAX_BODY, NAME_MAX, Says};
use crate::{Asked, Back, FIRST_ID, Front, ID_BLOCK, Kind, Link, WAIT_MS};

/// An application's GUID, any 16 bytes.
const APP: [u8; 16] = [
    0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc, 0xfe, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
];

/// The first session GUID the net makes, braced.
const FIRST: &str = "{01010101-0101-0101-0101-010101010101}";

/// The frames waiting for one copy, each with the link it came from.
type Waiting = VecDeque<(Link, Vec<u8>)>;

/// The copies on one in-memory net: each one's frames waiting, the copy
/// that hosts, a clock, the GUIDs made, and every frame sent and link let go.
#[derive(Default)]
struct Net {
    waiting: RefCell<Vec<Waiting>>,
    host: Cell<Option<usize>>,
    clock: Cell<u32>,
    guids: Cell<u8>,
    fronts: RefCell<Vec<Weak<Front<End>>>>,
    sent: RefCell<Vec<(usize, Link, Says)>>,
    parted: RefCell<Vec<(usize, Link)>>,
}

/// One copy's end of the net: a link is the other copy's number.
struct End {
    net: Rc<Net>,
    me: usize,
}

impl Back for End {
    fn transport(&self) -> bool {
        true
    }

    fn host(&self) -> bool {
        if self.net.host.get().is_some() {
            return false;
        }
        self.net.host.set(Some(self.me));
        true
    }

    fn unhost(&self) {
        if self.net.host.get() == Some(self.me) {
            self.net.host.set(None);
        }
    }

    fn reach(&self) -> Option<Link> {
        let host = self.net.host.get().filter(|&host| host != self.me)?;
        Some(u32::try_from(host).expect("a test's few copies"))
    }

    fn part(&self, link: Link) {
        self.net.parted.borrow_mut().push((self.me, link));
    }

    fn send(&self, link: Link, frame: &[u8]) -> bool {
        let says = Frame::read(frame).expect("a front sends whole frames").says;
        self.net.sent.borrow_mut().push((self.me, link, says));
        let from = u32::try_from(self.me).expect("a test's few copies");
        self.net.waiting.borrow_mut()[link as usize].push_back((from, frame.to_vec()));
        true
    }

    fn take(&self) -> Option<(Link, Vec<u8>)> {
        self.net.waiting.borrow_mut()[self.me].pop_front()
    }

    fn guid(&self) -> [u8; 16] {
        let made = self.net.guids.get() + 1;
        self.net.guids.set(made);
        [made; 16]
    }

    fn now(&self) -> u32 {
        self.net.clock.get()
    }

    /// 100 milliseconds pass, and every other copy hears what waits for it.
    fn wait(&self) {
        self.net.clock.set(self.net.clock.get() + 100);
        let fronts: Vec<_> = self.net.fronts.borrow().iter().cloned().collect();
        for (at, front) in fronts.iter().enumerate() {
            if let Some(front) = front.upgrade().filter(|_| at != self.me) {
                front.poll();
            }
        }
    }
}

/// `n` copies on one net, each with its front.
fn net(n: usize) -> (Rc<Net>, Vec<Rc<Front<End>>>) {
    let net = Rc::new(Net::default());
    *net.waiting.borrow_mut() = vec![VecDeque::new(); n];
    let fronts: Vec<_> = (0..n)
        .map(|me| {
            Rc::new(Front::new(End {
                net: Rc::clone(&net),
                me,
            }))
        })
        .collect();
    *net.fronts.borrow_mut() = fronts.iter().map(Rc::downgrade).collect();
    (net, fronts)
}

/// A new object on `front`, made as a program makes one.
fn made<B: Back>(front: &Front<B>) -> u32 {
    let mut object = 0;
    let answer = front.direct_play_create(0x0060_1000, Some(&DPSPGUID_TCPIP), Some(&mut object), 0);
    assert_eq!(answer, DP_OK);
    object
}

/// A create's description: kept alive, the application's GUID, 32 players.
fn hosting(name: &[u8]) -> Asked {
    Asked {
        size: 0x50,
        flags: DPSESSION_KEEPALIVE,
        application: APP,
        max_players: 0x20,
        name: name.to_vec(),
        ..Asked::default()
    }
}

/// A join's description: the GUID asked, and the flags a program sets.
fn joining(instance: [u8; 16]) -> Asked {
    Asked {
        size: 0x50,
        flags: DPSESSION_KEEPALIVE,
        instance,
        ..Asked::default()
    }
}

/// The session open on `object`: its description and its part.
fn session_of<B: Back>(front: &Front<B>, object: u32) -> Option<(Described, String)> {
    let state = front.state.borrow();
    state.sessions.get(&object).map(|Session { desc, role }| {
        let role = match role {
            Role::Host { copies, next } => format!("host {copies:?} next {next}"),
            Role::Joined { host, ids } => format!("joined {host:?} {ids:?}"),
        };
        (desc.clone(), role)
    })
}

/// A host on copy 0 with its session open, and copy 1's object: the two
/// objects.
fn hosted(fronts: &[Rc<Front<End>>]) -> (u32, u32) {
    let (host, joiner) = (made(&*fronts[0]), made(&*fronts[1]));
    assert_eq!(
        fronts[0].open(host, Some(&hosting(b"Test session")), DPOPEN_CREATE),
        DP_OK
    );
    (host, joiner)
}

#[test]
fn a_host_opens_its_session_and_its_caps_say_so() {
    let (net, fronts) = net(1);
    let front = &fronts[0];
    let object = made(&**front);
    let mut caps = [0; 10];
    caps[0] = 0x28;
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(front.open(object, Some(&hosting(b"Test session")), DPOPEN_CREATE));
        answers.push(front.get_caps(object, Some(&mut caps), 0));
    });
    assert_eq!(answers, [DP_OK, DP_OK]);
    assert_eq!(net.host.get(), Some(0), "the back hosts");
    let (desc, role) = session_of(&**front, object).expect("a session open");
    assert_eq!(
        desc,
        Described {
            flags: DPSESSION_KEEPALIVE,
            instance: [1; 16],
            application: APP,
            max_players: 0x20,
            current_players: 0,
            name: b"Test session".to_vec(),
        }
    );
    assert_eq!(role, format!("host {{}} next {FIRST_ID}"));
    assert_eq!(
        caps,
        [
            0x28, 0x42, MAX_BODY, 0, 0x100, 100_000, 0, ID_BLOCK, 20, WAIT_MS
        ]
    );
    assert_eq!(
        lines,
        [
            format!(
                "imp.call c=IDirectPlay3A::Open a=1,2,50,40,20 s=\"Test session\" v=0 o={FIRST} by=net-play"
            ),
            "imp.call c=IDirectPlay3A::GetCaps a=1,28,0 v=0 o=28,42,2000,0,100,186a0,0,40,14,1388 by=net-play"
                .to_owned(),
        ],
    );
}

#[test]
fn a_copy_joins_the_hosts_session_and_gets_its_ids() {
    let (net, fronts) = net(2);
    let (host, joiner) = hosted(&fronts);
    let mut caps = [0; 10];
    caps[0] = 0x28;
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(fronts[1].open(joiner, Some(&joining([1; 16])), DPOPEN_JOIN));
        answers.push(fronts[1].get_caps(joiner, Some(&mut caps), 1));
    });
    assert_eq!(answers, [DP_OK, DP_OK]);
    let (copy, role) = session_of(&*fronts[1], joiner).expect("joined");
    let (own, host_role) = session_of(&*fronts[0], host).expect("still hosted");
    assert_eq!(copy, own, "the joiner keeps the host's description");
    let ids = Handed {
        first: FIRST_ID,
        count: ID_BLOCK,
    };
    assert_eq!(role, format!("joined Some(0) {ids:?}"));
    assert_eq!(
        host_role,
        format!("host {{1}} next {}", FIRST_ID + ID_BLOCK)
    );
    assert_eq!(
        *net.sent.borrow(),
        [(1, 0, Says::Join), (0, 1, Says::Welcome)]
    );
    assert_eq!(caps[1], 0x40, "a joiner is not the host");
    assert!(
        net.clock.get() <= 100,
        "the host answered at the first wait"
    );
    assert_eq!(
        lines,
        [
            format!(
                "imp.call c=IDirectPlay3A::Open a=1,1,50,40,0 s={FIRST} v=0 o={FIRST} by=net-play"
            ),
            "imp.call c=IDirectPlay3A::GetCaps a=1,28,1 v=0 o=28,40,2000,0,100,186a0,0,40,14,1388 by=net-play"
                .to_owned(),
        ],
    );
}

#[test]
fn a_join_for_a_guid_no_session_has_waits_then_times_out() {
    let (net, fronts) = net(2);
    let (host, joiner) = hosted(&fronts);
    // Half the GUID, the rest 0: no session's.
    let mut half = [0; 16];
    half[..8].copy_from_slice(&[1; 8]);
    let mut answer = 0;
    let lines = debug_lines(|| answer = fronts[1].open(joiner, Some(&joining(half)), DPOPEN_JOIN));
    assert_eq!(answer, DPERR_TIMEOUT);
    assert!(net.clock.get() >= WAIT_MS, "it waited the whole wait");
    assert_eq!(session_of(&*fronts[1], joiner), None);
    assert_eq!(
        *net.sent.borrow(),
        [(1, 0, Says::Join), (1, 0, Says::Leave)],
        "the host does not answer; the copy says it leaves",
    );
    assert_eq!(*net.parted.borrow(), [(1, 0)]);
    fronts[0].poll();
    let (_, role) = session_of(&*fronts[0], host).expect("still hosted");
    assert_eq!(role, format!("host {{}} next {FIRST_ID}"), "no IDs handed");
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectPlay3A::Open a=1,1,50,40,0 s={01010101-0101-0101-0000-000000000000} v=887700f0 by=net-play",
        ],
        "the line shows the GUID asked",
    );
}

#[test]
fn a_session_closed_to_joiners_turns_a_copy_away() {
    let (net, fronts) = net(2);
    let (host, joiner) = (made(&*fronts[0]), made(&*fronts[1]));
    let mut closed = hosting(b"Closed");
    closed.flags |= DPSESSION_JOINDISABLED;
    assert_eq!(fronts[0].open(host, Some(&closed), DPOPEN_CREATE), DP_OK);
    let answer = fronts[1].open(joiner, Some(&joining([1; 16])), DPOPEN_JOIN);
    assert_eq!(answer, DPERR_NONEWPLAYERS);
    assert_eq!(
        *net.sent.borrow(),
        [(1, 0, Says::Join), (0, 1, Says::Refused)]
    );
    assert_eq!(*net.parted.borrow(), [(1, 0)]);
    assert_eq!(session_of(&*fronts[1], joiner), None);
}

#[test]
fn with_no_host_or_a_host_already_there_no_link_is_made() {
    let (_, fronts) = net(2);
    let (first, second) = (made(&*fronts[0]), made(&*fronts[1]));
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(fronts[1].open(second, Some(&joining([1; 16])), DPOPEN_JOIN));
        answers.push(fronts[0].open(first, Some(&hosting(b"One")), DPOPEN_CREATE));
        answers.push(fronts[1].open(second, Some(&hosting(b"Two")), DPOPEN_CREATE));
    });
    assert_eq!(answers, [DPERR_NOCONNECTION, DP_OK, DPERR_NOCONNECTION]);
    assert_eq!(
        lines[2],
        "imp.call c=IDirectPlay3A::Open a=1,2,50,40,20 s=Two v=887700aa by=net-play",
    );
}

#[test]
fn open_judges_the_object_the_description_and_the_flags_in_order() {
    let (_, fronts) = net(1);
    let front = &fronts[0];
    let object = made(&**front);
    let short = Asked {
        size: 0x4c,
        ..hosting(b"x")
    };
    let mut reserved = hosting(b"x");
    reserved.reserved = [1, 0];
    let mut password = hosting(b"x");
    password.password = true;
    let mut migrates = hosting(b"x");
    migrates.flags |= DPSESSION_MIGRATEHOST;
    let good = hosting(b"x");
    // (description, flags), each with the answer it gets.
    let asked: [(Option<&Asked>, u32, u32); 11] = [
        (None, DPOPEN_CREATE, DPERR_INVALIDPARAMS),
        (Some(&short), DPOPEN_CREATE, DPERR_INVALIDPARAMS),
        (Some(&good), 0, DPERR_INVALIDFLAGS),
        (Some(&good), DPOPEN_CREATE | DPOPEN_JOIN, DPERR_INVALIDFLAGS),
        (Some(&good), DPOPEN_RETURNSTATUS, DPERR_INVALIDFLAGS),
        (
            Some(&good),
            DPOPEN_CREATE | DPOPEN_RETURNSTATUS,
            DPERR_UNSUPPORTED,
        ),
        (Some(&reserved), DPOPEN_CREATE, DPERR_INVALIDPARAMS),
        (Some(&password), DPOPEN_CREATE, DPERR_UNSUPPORTED),
        (Some(&migrates), DPOPEN_CREATE, DPERR_UNSUPPORTED),
        (Some(&good), DPOPEN_CREATE, DP_OK),
        (Some(&good), DPOPEN_JOIN, DPERR_ALREADYINITIALIZED),
    ];
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        for (desc, flags, _) in asked {
            answers.push(front.open(object, desc, flags));
        }
    });
    let expected: Vec<u32> = asked.iter().map(|(_, _, answer)| *answer).collect();
    assert_eq!(answers, expected);
    assert_eq!(
        lines[..2],
        [
            "imp.call c=IDirectPlay3A::Open a=1,2 v=80070057 by=net-play",
            "imp.call c=IDirectPlay3A::Open a=1,2,4c,40,20 s=x v=80070057 by=net-play",
        ],
    );
    // The object released, then asked again.
    assert_eq!(front.release(Kind::Session, object), 0);
    assert_eq!(
        front.open(object, Some(&good), DPOPEN_CREATE),
        DPERR_INVALIDOBJECT
    );
}

#[test]
fn a_create_drops_the_password_flag_and_cuts_a_long_name() {
    let (_, fronts) = net(1);
    let object = made(&*fronts[0]);
    let mut desc = hosting(&[b'n'; 0x180]);
    desc.flags |= DPSESSION_PASSWORDREQUIRED;
    assert_eq!(fronts[0].open(object, Some(&desc), DPOPEN_CREATE), DP_OK);
    let (kept, _) = session_of(&*fronts[0], object).expect("a session open");
    assert_eq!(kept.flags, DPSESSION_KEEPALIVE);
    assert_eq!(kept.name.len(), NAME_MAX as usize);
}

#[test]
fn a_host_that_closes_tells_its_joiner_and_takes_no_more() {
    let (net, fronts) = net(2);
    let (host, joiner) = hosted(&fronts);
    assert_eq!(
        fronts[1].open(joiner, Some(&joining([1; 16])), DPOPEN_JOIN),
        DP_OK
    );
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(fronts[0].close(host));
        answers.push(fronts[0].close(host));
    });
    assert_eq!(answers, [DP_OK, DPERR_NOSESSIONS]);
    assert_eq!(net.host.get(), None, "the back hosts no more");
    assert_eq!(net.sent.borrow().last(), Some(&(0, 1, Says::Leave)));
    // The joiner hears it at its next call: its copy stays, with no host.
    let mut caps = [0; 10];
    caps[0] = 0x28;
    assert_eq!(fronts[1].get_caps(joiner, Some(&mut caps), 0), DP_OK);
    let (_, role) = session_of(&*fronts[1], joiner).expect("the copy stays open");
    assert!(role.starts_with("joined None"), "{role}");
    assert_eq!(*net.parted.borrow(), [(0, 1), (1, 0)]);
    let sent = net.sent.borrow().len();
    assert_eq!(fronts[1].close(joiner), DP_OK);
    assert_eq!(net.sent.borrow().len(), sent, "no host to tell");
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectPlay3A::Close a=1 v=0 by=net-play",
            "imp.call c=IDirectPlay3A::Close a=1 v=887700dc by=net-play",
        ],
    );
}

#[test]
fn a_joiner_that_closes_or_goes_is_forgotten_by_its_host() {
    let (net, fronts) = net(2);
    let (host, joiner) = hosted(&fronts);
    assert_eq!(
        fronts[1].open(joiner, Some(&joining([1; 16])), DPOPEN_JOIN),
        DP_OK
    );
    assert_eq!(fronts[1].close(joiner), DP_OK);
    fronts[0].poll();
    let (_, role) = session_of(&*fronts[0], host).expect("still hosted");
    assert_eq!(role, format!("host {{}} next {}", FIRST_ID + ID_BLOCK));
    // It joins again, then its object goes: the session goes with it.
    assert_eq!(
        fronts[1].open(joiner, Some(&joining([1; 16])), DPOPEN_JOIN),
        DP_OK
    );
    assert_eq!(fronts[1].release(Kind::Session, joiner), 0);
    assert_eq!(net.sent.borrow().last(), Some(&(1, 0, Says::Leave)));
    fronts[0].poll();
    let (_, role) = session_of(&*fronts[0], host).expect("still hosted");
    assert_eq!(
        role,
        format!("host {{}} next {}", FIRST_ID + 2 * ID_BLOCK),
        "each join a new block",
    );
}

#[test]
fn close_and_get_caps_judge_their_object_and_arguments() {
    let (_, fronts) = net(1);
    let front = &fronts[0];
    let object = made(&**front);
    let mut small = [0; 10];
    small[0] = 0x20;
    let mut right = [0; 10];
    right[0] = 0x28;
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(front.close(object));
        answers.push(front.get_caps(object, None, 0));
        answers.push(front.get_caps(object, Some(&mut small), 0));
        answers.push(front.get_caps(object, Some(&mut right), 2));
        answers.push(front.get_caps(object, Some(&mut right), 0));
    });
    assert_eq!(
        answers,
        [
            DPERR_NOSESSIONS,
            DPERR_INVALIDPARAMS,
            DPERR_INVALIDPARAMS,
            DPERR_INVALIDPARAMS,
            DP_OK
        ]
    );
    assert_eq!(small[1..], [0; 9], "a refusal writes nothing");
    assert_eq!(right[1], 0x40, "no session: not the host");
    assert_eq!(
        lines[1..4],
        [
            "imp.call c=IDirectPlay3A::GetCaps a=1,0,0 v=80070057 by=net-play",
            "imp.call c=IDirectPlay3A::GetCaps a=1,20,0 v=80070057 by=net-play",
            "imp.call c=IDirectPlay3A::GetCaps a=1,28,2 v=80070057 by=net-play",
        ],
    );
    assert_eq!(front.release(Kind::Session, object), 0);
    assert_eq!(front.close(object), DPERR_INVALIDOBJECT);
    assert_eq!(
        front.get_caps(object, Some(&mut right), 0),
        DPERR_INVALIDOBJECT
    );
}

// The frames.

#[test]
fn a_frame_reads_back_as_written_and_only_whole() {
    let frame = Frame {
        says: Says::Refused,
        from: 2,
        to: 3,
        flags: 4,
        body: wire::refuse(DPERR_NONEWPLAYERS),
    };
    let bytes = frame.bytes().expect("a small body");
    assert_eq!(
        bytes,
        [
            24, 0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 0x4a, 0x01, 0x77, 0x88
        ]
    );
    assert_eq!(Frame::read(&bytes), Some(frame));
    assert_eq!(Frame::read(&bytes[..23]), None, "short");
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(Frame::read(&longer), None, "past its length");
    let mut unknown = bytes;
    unknown[4] = 9;
    assert_eq!(Frame::read(&unknown), None, "says what no frame says");
    let big = Frame::new(Says::Join, vec![0; MAX_BODY as usize + 1]);
    assert_eq!(big.bytes(), None);
}

#[test]
fn a_welcome_reads_back_as_written_and_only_whole() {
    let session = Described {
        flags: DPSESSION_KEEPALIVE,
        instance: [7; 16],
        application: APP,
        max_players: 0x20,
        current_players: 1,
        name: b"Named".to_vec(),
    };
    let ids = Handed {
        first: 0x42,
        count: ID_BLOCK,
    };
    let body = wire::welcome(&session, ids).expect("a short name");
    assert_eq!(wire::welcomed(&body), Some((session.clone(), ids)));
    assert_eq!(wire::welcomed(&body[..body.len() - 1]), None, "short");
    let mut longer = body;
    longer.push(0);
    assert_eq!(wire::welcomed(&longer), None, "past its end");
    let long = Described {
        name: vec![b'n'; NAME_MAX as usize + 1],
        ..session
    };
    assert_eq!(wire::welcome(&long, ids), None);
    assert_eq!(wire::joined(&[1; 15]), None);
    assert_eq!(wire::refused(&[1; 5]), None);
}

// Through the session's table, as a program calls it.

/// The creator's table behind `this`.
fn play<B: 'static>(this: This<B>) -> &'static PlayTable<B> {
    // SAFETY: `this` is an interface the creator handed out, its table a
    // `'static` `PlayTable`.
    unsafe { &*(*this).table.cast() }
}

/// The session's table behind `this`.
fn table<B: 'static>(this: This<B>) -> &'static SessionTable<B> {
    // SAFETY: `this` is an interface `QueryInterface` handed out for the
    // session, its table a `'static` `SessionTable`.
    unsafe { &*(*this).table.cast() }
}

#[test]
fn the_session_table_opens_reports_and_closes() {
    let (_, fronts) = net(1);
    // The `Com` takes its own front over the same net, as a program's would.
    let end = End {
        net: Rc::clone(&fronts[0].back.net),
        me: 0,
    };
    let com: &'static Com<End> = Box::leak(Box::new(Com::new(Front::new(end))));
    let mut creator: This<End> = std::ptr::null_mut();
    // SAFETY: a GUID and a word of this test's own.
    let answer = unsafe { com.direct_play_create(&DPSPGUID_TCPIP, &raw mut creator, 0) };
    assert_eq!(answer, DP_OK);
    let mut got = std::ptr::null_mut();
    // SAFETY: the creator, as handed out; an IID and a word of this test's own.
    let asked =
        unsafe { (play(creator).query_interface)(creator, &IID_IDIRECTPLAY3A, &raw mut got) };
    assert_eq!(asked, DP_OK);
    let got: This<End> = got.cast();
    let name = b"Table test\0";
    let desc = SessionDesc {
        size: 0x50,
        flags: DPSESSION_KEEPALIVE,
        instance: [0; 16],
        application: APP,
        max_players: 0x20,
        current_players: 0,
        name: name.as_ptr(),
        password: null(),
        reserved: [0; 2],
        user: [0; 4],
    };
    let mut caps = [0x28_u32, 0x5a, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut small = [0x20_u32, 0x5a, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        // SAFETY: the session, as handed out; a description, records and
        // texts of this test's own.
        unsafe {
            answers.push((table(got).open)(got, &raw const desc, DPOPEN_CREATE));
            answers.push((table(got).get_caps)(got, &raw mut caps, 0));
            answers.push((table(got).get_caps)(got, &raw mut small, 0));
            answers.push((table(got).get_caps)(got, std::ptr::null_mut(), 0));
            answers.push((table(got).open)(got, null(), DPOPEN_JOIN));
            answers.push((table(got).close)(got));
        }
    });
    assert_eq!(
        answers,
        [
            DP_OK,
            DP_OK,
            DPERR_INVALIDPARAMS,
            DPERR_INVALIDPARAMS,
            DPERR_INVALIDPARAMS,
            DP_OK
        ]
    );
    assert_eq!(caps[..3], [0x28, 0x42, MAX_BODY]);
    assert_eq!(small[1], 0x5a, "a refusal writes nothing");
    assert_eq!(
        lines,
        [
            format!(
                "imp.call c=IDirectPlay3A::Open a=1,2,50,40,20 s=\"Table test\" v=0 o={FIRST} by=net-play"
            ),
            "imp.call c=IDirectPlay3A::GetCaps a=1,28,0 v=0 o=28,42,2000,0,100,186a0,0,40,14,1388 by=net-play"
                .to_owned(),
            "imp.call c=IDirectPlay3A::GetCaps a=1,20,0 v=80070057 by=net-play".to_owned(),
            "imp.call c=IDirectPlay3A::GetCaps a=1,0,0 v=80070057 by=net-play".to_owned(),
            "imp.call c=IDirectPlay3A::Open a=1,1 v=80070057 by=net-play".to_owned(),
            "imp.call c=IDirectPlay3A::Close a=1 v=0 by=net-play".to_owned(),
        ],
    );
}

#[test]
fn a_description_of_another_size_is_not_read_past_its_first_word() {
    let (_, fronts) = net(1);
    let end = End {
        net: Rc::clone(&fronts[0].back.net),
        me: 0,
    };
    let com: &'static Com<End> = Box::leak(Box::new(Com::new(Front::new(end))));
    let mut creator: This<End> = std::ptr::null_mut();
    // SAFETY: a GUID and a word of this test's own.
    unsafe { com.direct_play_create(&DPSPGUID_TCPIP, &raw mut creator, 0) };
    let mut got = std::ptr::null_mut();
    // SAFETY: as above.
    unsafe { (play(creator).query_interface)(creator, &IID_IDIRECTPLAY3A, &raw mut got) };
    let got: This<End> = got.cast();
    // Only the first word is the program's: the rest is never read.
    let size = 0x4c_u32;
    let mut answer = 0;
    let lines = debug_lines(|| {
        // SAFETY: the session, as handed out; one word of this test's own,
        // which the front reads alone.
        answer = unsafe { (table(got).open)(got, (&raw const size).cast(), DPOPEN_CREATE) };
    });
    assert_eq!(answer, DPERR_INVALIDPARAMS);
    assert_eq!(
        lines,
        ["imp.call c=IDirectPlay3A::Open a=1,2,4c,0,0 s=\"\" v=80070057 by=net-play"],
    );
}
