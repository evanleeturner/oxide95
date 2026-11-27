// SPDX-License-Identifier: MIT
//! The fronts on the page's back, on the host. The trace's replay is a game's
//! and lives in its rows crate; these hold what no run shows, pixels above all,
//! since the kept trace's flips are of a black screen: they are planted here, and
//! each test's doc says when an answer is the reading of a caller's code.
use core::mem::{offset_of, size_of};

use draw::easel::Easel;
use draw::page::Page;
use window::desk::Desk;
use window::page::Page as Host;

use crate::com::{
    Asked, Com, Interface, Object2Table, ObjectTable, PaletteTable, SurfaceTable, sdk_offset,
};
use crate::sdk::{
    DD_OK, DDBLT_COLORFILL, DDBLT_DEPTHFILL, DDBLT_ROP, DDBLT_WAIT, DDBLTFAST_WAIT,
    DDERR_CANNOTATTACHSURFACE, DDERR_CANNOTDETACHSURFACE, DDERR_DCALREADYCREATED,
    DDERR_INVALIDMODE, DDERR_INVALIDOBJECT, DDERR_INVALIDPARAMS, DDERR_INVALIDPIXELFORMAT,
    DDERR_NOTFLIPPABLE, DDERR_NOTFOUND, DDERR_OUTOFMEMORY, DDERR_SURFACEALREADYATTACHED,
    DDERR_UNSUPPORTED, DDPF_ALPHAPIXELS, DDPF_PALETTEINDEXED8, DDPF_RGB, DDSCAPS_BACKBUFFER,
    DDSCAPS_FLIP, DDSCAPS_SYSTEMMEMORY, DDSCAPS_VIDEOMEMORY, DDSCAPS_ZBUFFER, DESC_BACK_COUNT,
    DESC_BYTES, DESC_CAPS, DESC_FLAGS, DESC_FORMAT_ALPHA, DESC_FORMAT_BITS, DESC_FORMAT_FLAGS,
    DESC_FORMAT_RED, DESC_FORMAT_SIZE, DESC_HEIGHT, DESC_PITCH, DESC_SIZE, DESC_SURFACE,
    DESC_WIDTH, DESC_WORDS, DESC_Z_DEPTH, Desc, E_NOINTERFACE, FORMAT_WORDS, FX_COLOUR, FX_ROP,
    FX_WORDS, IID_IDIRECTDRAW2, SRCCOPY,
};
use crate::surfaces::{MONITOR_HZ, Masks, Surfaces, VIDEO_MEMORY};
use crate::table::Row;
use crate::test_log::debug_lines;

static ROW: Row = Row {
    file: "test",
    levels: &[0x51, 8],
    modes: &[(320, 200, 8), (64, 32, 8), (64, 32, 16)],
    refused: DDERR_INVALIDMODE,
    chain: 2,
    palette_flags: 0x44,
};

type Rig = Surfaces<'static, &'static Page, Desk<Host>>;

struct Parts {
    page: &'static Page,
    easel: &'static Easel<&'static Page>,
    surfaces: Rig,
}

fn parts() -> Parts {
    let page: &'static Page = Box::leak(Box::new(Page::new()));
    let easel: &'static Easel<&'static Page> = Box::leak(Box::new(Easel::new(page, 64, 32)));
    let desk: &'static Desk<Host> = Box::leak(Box::new(Desk::new(Host::new(64, 32))));
    Parts {
        page,
        easel,
        surfaces: Surfaces::new(&ROW, easel, desk),
    }
}

/// The description a chain's caller writes, `count` backs.
fn chain_desc(count: u32) -> Desc {
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = 0x20;
    desc[DESC_BACK_COUNT] = count;
    desc[DESC_CAPS] = 0x218;
    desc
}

/// The primary and its first back, the route a caller takes.
fn chain(surfaces: &Rig) -> (u32, u32) {
    let (mut primary, mut back) = (0, 0);
    assert_eq!(surfaces.create_surface(&chain_desc(2), &mut primary), DD_OK);
    assert_eq!(
        surfaces.get_attached_surface(primary, DDSCAPS_BACKBUFFER, &mut back),
        DD_OK
    );
    (primary, back)
}

fn plant(surfaces: &Rig, surface: u32, index: u8) {
    surfaces
        .with_surface(surface, |buffer| buffer.pixels.fill(index))
        .expect("invariant: the surface is live");
}

fn shown(parts: &Parts) -> u8 {
    parts.easel.shown().pixels[0]
}

/// 32 fronts, the crate's doc naming them.
#[test]
fn every_name_placed_in_the_crate_doc() {
    let doc = include_str!("lib.rs");
    for name in [
        "DirectDrawCreate",
        "AddAttachedSurface",
        "DeleteAttachedSurface",
        "SetCooperativeLevel",
        "SetDisplayMode",
        "GetCaps",
        "CreateSurface",
        "CreatePalette",
        "RestoreDisplayMode",
        "SetEntries",
        "GetAttachedSurface",
        "GetSurfaceDesc",
        "`Lock`",
        "`Unlock`",
        "`IsLost`",
        "`Restore`",
        "`Flip`",
        "`Blt`",
        "`BltFast`",
        "`SetPalette`",
        "`Release`",
        "FlipToGDISurface",
        "`GetDC`",
        "`ReleaseDC`",
        "GetMonitorFrequency",
        "GetVerticalBlankStatus",
        "GetPixelFormat",
        "IDirectDraw2",
        "GetAvailableVidMem",
    ] {
        assert!(doc.contains(name), "{name}");
    }
}

/// A slot's function, by its arguments, `this` counted.
trait Arguments {
    const COUNT: usize;
}

macro_rules! arguments {
    ($count:literal: $($a:ident),*) => {
        impl<R, $($a),*> Arguments for unsafe extern "system" fn($($a),*) -> R {
            const COUNT: usize = $count;
        }
    };
}
arguments!(1: A);
arguments!(2: A, C);
arguments!(3: A, C, D);
arguments!(4: A, C, D, E);
arguments!(5: A, C, D, E, F);
arguments!(6: A, C, D, E, F, G);

fn count<T, F: Arguments>(_: fn(&T) -> &F) -> usize {
    F::COUNT
}

macro_rules! slots {
    ($table:ident: $($field:ident $offset:literal $arguments:literal,)*) => {
        let mut seen = 0;
        $(
            assert_eq!(
                sdk_offset(offset_of!($table<(), ()>, $field)),
                $offset,
                stringify!($field)
            );
            assert_eq!(
                count(|table: &$table<(), ()>| &table.$field),
                $arguments,
                stringify!($field)
            );
            seen += 1;
        )*
        assert_eq!(size_of::<$table<(), ()>>(), seen * size_of::<usize>());
    };
}

/// All 90 of `ddraw.h`, the literal `s4-ddraw-h.txt` read from the header, and
/// `IDirectDraw2`'s 24 read from Wine's: each slot's offset and its
/// arguments, `this` counted, so `stdcall` pops right.
#[test]
fn every_slot_stands_at_its_sdk_offset_with_its_arguments() {
    assert_eq!(offset_of!(Interface<(), ()>, table), 0);
    slots!(ObjectTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, compact 0x0c 1,
        create_clipper 0x10 4, create_palette 0x14 5, create_surface 0x18 4,
        duplicate_surface 0x1c 3, enum_display_modes 0x20 5, enum_surfaces 0x24 5,
        flip_to_gdi_surface 0x28 1, get_caps 0x2c 3, get_display_mode 0x30 2,
        get_four_cc_codes 0x34 3, get_gdi_surface 0x38 2, get_monitor_frequency 0x3c 2,
        get_scan_line 0x40 2, get_vertical_blank_status 0x44 2, initialize 0x48 2,
        restore_display_mode 0x4c 1, set_cooperative_level 0x50 3, set_display_mode 0x54 4,
        wait_for_vertical_blank 0x58 3,
    );
    slots!(Object2Table:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, compact 0x0c 1,
        create_clipper 0x10 4, create_palette 0x14 5, create_surface 0x18 4,
        duplicate_surface 0x1c 3, enum_display_modes 0x20 5, enum_surfaces 0x24 5,
        flip_to_gdi_surface 0x28 1, get_caps 0x2c 3, get_display_mode 0x30 2,
        get_four_cc_codes 0x34 3, get_gdi_surface 0x38 2, get_monitor_frequency 0x3c 2,
        get_scan_line 0x40 2, get_vertical_blank_status 0x44 2, initialize 0x48 2,
        restore_display_mode 0x4c 1, set_cooperative_level 0x50 3, set_display_mode 0x54 6,
        wait_for_vertical_blank 0x58 3, get_available_vid_mem 0x5c 4,
    );
    slots!(SurfaceTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, add_attached_surface 0x0c 2,
        add_overlay_dirty_rect 0x10 2, blt 0x14 6, blt_batch 0x18 4, blt_fast 0x1c 6,
        delete_attached_surface 0x20 3, enum_attached_surfaces 0x24 3,
        enum_overlay_z_orders 0x28 4, flip 0x2c 3, get_attached_surface 0x30 3,
        get_blt_status 0x34 2, get_caps 0x38 2, get_clipper 0x3c 2, get_color_key 0x40 3,
        get_dc 0x44 2, get_flip_status 0x48 2, get_overlay_position 0x4c 3, get_palette 0x50 2,
        get_pixel_format 0x54 2, get_surface_desc 0x58 2, initialize 0x5c 3, is_lost 0x60 1,
        lock 0x64 5, release_dc 0x68 2, restore 0x6c 1, set_clipper 0x70 2, set_color_key 0x74 3,
        set_overlay_position 0x78 3, set_palette 0x7c 2, unlock 0x80 2, update_overlay 0x84 6,
        update_overlay_display 0x88 2, update_overlay_z_order 0x8c 3,
    );
    slots!(PaletteTable:
        query_interface 0x00 3, add_ref 0x04 1, release 0x08 1, get_caps 0x0c 2,
        get_entries 0x10 5, initialize 0x14 4, set_entries 0x18 5,
    );
}

