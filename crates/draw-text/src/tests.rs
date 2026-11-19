// SPDX-License-Identifier: MIT
//! The fronts on the page's back, on the host. No run reached these calls:
//! each answer is Microsoft's description of the call, each line harvested
//! from the front's own DEBUG output. The strings are a test's own.
use window::Rect;
use window::desk::{Desk, Window};
use window::page::Page as Host;

use draw::easel::Easel;
use draw::page::Page;

use crate::front::Front;
use crate::state::TextState;
use crate::table::{Calls, Row};
use crate::test_log::debug_lines;

static CALLS: Calls = Calls {
    create_font: "GDI32!CreateFontA",
    set_text_color: "GDI32!SetTextColor",
    set_bk_color: "GDI32!SetBkColor",
    set_bk_mode: "GDI32!SetBkMode",
    set_text_character_extra: "GDI32!SetTextCharacterExtra",
    get_text_extent_point: "GDI32!GetTextExtentPoint32A",
    ext_text_out: "GDI32!ExtTextOutA",
    draw_text: "USER32!DrawTextA",
};

static ROW: Row = Row {
    file: "test",
    calls: &CALLS,
};

const WINDOW: u32 = 0x2005e;
/// A handle no context holds.
const NO_CONTEXT: u32 = 0x1234;

fn rig() -> (Easel<Page>, Desk<Host>, TextState) {
    let desk = Desk::new(Host::new(0x280, 0x1e0));
    desk.state().windows.push(Window {
        handle: WINDOW,
        class: Vec::new(),
        procedure: 0,
        rect: Rect::sized(0, 0, 0x280, 0x1e0),
        style: 0,
        ex_style: 0,
        user: 0,
        longs: Vec::new(),
        title: Vec::new(),
        parent: 0,
        shown: true,
    });
    (
        Easel::new(Page::new(), 0x280, 0x1e0),
        desk,
        TextState::new(),
    )
}

/// The fronts, the crate's doc naming each.
#[test]
fn every_name_placed_in_the_crate_doc() {
    let doc = include_str!("lib.rs");
    let names = [
        "SetTextColor",
        "SetBkColor",
        "SetBkMode",
        "SetTextCharacterExtra",
    ];
    for name in names {
        assert!(doc.contains(&format!("`{name}`")), "{name}");
    }
}

/// A fresh context's text, black on white, `OPAQUE`, no extra; then each
/// setter answering the value before it. A second context starts fresh.
#[test]
fn setters_answer_the_value_before() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    let lines = debug_lines(|| {
        assert_eq!(front.set_text_color(dc, 0xff), 0);
        assert_eq!(front.set_text_color(dc, 0xff00), 0xff);
        assert_eq!(front.set_bk_color(dc, 0), 0x00ff_ffff);
        assert_eq!(front.set_bk_mode(dc, 1), 2);
        assert_eq!(front.set_bk_mode(dc, 2), 1);
        assert_eq!(front.set_text_character_extra(dc, 3), 0);
        assert_eq!(front.set_text_character_extra(dc, 0xffff_fffe), 3);
    });
    let want = [
        format!("imp.call c=GDI32!SetTextColor a={dc:x},ff v=0 by=draw-text"),
        format!("imp.call c=GDI32!SetTextColor a={dc:x},ff00 v=ff by=draw-text"),
        format!("imp.call c=GDI32!SetBkColor a={dc:x},0 v=ffffff by=draw-text"),
        format!("imp.call c=GDI32!SetBkMode a={dc:x},1 v=2 by=draw-text"),
        format!("imp.call c=GDI32!SetBkMode a={dc:x},2 v=1 by=draw-text"),
        format!("imp.call c=GDI32!SetTextCharacterExtra a={dc:x},3 v=0 by=draw-text"),
        format!("imp.call c=GDI32!SetTextCharacterExtra a={dc:x},fffffffe v=3 by=draw-text"),
    ];
    assert_eq!(lines, want);
    let fresh = easel.window_context(WINDOW);
    assert_eq!(front.set_text_color(fresh, 0), 0);
    assert_eq!(front.set_text_character_extra(fresh, 0), 0);
}

/// Each setter's failure on a handle no context holds, and on one let go;
/// `SetBkMode`'s on a mode not 1 or 2, the mode kept.
#[test]
fn setters_refuse_what_is_not_a_context() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let gone = easel.memory_context();
    assert!(easel.delete_context(gone));
    for dc in [NO_CONTEXT, gone] {
        assert_eq!(front.set_text_color(dc, 0xff), 0xffff_ffff);
        assert_eq!(front.set_bk_color(dc, 0xff), 0xffff_ffff);
        assert_eq!(front.set_bk_mode(dc, 1), 0);
        assert_eq!(front.set_text_character_extra(dc, 1), 0x8000_0000);
    }
    let dc = easel.memory_context();
    let lines = debug_lines(|| {
        assert_eq!(front.set_bk_mode(dc, 3), 0);
        assert_eq!(front.set_bk_mode(dc, 0), 0);
    });
    let want = [
        format!("imp.call c=GDI32!SetBkMode a={dc:x},3 v=0 by=draw-text"),
        format!("imp.call c=GDI32!SetBkMode a={dc:x},0 v=0 by=draw-text"),
    ];
    assert_eq!(lines, want);
    assert_eq!(front.set_bk_mode(dc, 1), 2);
}

/// A setter reached while the easel is lent out answers the value before and
/// sets nothing, its line a `draw.frozen` warning and no `imp.call`.
#[test]
fn a_setter_met_frozen_changes_nothing() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    assert_eq!(front.set_text_color(dc, 0xff), 0);
    let lines = debug_lines(|| {
        let answer = easel.with_screen(|_| front.set_text_color(dc, 0xff00));
        assert_eq!(answer, 0xff);
    });
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(front.set_text_color(dc, 0), 0xff);
}

/// A front given `from` names it on its line, as the layer's.
#[test]
fn a_line_names_from_when_given() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk).from(0x40_1000);
    let dc = easel.window_context(WINDOW);
    let lines = debug_lines(|| {
        let _ = front.set_bk_mode(dc, 1);
    });
    let want = format!("imp.call c=GDI32!SetBkMode a={dc:x},1 v=2 from=401000 by=draw-text");
    assert_eq!(lines, [want]);
}
