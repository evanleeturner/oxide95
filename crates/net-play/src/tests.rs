// SPDX-License-Identifier: MIT
//! The two creators in the numbers a program hands them, and the creator's
//! object through its tables as a program calls them, each line read back as
//! the front wrote it.
#![expect(
    unsafe_code,
    reason = "a program's raw calls, made by hand through the tables"
)]

use core::ffi::c_void;
use std::ptr::{null, null_mut};

use crate::com::{Com, PlayTable, SessionTable, This};
use crate::sdk::{
    CLASS_E_NOAGGREGATION, DP_OK, DPERR_INVALIDOBJECT, DPERR_INVALIDPARAMS, DPERR_NOINTERFACE,
    DPERR_OUTOFMEMORY, DPERR_UNAVAILABLE, DPERR_UNSUPPORTED, DPSPGUID_IPX, DPSPGUID_MODEM,
    DPSPGUID_SERIAL, DPSPGUID_TCPIP, IID_IDIRECTPLAY, IID_IDIRECTPLAY2A, IID_IDIRECTPLAY3A,
    PROVIDERS,
};
use crate::test_log::debug_lines;
use crate::{Back, Braced, FRONTS, Front};

/// A target with nothing to keep across a line and no transport.
struct Plain;

impl Back for Plain {}

/// A target that carries frames to other copies: its frames are the next rows'.
struct Carried;

impl Back for Carried {
    fn transport(&self) -> bool {
        true
    }
}

/// What the caller's word for the object holds before a create.
const BEFORE: u32 = 0x1234_5678;

/// `IID_IDirectPlay3`, the wide session interface, not served.
const IID_IDIRECTPLAY3: [u8; 16] = [
    0x40, 0xfe, 0x3e, 0x13, 0xdc, 0x32, 0xd0, 0x11, 0x9c, 0xfb, 0x00, 0xa0, 0xc9, 0x0a, 0x43, 0xcb,
];

/// The lines `call` logged that name `name`.
fn lines_of(name: &str, call: impl FnOnce()) -> Vec<String> {
    debug_lines(call)
        .into_iter()
        .filter(|line| line.contains(name))
        .collect()
}

#[test]
fn direct_play_create_makes_no_object_and_says_so() {
    let front = Front::new(Plain);
    let mut object = BEFORE;
    let mut answers = (0, 0, 0);
    let lines = lines_of(FRONTS[0], || {
        answers = (
            front.direct_play_create(0x0060_1000, None, Some(&mut object), 0),
            front.direct_play_create(0, None, None, 0),
            front.direct_play_create(0x0060_1000, Some(&DPSPGUID_TCPIP), None, 0),
        );
    });
    assert_eq!(
        answers,
        (DPERR_UNAVAILABLE, DPERR_UNAVAILABLE, DPERR_UNAVAILABLE)
    );
    assert_eq!(object, 0, "a failed create hands back a null object");
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 v=887700fa by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=0,0 v=887700fa by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 v=887700fa by=net-play",
        ],
        "with no transport, even a provider's GUID makes nothing, and the line is as built",
    );
}

#[test]
fn direct_play_create_refuses_an_outer_object() {
    let front = Front::new(Plain);
    let mut object = BEFORE;
    let mut answer = 0;
    let lines = lines_of(FRONTS[0], || {
        answer = front.direct_play_create(0x0060_1000, None, Some(&mut object), 0x0050_0000);
    });
    assert_eq!(answer, CLASS_E_NOAGGREGATION);
    assert_eq!(object, 0);
    assert_eq!(
        lines,
        ["imp.call c=DPLAYX!DirectPlayCreate a=601000,500000 v=80040110 by=net-play"],
    );
}

#[test]
fn the_four_providers_each_make_an_object_over_a_transport() {
    let front = Front::new(Carried);
    let mut objects = Vec::new();
    let mut answers = Vec::new();
    let lines = lines_of(FRONTS[0], || {
        for provider in &PROVIDERS {
            let mut object = BEFORE;
            answers.push(front.direct_play_create(
                0x0060_1000,
                Some(provider),
                Some(&mut object),
                0,
            ));
            objects.push(object);
        }
    });
    assert_eq!(answers, [DP_OK; 4]);
    assert_eq!(objects, [1, 2, 3, 4], "each a new number, never 0");
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={685BC400-9D2C-11CF-A9CD-00AA006886E3} v=0 o=1 by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={36E95EE0-8577-11CF-960C-0080C7534E82} v=0 o=2 by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={0F1D6860-88D9-11CF-9C4E-00A0C905425E} v=0 o=3 by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={44EAA760-CB68-11CF-9C4E-00A0C905425E} v=0 o=4 by=net-play",
        ],
    );
}

