// SPDX-License-Identifier: MIT
//! The two creators in the numbers a program hands them, each line read
//! back as the front wrote it.

use crate::sdk::{
    CLASS_E_NOAGGREGATION, DPERR_INVALIDPARAMS, DPERR_OUTOFMEMORY, DPERR_UNAVAILABLE,
};
use crate::test_log::debug_lines;
use crate::{Back, FRONTS, Front};

/// A target with nothing to keep across a line.
struct Plain;

impl Back for Plain {}

/// What the caller's word for the object holds before a create.
const BEFORE: u32 = 0x1234_5678;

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
    let mut answers = (0, 0);
    let lines = lines_of(FRONTS[0], || {
        answers = (
            front.direct_play_create(0x0060_1000, Some(&mut object), 0),
            front.direct_play_create(0, None, 0),
        );
    });
    assert_eq!(answers, (DPERR_UNAVAILABLE, DPERR_UNAVAILABLE));
    assert_eq!(object, 0, "a failed create hands back a null object");
    assert_eq!(
        lines,
        [
            "imp.call c=DPLAYX!DirectPlayCreate a=601000,0 v=887700fa by=net-play",
            "imp.call c=DPLAYX!DirectPlayCreate a=0,0 v=887700fa by=net-play",
        ],
    );
}

#[test]
fn direct_play_create_refuses_an_outer_object() {
    let front = Front::new(Plain);
    let mut object = BEFORE;
    let mut answer = 0;
    let lines = lines_of(FRONTS[0], || {
        answer = front.direct_play_create(0x0060_1000, Some(&mut object), 0x0050_0000);
    });
    assert_eq!(answer, CLASS_E_NOAGGREGATION);
    assert_eq!(object, 0);
    assert_eq!(
        lines,
        ["imp.call c=DPLAYX!DirectPlayCreate a=601000,500000 v=80040110 by=net-play"],
    );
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
