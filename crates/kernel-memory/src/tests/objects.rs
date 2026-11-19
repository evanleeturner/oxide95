// SPDX-License-Identifier: MIT
//! KERNEL32's memory objects' rows, on the rows' own `Spy`: each fence is a
//! relationship a call's Microsoft Learn page states, and each want is a
//! value the front's own DEBUG lines showed (`scene`, read by the line test).
//! A movable object asks the spy for its 4-byte slot first, then its block.

use super::{B1, B2, Line, MemoryObjects, Spy, at, pointer, row};

const S1: u32 = 0x4000;
const FIXED: u32 = 0x0;
const MOVABLE: u32 = 0x2;
const ZERO_INIT: u32 = 0x40;
/// A bit Microsoft ignores, as the front does.
const IGNORED: u32 = 0x100;

fn objects(spy: Spy) -> MemoryObjects<Spy> {
    MemoryObjects::new(spy)
}

/// `ME4`: a fixed object's handle, its lock's answer and `GlobalHandle`'s
/// are one value, and its unlock answers TRUE.
fn me4_fixed(out: &mut Vec<Line>) {
    for (name, local) in [
        ("global-fixed-one-value", false),
        ("local-fixed-one-value", true),
    ] {
        let o = objects(Spy::new().blocks(&[B1]));
        let handle = if local {
            o.local_alloc(FIXED, 16)
        } else {
            o.global_alloc(FIXED, 16)
        };
        let lock = o.global_lock(handle);
        let back = o.global_handle(lock);
        let unlock = o.global_unlock(handle);
        let got = (at(handle), at(lock), at(back), unlock, o.memory().fails());
        let none: Vec<u32> = Vec::new();
        row(
            out,
            "ME4",
            name,
            "fixed-handle-is-pointer",
            &got,
            &(B1, B1, B1, 1, none),
        );
    }
}

/// `ME5`: a movable object's handle is not its pointer, `GlobalHandle`
/// takes the pointer home, and the lock count runs down to `ERROR_NOT_LOCKED`.
fn me5_movable(out: &mut Vec<Line>) {
    let o = objects(Spy::new().blocks(&[S1, B1]));
    let handle = o.global_alloc(MOVABLE, 16);
    let locks = [
        at(o.global_lock(handle)),
        at(o.global_lock(handle)),
        at(o.global_lock(handle)),
    ];
    let back = at(o.global_handle(pointer(locks[0])));
    let got = (at(handle), locks, back);
    row(
        out,
        "ME5",
        "movable-handle-not-pointer",
        "movable-handle",
        &got,
        &(S1, [B1; 3], S1),
    );
    let unlocks = [
        o.global_unlock(handle),
        o.global_unlock(handle),
        o.global_unlock(handle),
        o.global_unlock(handle),
    ];
    let got = (unlocks, o.memory().fails());
    row(
        out,
        "ME5",
        "unlock-counts-down",
        "lock-count",
        &got,
        &([1, 1, 0, 0], [0, 158]),
    );
    let want = [(4, false, 0), (16, false, 0)];
    row(
        out,
        "ME5",
        "slot-then-block",
        "movable-slot",
        &o.memory().asks(),
        &want,
    );
}

/// `ME6`: `ZEROINIT` reaches the back in both families; the bits Microsoft
/// ignores are ignored.
fn me6_flags(out: &mut Vec<Line>) {
    let scenes = [
        ("local-zeroinit", ZERO_INIT, vec![(8, true, 0)]),
        (
            "global-zeroinit-movable",
            MOVABLE | ZERO_INIT,
            vec![(4, false, 0), (8, true, 0)],
        ),
        ("fixed-not-zeroed", FIXED, vec![(8, false, 0)]),
    ];
    for (name, flags, want) in scenes {
        let o = objects(Spy::new().blocks(&[B1, B2]));
        o.local_alloc(flags, 8);
        row(out, "ME6", name, "zeroinit", &o.memory().asks(), &want);
    }
    let o = objects(Spy::new().blocks(&[B1]));
    let handle = at(o.global_alloc(IGNORED, 8));
    let got = (handle, o.memory().asks());
    row(
        out,
        "ME6",
        "ignored-bit-fixed",
        "flags-ignored",
        &got,
        &(B1, [(8, false, 0)]),
    );
}

/// `ME7`: zero bytes with `MOVEABLE` is a handle with no block, and its lock
/// answers null.
fn me7_discarded(out: &mut Vec<Line>) {
    let o = objects(Spy::new().blocks(&[S1]));
    let handle = at(o.global_alloc(MOVABLE, 0));
    let lock = at(o.global_lock(pointer(handle)));
    let got = (handle, lock, o.memory().asks());
    row(
        out,
        "ME7",
        "zero-movable-discarded",
        "discarded",
        &got,
        &(S1, 0, [(4, false, 0)]),
    );
}

