// SPDX-License-Identifier: MIT
//! The fronts on the page's back, on the host. No run reached these calls:
//! each answer is Microsoft's description of the call, each line and pixel
//! count harvested from the front's own output. The strings are a test's own,
//! and a picture is compared by counts and a hash, never stored.
use std::collections::BTreeMap;

use window::Rect;
use window::desk::{Desk, Window};
use window::page::Page as Host;

use draw::easel::{Buffer, Easel, Palette};
use draw::page::Page;

use crate::face::Cell;
use crate::front::{Chars, ETO_CLIPPED, ETO_OPAQUE, Front};
use crate::ink::index;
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
/// `SYSTEM_FONT`'s index, a fresh context's font.
const SYSTEM_FONT: u32 = 13;
/// The box the ink tests read, around text drawn at 10, 10.
const BOXED: [u32; 4] = [0, 0, 60, 40];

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

/// The test's colours as `PALETTEENTRY`s, red low: black 0, white 1, red 2,
/// green 3, blue 4, the rest black.
const ENTRIES: [u32; 5] = [0, 0x00ff_ffff, 0xff, 0xff00, 0x00ff_0000];

/// [`ENTRIES`] selected into `dc` and realized.
fn colours(easel: &Easel<Page>, dc: u32) {
    let palette = easel.create_palette(&ENTRIES);
    let _ = easel.select_palette(dc, palette);
    easel.realize(dc);
}

/// How many pixels of each index lie in `left, top, right, bottom`.
fn census(buffer: &Buffer, [left, top, right, bottom]: [u32; 4]) -> BTreeMap<u8, usize> {
    let mut seen = BTreeMap::new();
    for y in top..bottom {
        for x in left..right {
            *seen.entry(buffer.pixel(x, y)).or_insert(0) += 1;
        }
    }
    seen
}