#[test]
fn every_other_create_over_a_transport_is_refused() {
    let front = Front::new(Carried);
    let null_guid = [0; 16];
    let mut objects = Vec::new();
    let mut answers = Vec::new();
    let lines = lines_of(FRONTS[0], || {
        // (guid, provider, out handed, outer)
        let asked: [(u32, Option<&[u8; 16]>, bool, u32); 5] = [
            (0x0060_1000, Some(&null_guid), true, 0),
            (0x0060_1000, Some(&IID_IDIRECTPLAY), true, 0),
            (0, None, true, 0),
            (0x0060_1000, Some(&DPSPGUID_IPX), false, 0),
            (0x0060_1000, Some(&DPSPGUID_IPX), true, 0x0050_0000),
        ];
        for (guid, provider, handed, outer) in asked {
            let mut object = BEFORE;
            let out = handed.then_some(&mut object);
            answers.push(front.direct_play_create(guid, provider, out, outer));
            objects.push(object);
        }
    });
    assert_eq!(
        answers,
        [
            DPERR_UNAVAILABLE,
            DPERR_UNAVAILABLE,
            DPERR_INVALIDPARAMS,
            DPERR_UNAVAILABLE,
            CLASS_E_NOAGGREGATION,
        ],
        "GUID_NULL and a GUID no provider has; a null GUID; no word; an outer object",
    );
    assert_eq!(
        objects,
        [0, 0, 0, BEFORE, 0],
        "a word handed gets 0 on a refusal"
    );
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={00000000-0000-0000-0000-000000000000} v=887700fa by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={5454E9A0-DB65-11CE-921C-00AA006C4972} v=887700fa by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=0,0 s=\"\" v=80070057 by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 s={685BC400-9D2C-11CF-A9CD-00AA006886E3} v=887700fa by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,500000 s={685BC400-9D2C-11CF-A9CD-00AA006886E3} v=80040110 by=net-play",
        ],
    );
}

#[test]
fn the_providers_are_the_headers_guids_as_written() {
    // `dplay.h`'s comments above each `DEFINE_GUID`.
    let written = [
        ("{685BC400-9D2C-11cf-A9CD-00AA006886E3}", DPSPGUID_IPX),
        ("{36E95EE0-8577-11cf-960C-0080C7534E82}", DPSPGUID_TCPIP),
        ("{0F1D6860-88D9-11cf-9C4E-00A0C905425E}", DPSPGUID_SERIAL),
        ("{44EAA760-CB68-11cf-9C4E-00A0C905425E}", DPSPGUID_MODEM),
    ];
    for (text, guid) in written {
        assert_eq!(Braced(Some(guid)).to_string(), text.to_uppercase());
    }
}

#[test]
fn a_lobby_asked_rightly_is_not_made() {
    let front = Front::new(Plain);
    let mut object = BEFORE;
    let mut answers = (0, 0);
    let lines = lines_of(FRONTS[1], || {
        answers = (
            front.direct_play_lobby_create(0, Some(&mut object), 0, 0, 0),
            front.direct_play_lobby_create(0, None, 0, 0, 0),
        );
    });
    assert_eq!(answers, (DPERR_OUTOFMEMORY, DPERR_OUTOFMEMORY));
    assert_eq!(object, 0, "a failed create hands back a null object");
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=0,0,0,0 v=8007000e by=net-play",
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=0,0,0,0 v=8007000e by=net-play",
        ],
    );
}

#[test]
fn a_lobby_judges_its_outer_object_then_its_reserved_arguments() {
    let front = Front::new(Plain);
    // (guid, outer, data, size), each with the answer the description gives it.
    let asked = [
        ((0x0060_2000, 0, 0, 0), DPERR_INVALIDPARAMS),
        ((0, 0, 0x0060_3000, 0), DPERR_INVALIDPARAMS),
        ((0, 0, 0, 4), DPERR_INVALIDPARAMS),
        ((0, 0x0050_0000, 0, 0), CLASS_E_NOAGGREGATION),
        ((0x0060_2000, 0x0050_0000, 0, 0), CLASS_E_NOAGGREGATION),
    ];
    let mut answers = Vec::new();
    let mut objects = Vec::new();
    let lines = lines_of(FRONTS[1], || {
        for ((guid, outer, data, size), _) in asked {
            let mut object = BEFORE;
            answers.push(front.direct_play_lobby_create(
                guid,
                Some(&mut object),
                outer,
                data,
                size,
            ));
            objects.push(object);
        }
    });
    let expected: Vec<u32> = asked.iter().map(|(_, answer)| *answer).collect();
    assert_eq!(answers, expected);
    assert_eq!(objects, [0; 5], "every refusal hands back a null object");
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=602000,0,0,0 v=80070057 by=net-play",
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=0,0,603000,0 v=80070057 by=net-play",
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=0,0,0,4 v=80070057 by=net-play",
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=0,500000,0,0 v=80040110 by=net-play",
            "imp.call c=DPLAYX!DirectPlayLobbyCreateA a=602000,500000,0,0 v=80040110 by=net-play",
        ],
    );
}