/// 3 flips of planted bytes: each back moves up, the primary's old pixels go to
/// the last, and the back's address cycles as the trace's 3 did.
#[test]
fn flips_turn_the_chain_and_the_lock_address_cycles() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let lock = || {
        let mut desc = [0; DESC_WORDS];
        assert_eq!(surfaces.lock(back, None, &mut desc, 1), DD_OK);
        desc[DESC_SURFACE]
    };
    let first = lock();
    plant(surfaces, back, 0x22);
    assert_eq!(surfaces.flip(primary, 0, 1), DD_OK);
    assert_eq!(shown(&parts), 0x22);
    let second = lock();
    plant(surfaces, back, 0x33);
    assert_eq!(surfaces.flip(primary, 0, 1), DD_OK);
    assert_eq!(shown(&parts), 0x33);
    let third = lock();
    assert_eq!(surfaces.flip(primary, 0, 1), DD_OK);
    assert_eq!(shown(&parts), 0);
    assert_eq!(lock(), first);
    assert_eq!(surfaces.flip(primary, 0, 1), DD_OK);
    assert_eq!(shown(&parts), 0x22);
    assert_eq!(lock(), second);
    assert_ne!(first, second);
    assert_ne!(second, third);
    assert_ne!(first, third);
}

/// The game file's `Flip(primary, third, 1)`, no run reaching it: with an override
/// the two swap alone, so two flips put them back.
#[test]
fn a_flip_with_an_override_swaps_the_two_alone() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    plant(surfaces, back, 0x22);
    assert_eq!(surfaces.flip(primary, back, 1), DD_OK);
    assert_eq!(shown(&parts), 0x22);
    assert_eq!(surfaces.flip(primary, back, 1), DD_OK);
    assert_eq!(shown(&parts), 0);
    assert_eq!(surfaces.flip(primary, primary, 1), DDERR_INVALIDPARAMS);
    assert_eq!(surfaces.flip(back, 0, 1), DDERR_NOTFLIPPABLE);
    assert_eq!(surfaces.flip(99, 0, 1), DDERR_INVALIDOBJECT);
}

/// The last flip wins and a present no one read is a `draw.drop` line: a flip
/// never waits for the page.
#[test]
fn the_last_flip_wins_and_a_dropped_flip_is_a_line() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let mut palette = 0;
    let mut entries = [0_u32; 256];
    entries[0x22] = 0x00ff_0000;
    entries[0x33] = 0x0000_00ff;
    assert_eq!(surfaces.create_palette(0x44, &entries, &mut palette), DD_OK);
    assert_eq!(surfaces.set_palette(primary, palette), DD_OK);
    plant(surfaces, back, 0x22);
    let lines = debug_lines(|| {
        assert_eq!(surfaces.flip(primary, 0, 1), DD_OK);
        plant(surfaces, back, 0x33);
        assert_eq!(surfaces.flip(primary, 0, 1), DD_OK);
    });
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("draw.drop"))
            .count(),
        2
    );
    let mut rgba = [0_u8; 4];
    assert!(parts.page.read(&mut rgba));
    assert_eq!(
        rgba,
        [0xff, 0, 0, 0xff],
        "0x33's entry, red in the low byte"
    );
    assert!(!parts.page.read(&mut rgba));
}

/// A fade flips nothing, so `SetEntries` on the primary's palette shows and
/// presents, and one on a palette no primary holds does neither.
#[test]
fn set_entries_presents_on_the_primarys_palette_alone() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, _) = chain(surfaces);
    let (mut attached, mut other) = (0, 0);
    assert_eq!(
        surfaces.create_palette(0x44, &[0; 256], &mut attached),
        DD_OK
    );
    assert_eq!(surfaces.create_palette(0x44, &[0; 256], &mut other), DD_OK);
    assert_eq!(surfaces.set_palette(primary, attached), DD_OK);
    let mut rgba = [0_u8; 4];
    assert!(parts.page.read(&mut rgba), "SetPalette itself presents");
    assert_eq!(surfaces.set_entries(other, 0, 0, &[0xff]), DD_OK);
    assert!(!parts.page.read(&mut rgba));
    assert_eq!(surfaces.set_entries(attached, 0, 0, &[0xff]), DD_OK);
    assert!(parts.page.read(&mut rgba));
    assert_eq!(rgba, [0xff, 0, 0, 0xff]);
    assert_eq!(
        surfaces.set_entries(0x7777, 0, 0, &[0xff]),
        DDERR_INVALIDOBJECT
    );
}

/// The trace's two fills: `(0,0)-(320,200)` is the whole, `(0,0)-(319,199)` leaves
/// the last row and column: right and bottom are exclusive.
#[test]
fn a_fill_writes_the_low_byte_over_the_rect_right_and_bottom_exclusive() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (_, back) = chain(surfaces);
    assert_eq!(
        surfaces.blt(
            back,
            Some([0, 0, 63, 31]),
            (0, None),
            0x0100_0400,
            0xabcd,
            0
        ),
        DD_OK
    );
    surfaces.with_surface(back, |buffer| {
        assert_eq!(buffer.pixel(0, 0), 0xcd);
        assert_eq!(buffer.pixel(62, 30), 0xcd);
        assert_eq!(buffer.pixel(63, 30), 0);
        assert_eq!(buffer.pixel(62, 31), 0);
    });
    assert_eq!(
        surfaces.blt(back, None, (0, None), DDBLT_COLORFILL, 7, 0),
        DD_OK
    );
    surfaces.with_surface(back, |buffer| assert_eq!(buffer.pixel(63, 31), 7));
    assert_eq!(
        surfaces.blt(
            back,
            Some([-9, -9, 900, 900]),
            (0, None),
            DDBLT_COLORFILL,
            8,
            0
        ),
        DD_OK,
        "a wild rectangle lands what fits"
    );
    assert_eq!(
        surfaces.blt(back, None, (0, None), 0x800, 0, 0),
        DDERR_UNSUPPORTED
    );
}

/// A fill or a copy onto the primary presents; onto a back it does not.
#[test]
fn a_blt_onto_the_primary_presents_and_a_copy_lands() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let mut rgba = [0_u8; 4];
    assert_eq!(
        surfaces.blt(back, None, (0, None), DDBLT_COLORFILL, 5, 0),
        DD_OK
    );
    assert!(!parts.page.read(&mut rgba));
    let whole = [0, 0, 64, 32];
    assert_eq!(
        surfaces.blt(primary, Some(whole), (back, Some(whole)), DDBLT_WAIT, 0, 0),
        DD_OK
    );
    assert!(parts.page.read(&mut rgba));
    assert_eq!(shown(&parts), 5);
    assert_eq!(
        surfaces.blt(primary, None, (99, None), DDBLT_WAIT, 0, 0),
        DDERR_INVALIDOBJECT
    );
}

/// An off-screen surface as the game asks for one, `CreateSurface
/// a=7,1e0,280,1,40` (caps, height and width; `DDSCAPS_OFFSCREENPLAIN`), at the
/// rig's 64 by 32.
fn off_screen(surfaces: &Rig) -> u32 {
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = 7;
    desc[DESC_WIDTH] = 64;
    desc[DESC_HEIGHT] = 32;
    desc[DESC_CAPS] = 0x40;
    let mut surface = 0;
    assert_eq!(surfaces.create_surface(&desc, &mut surface), DD_OK);
    surface
}

/// `surface` filled by two colour fills, its left half `left`, its right `right`.
fn two_halves(surfaces: &Rig, surface: u32, (left, right): (u32, u32)) {
    for (rect, colour) in [([0, 0, 32, 32], left), ([32, 0, 64, 32], right)] {
        let answer = surfaces.blt(surface, Some(rect), (0, None), DDBLT_COLORFILL, colour, 0);
        assert_eq!(answer, DD_OK);
    }
}

fn bytes(surfaces: &Rig, surface: u32) -> Vec<u8> {
    surfaces
        .with_surface(surface, |buffer| buffer.pixels.clone())
        .expect("invariant: the surface is live")
}

/// A game's copy each frame, as its run's lines hold it: `Blt` of a 16-bit
/// off-screen surface onto the back, `DDBLT_ROP | DDBLT_WAIT` with `SRCCOPY`,
/// once refused every frame; it lands the source's words byte for byte.
#[test]
fn a_16_bit_srccopy_lands_byte_for_byte() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    assert_eq!(surfaces.set_display_mode(64, 32, 16), DD_OK);
    let (_, back) = chain(surfaces);
    let source = off_screen(surfaces);
    two_halves(surfaces, source, (0xf800, 0x07e0));
    let copied = surfaces.blt(
        back,
        None,
        (source, None),
        DDBLT_ROP | DDBLT_WAIT,
        0,
        SRCCOPY,
    );
    assert_eq!(copied, DD_OK);
    let (from, onto) = (bytes(surfaces, source), bytes(surfaces, back));
    assert_eq!(onto, from, "byte for byte");
    assert_eq!(
        [onto[0], onto[1], onto[126], onto[127]],
        [0x00, 0xf8, 0xe0, 0x07],
        "two distinct words, low byte first"
    );
}

/// At 8 bits `SRCCOPY` is the plain copy: the same indexes land either way.
#[test]
fn an_8_bit_srccopy_is_the_plain_copy() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (_, back) = chain(surfaces);
    let source = off_screen(surfaces);
    two_halves(surfaces, source, (3, 9));
    let plain = surfaces.blt(back, None, (source, None), DDBLT_WAIT, 0, 0);
    assert_eq!(plain, DD_OK);
    let plain = bytes(surfaces, back);
    assert_eq!([plain[0], plain[63]], [3, 9]);
    plant(surfaces, back, 0);
    let by_rop = surfaces.blt(
        back,
        None,
        (source, None),
        DDBLT_ROP | DDBLT_WAIT,
        0,
        SRCCOPY,
    );
    assert_eq!(by_rop, DD_OK);
    assert_eq!(bytes(surfaces, back), plain);
}

/// A raster operation but `SRCCOPY`, `SRCPAINT` and `BLACKNESS` here, is
/// refused at both depths and lands nothing.
#[test]
fn a_rop_but_srccopy_is_refused_at_both_depths() {
    for bits in [8, 16] {
        let parts = parts();
        let surfaces = &parts.surfaces;
        assert_eq!(surfaces.set_display_mode(64, 32, bits), DD_OK);
        let (_, back) = chain(surfaces);
        let source = off_screen(surfaces);
        two_halves(surfaces, source, (3, 9));
        for rop in [0x00ee_0086, 0x42] {
            let flags = DDBLT_ROP | DDBLT_WAIT;
            let answer = surfaces.blt(back, None, (source, None), flags, 0, rop);
            assert_eq!(answer, DDERR_UNSUPPORTED, "{bits} bits, {rop:#x}");
            let untouched = bytes(surfaces, back).iter().all(|&byte| byte == 0);
            assert!(untouched, "{bits} bits, {rop:#x}");
        }
    }
}