/// The pixels of the box, row by row, hashed by FNV-1a.
fn hash(buffer: &Buffer, [left, top, right, bottom]: [u32; 4]) -> u64 {
    let mut hashed = 0xcbf2_9ce4_8422_2325_u64;
    for y in top..bottom {
        for x in left..right {
            hashed = (hashed ^ u64::from(buffer.pixel(x, y))).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hashed
}

/// The first and last column of the box holding a pixel of `index`.
fn columns(buffer: &Buffer, [left, top, right, bottom]: [u32; 4], index: u8) -> Option<(u32, u32)> {
    let inked: Vec<u32> = (left..right)
        .filter(|x| (top..bottom).any(|y| buffer.pixel(*x, y) == index))
        .collect();
    Some((*inked.first()?, *inked.last()?))
}

/// The screen all index 0 again.
fn wipe(easel: &Easel<Page>) {
    easel.with_screen(|buffer| buffer.pixels.fill(0));
}

/// A string handed whole.
fn chars(bytes: &[u8]) -> Chars<'_> {
    let count = u32::try_from(bytes.len()).expect("invariant: a test's string is short");
    Chars { bytes, count }
}

/// The `imp.call` lines alone: a window's context is presented after each
/// drawing, and the present's own lines are `draw`'s, tested there.
fn calls(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .filter(|line| line.starts_with("imp.call"))
        .collect()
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
        "CreateFontA",
        "GetTextExtentPoint32A",
        "ExtTextOutA",
        "DrawTextA",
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

/// `CreateFontA` keeps its 13 numbers and its name to the NUL, at most 31
/// bytes; a null name writes no `s`. The context selects it over
/// `SYSTEM_FONT`, and the easel refuses to let it go while it is selected.
#[test]
fn a_font_is_made_selected_and_let_go() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    let mut numbers = [0_u32; 13];
    numbers[0] = 0xffff_fff4;
    numbers[4] = 400;
    let long = [b'x'; 40];
    let (mut made, mut bare, mut cut) = (0, 0, 0);
    let lines = debug_lines(|| {
        made = front.create_font(numbers, Some(b"Test Sans\0tail"));
        bare = front.create_font([0; 13], None);
        cut = front.create_font([0; 13], Some(&long));
    });
    let want = [
        format!(
            "imp.call c=GDI32!CreateFontA a=fffffff4,0,0,0,190,0,0,0,0,0,0,0,0 s=\"Test Sans\" v={made:x} by=draw-text"
        ),
        format!("imp.call c=GDI32!CreateFontA a=0,0,0,0,0,0,0,0,0,0,0,0,0 v={bare:x} by=draw-text"),
        format!(
            "imp.call c=GDI32!CreateFontA a=0,0,0,0,0,0,0,0,0,0,0,0,0 s={} v={cut:x} by=draw-text",
            "x".repeat(40)
        ),
    ];
    assert_eq!(lines, want);
    let kept = text.font(made).expect("invariant: the font was just made");
    assert_eq!(
        (kept.numbers, kept.face.as_slice()),
        (numbers, &b"Test Sans"[..])
    );
    assert_eq!(text.font(cut).map(|font| font.face.len()), Some(31));
    let system = Easel::<Page>::stock_object(SYSTEM_FONT);
    assert_eq!(easel.select(dc, made), system);
    assert!(!easel.delete_object(made));
    assert_eq!(easel.select(dc, system), made);
    assert!(easel.delete_object(made));
}

/// `GetTextExtentPoint32A`'s size: each character's advance and the extra
/// across, the cell's height down; the stock cell 16 high, 9 across. A count
/// past the string measures what was handed; no context writes nothing.
#[test]
fn the_extent_is_each_advance_and_the_extra() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    let mut size = [0; 2];
    let mut sizes = Vec::new();
    let mut numbers = [0_u32; 13];
    numbers[0] = 0xffff_fff4;
    let lines = debug_lines(|| {
        assert_eq!(
            front.get_text_extent_point(dc, chars(b"Hello"), &mut size),
            1
        );
        sizes.push(size);
        let _ = front.set_text_character_extra(dc, 2);
        assert_eq!(
            front.get_text_extent_point(dc, chars(b"Hello"), &mut size),
            1
        );
        sizes.push(size);
        let _ = front.set_text_character_extra(dc, 0);
        let past = Chars {
            bytes: b"Hi",
            count: 99,
        };
        assert_eq!(front.get_text_extent_point(dc, past, &mut size), 1);
        sizes.push(size);
        let mut none = [7, 7];
        assert_eq!(
            front.get_text_extent_point(NO_CONTEXT, chars(b"Hi"), &mut none),
            0
        );
        sizes.push(none);
    });
    let want = [
        format!(
            "imp.call c=GDI32!GetTextExtentPoint32A a={dc:x},5 s=Hello o=2d,10 v=1 by=draw-text"
        ),
        format!("imp.call c=GDI32!SetTextCharacterExtra a={dc:x},2 v=0 by=draw-text"),
        format!(
            "imp.call c=GDI32!GetTextExtentPoint32A a={dc:x},5 s=Hello o=37,10 v=1 by=draw-text"
        ),
        format!("imp.call c=GDI32!SetTextCharacterExtra a={dc:x},0 v=2 by=draw-text"),
        format!("imp.call c=GDI32!GetTextExtentPoint32A a={dc:x},63 s=Hi o=12,10 v=1 by=draw-text"),
        "imp.call c=GDI32!GetTextExtentPoint32A a=1234,2 s=Hi v=0 by=draw-text".to_owned(),
    ];
    assert_eq!(lines, want);
    assert_eq!(sizes, [[45, 16], [55, 16], [18, 16], [7, 7]]);
    let small = front.create_font(numbers, Some(b"Small"));
    let _ = easel.select(dc, small);
    let _ = front.get_text_extent_point(dc, chars(b"Hello"), &mut size);
    assert_eq!(size, [35, 13]);
    numbers[1] = 5;
    let narrow = front.create_font(numbers, Some(b"Small"));
    let _ = easel.select(dc, narrow);
    let _ = front.get_text_extent_point(dc, chars(b"Hello"), &mut size);
    assert_eq!(size, [25, 13]);
}

