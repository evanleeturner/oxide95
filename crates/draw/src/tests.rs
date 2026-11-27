// SPDX-License-Identifier: MIT
//! The fronts on the page's back, on the host. A test replaying a run says so,
//! `from` and `tid` left out, handles apart. A name no run reached carries the
//! reading of its callers' code, its test's doc saying so. The rows are a
//! test's, their names the `DLL!NAME` spellings the layer logs.
use window::Rect;
use window::desk::{Desk, Window};
use window::page::Page as Host;

use crate::easel::{self, Area, Back, Easel, Fit, Painted, Palette, Scale, Shown};
use crate::front::{Front, Header};
use crate::page::Page;
use crate::table::{Calls, Route, Row};
use crate::test_log::debug_lines;

static CALLS: Calls = Calls {
    create_palette: "GDI32!CreatePalette",
    select_palette: "GDI32!SelectPalette",
    set_palette_entries: "GDI32!SetPaletteEntries",
    realize_palette: "GDI32!RealizePalette",
    set_dib_color_table: "GDI32!SetDIBColorTable",
    get_system_palette_entries: "GDI32!GetSystemPaletteEntries",
    create_dib_section: "GDI32!CreateDIBSection",
    bit_blt: "GDI32!BitBlt",
    set_dib_bits_to_device: "GDI32!SetDIBitsToDevice",
    stretch_dib_bits: "GDI32!StretchDIBits",
    stretch_blt: "GDI32!StretchBlt",
    create_compatible_dc: "GDI32!CreateCompatibleDC",
    delete_dc: "GDI32!DeleteDC",
    delete_object: "GDI32!DeleteObject",
    select_object: "GDI32!SelectObject",
    get_device_caps: "GDI32!GetDeviceCaps",
    get_stock_object: "GDI32!GetStockObject",
    get_dc: "USER32!GetDC",
    release_dc: "USER32!ReleaseDC",
    update_window: "USER32!UpdateWindow",
    begin_paint: "USER32!BeginPaint",
    end_paint: "USER32!EndPaint",
    validate_rect: "USER32!ValidateRect",
    create_dc: "GDI32!CreateDCA",
    set_map_mode: "GDI32!SetMapMode",
    rectangle: "GDI32!Rectangle",
    get_pixel: "GDI32!GetPixel",
    set_pixel: "GDI32!SetPixel",
};

static ROW: Row = Row {
    file: "test",
    calls: &CALLS,
    caps: &[(0x18, -1), (0xc, 32)],
    route: Route::Blit,
};

/// The header a run logged: 640 by 480, top-down, 8 bits.
const HEADER: Header = Header([0x28, 0x280, 0xffff_fe20, 0x8_0001, 0, 0, 0, 0, 0, 0]);
const WINDOW: u32 = 0x2005e;

fn rig() -> (Easel<Page>, Desk<Host>) {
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
    (Easel::new(Page::new(), 0x280, 0x1e0), desk)
}

/// 28 fronts, the crate's doc naming them, and another game's 2.
#[test]
fn every_name_placed_in_the_crate_doc() {
    let doc = include_str!("lib.rs");
    let names = [
        "CreatePalette",
        "SelectPalette",
        "SetPaletteEntries",
        "RealizePalette",
        "SetDIBColorTable",
        "GetSystemPaletteEntries",
        "CreateDIBSection",
        "BitBlt",
        "SetDIBitsToDevice",
        "StretchDIBits",
        "StretchBlt",
        "CreateCompatibleDC",
        "DeleteDC",
        "DeleteObject",
        "SelectObject",
        "GetDeviceCaps",
        "GetStockObject",
        "GetDC",
        "ReleaseDC",
        "UpdateWindow",
        "BeginPaint",
        "EndPaint",
        "ValidateRect",
        "GetPixel",
        "Rectangle",
        "SetPixel",
        "CreateDCA",
        "GetObjectA",
        "SetMapMode",
        "LoadImageA",
    ];
    assert_eq!(names.len(), 30);
    for name in names {
        assert!(doc.contains(&format!("`{name}`")), "{name}");
    }
}

/// A run's palette lines: `a=1000300`, then select, 0x100 entries, realize 0.
#[test]
fn palette_calls_replay_d1() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let dc = front.get_dc(WINDOW);
    let entries = [0x0400_0000_u32; 256];
    let lines = debug_lines(|| {
        let palette = front.create_palette(0x100_0300, &entries);
        assert_ne!(front.select_palette(dc, palette, 0), 0);
        assert_eq!(
            front.set_palette_entries(palette, 0, 0x100, &entries),
            0x100
        );
        assert_eq!(front.realize_palette(dc), 0);
    });
    let head = lines[0]
        .split(" v=")
        .next()
        .expect("invariant: a line has a v");
    assert_eq!(head, "imp.call c=GDI32!CreatePalette a=1000300");
    assert!(lines[1].starts_with("draw.table c=GDI32!CreatePalette i=0 a=4000000,"));
    assert_eq!(
        lines.iter().filter(|l| l.starts_with("draw.table")).count(),
        32
    );
    assert!(
        lines
            .iter()
            .any(|l| l.ends_with("a=") || l.contains(",0,100 v=100"))
    );
    assert!(
        lines
            .last()
            .expect("invariant: lines")
            .ends_with(" v=0 by=draw")
    );
}