/// The slot a port calls, `0x14`, reads `dwROP` at byte 8 under `DDBLT_ROP`:
/// `SRCCOPY` copies, `SRCPAINT` and no `DDBLTFX` at all are refused.
#[test]
#[expect(unsafe_code, reason = "calling a table as a program does")]
fn the_blt_slot_reads_the_rop() {
    type Create = unsafe extern "system" fn(This, *const Desc, *mut This, u32) -> u32;
    type Attached = unsafe extern "system" fn(This, *const u32, *mut This) -> u32;
    type Blt = unsafe extern "system" fn(
        This,
        *const [i32; 4],
        This,
        *const [i32; 4],
        u32,
        *const [u32; FX_WORDS],
    ) -> u32;
    let (_, object) = com();
    // SAFETY: as `a_program_walks_the_tables`: each `transmute` gives a slot the
    // type `ddraw.h` declares; each pointer handed is this test's own, alive
    // across its call.
    unsafe {
        let create: Create = core::mem::transmute(slot(object, 0x18));
        let mut primary: This = core::ptr::null_mut();
        let desc = chain_desc(2);
        assert_eq!(create(object, &raw const desc, &raw mut primary, 0), DD_OK);
        let attached: Attached = core::mem::transmute(slot(primary, 0x30));
        let mut back: This = core::ptr::null_mut();
        let caps = DDSCAPS_BACKBUFFER;
        assert_eq!(attached(primary, &raw const caps, &raw mut back), DD_OK);
        let blt: Blt = core::mem::transmute(slot(back, 0x14));
        let flags = DDBLT_ROP | DDBLT_WAIT;
        let mut fx = [0_u32; FX_WORDS];
        fx[0] = 100;
        let mut answers = Vec::new();
        for rop in [SRCCOPY, 0x00ee_0086] {
            fx[FX_ROP] = rop;
            let null = core::ptr::null();
            answers.push(blt(back, null, primary, null, flags, &raw const fx));
        }
        let null = core::ptr::null();
        answers.push(blt(back, null, primary, null, flags, null.cast()));
        assert_eq!(answers, [DD_OK, DDERR_UNSUPPORTED, DDERR_UNSUPPORTED]);
    }
}

/// The trace's 1,626 `BltFast`s are all of the back onto itself, nothing and 0.
#[test]
fn blt_fast_onto_itself_is_nothing_and_elsewhere_copies() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    plant(surfaces, back, 9);
    let mut rgba = [0_u8; 4];
    assert_eq!(
        surfaces.blt_fast((back, 0, 0), back, None, DDBLTFAST_WAIT),
        DD_OK
    );
    assert!(!parts.page.read(&mut rgba));
    assert_eq!(shown(&parts), 0);
    let rect = Some([0, 0, 4, 4]);
    assert_eq!(
        surfaces.blt_fast((primary, 0, 0), back, rect, DDBLTFAST_WAIT),
        DD_OK
    );
    assert!(parts.page.read(&mut rgba));
    assert_eq!(shown(&parts), 9);
    assert_eq!(parts.easel.shown().pixels[4], 0, "unscaled, 4 wide");
    assert_eq!(
        surfaces.blt_fast((primary, 0, 0), back, None, 1),
        DDERR_UNSUPPORTED
    );
    assert_eq!(
        surfaces.blt_fast((primary, 0, 0), 99, None, 0),
        DDERR_INVALIDOBJECT
    );
}

/// `Lock`'s two fields, what its callers read; the rest of the record untouched.
#[test]
fn lock_writes_the_pointer_and_the_pitch_and_leaves_the_rest() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (_, back) = chain(surfaces);
    let mut desc = [0x5a5a_5a5a; DESC_WORDS];
    assert_eq!(surfaces.lock(back, None, &mut desc, 1), DD_OK);
    assert_eq!(desc[DESC_PITCH], 64);
    assert_ne!(desc[DESC_SURFACE], 0);
    assert_eq!(desc[DESC_WIDTH], 0x5a5a_5a5a);
    assert_eq!(surfaces.unlock(back), DD_OK);
    assert_eq!(
        surfaces.lock(back, Some([0; 4]), &mut desc, 1),
        DDERR_UNSUPPORTED
    );
    assert_eq!(surfaces.lock(99, None, &mut desc, 1), DDERR_INVALIDOBJECT);
    assert_eq!(surfaces.unlock(99), DDERR_INVALIDOBJECT);
}

/// What `GetSurfaceDesc`'s one reader takes, the pitch, and the rest as `ddraw.h`.
#[test]
fn surface_desc_answers_the_shape() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let mut desc = [0; DESC_WORDS];
    assert_eq!(
        surfaces.get_surface_desc(back, &mut desc),
        DDERR_INVALIDPARAMS
    );
    desc[DESC_SIZE] = DESC_BYTES;
    assert_eq!(surfaces.get_surface_desc(back, &mut desc), DD_OK);
    assert_eq!(desc[DESC_PITCH], 64);
    assert_eq!((desc[DESC_WIDTH], desc[DESC_HEIGHT]), (64, 32));
    assert_eq!(desc[DESC_FORMAT_BITS], 8);
    assert_eq!(desc[DESC_CAPS], 0x81c, "Wine's own line for this surface");
    assert_eq!(surfaces.get_surface_desc(primary, &mut desc), DD_OK);
    assert_eq!(desc[DESC_BACK_COUNT], 2);
    assert_eq!(desc[DESC_CAPS], 0x238);
    assert_eq!(
        surfaces.get_surface_desc(99, &mut desc),
        DDERR_INVALIDOBJECT
    );
}

/// `GetCaps`' caller refuses the bank-switched bit: it stays clear, the size left.
#[test]
fn get_caps_clears_dw_caps_and_leaves_the_size() {
    let parts = parts();
    let mut driver = [0xac, u32::MAX];
    assert_eq!(parts.surfaces.get_caps(Some(&mut driver), None), DD_OK);
    assert_eq!(driver, [0xac, 0]);
}

/// A number no row holds is refused, the caller's own error path.
#[test]
fn what_no_row_holds_is_refused() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    assert_eq!(surfaces.set_cooperative_level(1, 0x51), DD_OK);
    assert_eq!(surfaces.set_cooperative_level(1, 8), DD_OK);
    assert_eq!(surfaces.set_cooperative_level(1, 9), DDERR_INVALIDPARAMS);
    assert_eq!(surfaces.set_display_mode(320, 200, 8), DD_OK);
    assert_eq!(parts.easel.shown().width, 320);
    assert_eq!(surfaces.set_display_mode(320, 200, 16), DDERR_INVALIDMODE);
    assert_eq!(surfaces.set_display_mode(321, 200, 8), DDERR_INVALIDMODE);
    assert_eq!(
        parts.easel.shown().width,
        320,
        "a refused mode leaves the screen"
    );
    let mut out = 0x77;
    assert_eq!(
        surfaces.create_surface(&chain_desc(3), &mut out),
        DDERR_OUTOFMEMORY
    );
    let mut wrong = chain_desc(2);
    wrong[DESC_SIZE] = 1;
    assert_eq!(
        surfaces.create_surface(&wrong, &mut out),
        DDERR_INVALIDPARAMS
    );
    assert_eq!(surfaces.create_palette(0, &[], &mut out), DDERR_UNSUPPORTED);
    assert_eq!(out, 0x77, "a refusal writes nothing");
    assert_eq!(
        surfaces.get_attached_surface(1, 0x40, &mut out),
        DDERR_NOTFOUND
    );
}

/// Both caps answer the one surface, its count 2 then 3, the trace's lines; the
/// primary's one `Release` to 0 frees the chain, and its palette keeps a count of
/// 1, the trace's `decreasing refcount to 1`.
#[test]
fn a_chain_answers_one_surface_and_goes_with_its_primary() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let mut again = 0;
    assert_eq!(
        surfaces.get_attached_surface(primary, DDSCAPS_FLIP, &mut again),
        DD_OK
    );
    assert_eq!(again, back);
    let mut palette = 0;
    assert_eq!(
        surfaces.create_palette(0x44, &[0; 256], &mut palette),
        DD_OK
    );
    assert_eq!(surfaces.set_palette(primary, palette), DD_OK);
    assert_eq!(surfaces.release_surface(back), 2, "a back never goes alone");
    assert!(surfaces.with_surface(back, |_| ()).is_some());
    assert_eq!(surfaces.release_surface(primary), 0);
    assert!(surfaces.with_surface(back, |_| ()).is_none());
    assert!(surfaces.with_surface(primary, |_| ()).is_none());
    assert_eq!(surfaces.release_palette(palette), 0);
    assert_eq!(surfaces.release_surface(primary), 0, "no such answers 0");
}

/// A plain surface, a caller's own buffer in a mode other than 320 by 200: the
/// reading of the callers, no run reaching it.
#[test]
fn a_plain_surface_is_sized_by_its_description_and_goes_alone() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = 6;
    desc[DESC_WIDTH] = 16;
    desc[DESC_HEIGHT] = 8;
    desc[DESC_CAPS] = 0x840;
    let mut plain = 0;
    assert_eq!(surfaces.create_surface(&desc, &mut plain), DD_OK);
    surfaces.with_surface(plain, |buffer| assert_eq!(buffer.pixels.len(), 16 * 8));
    assert_eq!(surfaces.release_surface(plain), 0);
    assert!(surfaces.with_surface(plain, |_| ()).is_none());
    desc[DESC_FLAGS] = 0;
    assert_eq!(
        surfaces.create_surface(&desc, &mut plain),
        DDERR_INVALIDPARAMS
    );
}

/// The object's `Release` to 0 takes everything; the reading of its callers.
#[test]
fn the_objects_release_frees_all() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    assert_eq!(surfaces.direct_draw_create(0, 0), DD_OK);
    let (primary, _) = chain(surfaces);
    let mut palette = 0;
    assert_eq!(
        surfaces.create_palette(0x44, &[0; 256], &mut palette),
        DD_OK
    );
    assert_eq!(surfaces.restore_display_mode(), DD_OK);
    assert_eq!(surfaces.is_lost(primary), DD_OK);
    assert_eq!(surfaces.restore(primary), DD_OK);
    assert_eq!(surfaces.release(), 0);
    assert!(surfaces.with_surface(primary, |_| ()).is_none());
    assert_eq!(
        surfaces.set_entries(palette, 0, 0, &[0]),
        DDERR_INVALIDOBJECT
    );
}