/// `ExtTextOutA` inks red through the realized palette: `TRANSPARENT` leaves
/// the rest, `OPAQUE` fills the cells white, `ETO_OPAQUE` fills its
/// rectangle with the background, `ETO_CLIPPED` keeps the first cell's ink
/// alone, and `lpDx` spreads the characters.
#[test]
fn ext_text_out_inks_by_the_mode_and_options() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    colours(&easel, dc);
    let _ = front.set_text_color(dc, 0xff);
    let _ = front.set_bk_mode(dc, 1);
    let at = [10, 10];
    let lines = debug_lines(|| {
        assert_eq!(front.ext_text_out(dc, at, 0, None, chars(b"Hi"), None), 1);
    });
    assert_eq!(
        calls(lines),
        [format!(
            "imp.call c=GDI32!ExtTextOutA a={dc:x},a,a,0,2 s=Hi v=1 by=draw-text"
        )]
    );
    let read = |buffer: &mut Buffer| {
        (
            census(buffer, BOXED),
            hash(buffer, BOXED),
            columns(buffer, BOXED, 2),
        )
    };
    let (counted, hashed, inked) = easel.with_screen(read);
    assert_eq!(counted, BTreeMap::from([(0, 2364), (2, 36)]));
    assert_eq!((hashed, inked), (0xadab_2bcb_9596_660d, Some((10, 22))));
    wipe(&easel);
    let _ = front.set_bk_mode(dc, 2);
    let _ = front.ext_text_out(dc, at, 0, None, chars(b"Hi"), None);
    let (counted, hashed, _) = easel.with_screen(read);
    assert_eq!(counted, BTreeMap::from([(0, 2112), (1, 252), (2, 36)]));
    assert_eq!(hashed, 0x6652_7298_d5f0_f59b);
    wipe(&easel);
    let _ = front.set_bk_mode(dc, 1);
    let _ = front.set_bk_color(dc, 0xff00);
    let lines = debug_lines(|| {
        let _ = front.ext_text_out(dc, at, ETO_OPAQUE, Some([5, 5, 50, 30]), chars(b"Hi"), None);
    });
    let want =
        format!("imp.call c=GDI32!ExtTextOutA a={dc:x},a,a,2,5,5,32,1e,2 s=Hi v=1 by=draw-text");
    assert_eq!(calls(lines), [want]);
    let counted = easel.with_screen(|buffer| census(buffer, BOXED));
    assert_eq!(counted, BTreeMap::from([(0, 1275), (2, 36), (3, 1089)]));
    wipe(&easel);
    let _ = front.ext_text_out(
        dc,
        at,
        ETO_CLIPPED,
        Some([10, 10, 19, 26]),
        chars(b"Hi"),
        None,
    );
    let (counted, _, inked) = easel.with_screen(read);
    assert_eq!(
        (counted, inked),
        (BTreeMap::from([(0, 2373), (2, 27)]), Some((10, 16)))
    );
    wipe(&easel);
    let lines = debug_lines(|| {
        let _ = front.ext_text_out(dc, at, 0, None, chars(b"Hi"), Some(&[20, 20]));
    });
    let want = format!("imp.call c=GDI32!ExtTextOutA a={dc:x},a,a,0,2,14,14 s=Hi v=1 by=draw-text");
    assert_eq!(calls(lines), [want]);
    assert_eq!(easel.with_screen(read).2, Some((10, 33)));
}

/// `DrawTextA` left at the rectangle's top left draws the pixels
/// `ExtTextOutA` draws there; it answers the text's height.
#[test]
fn draw_text_inks_as_ext_text_out_does() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    colours(&easel, dc);
    let _ = front.set_text_color(dc, 0xff);
    let _ = front.set_bk_mode(dc, 1);
    let _ = front.ext_text_out(dc, [10, 10], 0, None, chars(b"Hi"), None);
    let drawn = easel.with_screen(|buffer| hash(buffer, BOXED));
    wipe(&easel);
    let mut rect = [10, 10, 200, 100];
    let lines = debug_lines(|| {
        assert_eq!(front.draw_text(dc, chars(b"Hi"), Some(&mut rect), 0), 16);
    });
    let want = format!("imp.call c=USER32!DrawTextA a={dc:x},2,a,a,c8,64,0 s=Hi v=10 by=draw-text");
    assert_eq!(calls(lines), [want]);
    assert_eq!(easel.with_screen(|buffer| hash(buffer, BOXED)), drawn);
    assert_eq!(drawn, 0xadab_2bcb_9596_660d);
}