/// A run: `GetDeviceCaps` `NUMCOLORS` answers `ffffffff`; an index not in the
/// row 0. The 32 is unmeasured: `BITSPIXEL` reached no line.
#[test]
fn device_caps_answer_the_row() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    assert_eq!(front.get_device_caps(7, 0x18), 0xffff_ffff);
    assert_eq!(front.get_device_caps(7, 0xc), 32);
    assert_eq!(front.get_device_caps(7, 0x99), 0);
}

/// A run's line, handles apart: 32 of 32 answered `1e0`, a window's context.
#[test]
fn set_dib_bits_to_device_replays_d1() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let dc = front.get_dc(WINDOW);
    let mut bits = vec![0_u8; 0x280 * 0x1e0];
    bits[0x280 * 2 + 3] = 9;
    let lines = debug_lines(|| {
        let answer =
            front.set_dib_bits_to_device(dc, 0, 0, 0x280, 0x1e0, 0, 0, 0, 0x1e0, 1, HEADER, &bits);
        assert_eq!(answer, 0x1e0);
    });
    let want = format!(
        "imp.call c=GDI32!SetDIBitsToDevice a={dc:x},0,0,280,1e0,0,0,0,1e0,1,28,280,fffffe20,80001,0,0,0,0,0,0 v=1e0 by=draw"
    );
    assert!(lines.contains(&want), "{lines:?}");
    assert_eq!(easel.shown().pixels[0x280 * 2 + 3], 9);
}

/// A run's `BitBlt`, handles apart, 1 of 266 of 266: the rectangle lands, its
/// colours the section's own table, written by a program's bits pointer.
#[test]
fn section_blit_replays_d1_and_shows_its_table() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let window_dc = front.get_dc(WINDOW);
    let memory = front.create_compatible_dc(window_dc);
    let (mut bits, table) = (0, [0x00ab_cdef_u32; 256]);
    let section = front.create_dib_section(window_dc, 0, 0, 0, HEADER, &table, &mut bits);
    assert_ne!(section, 0);
    assert_ne!(bits, 0);
    let _ = front.select_object(memory, section);
    easel.with_buffer(section, |buffer| buffer.pixels[0x280 * 0x1ba + 0x1d] = 7);
    let lines = debug_lines(|| {
        let answer = front.bit_blt(
            window_dc, 0x1d, 0x1ba, 0xdb, 0xf, memory, 0x1d, 0x1ba, 0xcc_0020,
        );
        assert_eq!(answer, 1);
    });
    let want = format!(
        "imp.call c=GDI32!BitBlt a={window_dc:x},1d,1ba,db,f,{memory:x},1d,1ba,cc0020 v=1 by=draw"
    );
    assert!(lines.contains(&want), "{lines:?}");
    let shown = easel.shown();
    assert_eq!(shown.pixels[0x280 * 0x1ba + 0x1d], 7);
    assert_eq!(shown.palette.zero_rgb(7), 0x00ab_cdef);
}

/// Unreached by a run, the reading of the callers' code: other rops answer 0, the
/// stretches answer as their callers compare, the depth gate answers 0.
#[test]
fn unreached_answers_read_from_the_callers() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let dc = front.get_dc(WINDOW);
    let memory = front.create_compatible_dc(dc);
    let (mut bits, kept) = (5, 5);
    let deep = Header([0x28, 8, 8, 0x18_0001, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        front.create_dib_section(dc, 0, 0, 0, deep, &[], &mut bits),
        0
    );
    assert_eq!(bits, kept);
    let section = front.create_dib_section(dc, 1, 0, 0, HEADER, &[], &mut bits);
    let first = front.select_object(memory, section);
    assert_ne!(first, 0);
    assert_eq!(front.bit_blt(dc, 0, 0, 1, 1, memory, 0, 0, 0x42), 0);
    let whole = (0, 0, 2, 2);
    assert_eq!(front.stretch_blt(dc, whole, memory, whole, 0xcc_0020), 1);
    assert_eq!(front.stretch_blt(dc, whole, memory, whole, 0x42), 0);
    let bytes = [1_u8; 0x280 * 2];
    assert_eq!(
        front.stretch_dib_bits(dc, whole, whole, 1, 0xcc_0020, HEADER, &bytes),
        0x1e0
    );
    assert_eq!(
        front.stretch_dib_bits(dc, whole, whole, 1, 0x42, HEADER, &bytes),
        0
    );
    assert_eq!(front.get_stock_object(4), Easel::<Page>::stock_object(4));
    assert_eq!(front.get_stock_object(99), 0);
    // A selected object is refused, as Windows refuses; let go, it deletes.
    assert_eq!(front.delete_object(section), 0);
    assert_eq!(front.select_object(memory, first), section);
    assert_eq!(front.delete_object(section), 1);
    assert_eq!(front.delete_dc(memory), 1);
    assert_eq!(front.delete_dc(memory), 0);
    assert_eq!(front.release_dc(WINDOW, dc), 1);
}