/// One `imp.call` line a call, an interface's name in `c`; a palette's entries on
/// `draw.table` lines, 16 to a line.
#[test]
fn each_call_writes_one_line_as_interface_name() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let lines = debug_lines(|| {
        let _ = surfaces.direct_draw_create(0, 0);
        let _ = surfaces.set_display_mode(320, 200, 8);
        let _ = surfaces.is_lost(9);
        let _ = surfaces.restore_display_mode();
    });
    assert_eq!(
        lines,
        [
            "imp.call c=DDRAW!DirectDrawCreate a=0,0 v=0 by=draw-surfaces",
            "imp.call c=IDirectDraw::SetDisplayMode a=140,c8,8 v=0 by=draw-surfaces",
            "imp.call c=IDirectDrawSurface::IsLost a=9 v=0 by=draw-surfaces",
            "imp.call c=IDirectDraw::RestoreDisplayMode v=0 by=draw-surfaces",
        ]
    );
    let mut palette = 0;
    let lines = debug_lines(|| {
        let _ = surfaces.create_palette(0x44, &[1; 17], &mut palette);
    });
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        format!("imp.call c=IDirectDraw::CreatePalette a=44 o={palette:x} v=0 by=draw-surfaces")
    );
    assert!(lines[2].starts_with("draw.table c=IDirectDraw::CreatePalette i=10 a=1"));
}

type ComRig = Com<&'static Page, Desk<Host>>;
type This = *mut Interface<&'static Page, Desk<Host>>;

#[expect(unsafe_code, reason = "the created word is this test's own")]
fn com() -> (&'static ComRig, This) {
    let parts = parts();
    let com: &'static ComRig = Box::leak(Box::new(Com::new(parts.surfaces)));
    let mut object: This = core::ptr::null_mut();
    // SAFETY: `object` is this test's own word.
    let answer = unsafe { com.direct_draw_create(0, &raw mut object, 0) };
    assert_eq!(answer, DD_OK);
    (com, object)
}

/// The word at `offset` of `this`'s table: what a port reads as `*(*obj + off)`,
/// on the host's own slot size.
///
/// # Safety
/// `this` is live and its table holds that slot.
#[expect(unsafe_code, reason = "reading a table as a program does")]
unsafe fn slot(this: This, offset: usize) -> usize {
    // SAFETY: by this function's contract.
    unsafe {
        let table = (*this).table.cast::<usize>();
        *table.add(offset / 4)
    }
}

thread_local! {
    /// The windows and flags [`levelled`] was handed, in order.
    static LEVELLED: core::cell::RefCell<Vec<(u32, u32)>> =
        const { core::cell::RefCell::new(Vec::new()) };
    /// The windows and modes [`moded`] was handed, in order.
    static MODED: core::cell::RefCell<Vec<(u32, u32, u32, u32)>> =
        const { core::cell::RefCell::new(Vec::new()) };
}

/// A program's level: keeps what it is handed.
fn levelled(window: u32, flags: u32) {
    LEVELLED.with(|kept| kept.borrow_mut().push((window, flags)));
}

/// A level a row holds that holds both full-screen and exclusive runs the
/// program's level once, with its window, before answering 0; a level a row
/// holds that is not both, and one no row holds, never run it.
#[test]
#[expect(unsafe_code, reason = "calling a table as a program does")]
fn a_full_screen_level_runs_the_programs_level_first() {
    type SetLevel = unsafe extern "system" fn(This, u32, u32) -> u32;
    let parts = parts();
    let com: &'static ComRig = Box::leak(Box::new(Com::with_level(parts.surfaces, levelled)));
    let mut object: This = core::ptr::null_mut();
    // SAFETY: `object` is this test's own word, and the slot has the type
    // `ddraw.h` declares, which
    // `every_slot_stands_at_its_sdk_offset_with_its_arguments` holds.
    let answers = unsafe {
        assert_eq!(com.direct_draw_create(0, &raw mut object, 0), DD_OK);
        let level: SetLevel = core::mem::transmute(slot(object, 0x50));
        [
            level(object, 7, 0x51),
            level(object, 7, 8),
            level(object, 7, 0x11),
        ]
    };
    assert_eq!(answers, [DD_OK, DD_OK, DDERR_INVALIDPARAMS]);
    assert_eq!(LEVELLED.with(|kept| kept.borrow().clone()), [(7, 0x51)]);
}

/// A program's mode: keeps what it is handed.
fn moded(window: u32, width: u32, height: u32, bits: u32) {
    MODED.with(|kept| kept.borrow_mut().push((window, width, height, bits)));
}

/// A mode set while a full-screen exclusive level holds a window runs the
/// program's mode once, with that window and the mode; a mode before any
/// level, one refused, and one after a level that does not take never run
/// it.
#[test]
#[expect(unsafe_code, reason = "calling a table as a program does")]
fn a_mode_under_a_taking_level_runs_the_programs_mode() {
    type SetLevel = unsafe extern "system" fn(This, u32, u32) -> u32;
    type SetMode = unsafe extern "system" fn(This, u32, u32, u32) -> u32;
    let parts = parts();
    let com: &'static ComRig = Box::leak(Box::new(Com::new(parts.surfaces).with_mode(moded)));
    let mut object: This = core::ptr::null_mut();
    // SAFETY: `object` is this test's own word, and the slots have the types
    // `ddraw.h` declares, which
    // `every_slot_stands_at_its_sdk_offset_with_its_arguments` holds.
    let answers = unsafe {
        assert_eq!(com.direct_draw_create(0, &raw mut object, 0), DD_OK);
        let level: SetLevel = core::mem::transmute(slot(object, 0x50));
        let mode: SetMode = core::mem::transmute(slot(object, 0x54));
        [
            mode(object, 320, 200, 8),
            level(object, 7, 0x51),
            mode(object, 321, 200, 8),
            mode(object, 64, 32, 16),
            level(object, 7, 8),
            mode(object, 320, 200, 8),
        ]
    };
    assert_eq!(
        answers,
        [DD_OK, DD_OK, DDERR_INVALIDMODE, DD_OK, DD_OK, DD_OK]
    );
    assert_eq!(MODED.with(|kept| kept.borrow().clone()), [(7, 64, 32, 16)]);
}

/// A slot called through the raw table, the object first, as a port calls it: the
/// init and a frame of the trace, through the tables alone.
#[test]
#[expect(unsafe_code, reason = "calling a table as a program does")]
fn a_program_walks_the_tables() {
    type Create = unsafe extern "system" fn(This, *const Desc, *mut This, u32) -> u32;
    type Attached = unsafe extern "system" fn(This, *const u32, *mut This) -> u32;
    type Lost = unsafe extern "system" fn(This) -> u32;
    type Fill = unsafe extern "system" fn(
        This,
        *const [i32; 4],
        This,
        *const [i32; 4],
        u32,
        *const [u32; FX_WORDS],
    ) -> u32;
    type Lock = unsafe extern "system" fn(This, *const [i32; 4], *mut Desc, u32, u32) -> u32;
    type Unlock = unsafe extern "system" fn(This, u32) -> u32;
    type Flip = unsafe extern "system" fn(This, This, u32) -> u32;
    type NewPalette = unsafe extern "system" fn(This, u32, *const u32, *mut This, u32) -> u32;
    type SetPalette = unsafe extern "system" fn(This, This) -> u32;
    type Entries = unsafe extern "system" fn(This, u32, u32, u32, *const u32) -> u32;
    type GetDc = unsafe extern "system" fn(This, *mut u32) -> u32;
    type ReleaseDc = unsafe extern "system" fn(This, u32) -> u32;
    let (com, object) = com();
    // SAFETY: each `transmute` gives a slot the type `ddraw.h` declares, which
    // `every_slot_stands_at_its_sdk_offset_with_its_arguments` holds; each pointer
    // handed is this test's own, alive across its call.
    unsafe {
        let create: Create = core::mem::transmute(slot(object, 0x18));
        let mut primary: This = core::ptr::null_mut();
        let desc = chain_desc(2);
        assert_eq!(create(object, &raw const desc, &raw mut primary, 0), DD_OK);
        let attached: Attached = core::mem::transmute(slot(primary, 0x30));
        let (mut back, mut again): (This, This) = (core::ptr::null_mut(), core::ptr::null_mut());
        let caps = [DDSCAPS_BACKBUFFER, DDSCAPS_FLIP];
        assert_eq!(attached(primary, &raw const caps[0], &raw mut back), DD_OK);
        assert_eq!(attached(primary, &raw const caps[1], &raw mut again), DD_OK);
        assert_eq!(back, again, "both caps answer the one interface");
        assert_ne!(back, primary);
        let lost: Lost = core::mem::transmute(slot(primary, 0x60));
        assert_eq!(lost(primary), DD_OK);
        let fill: Fill = core::mem::transmute(slot(back, 0x14));
        let mut fx = [0_u32; FX_WORDS];
        fx[0] = 100;
        fx[FX_COLOUR] = 0x42;
        let rect = [0, 0, 64, 32];
        assert_eq!(
            fill(
                back,
                &raw const rect,
                core::ptr::null_mut(),
                core::ptr::null(),
                0x0100_0400,
                &raw const fx
            ),
            DD_OK
        );
        let lock: Lock = core::mem::transmute(slot(back, 0x64));
        let mut locked = [0; DESC_WORDS];
        assert_eq!(lock(back, core::ptr::null(), &raw mut locked, 1, 0), DD_OK);
        assert_eq!(locked[DESC_PITCH], 64);
        let unlock: Unlock = core::mem::transmute(slot(back, 0x80));
        assert_eq!(unlock(back, locked[DESC_SURFACE]), DD_OK);
        let flip: Flip = core::mem::transmute(slot(primary, 0x2c));
        assert_eq!(flip(primary, core::ptr::null_mut(), 1), DD_OK);
        let new_palette: NewPalette = core::mem::transmute(slot(object, 0x14));
        let entries = [0_u32; 256];
        let mut palette: This = core::ptr::null_mut();
        assert_eq!(
            new_palette(object, 0x44, entries.as_ptr(), &raw mut palette, 0),
            DD_OK
        );
        let set_palette: SetPalette = core::mem::transmute(slot(primary, 0x7c));
        assert_eq!(set_palette(primary, palette), DD_OK);
        let set_entries: Entries = core::mem::transmute(slot(palette, 0x18));
        let colours = [0x0000_00ff_u32; 256];
        assert_eq!(set_entries(palette, 0, 0, 256, colours.as_ptr()), DD_OK);
        // `GetDC` and `ReleaseDC` as a font maker calls them, a null place
        // refused; the palette's own `AddRef` a stub, never null.
        let get_dc: GetDc = core::mem::transmute(slot(primary, 0x44));
        let release_dc: ReleaseDc = core::mem::transmute(slot(primary, 0x68));
        let mut dc = 0;
        assert_eq!(get_dc(primary, core::ptr::null_mut()), DDERR_INVALIDPARAMS);
        assert_eq!(get_dc(primary, &raw mut dc), DD_OK);
        assert_ne!(dc, 0);
        assert_eq!(release_dc(primary, dc), DD_OK);
        let mut answer = 0;
        let add_ref: Lost = core::mem::transmute(slot(palette, 0x04));
        let lines = debug_lines(|| answer = add_ref(palette));
        assert_eq!(answer, DDERR_UNSUPPORTED);
        assert_eq!(lines, ["surfaces.absent c=IDirectDrawPalette i=4"]);
        let compact: Lost = core::mem::transmute(slot(object, 0x0c));
        let lines = debug_lines(|| answer = compact(object));
        assert_eq!(answer, DDERR_UNSUPPORTED);
        assert_eq!(lines, ["surfaces.absent c=IDirectDraw i=c"]);
        let release: Lost = core::mem::transmute(slot(primary, 0x08));
        assert_eq!(release(primary), 0);
    }
    assert!(com.surfaces().with_surface(1, |_| ()).is_none());
}