/// One `DT_CALCRECT` case: the string and its count, the rectangle and the
/// format given, then the answer and the rectangle written.
type Case = (&'static [u8], u32, [u32; 4], u32, u32, [u32; 4]);

/// `DrawTextA`'s format by `DT_CALCRECT`: the lines broken, a count of -1 to
/// the NUL, words wrapped, an `&` read or kept, a tab expanded, and the
/// answer of a single line centred or at the bottom.
#[test]
fn draw_text_lays_lines_as_its_format_says() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.memory_context();
    let cases: [Case; 8] = [
        (b"ab\ncde", 6, [0, 0, 100, 0], 0x400, 32, [0, 0, 27, 32]),
        (
            b"ab\0cd",
            u32::MAX,
            [0, 0, 100, 0],
            0x400,
            16,
            [0, 0, 18, 16],
        ),
        (b"aa bb cc", 8, [0, 0, 45, 0], 0x410, 32, [0, 0, 45, 32]),
        (b"&File", 5, [0, 0, 100, 0], 0x400, 16, [0, 0, 36, 16]),
        (b"&File", 5, [0, 0, 100, 0], 0xc00, 16, [0, 0, 45, 16]),
        (b"a\tb", 3, [0, 0, 200, 0], 0x440, 16, [0, 0, 81, 16]),
        (b"Hi", 2, [0, 0, 100, 40], 0x424, 28, [0, 0, 18, 16]),
        (b"Hi", 2, [0, 0, 100, 40], 0x428, 40, [0, 0, 18, 16]),
    ];
    let mut got = Vec::new();
    let lines = debug_lines(|| {
        for (bytes, count, rect, format, _, _) in cases {
            let mut rect = rect;
            let answer = front.draw_text(dc, Chars { bytes, count }, Some(&mut rect), format);
            got.push((answer, rect));
        }
    });
    let want: Vec<(u32, [u32; 4])> = cases.iter().map(|case| (case.4, case.5)).collect();
    assert_eq!(got, want);
    let shown = [
        "a=_,6,0,0,64,0,400 s=ab\\x0acde o=0,0,1b,20 v=20",
        "a=_,ffffffff,0,0,64,0,400 s=ab o=0,0,12,10 v=10",
        "a=_,8,0,0,2d,0,410 s=\"aa bb cc\" o=0,0,2d,20 v=20",
        "a=_,5,0,0,64,0,400 s=&File o=0,0,24,10 v=10",
        "a=_,5,0,0,64,0,c00 s=&File o=0,0,2d,10 v=10",
        "a=_,3,0,0,c8,0,440 s=a\\x09b o=0,0,51,10 v=10",
        "a=_,2,0,0,64,28,424 s=Hi o=0,0,12,10 v=1c",
        "a=_,2,0,0,64,28,428 s=Hi o=0,0,12,10 v=28",
    ];
    let want: Vec<String> = shown
        .iter()
        .map(|tail| {
            format!(
                "imp.call c=USER32!DrawTextA {} by=draw-text",
                tail.replace('_', &format!("{dc:x}"))
            )
        })
        .collect();
    assert_eq!(lines, want);
}

/// `DrawTextA`'s alignments by the first and last inked column, and the `&`
/// underline under the character it marks.
#[test]
fn draw_text_aligns_and_underlines() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    colours(&easel, dc);
    let _ = front.set_text_color(dc, 0xff);
    let _ = front.set_bk_mode(dc, 1);
    let full = [0, 0, 100, 16];
    let mut inked = Vec::new();
    for format in [0, 1, 2] {
        wipe(&easel);
        let mut rect = full;
        let _ = front.draw_text(dc, chars(b"Hi"), Some(&mut rect), format);
        inked.push(easel.with_screen(|buffer| columns(buffer, full, 2)));
    }
    assert_eq!(inked, [Some((0, 12)), Some((41, 53)), Some((82, 94))]);
    let row = Cell::of(0, 0, 0, (false, false, false)).row(0, 7);
    let row = u32::try_from(row).expect("invariant: the stock cell's row is small");
    let mut under = Vec::new();
    for bytes in [&b"&File"[..], b"File"] {
        wipe(&easel);
        let mut rect = full;
        let _ = front.draw_text(dc, chars(bytes), Some(&mut rect), 0);
        under.push(easel.with_screen(|buffer| census(buffer, [0, row, 100, row + 1])));
    }
    assert_eq!(row, 13);
    assert_eq!(
        under,
        [
            BTreeMap::from([(0, 91), (2, 9)]),
            BTreeMap::from([(0, 100)])
        ]
    );
}