/// Paint names: the record's 6 words, the window's whole rectangle; no such
/// window answers 0 and leaves the record. A real run reached none of the 4, so
/// this holds a reading of the code, not a measurement.
#[test]
fn paint_calls_answer_the_window() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let mut paint = [9; 6];
    assert_eq!(front.begin_paint(1, &mut paint), 0);
    assert_eq!(paint, [9; 6]);
    let lines = debug_lines(|| assert_ne!(front.begin_paint(WINDOW, &mut paint), 0));
    let want = format!(
        "imp.call c=USER32!BeginPaint a=2005e o={:x},0,0,0,280,1e0 v={:x} by=draw",
        paint[0], paint[0]
    );
    assert!(lines.contains(&want), "{lines:?}");
    assert_eq!(front.end_paint(WINDOW, &paint), 1);
    assert_eq!(front.end_paint(WINDOW, &paint), 0);
    assert_eq!(front.validate_rect(WINDOW, None), 1);
    assert_eq!(front.validate_rect(1, Some([0, 0, 1, 1])), 0);
    assert_eq!(front.update_window(1), 0);
    assert_eq!(front.update_window(WINDOW), 1);
}

/// `BeginPaint` and `ValidateRect` each end a desk window's waiting paint, part
/// of a window ending the whole; a window not here marks nothing.
#[test]
fn a_paint_call_ends_the_desks_waiting_paint() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let mut paint = [9; 6];
    assert!(!desk.state().painted.contains(&WINDOW));
    assert_ne!(front.begin_paint(WINDOW, &mut paint), 0);
    assert!(desk.state().painted.contains(&WINDOW));
    desk.state().painted.clear();
    assert_eq!(front.validate_rect(WINDOW, Some([0, 0, 1, 1])), 1);
    assert!(desk.state().painted.contains(&WINDOW));
    desk.state().painted.clear();
    assert_eq!(front.validate_rect(1, None), 0);
    assert!(desk.state().painted.is_empty());
}

/// Unreached by a run, and by any row yet, the reading of the callers' code: the
/// shell asks only when `BITSPIXEL` is 8, and a row answering 32 never gets here.
/// No value is harvested. The count is what fits: the buffer, the count asked
/// and the 256 entries each bound it, and one call writes one `imp.call` line.
#[test]
fn system_palette_entries_write_what_fits() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let dc = front.get_dc(WINDOW);
    let mut into = [9; 4];
    assert_eq!(front.get_system_palette_entries(dc, 0, 2, &mut into), 2);
    assert_eq!(into[2..], [9, 9]);
    assert_eq!(front.get_system_palette_entries(dc, 0, 256, &mut into), 4);
    assert_eq!(front.get_system_palette_entries(dc, 254, 4, &mut into), 2);
    assert_eq!(front.get_system_palette_entries(dc, 256, 4, &mut into), 0);
    assert_eq!(front.get_system_palette_entries(dc, 0, 4, &mut []), 0);
    let lines = debug_lines(|| {
        assert_eq!(front.get_system_palette_entries(dc, 0, 2, &mut into), 2);
    });
    let want = format!("imp.call c=GDI32!GetSystemPaletteEntries a={dc:x},0,2 v=2 by=draw");
    assert!(lines.contains(&want), "{lines:?}");
}

/// The named faults: a game's wild numbers neither panic nor allocate
/// their size, a mirror lands nothing, a window's context holds no table.
#[test]
fn wild_numbers_answer_without_a_panic() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let dc = front.get_dc(WINDOW);
    let memory = front.create_compatible_dc(dc);
    let mut bits = 0;
    let wild = Header([0x28, 0xffff_ffff, 0x7fff_ffff, 0x8_0001, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        front.create_dib_section(dc, 0, 0, 0, wild, &[], &mut bits),
        0
    );
    let section = front.create_dib_section(dc, 0, 0, 0, HEADER, &[], &mut bits);
    let _ = front.select_object(memory, section);
    let big = 0x7fff_ffff;
    assert_eq!(
        front.bit_blt(dc, big, big, big, big, memory, big, big, 0xcc_0020),
        1
    );
    assert_eq!(
        front.bit_blt(dc, 0, 0, 0xffff_ffff, 0xffff_ffff, memory, 0, 0, 0xcc_0020),
        1
    );
    assert_eq!(front.set_dib_color_table(dc, 0, 1, &[1]), 0);
    assert_eq!(front.set_dib_color_table(memory, 0, 1, &[1]), 1);
    let area = Area::new(0, 0, 0, 0);
    assert_eq!(easel.blit(dc, area, memory, area), Some(()));
}

/// All 256 palette entries to `0RGB` and to RGBA, from a
/// `PALETTEENTRY` (red low) and a `RGBQUAD` (blue low).
#[test]
fn all_256_entries_convert() {
    let (mut entries, mut quads) = (Palette::black(), Palette::black());
    let words: Vec<u32> = (0..256_u32)
        .map(|i| i | (0x11 << 8) | ((255 - i) << 16))
        .collect();
    assert_eq!(entries.set_entries(0, &words), 256);
    assert_eq!(quads.set_quads(0, &words), 256);
    for i in 0..=255_u8 {
        let (low, high) = (u32::from(i), 255 - u32::from(i));
        assert_eq!(entries.zero_rgb(i), (low << 16) | 0x1100 | high);
        assert_eq!(entries.rgba(i), [i, 0x11, 255 - i, 0xff]);
        assert_eq!(entries.entry(i), low | 0x1100 | (high << 16));
        assert_eq!(quads.zero_rgb(i), low | 0x1100 | (high << 16));
        assert_eq!(quads.rgba(i), [255 - i, 0x11, i, 0xff]);
    }
}