// Through the tables, as a program calls them.

/// A [`Com`] for the test's whole run, as a program's lives as long as it.
fn com<B: Back + 'static>(back: B) -> &'static Com<B> {
    Box::leak(Box::new(Com::new(Front::new(back))))
}

/// The creator's table behind `this`.
fn play<B: 'static>(this: This<B>) -> &'static PlayTable<B> {
    // SAFETY: `this` is an interface the creator handed out, its table a
    // `'static` `PlayTable`.
    unsafe { &*(*this).table.cast() }
}

/// The session's table behind `this`.
fn session<B: 'static>(this: This<B>) -> &'static SessionTable<B> {
    // SAFETY: `this` is an interface `QueryInterface` handed out for the
    // session, its table a `'static` `SessionTable`.
    unsafe { &*(*this).table.cast() }
}

/// A create through the [`Com`] for `provider`: its answer and interface.
fn create<B: Back + 'static>(com: &'static Com<B>, provider: &[u8; 16]) -> (u32, This<B>) {
    let mut out: This<B> = null_mut();
    // SAFETY: a GUID and a word of this test's own.
    let answer = unsafe { com.direct_play_create(provider, &raw mut out, 0) };
    (answer, out)
}

/// `QueryInterface` on `this` through its table's first slot: the answer and
/// the word it wrote.
fn query<B: Back + 'static>(this: This<B>, iid: Option<&[u8; 16]>) -> (u32, *mut c_void) {
    let mut out = 0x5a5a_usize as *mut c_void;
    let iid = iid.map_or(null(), core::ptr::from_ref);
    // SAFETY: an interface the crate handed out, and an IID and a word of this
    // test's own.
    let answer = unsafe { (play(this).query_interface)(this, iid, &raw mut out) };
    (answer, out)
}

#[test]
fn create_ask_for_the_session_then_release_the_creator() {
    let com = com(Carried);
    let mut lines = debug_lines(|| {
        let (answer, creator) = create(com, &DPSPGUID_IPX);
        assert_eq!(answer, DP_OK);
        assert!(!creator.is_null());
        let (asked, got) = query(creator, Some(&IID_IDIRECTPLAY3A));
        assert_eq!(asked, DP_OK);
        let got: This<Carried> = got.cast();
        // SAFETY: the creator, as handed out.
        let count = unsafe { (play(creator).release)(creator) };
        assert_eq!(count, 1, "the session interface holds the object");
        // SAFETY: the session, as handed out.
        let count = unsafe { (session(got).release)(got) };
        assert_eq!(count, 0, "the last release ends the object");
    });
    for line in &mut lines {
        *line = line.replace("a=ffffffff,0", "a=G,0");
    }
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayCreate a=G,0 s={685BC400-9D2C-11CF-A9CD-00AA006886E3} v=0 o=1 by=net-play",
            "imp.call c=IDirectPlay::QueryInterface a=1,133efe41,11d032dc,a000fb9c,cb430ac9 v=0 o=2 by=net-play",
            "imp.call c=IDirectPlay::Release a=1 v=1 by=net-play",
            "imp.call c=IDirectPlay3A::Release a=1 v=0 by=net-play",
        ],
    );
}

#[test]
fn query_interface_answers_both_ansi_sessions_with_one_table_and_one_count() {
    let com = com(Carried);
    let (_, creator) = create(com, &DPSPGUID_TCPIP);
    let (answers, outs, lines) = {
        let mut answers = Vec::new();
        let mut outs = Vec::new();
        let lines = debug_lines(|| {
            for iid in [IID_IDIRECTPLAY3A, IID_IDIRECTPLAY2A, IID_IDIRECTPLAY] {
                let (answer, out) = query(creator, Some(&iid));
                answers.push(answer);
                outs.push(out);
            }
            let got: This<Carried> = outs[0].cast();
            // SAFETY: the session, as handed out.
            let count = unsafe { (session(got).add_ref)(got) };
            assert_eq!(count, 5);
        });
        (answers, outs, lines)
    };
    assert_eq!(answers, [DP_OK; 3]);
    assert_eq!(
        outs[0], outs[1],
        "IDirectPlay2A and 3A share the session table"
    );
    assert_eq!(
        outs[2],
        creator.cast(),
        "IID_IDirectPlay answers the creator itself"
    );
    assert_ne!(outs[0], creator.cast());
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectPlay::QueryInterface a=1,133efe41,11d032dc,a000fb9c,cb430ac9 v=0 o=2 by=net-play",
            "imp.call c=IDirectPlay::QueryInterface a=1,9d460580,11cfa822,80000c96,824e53c7 v=0 o=3 by=net-play",
            "imp.call c=IDirectPlay::QueryInterface a=1,5454e9a0,11cedb65,aa001c92,72496c00 v=0 o=4 by=net-play",
            "imp.call c=IDirectPlay3A::AddRef a=1 v=5 by=net-play",
        ],
    );
}