/// `ME8`: free answers null and hands back the block and the slot; null in
/// releases nothing; an unknown handle answers itself with 6; a locked
/// object frees; either family's free releases either's object.
fn me8_free(out: &mut Vec<Line>) {
    let none: Vec<(u32, i32)> = Vec::new();
    let o = objects(Spy::new().blocks(&[B1]));
    let answer = at(o.global_free(o.global_alloc(FIXED, 8)));
    let got = (answer, o.memory().releases());
    row(out, "ME8", "free-fixed", "free-null", &got, &(0, [(B1, 0)]));
    let o = objects(Spy::new().blocks(&[S1, B1]));
    let answer = at(o.global_free(o.global_alloc(MOVABLE, 8)));
    let got = (answer, o.memory().releases());
    row(
        out,
        "ME8",
        "free-movable-block-and-slot",
        "free-null",
        &got,
        &(0, [(B1, 0), (S1, 0)]),
    );
    let o = objects(Spy::new());
    let answer = at(o.local_free(pointer(0)));
    let got = (answer, o.memory().releases(), o.memory().fails());
    row(
        out,
        "ME8",
        "free-null-nothing",
        "free-null-in",
        &got,
        &(0, &none, Vec::<u32>::new()),
    );
    let o = objects(Spy::new());
    let answer = at(o.global_free(pointer(B2)));
    let got = (answer, o.memory().releases(), o.memory().fails());
    row(
        out,
        "ME8",
        "free-unknown-itself",
        "free-unknown",
        &got,
        &(B2, &none, [6]),
    );
    let o = objects(Spy::new().blocks(&[S1, B1]));
    let handle = o.global_alloc(MOVABLE, 8);
    o.global_lock(handle);
    let answer = at(o.global_free(handle));
    let after = at(o.global_lock(handle));
    let got = (answer, o.memory().releases(), after, o.memory().fails());
    let want = (0, [(B1, 0), (S1, 0)], 0, [6]);
    row(out, "ME8", "free-locked", "free-locked", &got, &want);
    let o = objects(Spy::new().blocks(&[B1]));
    let answer = at(o.local_free(o.global_alloc(FIXED, 8)));
    let got = (answer, o.memory().releases());
    row(
        out,
        "ME8",
        "local-free-global-object",
        "one-table",
        &got,
        &(0, [(B1, 0)]),
    );
}

/// `ME9`: the refusals and their last errors, and one quiet a call.
fn me9_refusals(out: &mut Vec<Line>) {
    let o = objects(Spy::new());
    let got = (at(o.global_alloc(FIXED, 8)), o.memory().fails());
    row(out, "ME9", "alloc-refused", "alloc-8", &got, &(0, [8]));
    let o = objects(Spy::new());
    let got = (
        at(o.global_alloc(MOVABLE, 8)),
        o.memory().asks(),
        o.memory().fails(),
    );
    row(
        out,
        "ME9",
        "slot-refused",
        "alloc-8",
        &got,
        &(0, [(4, false, 0)], [8]),
    );
    let o = objects(Spy::new().blocks(&[S1]));
    let answer = at(o.global_alloc(MOVABLE, 8));
    let got = (answer, o.memory().releases(), o.memory().fails());
    row(
        out,
        "ME9",
        "block-refused-slot-back",
        "alloc-8",
        &got,
        &(0, [(S1, 0)], [8]),
    );
    let o = objects(Spy::new().blocks(&[B1]));
    o.global_alloc(FIXED, 16);
    let got = (
        at(o.global_lock(pointer(B2))),
        o.global_unlock(pointer(B2)),
        at(o.global_handle(pointer(B2))),
        at(o.global_handle(pointer(B1 + 4))),
        at(o.global_handle(pointer(0))),
        o.memory().fails(),
    );
    row(
        out,
        "ME9",
        "unknown-6",
        "unknown-handle",
        &got,
        &(0, 0, 0, 0, 0, [6; 5]),
    );
    let o = objects(Spy::new().blocks(&[B1, S1, B2]));
    scene_on(&o);
    let got = o.memory().quiets.get();
    row(out, "ME9", "quiet-once-a-call", "quiet-once", &got, &13);
}

/// Every call once in each of its answer forms, on the spy `o`: 13 calls.
fn scene_on(o: &MemoryObjects<Spy>) {
    let fixed = o.local_alloc(ZERO_INIT, 8);
    let movable = o.global_alloc(MOVABLE, 16);
    let block = o.global_lock(movable);
    o.global_lock(movable);
    o.global_unlock(movable);
    o.global_unlock(movable);
    o.global_unlock(movable);
    o.global_handle(block);
    o.global_lock(pointer(0x7000));
    o.local_free(fixed);
    o.global_free(movable);
    o.global_free(movable);
    o.global_alloc(FIXED, 8);
}

/// The scene the line test reads: every call once in each answer form.
pub fn scene() {
    scene_on(&objects(Spy::new().blocks(&[B1, S1, B2])));
}

pub fn all(out: &mut Vec<Line>) {
    me4_fixed(out);
    me5_movable(out);
    me6_flags(out);
    me7_discarded(out);
    me8_free(out);
    me9_refusals(out);
}