fn one_pixel(index: u8, palette: Palette) -> Shown {
    Shown {
        width: 1,
        height: 1,
        pitch: 4,
        bits: 8,
        pixels: vec![index, 0, 0, 0],
        palette,
    }
}

/// The page's read once a frame, the last present wins, a dropped
/// present a DEBUG line; no new one reads false and leaves the bytes.
#[test]
fn page_read_once_last_wins_drop_logged() {
    let page = Page::new();
    let mut palette = Palette::black();
    palette.set_quads(1, &[0x0001_0203, 0x0004_0506]);
    let mut into = [0_u8; 4];
    assert!(!page.read(&mut into));
    assert_eq!(page.size(), (0, 0));
    let lines = debug_lines(|| {
        page.present(&one_pixel(1, palette.clone()));
        page.present(&one_pixel(2, palette.clone()));
    });
    assert_eq!(lines, ["draw.drop n=1"]);
    assert_eq!(page.size(), (1, 1));
    assert!(page.read(&mut into));
    assert_eq!(into, [4, 5, 6, 0xff]);
    into = [9; 4];
    assert!(!page.read(&mut into));
    assert_eq!(into, [9; 4]);
}

/// A 2 by 2 picture, its rows 3 bytes apart: a row's last byte is padding, so
/// a read that keeps it shears the row after.
fn two_by_two() -> Shown {
    let mut palette = Palette::black();
    palette.0[1] = 0x11_0000;
    palette.0[2] = 0x22_0000;
    palette.0[3] = 0x33_0000;
    palette.0[4] = 0x44_0000;
    Shown {
        width: 2,
        height: 2,
        pitch: 3,
        bits: 8,
        pixels: vec![1, 2, 9, 3, 4, 9],
        palette,
    }
}

#[test]
fn a_wider_taller_window_shows_the_picture_at_its_corner_the_rest_black() {
    let mut into = [0xdead_beef_u32; 12];
    two_by_two().to_zero_rgb(&mut into, 4);
    assert_eq!(
        into,
        [
            0x11_0000, 0x22_0000, 0, 0, //
            0x33_0000, 0x44_0000, 0, 0, //
            0, 0, 0, 0,
        ]
    );
}

#[test]
fn a_narrower_shorter_window_cuts_the_picture_never_shears_it() {
    let mut into = [0xdead_beef_u32; 1];
    two_by_two().to_zero_rgb(&mut into, 1);
    assert_eq!(into, [0x11_0000]);

    let mut narrow = [0xdead_beef_u32; 2];
    two_by_two().to_zero_rgb(&mut narrow, 1);
    assert_eq!(narrow, [0x11_0000, 0x33_0000]);
}

/// A picture each of whose pixels differs in colour from its 8 neighbours,
/// none black, its rows 3 bytes of padding apart: a block drawn out of place,
/// a black word left inside the box, or a sheared row each shows.
fn patterned(width: u32, height: u32) -> Shown {
    let mut palette = Palette::black();
    for (index, entry) in (0_u32..).zip(palette.0.iter_mut()) {
        *entry = 0x80_0000 | (index * 0x101);
    }
    let pitch = width + 3;
    let pixels = (0..height)
        .flat_map(|y| {
            (0..pitch).map(move |x| {
                if x < width {
                    (x + 3 * y).to_le_bytes()[0]
                } else {
                    0xee
                }
            })
        })
        .collect();
    Shown {
        width,
        height,
        pitch,
        bits: 8,
        pixels,
        palette,
    }
}

#[test]
fn a_640_by_480_picture_on_2560_by_1440_is_3_by_3_blocks_centred_black_around() {
    let shown = patterned(640, 480);
    let mut into = vec![0xdead_beef_u32; 2560 * 1440];
    let fit = shown.to_zero_rgb_scaled(&mut into, 2560, Scale::Whole);
    assert_eq!(
        fit,
        Some(Fit {
            factor: 3,
            x: 320,
            y: 0
        })
    );
    for (y, line) in (0_u32..).zip(into.chunks_exact(2560)) {
        for (x, word) in (0_u32..).zip(line) {
            let want = if (320..2240).contains(&x) {
                let at = (y / 3) * shown.pitch + (x - 320) / 3;
                shown.palette.zero_rgb(shown.pixels[at as usize])
            } else {
                0
            };
            assert_eq!(*word, want, "x {x} y {y}");
        }
    }
}

/// An odd strip's extra pixel goes right and below; the words past the last
/// whole row are 0.
#[test]
fn an_odd_strip_puts_its_extra_pixel_right_and_below() {
    let mut into = [0xdead_beef_u32; 7 * 5 + 2];
    let fit = two_by_two().to_zero_rgb_scaled(&mut into, 7, Scale::Whole);
    assert_eq!(
        fit,
        Some(Fit {
            factor: 2,
            x: 1,
            y: 0
        })
    );
    let (a, b, c, d) = (0x11_0000, 0x22_0000, 0x33_0000, 0x44_0000);
    assert_eq!(
        into,
        [
            0, a, a, b, b, 0, 0, //
            0, a, a, b, b, 0, 0, //
            0, c, c, d, d, 0, 0, //
            0, c, c, d, d, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, //
            0, 0,
        ]
    );
}