/// A row with no modes: the number it answers is its own, the screen stays.
static NO_MODES: Row = Row {
    file: "test",
    levels: &[0x51],
    modes: &[],
    refused: DDERR_UNSUPPORTED,
    chain: 2,
    palette_flags: 0x44,
};

#[test]
fn a_row_names_its_own_refusal() {
    let page: &'static Page = Box::leak(Box::new(Page::new()));
    let easel: &'static Easel<&'static Page> = Box::leak(Box::new(Easel::new(page, 64, 32)));
    let desk: &'static Desk<Host> = Box::leak(Box::new(Desk::new(Host::new(64, 32))));
    let surfaces = Surfaces::new(&NO_MODES, easel, desk);
    assert_eq!(surfaces.set_display_mode(320, 200, 8), DDERR_UNSUPPORTED);
    assert_eq!(easel.shown().width, 64, "a refused mode leaves the screen");
}

/// A 16-bit mode: the screen and the surfaces made after it are 16 bits, the
/// pitch twice the width, the format 5-6-5 with no palette; a colour fill
/// writes the colour's low word; a `BltFast` copy and a `Blt` copy between
/// 16-bit surfaces land.
#[test]
fn a_16_bit_mode_makes_16_bit_surfaces() {
    use crate::sdk::{DDBLT_COLORFILL, DDPF_RGB, DESC_FORMAT_BLUE, DESC_FORMAT_FLAGS};
    use crate::sdk::{DESC_FORMAT_GREEN, DESC_FORMAT_RED};
    let parts = parts();
    let surfaces = &parts.surfaces;
    assert_eq!(surfaces.set_display_mode(64, 32, 16), DD_OK);
    assert_eq!(parts.easel.shown().bits, 16);
    let (primary, back) = chain(surfaces);
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    assert_eq!(surfaces.get_surface_desc(back, &mut desc), DD_OK);
    assert_eq!((desc[DESC_PITCH], desc[DESC_FORMAT_BITS]), (128, 16));
    assert_eq!(desc[DESC_FORMAT_FLAGS], DDPF_RGB);
    let masks = [DESC_FORMAT_RED, DESC_FORMAT_GREEN, DESC_FORMAT_BLUE].map(|at| desc[at]);
    assert_eq!(masks, [0xf800, 0x07e0, 0x001f]);
    let filled = surfaces.blt(primary, None, (0, None), DDBLT_COLORFILL, 0x1234_07e0, 0);
    assert_eq!(filled, DD_OK);
    assert_eq!(parts.easel.shown().pixels[..4], [0xe0, 0x07, 0xe0, 0x07]);
    let fast = surfaces.blt_fast((primary, 0, 0), back, None, 0);
    assert_eq!(fast, DD_OK);
    assert_eq!(parts.easel.shown().pixels[..4], [0; 4]);
    let back_filled = surfaces.blt(back, None, (0, None), DDBLT_COLORFILL, 0xf800, 0);
    assert_eq!(back_filled, DD_OK);
    assert_eq!(surfaces.blt(primary, None, (back, None), 0, 0, 0), DD_OK);
    assert_eq!(parts.easel.shown().pixels[..4], [0x00, 0xf8, 0x00, 0xf8]);
}

/// `GetDC` lends a context on the surface's own pixels: a pixel `draw` sets
/// through it is the word `Lock` reads back, on an off-screen surface and on
/// the primary, the screen. A second `GetDC` before the `ReleaseDC` is
/// refused; a `ReleaseDC` of a context not lent is refused; a released one
/// is gone. Read from the callers' code: no run reached either.
#[test]
fn get_dc_lends_a_context_on_the_surfaces_pixels() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    assert_eq!(surfaces.set_display_mode(64, 32, 16), DD_OK);
    let (primary, _) = chain(surfaces);
    let source = off_screen(surfaces);
    let mut dc = 0;
    let lines = debug_lines(|| assert_eq!(surfaces.get_dc(source, &mut dc), DD_OK));
    assert_eq!(
        lines,
        [format!(
            "imp.call c=IDirectDrawSurface::GetDC a={source:x} o={dc:x} v=0 by=draw-surfaces"
        )]
    );
    assert_eq!(
        parts.easel.set_pixel(dc, 1, 0, 0x00ff_0000),
        Some(0x00ff_0000)
    );
    assert_eq!(bytes(surfaces, source)[2..4], [0x1f, 0x00]);
    let mut again = 7;
    assert_eq!(surfaces.get_dc(source, &mut again), DDERR_DCALREADYCREATED);
    assert_eq!(again, 7);
    assert_eq!(surfaces.release_dc(source, dc + 1), DDERR_INVALIDPARAMS);
    let lines = debug_lines(|| assert_eq!(surfaces.release_dc(source, dc), DD_OK));
    assert_eq!(
        lines,
        [format!(
            "imp.call c=IDirectDrawSurface::ReleaseDC a={source:x},{dc:x} v=0 by=draw-surfaces"
        )]
    );
    assert_eq!(
        parts.easel.set_pixel(dc, 0, 0, 0),
        None,
        "the context is gone"
    );
    assert_eq!(surfaces.release_dc(source, dc), DDERR_INVALIDPARAMS);
    let mut screen_dc = 0;
    assert_eq!(surfaces.get_dc(primary, &mut screen_dc), DD_OK);
    assert_eq!(
        parts.easel.set_pixel(screen_dc, 0, 0, 0x00ff_ffff),
        Some(0x00ff_ffff)
    );
    assert_eq!(parts.easel.shown().pixels[..2], [0xff, 0xff]);
    assert_eq!(surfaces.release_dc(primary, screen_dc), DD_OK);
    assert_eq!(surfaces.get_dc(99, &mut dc), DDERR_INVALIDOBJECT);
    assert_eq!(surfaces.release_dc(99, dc), DDERR_INVALIDOBJECT);
    assert_eq!(surfaces.get_dc(source, &mut dc), DD_OK);
    assert_eq!(
        surfaces.release_surface(source),
        0,
        "a lent context goes with its surface"
    );
}

/// The IID [`served`] answers, its first byte 0x42 and the rest 0.
static SERVED: [u8; 16] = {
    let mut iid = [0; 16];
    iid[0] = 0x42;
    iid
};

/// Another stand-in's query: it serves [`SERVED`] alone, of the object or any
/// surface, writing a word of its own.
fn served(asked: Asked, iid: &[u8; 16], out: &mut *mut core::ffi::c_void) -> Option<u32> {
    let _ = asked;
    if *iid != SERVED {
        return None;
    }
    *out = core::ptr::without_provenance_mut(0x1234);
    Some(DD_OK)
}

type Query = unsafe extern "system" fn(This, *const [u8; 16], *mut *mut core::ffi::c_void) -> u32;
type Create = unsafe extern "system" fn(This, *const Desc, *mut This, u32) -> u32;

/// With no query handed, `QueryInterface` stays absent; with one, what it serves
/// is its answer, of the object and a surface alike, and any other IID answers
/// `E_NOINTERFACE` with the word null and its line, the IID as 4 words.
#[test]
#[expect(unsafe_code, reason = "calling the tables as a program does")]
fn query_interface_hands_on_to_the_query_and_refuses_the_rest() {
    let (_, object) = com();
    let mut out: *mut core::ffi::c_void = core::ptr::null_mut();
    // SAFETY: the interface's own slot, called with this test's own words.
    unsafe {
        let query: Query = core::mem::transmute(slot(object, 0));
        let mut answer = 0;
        let lines = debug_lines(|| answer = query(object, &raw const SERVED, &raw mut out));
        assert_eq!(answer, DDERR_UNSUPPORTED);
        assert_eq!(lines, ["surfaces.absent c=IDirectDraw i=0"]);
    }

    let parts = parts();
    let com: &'static ComRig = Box::leak(Box::new(Com::new(parts.surfaces).with_query(served)));
    let mut object: This = core::ptr::null_mut();
    // SAFETY: `object` is this test's own word, and each slot is called with
    // the interface it was read from and this test's own words.
    unsafe {
        assert_eq!(com.direct_draw_create(0, &raw mut object, 0), DD_OK);
        let query: Query = core::mem::transmute(slot(object, 0));
        assert_eq!(query(object, &raw const SERVED, &raw mut out), DD_OK);
        assert_eq!(out.addr(), 0x1234);
        assert_eq!(
            query(object, core::ptr::null(), &raw mut out),
            DDERR_INVALIDPARAMS
        );
        let other = [7_u8; 16];
        let mut answer = 0;
        let lines = debug_lines(|| answer = query(object, &raw const other, &raw mut out));
        assert_eq!(answer, E_NOINTERFACE);
        assert!(out.is_null());
        assert_eq!(
            lines,
            [
                "imp.call c=IDirectDraw::QueryInterface a=7070707,7070707,7070707,7070707 v=80004002 by=draw-surfaces"
            ]
        );

        let create: Create = core::mem::transmute(slot(object, 0x18));
        let mut primary: This = core::ptr::null_mut();
        let desc = chain_desc(1);
        assert_eq!(create(object, &raw const desc, &raw mut primary, 0), DD_OK);
        let query: Query = core::mem::transmute(slot(primary, 0));
        assert_eq!(query(primary, &raw const SERVED, &raw mut out), DD_OK);
        assert_eq!(out.addr(), 0x1234);
        let lines = debug_lines(|| answer = query(primary, &raw const other, &raw mut out));
        assert_eq!(answer, E_NOINTERFACE);
        assert_eq!(
            lines,
            [
                "imp.call c=IDirectDrawSurface::QueryInterface a=2,7070707,7070707,7070707,7070707 v=80004002 by=draw-surfaces"
            ]
        );
    }
}