/// A colour's index: `PALETTEINDEX` its low byte, RGB and `PALETTERGB` the
/// nearest entry; a section draws through its own table, not the realized.
#[test]
fn a_colour_takes_the_nearest_index() {
    let mut realized = Palette::black();
    let _ = realized.set_entries(0, &ENTRIES);
    let found = [
        0x0000_00f0,
        0x0100_0004,
        0x0200_00ff,
        0x00f0_f0f0,
        0x0001_0101,
    ]
    .map(|color| index(color, &realized));
    assert_eq!(found, [2, 4, 2, 1, 0]);
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    colours(&easel, easel.window_context(WINDOW));
    let mut table = Palette::black();
    let _ = table.set_quads(7, &[0x00ff_0000]);
    let mut section = Buffer::new(32, 16, false);
    section.table = Some(table);
    let bitmap = easel.create_bitmap(section);
    let dc = easel.memory_context();
    let _ = easel.select(dc, bitmap);
    let _ = front.set_bk_mode(dc, 1);
    let _ = front.set_text_color(dc, 0xff);
    let lines = debug_lines(|| {
        assert_eq!(
            front.ext_text_out(dc, [0, 0], 0, None, chars(b"Hi"), None),
            1
        );
    });
    assert_eq!(
        lines,
        [format!(
            "imp.call c=GDI32!ExtTextOutA a={dc:x},0,0,0,2 s=Hi v=1 by=draw-text"
        )]
    );
    let counted = easel.with_buffer(bitmap, |buffer| census(buffer, [0, 0, 32, 16]));
    assert_eq!(counted, Some(BTreeMap::from([(0, 476), (7, 36)])));
    let bare = easel.memory_context();
    assert_eq!(
        front.ext_text_out(bare, [0, 0], 0, None, chars(b"Hi"), None),
        1
    );
}

/// Wild numbers answer and never panic: a height of `i32::MIN`, an extra of
/// `i32::MAX`, a count of -1, the far corners, no rectangle, and a
/// rectangle turned inside out.
#[test]
fn wild_numbers_answer_and_never_panic() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    let mut numbers = [0_u32; 13];
    numbers[0] = 0x8000_0000;
    let wild = front.create_font(numbers, Some(b"Wild"));
    let _ = easel.select(dc, wild);
    let mut size = [0; 2];
    let mut far = [0x8000_0000, 0x8000_0000, 0x7fff_ffff, 0x7fff_ffff];
    let mut turned = [100, 0, 0, 100];
    let mut answers = Vec::new();
    let lines = debug_lines(|| {
        answers.push(front.get_text_extent_point(dc, chars(b"Hello"), &mut size));
        answers.extend(size);
        let _ = front.set_text_character_extra(dc, 0x7fff_ffff);
        answers.push(front.get_text_extent_point(dc, chars(b"Hello"), &mut size));
        answers.extend(size);
        let _ = front.set_text_character_extra(dc, 0);
        let all = Chars {
            bytes: b"A",
            count: u32::MAX,
        };
        answers.push(front.ext_text_out(dc, [0x8000_0000, 0x7fff_ffff], 0, None, all, None));
        answers.push(front.draw_text(dc, chars(b"A"), None, 0));
        answers.push(front.draw_text(dc, chars(b"A B"), Some(&mut far), 0x15));
        answers.push(front.draw_text(dc, chars(b"A B"), Some(&mut turned), 0x410));
    });
    assert_eq!(
        answers,
        [1, 98300, 32767, 1, 0x7fff_ffff, 32767, 1, 0, 32767, 65534]
    );
    assert_eq!(turned, [100, 0, 19760, 65534]);
    let want = [
        format!(
            "imp.call c=GDI32!GetTextExtentPoint32A a={dc:x},5 s=Hello o=17ffc,7fff v=1 by=draw-text"
        ),
        format!("imp.call c=GDI32!SetTextCharacterExtra a={dc:x},7fffffff v=0 by=draw-text"),
        format!(
            "imp.call c=GDI32!GetTextExtentPoint32A a={dc:x},5 s=Hello o=7fffffff,7fff v=1 by=draw-text"
        ),
        format!("imp.call c=GDI32!SetTextCharacterExtra a={dc:x},0 v=7fffffff by=draw-text"),
        format!(
            "imp.call c=GDI32!ExtTextOutA a={dc:x},80000000,7fffffff,0,ffffffff s=A v=1 by=draw-text"
        ),
        format!("imp.call c=USER32!DrawTextA a={dc:x},1,0 s=A v=0 by=draw-text"),
        format!(
            "imp.call c=USER32!DrawTextA a={dc:x},3,80000000,80000000,7fffffff,7fffffff,15 s=\"A B\" v=7fff by=draw-text"
        ),
        format!(
            "imp.call c=USER32!DrawTextA a={dc:x},3,64,0,0,64,410 s=\"A B\" o=64,0,4d30,fffe v=fffe by=draw-text"
        ),
    ];
    assert_eq!(calls(lines), want);
}