#[test]
fn a_surface_the_pictures_size_gets_the_corner_fills_words() {
    let shown = patterned(640, 480);
    let mut scaled = vec![0xdead_beef_u32; 640 * 480];
    let mut corner = scaled.clone();
    let fit = shown.to_zero_rgb_scaled(&mut scaled, 640, Scale::Whole);
    shown.to_zero_rgb(&mut corner, 640);
    assert_eq!(
        fit,
        Some(Fit {
            factor: 1,
            x: 0,
            y: 0
        })
    );
    assert!(scaled == corner);
}

/// Narrower, shorter, or both: no whole factor fits, so the corner fill's
/// crop; and the corner asked for on a larger surface.
#[test]
fn a_smaller_surface_or_the_corner_asked_gets_the_corner_fills_words() {
    let shown = patterned(640, 480);
    let cases = [
        (639, 480, Scale::Whole),
        (640, 479, Scale::Whole),
        (639, 479, Scale::Whole),
        (2560, 1440, Scale::Corner),
    ];
    for (width, height, scale) in cases {
        let mut scaled = vec![0xdead_beef_u32; width * height];
        let mut corner = scaled.clone();
        let fit = shown.to_zero_rgb_scaled(&mut scaled, u32::try_from(width).unwrap(), scale);
        shown.to_zero_rgb(&mut corner, u32::try_from(width).unwrap());
        assert_eq!(fit, None, "{width} by {height}");
        assert!(scaled == corner, "{width} by {height}");
    }
}

/// A back that sizes its own words, on an inside the picture's own size, one
/// narrower or shorter, one of no size, or one whose size is not known: the
/// corner fill's words at the picture's own width and height, every word,
/// whatever the words held before.
#[test]
fn a_sized_paint_on_the_pictures_size_or_smaller_is_the_corner_fill() {
    let shown = patterned(640, 480);
    let mut corner = vec![0_u32; 640 * 480];
    shown.to_zero_rgb(&mut corner, 640);
    let own = Some(Fit {
        factor: 1,
        x: 0,
        y: 0,
    });
    let cases = [
        (Some((640, 480)), own),
        (Some((639, 480)), None),
        (Some((640, 479)), None),
        (Some((0, 0)), None),
        (None, None),
    ];
    for (inside, fit) in cases {
        for before in [7, 1440 * 1080] {
            let mut words = vec![0xdead_beef_u32; before];
            let painted = shown.to_zero_rgb_sized(&mut words, inside);
            let want = Painted {
                width: 640,
                height: 480,
                fit,
            };
            assert_eq!(painted, want, "{inside:?} after {before}");
            assert!(words == corner, "{inside:?} after {before}");
        }
    }
}

/// On a larger inside, the sizes a larger screen meets: the inside's words,
/// the whole factor's fill, the fit [`Fit::whole`]'s.
#[test]
fn a_sized_paint_on_a_larger_inside_is_the_whole_factor_fill() {
    let shown = patterned(640, 480);
    let sizes = [
        (641, 480),
        (800, 600),
        (1280, 960),
        (1280, 1080),
        (1440, 1080),
        (1920, 1080),
        (2560, 1440),
    ];
    for (width, height) in sizes {
        let mut words = Vec::new();
        let painted = shown.to_zero_rgb_sized(&mut words, Some((width, height)));
        let mut scaled = vec![0xdead_beef_u32; width as usize * height as usize];
        let fit = shown.to_zero_rgb_scaled(&mut scaled, width, Scale::Whole);
        assert_eq!(
            fit,
            Fit::whole((640, 480), (width, height)),
            "{width} by {height}"
        );
        let want = Painted { width, height, fit };
        assert_eq!(painted, want, "{width} by {height}");
        assert!(words == scaled, "{width} by {height}");
    }
    let mut words = Vec::new();
    let painted = shown.to_zero_rgb_sized(&mut words, Some((1440, 1080)));
    let two = Fit {
        factor: 2,
        x: 80,
        y: 60,
    };
    assert_eq!(painted.fit, Some(two));
}

/// Where the whole factor's box lands at 0,0, a cornered paint at the same
/// factor is the whole factor's fill, every word, whatever the words held.
#[test]
fn a_cornered_paint_where_the_whole_fit_is_at_0_0_is_the_whole_fill() {
    let shown = patterned(640, 480);
    let mut words = vec![0xdead_beef_u32; 7];
    let painted = shown.to_zero_rgb_cornered(&mut words, (1280, 960), 2);
    let mut scaled = vec![0xdead_beef_u32; 1280 * 960];
    let fit = shown.to_zero_rgb_scaled(&mut scaled, 1280, Scale::Whole);
    let two = Fit {
        factor: 2,
        x: 0,
        y: 0,
    };
    assert_eq!(fit, Some(two));
    let want = Painted {
        width: 1280,
        height: 960,
        fit,
    };
    assert_eq!(painted, want);
    assert!(words == scaled);
}