/// The description a 3D setup's depth buffer is made from, as its code lays
/// it: flags `0x47`, the size, `bits` deep, caps `DDSCAPS_ZBUFFER` and
/// `memory`.
fn depth_desc(bits: u32, memory: u32) -> Desc {
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = 0x47;
    desc[DESC_HEIGHT] = 32;
    desc[DESC_WIDTH] = 64;
    desc[DESC_Z_DEPTH] = bits;
    desc[DESC_CAPS] = DDSCAPS_ZBUFFER | memory;
    desc
}

/// A 16-bit depth buffer, made as a 3D setup makes it.
fn depth(surfaces: &Rig) -> u32 {
    let mut depth = 0;
    let desc = depth_desc(16, DDSCAPS_SYSTEMMEMORY);
    assert_eq!(surfaces.create_surface(&desc, &mut depth), DD_OK);
    depth
}

/// The reading of a 3D setup's code, no run reaching it: a depth buffer asked
/// 16 bits on an 8-bit screen is 16 bits, two bytes a pixel. Its description
/// answers the bits and the memory caps asked, which the setup reads back for
/// its log, and no format. 32 bits, or a depth buffer with no bits asked, is
/// refused.
#[test]
fn a_depth_buffer_is_16_bits_whatever_the_screen() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let mut depth = 0;
    let wide = depth_desc(32, DDSCAPS_SYSTEMMEMORY);
    assert_eq!(
        surfaces.create_surface(&wide, &mut depth),
        DDERR_UNSUPPORTED
    );
    let mut bitless = depth_desc(16, DDSCAPS_SYSTEMMEMORY);
    bitless[DESC_FLAGS] = 0x7;
    assert_eq!(
        surfaces.create_surface(&bitless, &mut depth),
        DDERR_INVALIDPARAMS
    );
    assert_eq!(depth, 0);
    for memory in [DDSCAPS_SYSTEMMEMORY, DDSCAPS_VIDEOMEMORY] {
        let desc = depth_desc(16, memory);
        assert_eq!(surfaces.create_surface(&desc, &mut depth), DD_OK);
        let mut described = [0; DESC_WORDS];
        described[DESC_SIZE] = DESC_BYTES;
        assert_eq!(surfaces.get_surface_desc(depth, &mut described), DD_OK);
        assert_eq!(described[DESC_FLAGS], 0x4f, "caps, size, pitch and bits");
        assert_eq!(described[DESC_Z_DEPTH], 16);
        assert_eq!(described[DESC_PITCH], 128);
        assert_eq!(described[DESC_CAPS], DDSCAPS_ZBUFFER | memory);
        assert_eq!(described[DESC_FORMAT_BITS], 0, "no format written");
        let mut locked = [0; DESC_WORDS];
        assert_eq!(surfaces.lock(depth, None, &mut locked, 0), DD_OK);
        assert_eq!(locked[DESC_PITCH], 128);
        assert_eq!(surfaces.unlock(depth), DD_OK);
        let bits = surfaces.with_surface(depth, |buffer| buffer.bits);
        assert_eq!(bits, Some(16));
    }
    assert_eq!(parts.easel.with_screen(|screen| screen.bits), 8);
}

/// The reading of a 3D setup's code and its teardown's, no run reaching
/// them: a depth buffer attached to a flip chain's back, asked back by
/// `DDSCAPS_ZBUFFER`, then parted and released. The counts: made 1, attached
/// 2, asked back 3, parted 2, released 1.
#[test]
fn a_depth_buffer_attaches_and_parts_as_a_setup_calls_it() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let depth = depth(surfaces);
    let mut asked = 0;
    let none = surfaces.get_attached_surface(back, DDSCAPS_ZBUFFER, &mut asked);
    assert_eq!(none, DDERR_NOTFOUND);
    assert_eq!(surfaces.depth_of(back), None);
    assert_eq!(surfaces.add_attached_surface(back, depth), DD_OK);
    assert_eq!(surfaces.depth_of(back), Some(depth));
    let found = surfaces.get_attached_surface(back, DDSCAPS_ZBUFFER, &mut asked);
    assert_eq!((found, asked), (DD_OK, depth));
    let mut other = 0;
    let none = surfaces.get_attached_surface(primary, DDSCAPS_ZBUFFER, &mut other);
    assert_eq!((none, other), (DDERR_NOTFOUND, 0));
    assert_eq!(surfaces.delete_attached_surface(back, 0, depth), DD_OK);
    assert_eq!(surfaces.depth_of(back), None);
    let again = surfaces.delete_attached_surface(back, 0, depth);
    assert_eq!(again, DDERR_CANNOTDETACHSURFACE);
    assert_eq!(surfaces.release_surface(depth), 1);
    assert_eq!(surfaces.release_surface(depth), 0);
    assert!(surfaces.with_surface(depth, |_| ()).is_none());
}

/// What `AddAttachedSurface` refuses, each leaving the counts: a surface onto
/// itself, a depth buffer as the one attached to, anything but a depth
/// buffer attached, no such surface, a depth buffer already on a surface
/// (Wine's), and a second onto one surface (this crate's wall).
/// `DeleteAttachedSurface` refuses none handed and one not on the surface.
#[test]
fn an_attach_this_crate_does_not_serve_is_refused() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let (depth, other) = (depth(surfaces), depth(surfaces));
    let mut plain_desc = depth_desc(16, 0);
    plain_desc[DESC_FLAGS] = 0x7;
    plain_desc[DESC_CAPS] = 0x40;
    let mut plain = 0;
    assert_eq!(surfaces.create_surface(&plain_desc, &mut plain), DD_OK);
    for (on, attached) in [(back, back), (depth, other), (back, plain)] {
        let answer = surfaces.add_attached_surface(on, attached);
        assert_eq!(answer, DDERR_CANNOTATTACHSURFACE, "{on} {attached}");
    }
    assert_eq!(surfaces.add_attached_surface(back, 99), DDERR_INVALIDOBJECT);
    assert_eq!(surfaces.add_attached_surface(back, depth), DD_OK);
    let twice = surfaces.add_attached_surface(primary, depth);
    assert_eq!(twice, DDERR_SURFACEALREADYATTACHED);
    assert_eq!(
        surfaces.add_attached_surface(back, other),
        DDERR_UNSUPPORTED
    );
    let none = surfaces.delete_attached_surface(back, 0, 0);
    assert_eq!(none, DDERR_CANNOTDETACHSURFACE);
    let elsewhere = surfaces.delete_attached_surface(primary, 0, depth);
    assert_eq!(elsewhere, DDERR_CANNOTDETACHSURFACE);
    assert_eq!(surfaces.release_surface(other), 0);
    assert_eq!(surfaces.release_surface(depth), 1);
    assert_eq!(surfaces.depth_of(back), Some(depth));
}

/// A program's own `Release` of an attached depth buffer leaves it, the
/// attachment holding a count, and its surface's going lets it go; one let
/// go a count too many leaves its surface holding none.
#[test]
fn a_release_of_either_keeps_the_other_sound() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, back) = chain(surfaces);
    let depth = depth(surfaces);
    assert_eq!(surfaces.add_attached_surface(back, depth), DD_OK);
    assert_eq!(surfaces.release_surface(depth), 1);
    assert!(surfaces.with_surface(depth, |_| ()).is_some());
    assert_eq!(surfaces.release_surface(primary), 0);
    assert!(surfaces.with_surface(back, |_| ()).is_none());
    assert!(surfaces.with_surface(depth, |_| ()).is_none());
    let (primary, back) = chain(surfaces);
    let depth = self::depth(surfaces);
    assert_eq!(surfaces.add_attached_surface(back, depth), DD_OK);
    assert_eq!(surfaces.release_surface(depth), 1);
    assert_eq!(surfaces.release_surface(depth), 0);
    assert_eq!(surfaces.depth_of(back), None);
    assert_eq!(surfaces.release_surface(primary), 0);
}