#[test]
fn query_interface_refuses_the_wide_session_a_null_iid_and_no_word() {
    let com = com(Carried);
    let (_, creator) = create(com, &DPSPGUID_SERIAL);
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        let (answer, out) = query(creator, Some(&IID_IDIRECTPLAY3));
        assert!(out.is_null(), "a refusal nulls the word");
        answers.push(answer);
        let (answer, out) = query(creator, None);
        assert!(out.is_null());
        answers.push(answer);
        // SAFETY: the creator, as handed out; an IID of this test's own and no
        // word.
        answers.push(unsafe {
            (play(creator).query_interface)(creator, &IID_IDIRECTPLAY3A, null_mut())
        });
    });
    assert_eq!(
        answers,
        [DPERR_NOINTERFACE, DPERR_INVALIDPARAMS, DPERR_INVALIDPARAMS]
    );
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectPlay::QueryInterface a=1,133efe40,11d032dc,a000fb9c,cb430ac9 v=80004002 by=net-play",
            "imp.call c=IDirectPlay::QueryInterface a=1 v=80070057 by=net-play",
            "imp.call c=IDirectPlay::QueryInterface a=1,133efe41,11d032dc,a000fb9c,cb430ac9 v=80070057 by=net-play",
        ],
    );
}

#[test]
fn an_object_released_answers_without_a_crash() {
    let com = com(Carried);
    let (_, creator) = create(com, &DPSPGUID_MODEM);
    // SAFETY: the creator, as handed out.
    assert_eq!(unsafe { (play(creator).release)(creator) }, 0);
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(query(creator, Some(&IID_IDIRECTPLAY3A)).0);
        // SAFETY: the creator's interface, kept by the `Com` after its object
        // went.
        answers.push(unsafe { (play(creator).add_ref)(creator) });
        // SAFETY: as above.
        answers.push(unsafe { (play(creator).release)(creator) });
    });
    assert_eq!(answers, [DPERR_INVALIDOBJECT, 0, 0]);
    assert_eq!(
        lines,
        [
            "imp.call c=IDirectPlay::QueryInterface a=1,133efe41,11d032dc,a000fb9c,cb430ac9 v=88770082 by=net-play",
            "imp.call c=IDirectPlay::AddRef a=1 v=0 by=net-play",
            "imp.call c=IDirectPlay::Release a=1 v=0 by=net-play",
        ],
    );
}

#[test]
fn a_slot_with_no_front_answers_unsupported_and_says_where() {
    let com = com(Carried);
    let (_, creator) = create(com, &DPSPGUID_IPX);
    let (_, got) = query(creator, Some(&IID_IDIRECTPLAY3A));
    let got: This<Carried> = got.cast();
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        // SAFETY: the creator and the session, as handed out; every argument a
        // number the stubs do not read.
        unsafe {
            answers.push((play(creator).open)(creator, 0));
            answers.push((session(got).send)(got, 2, 3, 0, 0, 4));
            answers.push((session(got).receive)(got, 0, 0, 1, 0, 0));
            answers.push((session(got).get_player_flags)(got, 2, 0));
        }
    });
    assert_eq!(answers, [DPERR_UNSUPPORTED; 4]);
    assert_eq!(
        lines,
        [
            "net.play.absent c=IDirectPlay i=50 by=net-play",
            "net.play.absent c=IDirectPlay3A i=68 by=net-play",
            "net.play.absent c=IDirectPlay3A i=64 by=net-play",
            "net.play.absent c=IDirectPlay3A i=b8 by=net-play",
        ],
    );
}

#[test]
fn a_com_with_no_transport_hands_back_a_null_object() {
    let com = com(Plain);
    let mut out: This<Plain> = 0x5a5a_usize as This<Plain>;
    let mut answer = 0;
    let lines = debug_lines(|| {
        // SAFETY: a GUID and a word of this test's own.
        answer = unsafe { com.direct_play_create(&DPSPGUID_IPX, &raw mut out, 0) };
    });
    assert_eq!(answer, DPERR_UNAVAILABLE);
    assert!(out.is_null());
    assert_eq!(
        lines,
        ["imp.call c=DPLAYX!DirectPlayCreate a=ffffffff,0 v=887700fa by=net-play"],
        "the line as built: the GUID's address past 32 bits, its bytes not read",
    );
}