/// At factor 1 on a surface smaller than the picture: the corner fill's
/// words cropped to the surface.
#[test]
fn a_cornered_paint_at_1_on_a_smaller_surface_is_the_corner_fill_cropped() {
    let shown = patterned(640, 480);
    let mut corner = vec![0_u32; 640 * 480];
    shown.to_zero_rgb(&mut corner, 640);
    let one = Some(Fit {
        factor: 1,
        x: 0,
        y: 0,
    });
    for (width, height) in [(320, 200), (639, 480), (640, 479), (1, 1)] {
        let mut words = vec![0xdead_beef_u32; 1440 * 1080];
        let painted = shown.to_zero_rgb_cornered(&mut words, (width, height), 1);
        let want = Painted {
            width,
            height,
            fit: one,
        };
        assert_eq!(painted, want, "{width} by {height}");
        let cropped: Vec<u32> = corner
            .chunks_exact(640)
            .take(height as usize)
            .flat_map(|row| &row[..width as usize])
            .copied()
            .collect();
        assert!(words == cropped, "{width} by {height}");
    }
}

/// A framed inside of 640x400 at factor 2: the whole factor's 1280x960
/// fill cropped to it, so each 2x2 block one colour and the picture's top
/// left 320x200 shown; a surface wider and taller than the picture at the
/// factor keeps 0 past it.
#[test]
fn a_cornered_paint_at_2_shows_the_top_left_in_2_by_2_blocks() {
    let shown = patterned(640, 480);
    let mut whole = vec![0_u32; 1280 * 960];
    shown.to_zero_rgb_scaled(&mut whole, 1280, Scale::Whole);
    let mut words = Vec::new();
    let painted = shown.to_zero_rgb_cornered(&mut words, (640, 400), 2);
    assert_eq!((painted.width, painted.height), (640, 400));
    for y in 0..400 {
        for x in 0..640 {
            let word = words[y * 640 + x];
            assert_eq!(word, whole[y * 1280 + x], "{x},{y}");
            assert_eq!(word, words[(y & !1) * 640 + (x & !1)], "{x},{y}");
        }
    }
    let small = patterned(320, 200);
    let mut fill = vec![0_u32; 640 * 400];
    small.to_zero_rgb_scaled(&mut fill, 640, Scale::Whole);
    small.to_zero_rgb_cornered(&mut words, (700, 450), 2);
    for y in 0..450 {
        for x in 0..700 {
            let want = if x < 640 && y < 400 {
                fill[y * 640 + x]
            } else {
                0
            };
            assert_eq!(words[y * 700 + x], want, "{x},{y}");
        }
    }
}

#[test]
fn a_new_screen_is_all_index_0_and_a_wild_size_leaves_the_old() {
    let (easel, _) = rig();
    easel.with_screen(|screen| screen.pixels.fill(7));
    assert!(easel.resize_screen(320, 200));
    let shown = easel.shown();
    assert_eq!((shown.width, shown.height, shown.pitch), (320, 200, 320));
    assert!(shown.pixels.iter().all(|index| *index == 0));
    assert!(!easel.resize_screen(0x8000_0000, 0x8000_0000));
    assert_eq!(easel.shown().width, 320);
}

/// No copy: the pixels' address moves with them, what a flip's next `Lock` reads.
#[test]
fn a_swap_moves_the_pixels_and_their_address() {
    let (easel, _) = rig();
    assert!(easel.resize_screen(4, 2));
    let buffer = easel::Buffer::new(4, 2, false);
    let bitmap = easel.create_bitmap(buffer);
    easel.with_buffer(bitmap, |buffer| buffer.pixels.fill(9));
    let screen = easel.with_screen(|screen| screen.address());
    let kept = easel.with_buffer(bitmap, |buffer| buffer.address());
    assert!(easel.swap_screen(bitmap));
    assert_eq!(easel.shown().pixels[0], 9);
    assert_eq!(
        easel.with_screen(|screen| screen.address()),
        kept.expect("the bitmap")
    );
    assert_eq!(
        easel.with_buffer(bitmap, |buffer| buffer.address()),
        Some(screen)
    );
    let other = easel.create_bitmap(easel::Buffer::new(8, 2, false));
    assert!(!easel.swap_screen(other), "another shape moves nothing");
    assert!(!easel.swap_screen(0x7777), "no such bitmap");
    assert_eq!(easel.shown().pixels[0], 9);
}

#[test]
fn a_shown_palette_is_the_colours_and_what_a_blit_reads_through() {
    let (easel, _) = rig();
    let palette = easel.create_palette(&[0xff]);
    assert!(easel.show_palette(palette));
    assert_eq!(easel.shown().palette.zero_rgb(0), 0xff_0000);
    assert!(!easel.show_palette(0x7777));
    let dc = easel.window_context(0);
    let memory = easel.memory_context();
    let bitmap = easel.create_bitmap(easel::Buffer::new(4, 2, false));
    easel.select(memory, bitmap);
    let whole = Area::new(0, 0, 4, 2);
    assert_eq!(easel.blit(dc, whole, memory, whole), Some(()));
    assert_eq!(
        easel.shown().palette.zero_rgb(0),
        0xff_0000,
        "the realized colours"
    );
}

/// The pointer's fit is the picture's: on each size these tests draw at, and
/// on four common screens, a pointer over a rectangle the picture's size is
/// placed by the fit the picture is drawn at.
#[test]
fn the_pointers_fit_is_the_pictures_on_every_size_drawn() {
    let cases = [
        ((640, 480), (2560, 1440)),
        ((2, 2), (7, 5)),
        ((640, 480), (640, 480)),
        ((640, 480), (639, 480)),
        ((640, 480), (640, 479)),
        ((640, 480), (639, 479)),
        ((640, 480), (1920, 1080)),
        ((640, 480), (1280, 1024)),
        ((640, 480), (800, 600)),
    ];
    for (picture, surface) in cases {
        let (width, height): (u32, u32) = picture;
        let rect = window::Rect::sized(
            0,
            0,
            i32::try_from(width).expect("a test size fits"),
            i32::try_from(height).expect("a test size fits"),
        );
        assert_eq!(
            window::PointerFit::new(rect, surface).fit(),
            Fit::whole(picture, surface),
            "{picture:?} on {surface:?}"
        );
    }
}