/// The reading of a 3D setup's code, through the tables as it calls them:
/// `CreateSurface` (`0x18`) of a depth buffer in video memory, the back's
/// `AddAttachedSurface` (`0x0c`), the depth buffer's `GetSurfaceDesc`
/// (`0x58`) read for its memory caps, the back's `GetAttachedSurface`
/// (`0x30`) by `DDSCAPS_ZBUFFER` answering the same interface, then the
/// teardown's `DeleteAttachedSurface` (`0x20`) and `Release` (`0x08`).
#[test]
#[expect(unsafe_code, reason = "calling a table as a program does")]
fn a_setup_attaches_its_depth_buffer_through_the_tables() {
    type Create = unsafe extern "system" fn(This, *const Desc, *mut This, u32) -> u32;
    type Attached = unsafe extern "system" fn(This, *const u32, *mut This) -> u32;
    type Attach = unsafe extern "system" fn(This, This) -> u32;
    type Describe = unsafe extern "system" fn(This, *mut Desc) -> u32;
    type Part = unsafe extern "system" fn(This, u32, This) -> u32;
    type Release = unsafe extern "system" fn(This) -> u32;
    let (_, object) = com();
    let null = core::ptr::null_mut;
    let (mut primary, mut back, mut depth, mut asked): (This, This, This, This) =
        (null(), null(), null(), null());
    let caps = [DDSCAPS_BACKBUFFER, DDSCAPS_ZBUFFER];
    // SAFETY: each `transmute` gives a slot the type `ddraw.h` declares, which
    // `every_slot_stands_at_its_sdk_offset_with_its_arguments` holds; each pointer
    // handed is this test's own, alive across its call.
    unsafe {
        let create: Create = core::mem::transmute(slot(object, 0x18));
        let desc = chain_desc(2);
        assert_eq!(create(object, &raw const desc, &raw mut primary, 0), DD_OK);
        let attached: Attached = core::mem::transmute(slot(primary, 0x30));
        assert_eq!(attached(primary, &raw const caps[0], &raw mut back), DD_OK);
        let desc = depth_desc(16, DDSCAPS_VIDEOMEMORY);
        assert_eq!(create(object, &raw const desc, &raw mut depth, 0), DD_OK);
        let attach: Attach = core::mem::transmute(slot(back, 0x0c));
        assert_eq!(attach(back, depth), DD_OK);
        let describe: Describe = core::mem::transmute(slot(depth, 0x58));
        let mut described = [0; DESC_WORDS];
        described[DESC_SIZE] = DESC_BYTES;
        assert_eq!(describe(depth, &raw mut described), DD_OK);
        assert_ne!(described[DESC_CAPS] & DDSCAPS_VIDEOMEMORY, 0);
        assert_eq!(attached(back, &raw const caps[1], &raw mut asked), DD_OK);
        assert_eq!(asked, depth, "the one interface");
        let part: Part = core::mem::transmute(slot(back, 0x20));
        assert_eq!(part(back, 0, asked), DD_OK);
        let release: Release = core::mem::transmute(slot(asked, 0x08));
        assert_eq!(release(asked), 1);
    }
}

/// `surface`'s pixels as 16-bit words, low byte first.
fn words(surfaces: &Rig, surface: u32) -> Vec<u16> {
    let pairs = bytes(surfaces, surface);
    let pairs = pairs.chunks_exact(2);
    pairs
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

/// The reading of a 3D setup's clear, no run reaching it: `Blt` of its depth
/// buffer over its view, no source, `DDBLT_DEPTHFILL | DDBLT_WAIT`, the fill
/// depth `0xffff`, or 0 under a `GREATER` compare; each word in the view
/// written whole, the rest left. A depth fill onto the back or with a
/// source, and a colour fill onto a depth buffer, are refused, as Wine's.
#[test]
fn a_depth_fill_writes_the_fill_depth_over_the_view() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (_, back) = chain(surfaces);
    let depth = depth(surfaces);
    let flags = DDBLT_DEPTHFILL | DDBLT_WAIT;
    let view = Some([8, 4, 24, 12]);
    assert_eq!(
        surfaces.blt(depth, view, (0, None), flags, 0xffff, 0),
        DD_OK
    );
    let filled = words(surfaces, depth);
    let at = |x: usize, y: usize| filled[y * 64 + x];
    assert_eq!([at(8, 4), at(23, 11)], [0xffff; 2], "the view's corners");
    let outside = [at(7, 4), at(24, 11), at(8, 3), at(8, 12)];
    assert_eq!(outside, [0; 4], "right and bottom left out");
    assert_eq!(surfaces.blt(depth, None, (0, None), flags, 0, 0), DD_OK);
    assert!(words(surfaces, depth).iter().all(|&word| word == 0));
    let colour = DDBLT_COLORFILL | DDBLT_WAIT;
    for (target, source, flags) in [(back, 0, flags), (depth, back, flags), (depth, 0, colour)] {
        let answer = surfaces.blt(target, None, (source, None), flags, 0xffff, 0);
        assert_eq!(answer, DDERR_INVALIDPARAMS, "{target} {source} {flags:#x}");
    }
    assert!(bytes(surfaces, back).iter().all(|&byte| byte == 0));
    assert!(words(surfaces, depth).iter().all(|&word| word == 0));
}

/// The reading of a 3D setup's clear through the slot it calls, `0x14`, with
/// its flags, `0x0300_0000`: the fill depth read at byte `0x50` of its
/// `DDBLTFX`, where a colour fill's colour lies (Wine's `ddraw.h`).
#[test]
#[expect(unsafe_code, reason = "calling a table as a program does")]
fn the_blt_slot_reads_the_fill_depth() {
    type Create = unsafe extern "system" fn(This, *const Desc, *mut This, u32) -> u32;
    type Blt = unsafe extern "system" fn(
        This,
        *const [i32; 4],
        This,
        *const [i32; 4],
        u32,
        *const [u32; FX_WORDS],
    ) -> u32;
    let (com, object) = com();
    let flags = DDBLT_DEPTHFILL | DDBLT_WAIT;
    assert_eq!((flags, FX_COLOUR * 4), (0x0300_0000, 0x50));
    let mut depth: This = core::ptr::null_mut();
    // SAFETY: as `a_program_walks_the_tables`: each `transmute` gives a slot the
    // type `ddraw.h` declares; each pointer handed is this test's own, alive
    // across its call.
    unsafe {
        let create: Create = core::mem::transmute(slot(object, 0x18));
        let desc = depth_desc(16, DDSCAPS_SYSTEMMEMORY);
        assert_eq!(create(object, &raw const desc, &raw mut depth, 0), DD_OK);
        let blt: Blt = core::mem::transmute(slot(depth, 0x14));
        let mut fx = [0_u32; FX_WORDS];
        fx[0] = 100;
        fx[FX_COLOUR] = 0xffff;
        let (null, none) = (core::ptr::null(), core::ptr::null_mut());
        assert_eq!(blt(depth, null, none, null, flags, &raw const fx), DD_OK);
    }
    // The rig's one surface, its first: number 1.
    let surfaces = com.surfaces();
    let filled = surfaces.with_surface(1, |buffer| buffer.pixels.iter().all(|&byte| byte == 0xff));
    assert_eq!(filled, Some(true));
}

/// 1-5-5-5 and 4-4-4-4, each with its alpha: the formats a 3D stand-in's
/// device offers its textures.
const ONE_FIVE: [u32; 4] = [0x7c00, 0x03e0, 0x001f, 0x8000];
const FOUR_FOUR: [u32; 4] = [0x0f00, 0x00f0, 0x000f, 0xf000];

/// A texture's description as a 3D upload's code lays it: flags `0x1007`
/// (caps, height, width, format), caps `DDSCAPS_TEXTURE |
/// DDSCAPS_SYSTEMMEMORY` (`0x1800`), 16-bit RGB of `masks`, the alpha under
/// `DDPF_ALPHAPIXELS` when it has one.
fn texture_desc(masks: [u32; 4]) -> Desc {
    let mut desc = [0; DESC_WORDS];
    desc[DESC_SIZE] = DESC_BYTES;
    desc[DESC_FLAGS] = 0x1007;
    desc[DESC_HEIGHT] = 32;
    desc[DESC_WIDTH] = 64;
    desc[DESC_FORMAT_SIZE] = 0x20;
    let alpha = if masks[3] == 0 { 0 } else { DDPF_ALPHAPIXELS };
    desc[DESC_FORMAT_FLAGS] = DDPF_RGB | alpha;
    desc[DESC_FORMAT_BITS] = 16;
    desc[DESC_FORMAT_RED..=DESC_FORMAT_ALPHA].copy_from_slice(&masks);
    desc[DESC_CAPS] = 0x1800;
    desc
}

/// The reading of a 3D upload's code, no run reaching it: a texture asked
/// 1-5-5-5 or 4-4-4-4 on an 8-bit screen is 16 bits of those masks; its
/// description answers them, and the second surface the upload makes from
/// that description, flags `0x1007` and caps `0x0400_5000` put back, keeps
/// them too. An 8-bit back and a depth buffer have no masks.
#[test]
fn a_texture_keeps_its_format_and_its_twin_is_made_from_it() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    for masks in [ONE_FIVE, FOUR_FOUR] {
        let [red, green, blue, alpha] = masks;
        let kept = Some(Masks {
            red,
            green,
            blue,
            alpha,
        });
        let mut texture = 0;
        let desc = texture_desc(masks);
        assert_eq!(surfaces.create_surface(&desc, &mut texture), DD_OK);
        assert_eq!(surfaces.format_of(texture), kept);
        let mut described = [0; DESC_WORDS];
        described[DESC_SIZE] = DESC_BYTES;
        assert_eq!(surfaces.get_surface_desc(texture, &mut described), DD_OK);
        let flags = described[DESC_FORMAT_FLAGS];
        assert_eq!(flags, DDPF_RGB | DDPF_ALPHAPIXELS);
        assert_eq!(described[DESC_FORMAT_BITS], 16);
        assert_eq!(described[DESC_FORMAT_RED..=DESC_FORMAT_ALPHA], masks);
        assert_eq!(described[DESC_PITCH], 128);
        described[DESC_FLAGS] = 0x1007;
        described[DESC_CAPS] = 0x0400_5000;
        let mut twin = 0;
        assert_eq!(surfaces.create_surface(&described, &mut twin), DD_OK);
        assert_eq!(surfaces.format_of(twin), kept);
    }
    let (_, back) = chain(surfaces);
    assert_eq!(surfaces.format_of(back), None, "8 bits");
    assert_eq!(surfaces.format_of(depth(surfaces)), None, "a depth buffer");
    assert_eq!(surfaces.format_of(99), None);
}