/// A text call met frozen draws and keeps nothing and answers 0, its line a
/// `draw.frozen` warning; no context answers 0 with its `imp.call`.
#[test]
fn a_text_call_met_frozen_or_lost_answers_0() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    let lines = debug_lines(|| {
        let answers = easel.with_screen(|_| {
            let mut size = [7, 7];
            let mut rect = [0, 0, 100, 16];
            [
                front.create_font([0; 13], Some(b"Frozen")),
                front.get_text_extent_point(dc, chars(b"Hi"), &mut size),
                front.ext_text_out(dc, [0, 0], 0, None, chars(b"Hi"), None),
                front.draw_text(dc, chars(b"Hi"), Some(&mut rect), 0),
            ]
        });
        assert_eq!(answers, [0; 4]);
    });
    assert!(lines.is_empty(), "{lines:?}");
    let mut rect = [0, 0, 100, 16];
    let lines = debug_lines(|| {
        assert_eq!(
            front.ext_text_out(NO_CONTEXT, [0, 0], 0, None, chars(b"Hi"), None),
            0
        );
        assert_eq!(
            front.draw_text(NO_CONTEXT, chars(b"Hi"), Some(&mut rect), 0),
            0
        );
    });
    let want = [
        "imp.call c=GDI32!ExtTextOutA a=1234,0,0,0,2 s=Hi v=0 by=draw-text",
        "imp.call c=USER32!DrawTextA a=1234,2,0,0,64,10,0 s=Hi v=0 by=draw-text",
    ];
    assert_eq!(lines, want);
}

/// The face: each printable character but the space inks the stock cell,
/// the space nothing, and every other byte the box's 32 pixels.
#[test]
fn every_printable_character_inks() {
    let cell = Cell::of(0, 0, 0, (false, false, false));
    let inked = |byte: u8| {
        (0..16)
            .flat_map(|y| (0..9).map(move |x| (x, y)))
            .filter(|at| cell.inks(byte, (0, 0), *at))
            .count()
    };
    assert_eq!(inked(b' '), 0);
    let blank: Vec<u8> = (0x21..=0x7e).filter(|byte| inked(*byte) == 0).collect();
    assert!(blank.is_empty(), "{blank:?}");
    let boxes = [0x00, 0x1f, 0x7f, 0x80, 0xff].map(inked);
    assert_eq!(boxes, [32; 5]);
}

/// The pixels of the box whose index or word is `value`, row by row.
fn where_inked(
    buffer: &Buffer,
    [left, top, right, bottom]: [u32; 4],
    value: u16,
) -> Vec<(u32, u32)> {
    let word = |x: u32, y: u32| {
        let at = (y * buffer.pitch + x * buffer.bits / 8) as usize;
        if buffer.bits == 16 {
            u16::from_le_bytes([buffer.pixels[at], buffer.pixels[at + 1]])
        } else {
            u16::from(buffer.pixels[at])
        }
    };
    (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .filter(|(x, y)| word(*x, *y) == value)
        .collect()
}

/// On a 16-bit screen `ExtTextOutA` and `DrawTextA` ink the glyphs an 8-bit
/// screen inks, at the same pixels, each pixel the colour's 5-6-5 word: red
/// text `0xf800`, `OPAQUE` cells filled with white `0xffff`. Read from
/// Microsoft's description: no run reached a 16-bit context.
#[test]
fn text_inks_the_same_pixels_at_16_bits() {
    let (easel, desk, text) = rig();
    let front = Front::new(&ROW, &easel, &text, &desk);
    let dc = easel.window_context(WINDOW);
    colours(&easel, dc);
    let _ = front.set_text_color(dc, 0xff);
    let _ = front.set_bk_color(dc, 0x00ff_ffff);
    let draw = || {
        let _ = front.ext_text_out(dc, [10, 10], 0, None, chars(b"Hi"), None);
        let mut rect = [10, 24, 60, 40];
        let _ = front.draw_text(dc, chars(b"Ok"), Some(&mut rect), 0);
    };
    draw();
    let red = easel.with_screen(|buffer| where_inked(buffer, BOXED, 2));
    let white = easel.with_screen(|buffer| where_inked(buffer, BOXED, 1));
    assert!(!red.is_empty() && !white.is_empty());
    assert!(easel.resize_screen_bits(0x280, 0x1e0, 16));
    draw();
    assert_eq!(
        easel.with_screen(|buffer| where_inked(buffer, BOXED, 0xf800)),
        red
    );
    assert_eq!(
        easel.with_screen(|buffer| where_inked(buffer, BOXED, 0xffff)),
        white
    );
}