/// A 16-bit screen: each pixel a word, the pitch twice the width, read 5-6-5
/// by every conversion, the palette never read.
#[test]
fn a_16_bit_screen_reads_its_words_as_five_six_five() {
    let (easel, _) = rig();
    assert!(easel.resize_screen_bits(3, 2, 16));
    easel.with_screen(|screen| {
        assert_eq!((screen.bits, screen.pitch), (16, 8));
        let words = [
            (0, 0xf800_u16),
            (2, 0x07e0),
            (4, 0x001f),
            (8, 0xffff),
            (12, 0x8410),
        ];
        for (at, word) in words {
            screen.pixels[at..at + 2].copy_from_slice(&word.to_le_bytes());
        }
    });
    let shown = easel.shown();
    assert_eq!(shown.bits, 16);
    let (red, green, blue) = (0x00ff_0000, 0x0000_ff00, 0x0000_00ff);
    let mut words = [7; 6];
    shown.to_zero_rgb(&mut words, 3);
    assert_eq!(words, [red, green, blue, 0x00ff_ffff, 0, 0x0084_8284]);
    let mut bytes = [0; 24];
    shown.to_rgba(&mut bytes);
    assert_eq!(bytes[..4], [0xff, 0, 0, 0xff]);
    assert_eq!(bytes[20..], [0x84, 0x82, 0x84, 0xff]);
    let mut cornered = Vec::new();
    shown.to_zero_rgb_cornered(&mut cornered, (6, 4), 2);
    assert_eq!(cornered[..6], [red, red, green, green, blue, blue]);
    let mut scaled = [0; 24];
    assert!(
        shown
            .to_zero_rgb_scaled(&mut scaled, 6, Scale::Whole)
            .is_some()
    );
    assert_eq!(scaled[..], cornered[..]);
}

/// A depth but 8 or 16 is refused, the screen as it was; GDI's blit onto a
/// 16-bit screen lands nothing and answers `None`.
#[test]
fn a_depth_but_8_or_16_is_refused_and_gdi_blits_8_bits_alone() {
    let (easel, _) = rig();
    assert!(!easel.resize_screen_bits(4, 2, 24));
    assert_eq!(easel.shown().bits, 8);
    assert!(easel.resize_screen_bits(4, 2, 16));
    let bitmap = easel.create_bitmap(easel::Buffer::new(4, 2, false));
    let from = easel.memory_context();
    let _ = easel.select(from, bitmap);
    let whole = Area::new(0, 0, 4, 2);
    assert_eq!(
        easel.blit(easel.window_context(0), whole, from, whole),
        None
    );
}

/// An 8-by-8 top-down 8-bit section's header.
const SMALL: Header = Header([0x28, 8, 0xffff_fff8, 0x8_0001, 0, 0, 0, 0, 0, 0]);

/// A memory context holding an 8-by-8 section whose table is black, white
/// and red, every pixel red; the context and the section.
fn small_section(
    easel: &Easel<Page>,
    front: &Front<'_, Page, Desk<Host>>,
    window_dc: u32,
) -> (u32, u32) {
    let memory = front.create_compatible_dc(window_dc);
    let mut bits = 0;
    let table = [0, 0x00ff_ffff, 0x00ff_0000];
    let section = front.create_dib_section(window_dc, 0, 0, 0, SMALL, &table, &mut bits);
    let _ = front.select_object(memory, section);
    easel.with_buffer(section, |buffer| buffer.pixels.fill(2));
    (memory, section)
}

/// `CreateDCA` serves the driver `DISPLAY`, case ignored, a context on the
/// whole screen that draws as `GetDC`'s for window 0 does; any other driver
/// or a null one answers 0. Read from the callers' code: the game file
/// names `DISPLAY` and 3 nulls.
#[test]
fn create_dc_serves_the_display_alone() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let mut dc = 0;
    let lines = debug_lines(|| dc = front.create_dc(Some(b"DISPLAY\0junk"), [0; 3]));
    assert_ne!(dc, 0);
    assert_eq!(
        lines,
        [format!(
            "imp.call c=GDI32!CreateDCA a=0,0,0 s=DISPLAY v={dc:x} by=draw"
        )]
    );
    assert_ne!(front.create_dc(Some(b"display"), [0; 3]), 0);
    assert_eq!(front.create_dc(Some(b"WINSPOOL"), [0; 3]), 0);
    assert_eq!(front.create_dc(None, [0; 3]), 0);
    assert_eq!(front.rectangle(dc, [0, 0, 2, 2]), 1);
    assert_eq!(front.delete_dc(dc), 1);
}