/// What `CreateSurface` keeps no format of answers `DDERR_INVALIDPIXELFORMAT`,
/// `out` left: masks sharing a bit, one past 16 bits or broken in two, no
/// blue, 24 bits, 8-bit indexes on a 16-bit screen. A copy between 1-5-5-5
/// and 5-6-5 is refused both ways and by `BltFast`, none converted, and
/// `GetDC` on a 1-5-5-5 surface is refused, `draw`'s fronts writing 5-6-5. A
/// texture asked 5-6-5 copies onto the back as any surface of the screen's.
#[test]
fn a_format_not_kept_or_a_copy_between_two_is_refused() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    assert_eq!(surfaces.set_display_mode(64, 32, 16), DD_OK);
    let mut deep = texture_desc([0xff_0000, 0xff00, 0xff, 0]);
    deep[DESC_FORMAT_BITS] = 24;
    let mut indexed = texture_desc([0; 4]);
    indexed[DESC_FORMAT_FLAGS] = DDPF_PALETTEINDEXED8 | DDPF_RGB;
    indexed[DESC_FORMAT_BITS] = 8;
    let mut out = 0;
    for desc in [
        texture_desc([0xf800, 0x0fe0, 0x001f, 0]),
        texture_desc([0x1f_0000, 0x07e0, 0x001f, 0]),
        texture_desc([0xf800, 0x07e0, 0x0011, 0]),
        texture_desc([0xf800, 0x07e0, 0, 0]),
        deep,
        indexed,
    ] {
        let answer = surfaces.create_surface(&desc, &mut out);
        assert_eq!(answer, DDERR_INVALIDPIXELFORMAT, "{:x?}", &desc[19..26]);
    }
    assert_eq!(out, 0);
    let (_, back) = chain(surfaces);
    let mut texture = 0;
    let desc = texture_desc(ONE_FIVE);
    assert_eq!(surfaces.create_surface(&desc, &mut texture), DD_OK);
    let plain = DDBLT_WAIT;
    let onto_back = surfaces.blt(back, None, (texture, None), plain, 0, 0);
    let onto_texture = surfaces.blt(texture, None, (back, None), plain, 0, 0);
    let fast = surfaces.blt_fast((back, 0, 0), texture, None, DDBLTFAST_WAIT);
    assert_eq!([onto_back, onto_texture, fast], [DDERR_UNSUPPORTED; 3]);
    let mut dc = 7;
    assert_eq!(surfaces.get_dc(texture, &mut dc), DDERR_UNSUPPORTED);
    assert_eq!(dc, 7);
    let mut screens = 0;
    let desc = texture_desc([0xf800, 0x07e0, 0x001f, 0]);
    assert_eq!(surfaces.create_surface(&desc, &mut screens), DD_OK);
    let copied = surfaces.blt(back, None, (screens, None), plain, 0, 0);
    assert_eq!(copied, DD_OK);
}

/// A slot that writes one word.
type Word = unsafe extern "system" fn(This, *mut u32) -> u32;
/// A slot that takes only `this`.
type Bare = unsafe extern "system" fn(This) -> u32;

/// The reading of a frame pacer's code, no run reaching it: it asks the
/// blank, waits while in it, then waits while out of it, and asks the rate.
/// Each wait ends at its next call, the flag turning; the rate is the fixed
/// one; a null word is refused. `FlipToGDISurface`, called before a message
/// box and at shutdown, answers 0.
#[test]
#[expect(unsafe_code, reason = "calling the tables as a program does")]
fn a_pacer_meets_each_blank_in_one_call_at_the_fixed_rate() {
    let (_, object) = com();
    // SAFETY: the interface's own slots, called with this test's own words.
    unsafe {
        let status: Word = core::mem::transmute(slot(object, 0x44));
        let rate: Word = core::mem::transmute(slot(object, 0x3c));
        let flip: Bare = core::mem::transmute(slot(object, 0x28));
        let mut blank = 7;
        let mut calls = 1;
        let mut answer = 7;
        let lines = debug_lines(|| answer = status(object, &raw mut blank));
        assert_eq!([answer, blank], [DD_OK, 1]);
        assert_eq!(
            lines,
            ["imp.call c=IDirectDraw::GetVerticalBlankStatus o=1 v=0 by=draw-surfaces"]
        );
        while blank != 0 {
            assert_eq!(status(object, &raw mut blank), DD_OK);
            calls += 1;
        }
        while blank == 0 {
            assert_eq!(status(object, &raw mut blank), DD_OK);
            calls += 1;
        }
        assert_eq!(calls, 3);
        let mut hz = 0;
        let lines = debug_lines(|| answer = rate(object, &raw mut hz));
        assert_eq!([answer, hz], [DD_OK, MONITOR_HZ]);
        assert_eq!(
            lines,
            ["imp.call c=IDirectDraw::GetMonitorFrequency o=3c v=0 by=draw-surfaces"]
        );
        assert_eq!(status(object, core::ptr::null_mut()), DDERR_INVALIDPARAMS);
        assert_eq!(rate(object, core::ptr::null_mut()), DDERR_INVALIDPARAMS);
        let lines = debug_lines(|| answer = flip(object));
        assert_eq!(answer, DD_OK);
        assert_eq!(
            lines,
            ["imp.call c=IDirectDraw::FlipToGDISurface v=0 by=draw-surfaces"]
        );
    }
}

type PixelFormat = unsafe extern "system" fn(This, *mut [u32; FORMAT_WORDS]) -> u32;

/// The reading of a movie player's code, no run reaching it: it hands a
/// format record, `dwSize` and `DDPF_RGB` set, and reads the bits and the
/// masks. The words are those `GetSurfaceDesc` writes, at 8 bits and at 16; a
/// depth buffer's and no surface's are refused, the record left; through the
/// table a null record is refused.
#[test]
#[expect(unsafe_code, reason = "calling the tables as a program does")]
fn get_pixel_format_answers_the_descriptions_own_words() {
    let parts = parts();
    let surfaces = &parts.surfaces;
    let (primary, _) = chain(surfaces);
    let mut texture = 0;
    let desc = texture_desc(ONE_FIVE);
    assert_eq!(surfaces.create_surface(&desc, &mut texture), DD_OK);
    let indexed = DDPF_PALETTEINDEXED8 | DDPF_RGB;
    for (surface, flags, bits) in [
        (primary, indexed, 8),
        (texture, DDPF_RGB | DDPF_ALPHAPIXELS, 16),
    ] {
        let mut format = [0; FORMAT_WORDS];
        format[0] = 0x20;
        format[1] = DDPF_RGB;
        assert_eq!(surfaces.get_pixel_format(surface, &mut format), DD_OK);
        let mut described = [0; DESC_WORDS];
        described[DESC_SIZE] = DESC_BYTES;
        assert_eq!(surfaces.get_surface_desc(surface, &mut described), DD_OK);
        assert_eq!(format, described[DESC_FORMAT_SIZE..DESC_CAPS]);
        assert_eq!([format[1], format[3]], [flags, bits]);
    }
    let mut format = [7; FORMAT_WORDS];
    let deep = depth(surfaces);
    assert_eq!(
        surfaces.get_pixel_format(deep, &mut format),
        DDERR_UNSUPPORTED
    );
    assert_eq!(
        surfaces.get_pixel_format(99, &mut format),
        DDERR_INVALIDOBJECT
    );
    assert_eq!(format, [7; FORMAT_WORDS]);

    let (_, object) = com();
    // SAFETY: each slot is called with the interface it was read from and
    // this test's own words.
    unsafe {
        let create: Create = core::mem::transmute(slot(object, 0x18));
        let mut primary: This = core::ptr::null_mut();
        let desc = chain_desc(1);
        assert_eq!(create(object, &raw const desc, &raw mut primary, 0), DD_OK);
        let get: PixelFormat = core::mem::transmute(slot(primary, 0x54));
        let mut format = [0; FORMAT_WORDS];
        assert_eq!(get(primary, &raw mut format), DD_OK);
        assert_eq!([format[0], format[1], format[3]], [0x20, indexed, 8]);
        assert_eq!(get(primary, core::ptr::null_mut()), DDERR_INVALIDPARAMS);
    }
}

type VidMem = unsafe extern "system" fn(This, *const u32, *mut u32, *mut u32) -> u32;
type SetMode2 = unsafe extern "system" fn(This, u32, u32, u32, u32, u32) -> u32;

/// The reading of a 3D setup's code, no run reaching it: it asks the object
/// for `IID_IDirectDraw2`, reads the texture memory through the second
/// table's `0x5c`, and releases it. The object's count goes up and back; the
/// memory is the fixed one less the 64 by 32 screen's bytes; both words null
/// are refused. A query handed does not take the IID over, and the second
/// table's `SetDisplayMode` takes 5 and answers as the object's.
#[test]
#[expect(unsafe_code, reason = "calling the tables as a program does")]
fn direct_draw2_is_answered_here_and_counts_the_video_memory() {
    let (_, object) = com();
    let mut second: This = core::ptr::null_mut();
    // SAFETY: each slot is called with the interface it was read from and
    // this test's own words.
    unsafe {
        let query: Query = core::mem::transmute(slot(object, 0));
        let mut answer = 7;
        let (iid, out) = (IID_IDIRECTDRAW2, (&raw mut second).cast());
        let lines = debug_lines(|| answer = query(object, &raw const iid, out));
        assert_eq!(answer, DD_OK);
        assert_eq!(
            lines,
            [
                "imp.call c=IDirectDraw::QueryInterface a=b3a6f3e0,11cf2b43,aa00dea2,5633b900 o=2 v=0 by=draw-surfaces"
            ]
        );
        assert!(!second.is_null());
        assert_ne!((*second).table, (*object).table);
        let available: VidMem = core::mem::transmute(slot(second, 0x5c));
        let caps = 0x1000;
        let (mut total, mut free) = (0, 0);
        assert_eq!(
            available(second, &raw const caps, &raw mut total, &raw mut free),
            DD_OK
        );
        assert_eq!([total, free], [VIDEO_MEMORY - 64 * 32; 2]);
        let none = core::ptr::null_mut();
        assert_eq!(
            available(second, &raw const caps, none, none),
            DDERR_INVALIDPARAMS
        );
        let release: Bare = core::mem::transmute(slot(second, 8));
        let lines = debug_lines(|| answer = release(second));
        assert_eq!(answer, 1);
        assert_eq!(
            lines,
            ["imp.call c=IDirectDraw2::Release v=1 by=draw-surfaces"]
        );
        let release: Bare = core::mem::transmute(slot(object, 8));
        assert_eq!(release(object), 0);
    }

    let parts = parts();
    let com: &'static ComRig = Box::leak(Box::new(Com::new(parts.surfaces).with_query(served)));
    let mut object: This = core::ptr::null_mut();
    // SAFETY: as above.
    unsafe {
        assert_eq!(com.direct_draw_create(0, &raw mut object, 0), DD_OK);
        let query: Query = core::mem::transmute(slot(object, 0));
        let mut out: *mut core::ffi::c_void = core::ptr::null_mut();
        let iid = IID_IDIRECTDRAW2;
        assert_eq!(query(object, &raw const iid, &raw mut out), DD_OK);
        assert!(!out.is_null());
        assert_ne!(out.addr(), 0x1234);
        let second: This = out.cast();
        let set: SetMode2 = core::mem::transmute(slot(second, 0x54));
        assert_eq!(set(second, 64, 32, 8, 60, 0), DD_OK);
    }
}