/// `SetMapMode` answers the mode before, `MM_TEXT` for a fresh context; a
/// mode past 8, 0 and no context answer 0 and set nothing.
#[test]
fn set_map_mode_answers_the_mode_before() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let dc = front.get_dc(WINDOW);
    let mut answer = 0;
    let lines = debug_lines(|| answer = front.set_map_mode(dc, 8));
    assert_eq!(answer, 1);
    assert_eq!(
        lines,
        [format!(
            "imp.call c=GDI32!SetMapMode a={dc:x},8 v=1 by=draw"
        )]
    );
    assert_eq!(front.set_map_mode(dc, 9), 0);
    assert_eq!(front.set_map_mode(dc, 0), 0);
    assert_eq!(front.set_map_mode(dc, 1), 8);
    assert_eq!(front.set_map_mode(dc + 99, 1), 0);
}

/// `Rectangle` edges its box in the pen and fills it with the brush, right
/// and bottom left out; the null pen draws the inside one narrower and
/// shorter; a fresh context's pen is black and its brush white, at 16 bits
/// as at 8. Read from Microsoft's description: no run reached it.
#[test]
fn rectangle_edges_with_the_pen_and_fills_with_the_brush() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let window_dc = front.get_dc(WINDOW);
    let (memory, section) = small_section(&easel, &front, window_dc);
    let fill_red = || easel.with_buffer(section, |buffer| buffer.pixels.fill(2));
    let _ = front.select_object(memory, front.get_stock_object(4));
    assert_eq!(front.select_object(memory, front.get_stock_object(6)), 0x87);
    let mut answer = 0;
    let lines = debug_lines(|| answer = front.rectangle(memory, [1, 1, 5, 4]));
    assert_eq!(answer, 1);
    assert_eq!(
        lines,
        [format!(
            "imp.call c=GDI32!Rectangle a={memory:x},1,1,5,4 v=1 by=draw"
        )]
    );
    let at = |x, y| easel.with_buffer(section, |buffer| buffer.pixel(x, y));
    assert_eq!(
        [at(0, 0), at(1, 1), at(4, 3), at(2, 2), at(5, 1), at(1, 4)],
        [Some(2), Some(1), Some(1), Some(0), Some(2), Some(2)]
    );
    fill_red();
    assert_eq!(front.select_object(memory, front.get_stock_object(8)), 0x86);
    assert_eq!(front.rectangle(memory, [5, 4, 1, 1]), 1);
    assert_eq!(
        [at(1, 1), at(3, 2), at(4, 1), at(1, 3)],
        [Some(0), Some(0), Some(2), Some(2)]
    );
    assert_eq!(front.rectangle(memory + 99, [0, 0, 1, 1]), 0);
    assert!(easel.resize_screen_bits(4, 3, 16));
    assert_eq!(front.rectangle(window_dc, [0, 0, 4, 3]), 1);
    let word = |x: usize, y: usize| {
        easel.with_screen(|screen| {
            let at = y * screen.pitch as usize + 2 * x;
            u16::from_le_bytes([screen.pixels[at], screen.pixels[at + 1]])
        })
    };
    assert_eq!(
        [word(0, 0), word(1, 1), word(2, 1), word(3, 2)],
        [0, 0xffff, 0xffff, 0]
    );
}

/// `SetPixel` answers the colour the pixel now reads: at 16 bits each part
/// cut to 5-6-5 and widened again, which `GetPixel` reads back and a second
/// `SetPixel` of it writes the same word; at 8 bits the nearest entry. A
/// pixel outside answers `CLR_INVALID`, each. Read from Microsoft's
/// description: no run reached it.
#[test]
fn set_pixel_answers_what_get_pixel_reads_at_either_depth() {
    let (easel, desk) = rig();
    let front = Front::new(&ROW, &easel, &desk);
    let window_dc = front.get_dc(WINDOW);
    let (memory, _) = small_section(&easel, &front, window_dc);
    assert_eq!(front.get_pixel(memory, 0, 0), 0x0000_00ff);
    assert_eq!(front.set_pixel(memory, 1, 1, 0x00f0_f0f0), 0x00ff_ffff);
    assert_eq!(front.get_pixel(memory, 1, 1), 0x00ff_ffff);
    assert_eq!(front.get_pixel(memory, 8, 0), 0xffff_ffff);
    assert!(easel.resize_screen_bits(4, 3, 16));
    let mut answer = 0;
    let lines = debug_lines(|| answer = front.set_pixel(window_dc, 0, 0, 0x00ff_8040));
    assert_eq!(answer, 0x00ff_8242);
    assert_eq!(
        lines,
        [format!(
            "imp.call c=GDI32!SetPixel a={window_dc:x},0,0,ff8040 v=ff8242 by=draw"
        )]
    );
    let word = easel.with_screen(|screen| u16::from_le_bytes([screen.pixels[0], screen.pixels[1]]));
    assert_eq!(word, 0x441f);
    assert_eq!(front.get_pixel(window_dc, 0, 0), 0x00ff_8242);
    assert_eq!(front.set_pixel(window_dc, 0, 0, 0x00ff_8242), 0x00ff_8242);
    assert_eq!(
        easel.with_screen(|screen| u16::from_le_bytes([screen.pixels[0], screen.pixels[1]])),
        0x441f
    );
    assert_eq!(front.set_pixel(window_dc, 4, 0, 0), 0xffff_ffff);
    assert_eq!(front.get_pixel(window_dc, 0xffff_ffff, 0), 0xffff_ffff);
    assert_eq!(front.get_pixel(window_dc + 99, 0, 0), 0xffff_ffff);
}
