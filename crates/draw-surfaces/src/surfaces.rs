// SPDX-License-Identifier: MIT
//! The portable part: one `DirectDraw` object, its surfaces and palettes, in a
//! file's 32-bit numbers over [`Easel`]. A surface is a number and a palette is
//! the easel's handle; no pointer crosses here.
//!
//! Each method writes one `imp.call` line and answers an `HRESULT`, a `Release`
//! its count. A chain's root is its primary, and the primary's pixels are the
//! easel's screen; its backs are bitmaps. A flip moves pixels, never copies them,
//! so the next `Lock` of a back answers another address, as the trace's did.
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cell::RefCell;

use draw::easel::{Area, Back, Buffer, Easel};
use draw::front::Windows;
use window::Numbers;

use crate::sdk::{
    BLUE_565, DD_OK, DDBLT_COLORFILL, DDBLT_DEPTHFILL, DDBLT_ROP, DDBLT_WAIT, DDBLTFAST_WAIT,
    DDERR_CANNOTATTACHSURFACE, DDERR_CANNOTDETACHSURFACE, DDERR_DCALREADYCREATED,
    DDERR_INVALIDOBJECT, DDERR_INVALIDPARAMS, DDERR_INVALIDPIXELFORMAT, DDERR_NOTFLIPPABLE,
    DDERR_NOTFOUND, DDERR_OUTOFMEMORY, DDERR_SURFACEALREADYATTACHED, DDERR_UNSUPPORTED,
    DDPF_ALPHAPIXELS, DDPF_PALETTEINDEXED8, DDPF_RGB, DDSCAPS_BACKBUFFER, DDSCAPS_COMPLEX,
    DDSCAPS_FLIP, DDSCAPS_FRONTBUFFER, DDSCAPS_PRIMARYSURFACE, DDSCAPS_SYSTEMMEMORY,
    DDSCAPS_ZBUFFER, DDSD_BACKBUFFERCOUNT, DDSD_CAPS, DDSD_HEIGHT, DDSD_PITCH, DDSD_PIXELFORMAT,
    DDSD_WIDTH, DDSD_ZBUFFERBITDEPTH, DESC_BACK_COUNT, DESC_BYTES, DESC_CAPS, DESC_FLAGS,
    DESC_FORMAT_ALPHA, DESC_FORMAT_BITS, DESC_FORMAT_BLUE, DESC_FORMAT_FLAGS, DESC_FORMAT_GREEN,
    DESC_FORMAT_RED, DESC_FORMAT_SIZE, DESC_HEIGHT, DESC_PITCH, DESC_SIZE, DESC_SURFACE,
    DESC_WIDTH, DESC_Z_DEPTH, Desc, E_NOINTERFACE, FORMAT_BYTES, FORMAT_WORDS, GREEN_565, RED_565,
    SRCCOPY, Z_BITS,
};
use crate::table::Row;

/// What `GetMonitorFrequency` answers, in Hz: no screen here has a rate, so
/// one fixed rate.
pub const MONITOR_HZ: u32 = 60;
/// The video memory `IDirectDraw2::GetAvailableVidMem` counts, in bytes: no
/// card is here, so a fixed 4 MiB, a 1997 card's, and a program sizing its
/// textures by it sizes them for the cards it was written for.
pub const VIDEO_MEMORY: u32 = 0x40_0000;

/// A palette's entries a `draw.table` line, the layer's.
const TABLE_LINE: u32 = 16;
/// A flip chain's first back, as Wine answered it (`0x81c`).
const FIRST_BACK: u32 = DDSCAPS_BACKBUFFER | OTHER_BACK;
/// A flip chain's later backs.
const OTHER_BACK: u32 = DDSCAPS_COMPLEX | DDSCAPS_FLIP | DDSCAPS_SYSTEMMEMORY;

/// Where a surface's pixels are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pixels {
    Screen,
    Bitmap(u32),
}

/// A 16-bit pixel's masks: red, green, blue, and alpha, 0 for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Masks {
    pub red: u32,
    pub green: u32,
    pub blue: u32,
    pub alpha: u32,
}

impl Masks {
    /// 5-6-5, no alpha: a 16-bit surface's when its description asks none.
    pub const FIVE_SIX_FIVE: Self = Self {
        red: RED_565,
        green: GREEN_565,
        blue: BLUE_565,
        alpha: 0,
    };

    /// Whether these are a 16-bit format's: each one run of bits inside 16,
    /// red, green and blue each set, no two sharing a bit.
    fn sound(self) -> bool {
        let parts = [self.red, self.green, self.blue, self.alpha];
        let run = |mask: u32| {
            mask == 0 || {
                let low = mask >> mask.trailing_zeros();
                low & low.wrapping_add(1) == 0
            }
        };
        let all = parts.iter().fold(0, |all, mask| all | mask);
        let bits: u32 = parts.iter().map(|mask| mask.count_ones()).sum();
        let set = self.red != 0 && self.green != 0 && self.blue != 0;
        set && all <= 0xffff && bits == all.count_ones() && parts.into_iter().all(run)
    }
}

struct Surface {
    pixels: Pixels,
    /// Its masks, read at 16 bits alone.
    masks: Masks,
    /// The context a blit reaches it through.
    dc: u32,
    /// The context `GetDC` lent, 0 while none is out.
    lent: u32,
    caps: u32,
    refs: u32,
    /// A root's backs, the next to show first.
    chain: Vec<u32>,
    /// A chain's back: it goes with its root, never alone.
    member: bool,
    palette: u32,
    /// The depth buffer attached, 0 for none; the attachment holds one of its
    /// counts.
    depth: u32,
}

struct State {
    next: u32,
    refs: u32,
    surfaces: BTreeMap<u32, Surface>,
    /// Each palette's handle and its count; an attached one is counted, as COM's.
    palettes: BTreeMap<u32, u32>,
    /// What the last `GetVerticalBlankStatus` answered: in the blank or not.
    blank: bool,
}

/// A whole picture's area, or `rect` as Windows holds one: right and bottom
/// exclusive, so `(0,0)-(319,199)` leaves the last row and column.
fn area(rect: Option<[i32; 4]>, (width, height): (u32, u32)) -> Area {
    rect.map_or(
        Area::new(0, 0, width, height),
        |[left, top, right, bottom]| Area {
            x: left,
            y: top,
            width: right.saturating_sub(left),
            height: bottom.saturating_sub(top),
        },
    )
}

/// `colour` over what lands of `to` on `buffer`, a top-down buffer's, a pixel
/// its low byte at 8 bits and its low word at 16: a wild rectangle costs what
/// lands and no more.
fn fill(buffer: &mut Buffer, to: Area, colour: u32) {
    let clip = |at: i32, size: i32, whole: u32| {
        let (at, size) = (i64::from(at), i64::from(size));
        let whole = i64::from(whole);
        let first = at.clamp(0, whole);
        let last = at.saturating_add(size).clamp(first, whole);
        let at = |edge: i64| usize::try_from(edge).unwrap_or(0);
        (at(first), at(last))
    };
    let (left, right) = clip(to.x, to.width, buffer.width);
    let (top, bottom) = clip(to.y, to.height, buffer.height);
    let (pitch, bytes) = (buffer.pitch as usize, (buffer.bits / 8) as usize);
    let pixel = &colour.to_le_bytes()[..bytes];
    for row in top..bottom {
        let line = &mut buffer.pixels[row * pitch + left * bytes..row * pitch + right * bytes];
        for slot in line.chunks_exact_mut(bytes) {
            slot.copy_from_slice(pixel);
        }
    }
}

/// A number's bits as a signed number: `cast_signed` is newer than the crate's
/// Rust.
const fn signed(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

/// `rect` as the numbers a line shows, a null one 4 zeros: a program's own
/// `(0,0)-(0,0)` rectangle lands nothing, so the two never need telling apart in
/// a run read back.
fn rect_words(rect: Option<[i32; 4]>) -> [u32; 4] {
    rect.unwrap_or([0; 4])
        .map(|edge| u32::from_ne_bytes(edge.to_ne_bytes()))
}

/// Writes a colour surface's `DDPIXELFORMAT` over `format`'s first
/// [`FORMAT_WORDS`]: the size, the flags and the bits, and at 16 bits the 4
/// masks. `dwFourCC`, and the masks at 8 bits, are left as the caller had
/// them. What `GetSurfaceDesc` writes from `DESC_FORMAT_SIZE` and
/// `GetPixelFormat` writes whole.
fn write_format(format: &mut [u32], bits: u32, masks: Masks) {
    let at = |field: usize| field - DESC_FORMAT_SIZE;
    format[0] = FORMAT_BYTES;
    if bits == 16 {
        let alpha = if masks.alpha == 0 {
            0
        } else {
            DDPF_ALPHAPIXELS
        };
        format[at(DESC_FORMAT_FLAGS)] = DDPF_RGB | alpha;
        format[at(DESC_FORMAT_RED)] = masks.red;
        format[at(DESC_FORMAT_GREEN)] = masks.green;
        format[at(DESC_FORMAT_BLUE)] = masks.blue;
        format[at(DESC_FORMAT_ALPHA)] = masks.alpha;
    } else {
        format[at(DESC_FORMAT_FLAGS)] = DDPF_PALETTEINDEXED8 | DDPF_RGB;
    }
    format[at(DESC_FORMAT_BITS)] = bits;
}

/// One program's `DirectDraw` object, over its easel and its windows.
pub struct Surfaces<'e, B, W> {
    row: &'static Row,
    easel: &'e Easel<B>,
    desk: &'e W,
    state: RefCell<State>,
}

impl<'e, B: Back, W: Windows> Surfaces<'e, B, W> {
    #[must_use]
    pub const fn new(row: &'static Row, easel: &'e Easel<B>, desk: &'e W) -> Self {
        Self {
            row,
            easel,
            desk,
            state: RefCell::new(State {
                next: 1,
                refs: 0,
                surfaces: BTreeMap::new(),
                palettes: BTreeMap::new(),
                blank: false,
            }),
        }
    }

    /// Writes the call's one line: `a` when it takes numbers, `o` only when it
    /// wrote, as `draw`'s fronts show them.
    fn line(&self, call: &str, arguments: &[u32], wrote: &[u32], answer: u32) {
        let (a, o) = (Numbers(arguments), Numbers(wrote));
        let v = oxide_trace::__shown!(answer);
        self.desk.quiet(|| {
            if !wrote.is_empty() && arguments.is_empty() {
                log::debug!(c = call, o:% = o, v:% = v, by = "draw-surfaces"; "imp.call");
            } else if !wrote.is_empty() {
                log::debug!(c = call, a:% = a, o:% = o, v:% = v, by = "draw-surfaces"; "imp.call");
            } else if arguments.is_empty() {
                log::debug!(c = call, v:% = v, by = "draw-surfaces"; "imp.call");
            } else {
                log::debug!(c = call, a:% = a, v:% = v, by = "draw-surfaces"; "imp.call");
            }
        });
    }

    /// The `draw.table` lines of `entries`, numbered from `start`.
    fn table(&self, call: &str, start: u32, entries: &[u32]) {
        self.desk.quiet(|| {
            for (at, chunk) in (0_u32..).zip(entries.chunks(TABLE_LINE as usize)) {
                let first = start.wrapping_add(at * TABLE_LINE);
                let first = oxide_trace::__shown!(first);
                log::debug!(c = call, i:% = first, a:% = Numbers(chunk); "draw.table");
            }
        });
    }

    fn lend<T>(&self, pixels: Pixels, run: impl FnOnce(&mut Buffer) -> T) -> Option<T> {
        match pixels {
            Pixels::Screen => Some(self.easel.with_screen(run)),
            Pixels::Bitmap(handle) => self.easel.with_buffer(handle, run),
        }
    }

    /// A surface's pixels and its context; `None` for no such.
    fn found(&self, surface: u32) -> Option<(Pixels, u32)> {
        let state = self.state.borrow();
        let kept = state.surfaces.get(&surface)?;
        Some((kept.pixels, kept.dc))
    }

    fn size(&self, pixels: Pixels) -> Option<(u32, u32)> {
        self.lend(pixels, |buffer| (buffer.width, buffer.height))
    }

    fn keep(&self, surface: Surface) -> u32 {
        let state = &mut *self.state.borrow_mut();
        let id = state.next;
        state.next += 1;
        state.surfaces.insert(id, surface);
        id
    }

    fn screen_bits(&self) -> u32 {
        self.easel.with_screen(|screen| screen.bits)
    }

    /// A bitmap surface of `bits` and its context; `None` past the easel's
    /// biggest picture.
    fn bitmap(
        &self,
        (width, height): (u32, u32),
        (bits, masks): (u32, Masks),
        caps: u32,
        member: bool,
    ) -> Option<u32> {
        let buffer = Buffer::sized_bits(width, height, false, bits)?;
        let handle = self.easel.create_bitmap(buffer);
        let dc = self.easel.memory_context();
        self.easel.select(dc, handle);
        Some(self.keep(Surface {
            pixels: Pixels::Bitmap(handle),
            masks,
            dc,
            lent: 0,
            caps,
            refs: 1,
            chain: Vec::new(),
            member,
            palette: 0,
            depth: 0,
        }))
    }

    /// The primary and its `count` backs, the screen's size each.
    fn primary(&self, caps: u32, count: u32) -> Result<u32, u32> {
        if count > self.row.chain {
            return Err(DDERR_OUTOFMEMORY);
        }
        let size = self
            .easel
            .with_screen(|screen| (screen.width, screen.height));
        let format = (self.screen_bits(), Masks::FIVE_SIX_FIVE);
        let mut chain = Vec::new();
        for at in 0..count {
            let back = if at == 0 { FIRST_BACK } else { OTHER_BACK };
            let member = self.bitmap(size, format, back, true);
            chain.push(member.ok_or(DDERR_OUTOFMEMORY)?);
        }
        let front = if count > 0 { DDSCAPS_FRONTBUFFER } else { 0 };
        Ok(self.keep(Surface {
            pixels: Pixels::Screen,
            masks: Masks::FIVE_SIX_FIVE,
            dc: self.easel.window_context(0),
            lent: 0,
            caps: caps | front,
            refs: 1,
            chain,
            member: false,
            palette: 0,
            depth: 0,
        }))
    }

    /// A depth buffer of `desc`'s size, 16 bits whatever the screen's depth,
    /// its caps as asked. `DDERR_INVALIDPARAMS` with no size or no bits asked,
    /// `DDERR_UNSUPPORTED` for bits but 16, `DDERR_OUTOFMEMORY` past the
    /// easel's biggest picture.
    fn depth_buffer(&self, desc: &Desc) -> Result<u32, u32> {
        let needed = DDSD_HEIGHT | DDSD_WIDTH | DDSD_ZBUFFERBITDEPTH;
        if desc[DESC_FLAGS] & needed != needed {
            return Err(DDERR_INVALIDPARAMS);
        }
        if desc[DESC_Z_DEPTH] != Z_BITS {
            return Err(DDERR_UNSUPPORTED);
        }
        let size = (desc[DESC_WIDTH], desc[DESC_HEIGHT]);
        let format = (Z_BITS, Masks::FIVE_SIX_FIVE);
        let made = self.bitmap(size, format, desc[DESC_CAPS], false);
        made.ok_or(DDERR_OUTOFMEMORY)
    }

    /// The depth and masks a plain surface's description asks: the screen's
    /// with no `DDSD_PIXELFORMAT`; 16-bit `DDPF_RGB` of sound masks, its alpha
    /// by `DDPF_ALPHAPIXELS`, whatever the screen's depth; 8-bit palette
    /// indexes on an 8-bit screen alone. `DDERR_INVALIDPIXELFORMAT` for any
    /// other.
    fn asked_format(&self, desc: &Desc) -> Result<(u32, Masks), u32> {
        let screen = self.screen_bits();
        if desc[DESC_FLAGS] & DDSD_PIXELFORMAT == 0 {
            return Ok((screen, Masks::FIVE_SIX_FIVE));
        }
        let (flags, bits) = (desc[DESC_FORMAT_FLAGS], desc[DESC_FORMAT_BITS]);
        if flags & !DDPF_RGB == DDPF_PALETTEINDEXED8 && bits == 8 && screen == 8 {
            return Ok((8, Masks::FIVE_SIX_FIVE));
        }
        let alpha = flags & DDPF_ALPHAPIXELS != 0;
        let masks = Masks {
            red: desc[DESC_FORMAT_RED],
            green: desc[DESC_FORMAT_GREEN],
            blue: desc[DESC_FORMAT_BLUE],
            alpha: if alpha { desc[DESC_FORMAT_ALPHA] } else { 0 },
        };
        if flags & !DDPF_ALPHAPIXELS == DDPF_RGB && bits == 16 && masks.sound() {
            Ok((16, masks))
        } else {
            Err(DDERR_INVALIDPIXELFORMAT)
        }
    }

    /// Lets one surface go, its palette's count and its depth buffer's down.
    fn free(&self, id: u32) {
        let gone = {
            let state = &mut *self.state.borrow_mut();
            let gone = state.surfaces.remove(&id);
            // A depth buffer let go a count too many while attached leaves no
            // surface holding its number.
            for kept in state.surfaces.values_mut().filter(|kept| kept.depth == id) {
                kept.depth = 0;
            }
            gone
        };
        let Some(gone) = gone else {
            return;
        };
        self.easel.delete_context(gone.dc);
        self.easel.delete_context(gone.lent);
        if let Pixels::Bitmap(handle) = gone.pixels {
            self.easel.delete_object(handle);
        }
        self.drop_palette(gone.palette);
        self.drop_surface(gone.depth);
        for member in gone.chain {
            self.free(member);
        }
    }

    /// One count off `surface`; at 0 a surface that is no chain's back goes.
    /// The count left, 0 for no such.
    fn drop_surface(&self, surface: u32) -> u32 {
        let (left, goes) = {
            let mut state = self.state.borrow_mut();
            state.surfaces.get_mut(&surface).map_or((0, false), |kept| {
                kept.refs = kept.refs.saturating_sub(1);
                (kept.refs, kept.refs == 0 && !kept.member)
            })
        };
        if goes {
            self.free(surface);
        }
        left
    }

    /// One count off `palette`; it goes at 0. The count left, 0 for no such.
    fn drop_palette(&self, palette: u32) -> u32 {
        let left = {
            let state = &mut *self.state.borrow_mut();
            let Some(refs) = state.palettes.get_mut(&palette) else {
                return 0;
            };
            *refs = refs.saturating_sub(1);
            let left = *refs;
            if left == 0 {
                state.palettes.remove(&palette);
            }
            left
        };
        if left == 0 {
            self.easel.delete_object(palette);
        }
        left
    }

    /// What a program's write through the bits pointer stands for where that
    /// pointer is not one: the surface's pixels lent to `run`. `None` for no such.
    pub fn with_surface<T>(&self, surface: u32, run: impl FnOnce(&mut Buffer) -> T) -> Option<T> {
        let (pixels, _) = self.found(surface)?;
        self.lend(pixels, run)
    }

    /// `DirectDrawCreate`: 0, the object's count 1. `guid` and `outer` are shown
    /// and not read: a caller naming a device gets this one.
    #[must_use]
    pub fn direct_draw_create(&self, guid: u32, outer: u32) -> u32 {
        self.state.borrow_mut().refs = 1;
        self.line("DDRAW!DirectDrawCreate", &[guid, outer], &[], DD_OK);
        DD_OK
    }

    /// The object's `Release`: the count left; at 0 every surface and palette
    /// goes with it. No run reached it: the reading of its callers, who read
    /// nothing back.
    #[must_use]
    pub fn release(&self) -> u32 {
        self.release_as("IDirectDraw::Release")
    }

    /// `IDirectDraw2`'s `Release`: the object's own, one count for both
    /// tables, its line named for the table it came through.
    #[must_use]
    pub fn release_direct_draw2(&self) -> u32 {
        self.release_as("IDirectDraw2::Release")
    }

    fn release_as(&self, call: &str) -> u32 {
        let left = {
            let mut state = self.state.borrow_mut();
            state.refs = state.refs.saturating_sub(1);
            state.refs
        };
        if left == 0 {
            let roots: Vec<u32> = {
                let state = self.state.borrow();
                let roots = state.surfaces.iter().filter(|(_, kept)| !kept.member);
                roots.map(|(id, _)| *id).collect()
            };
            for root in roots {
                self.free(root);
            }
            let palettes = core::mem::take(&mut self.state.borrow_mut().palettes);
            for palette in palettes.into_keys() {
                self.easel.delete_object(palette);
            }
        }
        self.line(call, &[], &[], left);
        left
    }

    /// Whether the row holds `flags` as a `SetCooperativeLevel` level.
    #[must_use]
    pub fn knows_level(&self, flags: u32) -> bool {
        self.row.levels.contains(&flags)
    }

    /// `SetCooperativeLevel`: 0, or `DDERR_INVALIDPARAMS` for flags no row holds.
    /// The level changes nothing here, this being every target's only screen;
    /// a [`crate::com::Com`] made `with_level` runs the program's level first.
    #[must_use]
    pub fn set_cooperative_level(&self, window: u32, flags: u32) -> u32 {
        let known = self.knows_level(flags);
        let answer = if known { DD_OK } else { DDERR_INVALIDPARAMS };
        let call = "IDirectDraw::SetCooperativeLevel";
        self.line(call, &[window, flags], &[], answer);
        answer
    }

    /// `SetDisplayMode`: 0 and a new screen at the mode's depth, all 0, whose
    /// depth the surfaces made after it take; the row's `refused`, the screen
    /// as it was, for a mode no row lists or a depth but 8 or 16.
    #[must_use]
    pub fn set_display_mode(&self, width: u32, height: u32, bits: u32) -> u32 {
        self.set_display_mode_then(width, height, bits, || {})
    }

    /// `SetDisplayMode` as [`Surfaces::set_display_mode`] answers it, `then`
    /// run once the new screen is made and before the line, never for a
    /// mode refused: a probe's refused mode sent its window nothing.
    #[must_use]
    pub fn set_display_mode_then(
        &self,
        width: u32,
        height: u32,
        bits: u32,
        then: impl FnOnce(),
    ) -> u32 {
        let known = self.row.modes.contains(&(width, height, bits));
        let made = known && self.easel.resize_screen_bits(width, height, bits);
        if made {
            then();
        }
        let answer = if made { DD_OK } else { self.row.refused };
        let call = "IDirectDraw::SetDisplayMode";
        self.line(call, &[width, height, bits], &[], answer);
        answer
    }

    /// `RestoreDisplayMode`: 0, the screen as it is: no earlier mode is kept. No
    /// run reached it: the reading of its one caller, who reads nothing back.
    #[must_use]
    pub fn restore_display_mode(&self) -> u32 {
        self.line("IDirectDraw::RestoreDisplayMode", &[], &[], DD_OK);
        DD_OK
    }

    /// `FlipToGDISurface`: 0. The primary is `draw`'s screen, the one GDI
    /// draws on, so the screen GDI sees already shows. Its callers, before a
    /// message box and at shutdown, read nothing back.
    #[must_use]
    pub fn flip_to_gdi_surface(&self) -> u32 {
        self.line("IDirectDraw::FlipToGDISurface", &[], &[], DD_OK);
        DD_OK
    }

    /// `GetMonitorFrequency`: 0 and `out` [`MONITOR_HZ`]. A caller paces its
    /// frames by it; with an error it times blanks instead.
    #[must_use]
    pub fn get_monitor_frequency(&self, out: &mut u32) -> u32 {
        *out = MONITOR_HZ;
        self.line(
            "IDirectDraw::GetMonitorFrequency",
            &[],
            &[MONITOR_HZ],
            DD_OK,
        );
        DD_OK
    }

    /// `GetVerticalBlankStatus`: 0 and `out` 1 in the blank, 0 out of it. No
    /// screen here has a beam, so the flag turns at each call, in the blank
    /// first. A caller that waits out one blank and then waits for the next
    /// meets each in one call; a flag that never turned would hold it for ever.
    #[must_use]
    pub fn get_vertical_blank_status(&self, out: &mut u32) -> u32 {
        let blank = {
            let mut state = self.state.borrow_mut();
            state.blank = !state.blank;
            state.blank
        };
        *out = u32::from(blank);
        self.line("IDirectDraw::GetVerticalBlankStatus", &[], &[*out], DD_OK);
        DD_OK
    }

    /// The object's `QueryInterface` for `IID_IDirectDraw2`, `iid` its 4
    /// words: 0 and the object's count one more, the second table's
    /// `Release` taking it back. That table is the object's, but for its
    /// `SetDisplayMode`, which takes a rate and flags, and its added
    /// `GetAvailableVidMem`.
    #[must_use]
    pub fn query_direct_draw2(&self, iid: [u32; 4]) -> u32 {
        let refs = {
            let mut state = self.state.borrow_mut();
            state.refs = state.refs.saturating_add(1);
            state.refs
        };
        self.line("IDirectDraw::QueryInterface", &iid, &[refs], DD_OK);
        DD_OK
    }

    /// `IDirectDraw2::GetAvailableVidMem`: 0, `total` [`VIDEO_MEMORY`] less the
    /// screen's bytes and `free` the same, as Wine counts the screen out of
    /// both; the surfaces made are not counted out of `free`. Either word may
    /// be null; `DDERR_INVALIDPARAMS` for both. `caps`, a `DDSCAPS`, is shown
    /// and not read: one memory serves every kind.
    #[must_use]
    pub fn get_available_vid_mem(
        &self,
        caps: u32,
        total: Option<&mut u32>,
        free: Option<&mut u32>,
    ) -> u32 {
        let call = "IDirectDraw2::GetAvailableVidMem";
        if total.is_none() && free.is_none() {
            self.line(call, &[caps], &[], DDERR_INVALIDPARAMS);
            return DDERR_INVALIDPARAMS;
        }
        let screen = self
            .lend(Pixels::Screen, |buffer| {
                buffer.pitch.saturating_mul(buffer.height)
            })
            .unwrap_or(0);
        let left = VIDEO_MEMORY.saturating_sub(screen);
        for word in [total, free].into_iter().flatten() {
            *word = left;
        }
        self.line(call, &[caps], &[left, left], DD_OK);
        DD_OK
    }

    /// `GetCaps`: 0, each record's `dwCaps` 0 and its `dwSize` and the rest left:
    /// the bank-switched bit a caller refuses stays clear. `driver` and `hel` are
    /// each a record's first two words, `dwSize` then `dwCaps`.
    #[must_use]
    pub fn get_caps(&self, driver: Option<&mut [u32; 2]>, hel: Option<&mut [u32; 2]>) -> u32 {
        let size = driver.as_ref().map_or(0, |caps| caps[0]);
        for caps in [driver, hel].into_iter().flatten() {
            caps[1] = 0;
        }
        self.line("IDirectDraw::GetCaps", &[size], &[0], DD_OK);
        DD_OK
    }

    /// `CreateSurface`: 0 and `out` the new surface; `out` untouched and
    /// `DDERR_INVALIDPARAMS` for a wrong `dwSize` or an unsized plain surface,
    /// `DDERR_OUTOFMEMORY` for more backs than the row's chain (a caller retries
    /// with fewer) or a picture past the easel's biggest. A plain surface is
    /// the screen's depth, or of the `DDSD_PIXELFORMAT` it asks: 16-bit masks
    /// are kept, as a texture's 1-5-5-5 or 4-4-4-4, and a format not kept
    /// answers `DDERR_INVALIDPIXELFORMAT`. A depth buffer,
    /// `DDSCAPS_ZBUFFER`, is 16 bits whatever the screen's depth, by
    /// `DDSD_ZBUFFERBITDEPTH`; other bits answer `DDERR_UNSUPPORTED`, the one
    /// depth served being what a `Direct3D` stand-in's device offers.
    #[must_use]
    pub fn create_surface(&self, desc: &Desc, out: &mut u32) -> u32 {
        let (flags, caps) = (desc[DESC_FLAGS], desc[DESC_CAPS]);
        let numbers = [
            flags,
            desc[DESC_HEIGHT],
            desc[DESC_WIDTH],
            desc[DESC_BACK_COUNT],
            caps,
        ];
        let call = "IDirectDraw::CreateSurface";
        let made = if desc[DESC_SIZE] != DESC_BYTES {
            Err(DDERR_INVALIDPARAMS)
        } else if caps & DDSCAPS_PRIMARYSURFACE != 0 {
            let asked = flags & DDSD_BACKBUFFERCOUNT != 0;
            self.primary(caps, if asked { desc[DESC_BACK_COUNT] } else { 0 })
        } else if caps & DDSCAPS_ZBUFFER != 0 {
            self.depth_buffer(desc)
        } else if flags & (DDSD_HEIGHT | DDSD_WIDTH) == DDSD_HEIGHT | DDSD_WIDTH {
            let size = (desc[DESC_WIDTH], desc[DESC_HEIGHT]);
            self.asked_format(desc).and_then(|format| {
                let made = self.bitmap(size, format, caps, false);
                made.ok_or(DDERR_OUTOFMEMORY)
            })
        } else {
            Err(DDERR_INVALIDPARAMS)
        };
        match made {
            Ok(id) => {
                *out = id;
                self.line(call, &numbers, &[id], DD_OK);
                DD_OK
            }
            Err(answer) => {
                self.line(call, &numbers, &[], answer);
                answer
            }
        }
    }

    /// `CreatePalette`: 0 and `out` the palette, its count 1;
    /// `DDERR_UNSUPPORTED`, `out` untouched, for flags no row holds. `entries`
    /// are each 32 bits as the caller's memory holds them.
    #[must_use]
    pub fn create_palette(&self, flags: u32, entries: &[u32], out: &mut u32) -> u32 {
        let call = "IDirectDraw::CreatePalette";
        if flags != self.row.palette_flags {
            self.line(call, &[flags], &[], DDERR_UNSUPPORTED);
            return DDERR_UNSUPPORTED;
        }
        let palette = self.easel.create_palette(entries);
        self.state.borrow_mut().palettes.insert(palette, 1);
        *out = palette;
        self.line(call, &[flags], &[palette], DD_OK);
        self.table(call, 0, entries);
        DD_OK
    }

    /// `SetEntries`: 0, the entries set from `start`; `DDERR_INVALIDOBJECT` for no
    /// such palette. On the palette attached to the primary it also shows the
    /// colours and presents, since a fade flips nothing: it moves by this alone.
    #[must_use]
    pub fn set_entries(&self, palette: u32, flags: u32, start: u32, entries: &[u32]) -> u32 {
        let call = "IDirectDrawPalette::SetEntries";
        let count = u32::try_from(entries.len()).unwrap_or(u32::MAX);
        let numbers = [palette, flags, start, count];
        let shows = {
            let state = self.state.borrow();
            if !state.palettes.contains_key(&palette) {
                drop(state);
                self.line(call, &numbers, &[], DDERR_INVALIDOBJECT);
                return DDERR_INVALIDOBJECT;
            }
            let mut kept = state.surfaces.values();
            kept.any(|surface| surface.pixels == Pixels::Screen && surface.palette == palette)
        };
        self.easel.set_palette_entries(palette, start, entries);
        if shows {
            self.easel.show_palette(palette);
            self.easel.present();
        }
        self.line(call, &numbers, &[], DD_OK);
        self.table(call, start, entries);
        DD_OK
    }

    /// A palette's `Release`: the count left, 0 for no such; it goes at 0. An
    /// attached one holds a count, so the game file's `Release` leaves it until
    /// its primary goes, as the trace's did.
    #[must_use]
    pub fn release_palette(&self, palette: u32) -> u32 {
        let left = self.drop_palette(palette);
        self.line("IDirectDrawPalette::Release", &[palette], &[], left);
        left
    }

    /// `GetAttachedSurface`: 0 and `out` the chain's next member, for
    /// `DDSCAPS_BACKBUFFER` and `DDSCAPS_FLIP` alike, as Wine's answered both
    /// with the one interface, or the depth buffer attached, for
    /// `DDSCAPS_ZBUFFER`; its count up by 1. `DDERR_NOTFOUND`, `out` untouched,
    /// for other caps or none there.
    #[must_use]
    pub fn get_attached_surface(&self, surface: u32, caps: u32, out: &mut u32) -> u32 {
        let call = "IDirectDrawSurface::GetAttachedSurface";
        let next = {
            let state = self.state.borrow();
            state.surfaces.get(&surface).and_then(|kept| match caps {
                DDSCAPS_BACKBUFFER | DDSCAPS_FLIP => kept.chain.first().copied(),
                DDSCAPS_ZBUFFER => Some(kept.depth).filter(|depth| *depth != 0),
                _ => None,
            })
        };
        let Some(next) = next else {
            self.line(call, &[surface, caps], &[], DDERR_NOTFOUND);
            return DDERR_NOTFOUND;
        };
        if let Some(kept) = self.state.borrow_mut().surfaces.get_mut(&next) {
            kept.refs += 1;
        }
        *out = next;
        self.line(call, &[surface, caps], &[next], DD_OK);
        DD_OK
    }

    /// `GetSurfaceDesc`: 0 and the size, pitch, format and caps written, the
    /// other fields left; a 16-bit surface's masks as kept, alpha with
    /// `DDPF_ALPHAPIXELS`; a depth buffer's bits in place of a format, by
    /// `DDSD_ZBUFFERBITDEPTH`. A texture's caller makes its second surface
    /// from what it reads back. `DDERR_INVALIDPARAMS` for a wrong `dwSize`,
    /// `DDERR_INVALIDOBJECT` for no such surface. A caller reads the pitch, or
    /// a depth buffer's memory caps.
    #[must_use]
    pub fn get_surface_desc(&self, surface: u32, desc: &mut Desc) -> u32 {
        let call = "IDirectDrawSurface::GetSurfaceDesc";
        if desc[DESC_SIZE] != DESC_BYTES {
            self.line(call, &[surface], &[], DDERR_INVALIDPARAMS);
            return DDERR_INVALIDPARAMS;
        }
        let kept = {
            let state = self.state.borrow();
            let kept = state.surfaces.get(&surface);
            kept.map(|kept| (kept.pixels, kept.masks, kept.caps, kept.chain.len()))
        };
        let shape = kept.and_then(|(pixels, masks, caps, backs)| {
            let lent = self.lend(pixels, |b| (b.width, b.height, b.pitch, b.bits))?;
            Some((lent, masks, caps, u32::try_from(backs).unwrap_or(u32::MAX)))
        });
        let Some(((width, height, pitch, bits), masks, caps, backs)) = shape else {
            self.line(call, &[surface], &[], DDERR_INVALIDOBJECT);
            return DDERR_INVALIDOBJECT;
        };
        let counted = if backs > 0 { DDSD_BACKBUFFERCOUNT } else { 0 };
        let depth = caps & DDSCAPS_ZBUFFER != 0;
        let shape = if depth {
            DDSD_ZBUFFERBITDEPTH
        } else {
            DDSD_PIXELFORMAT
        };
        desc[DESC_FLAGS] = DDSD_CAPS | DDSD_HEIGHT | DDSD_WIDTH | DDSD_PITCH | shape | counted;
        desc[DESC_HEIGHT] = height;
        desc[DESC_WIDTH] = width;
        desc[DESC_PITCH] = pitch;
        desc[DESC_BACK_COUNT] = backs;
        if depth {
            desc[DESC_Z_DEPTH] = bits;
        } else {
            write_format(&mut desc[DESC_FORMAT_SIZE..], bits, masks);
        }
        desc[DESC_CAPS] = caps;
        self.line(call, &[surface], &[width, height, pitch, caps], DD_OK);
        DD_OK
    }

    /// `GetPixelFormat`: 0 and `format` the surface's `DDPIXELFORMAT`, the
    /// words its `GetSurfaceDesc` writes. `dwSize` is not read: Wine copies
    /// by it, and a caller hands the whole record. `DDERR_UNSUPPORTED` for a
    /// depth buffer, whose format no measured caller asks;
    /// `DDERR_INVALIDOBJECT` for no such surface. A movie player reads the
    /// bits and the masks.
    #[must_use]
    pub fn get_pixel_format(&self, surface: u32, format: &mut [u32; FORMAT_WORDS]) -> u32 {
        let call = "IDirectDrawSurface::GetPixelFormat";
        let kept = {
            let state = self.state.borrow();
            let kept = state.surfaces.get(&surface);
            kept.map(|kept| (kept.pixels, kept.masks, kept.caps))
        };
        let shape = kept.and_then(|(pixels, masks, caps)| {
            Some((self.lend(pixels, |buffer| buffer.bits)?, masks, caps))
        });
        let Some((bits, masks, caps)) = shape else {
            self.line(call, &[surface], &[], DDERR_INVALIDOBJECT);
            return DDERR_INVALIDOBJECT;
        };
        if caps & DDSCAPS_ZBUFFER != 0 {
            self.line(call, &[surface], &[], DDERR_UNSUPPORTED);
            return DDERR_UNSUPPORTED;
        }
        write_format(format, bits, masks);
        let flags = format[DESC_FORMAT_FLAGS - DESC_FORMAT_SIZE];
        self.line(call, &[surface], &[flags, bits], DD_OK);
        DD_OK
    }

    /// `Lock`: 0, `lpSurface` and `lPitch` written and every other field left, a
    /// caller reading those two alone. `DDERR_UNSUPPORTED` for a rectangle, none
    /// measured; `DDERR_INVALIDOBJECT` for no such surface. `dwSize` is not read.
    #[must_use]
    pub fn lock(&self, surface: u32, rect: Option<[i32; 4]>, desc: &mut Desc, flags: u32) -> u32 {
        let call = "IDirectDrawSurface::Lock";
        let numbers = [surface, flags];
        if rect.is_some() {
            self.line(call, &numbers, &[], DDERR_UNSUPPORTED);
            return DDERR_UNSUPPORTED;
        }
        let lent = self
            .found(surface)
            .and_then(|(pixels, _)| self.lend(pixels, |buffer| (buffer.address(), buffer.pitch)));
        let Some((address, pitch)) = lent else {
            self.line(call, &numbers, &[], DDERR_INVALIDOBJECT);
            return DDERR_INVALIDOBJECT;
        };
        desc[DESC_SURFACE] = address;
        desc[DESC_PITCH] = pitch;
        self.line(call, &numbers, &[address, pitch], DD_OK);
        DD_OK
    }

    /// `Unlock`: 0, the writes already in the pixels. No present: a caller's next
    /// `Flip` shows them. `DDERR_INVALIDOBJECT` for no such surface.
    #[must_use]
    pub fn unlock(&self, surface: u32) -> u32 {
        let known = self.found(surface).is_some();
        let answer = if known { DD_OK } else { DDERR_INVALIDOBJECT };
        self.line("IDirectDrawSurface::Unlock", &[surface], &[], answer);
        answer
    }

    /// `IsLost`: 0: nothing here is ever lost, so `Restore` is never reached.
    #[must_use]
    pub fn is_lost(&self, surface: u32) -> u32 {
        self.line("IDirectDrawSurface::IsLost", &[surface], &[], DD_OK);
        DD_OK
    }

    /// `Restore`: 0, nothing having been lost. No run reached it: a caller's
    /// `IsLost` never answers lost.
    #[must_use]
    pub fn restore(&self, surface: u32) -> u32 {
        self.line("IDirectDrawSurface::Restore", &[surface], &[], DD_OK);
        DD_OK
    }

    /// `Flip`: 0 and a present. With no `over` the chain turns: the primary shows
    /// the first back's pixels, each back the next's, the last the primary's old.
    /// With `over`, the primary and it swap alone. `DDERR_NOTFLIPPABLE` with no
    /// chain, `DDERR_INVALIDPARAMS` for an `over` outside it. The last flip wins;
    /// a present no one read is the back's `draw.drop` line.
    #[must_use]
    pub fn flip(&self, surface: u32, over: u32, flags: u32) -> u32 {
        let answer = self.turn(surface, over);
        if answer == DD_OK {
            self.easel.present();
        }
        self.line(
            "IDirectDrawSurface::Flip",
            &[surface, over, flags],
            &[],
            answer,
        );
        answer
    }

    fn turn(&self, surface: u32, over: u32) -> u32 {
        let state = self.state.borrow();
        let Some(root) = state.surfaces.get(&surface) else {
            return DDERR_INVALIDOBJECT;
        };
        if root.chain.is_empty() {
            return DDERR_NOTFLIPPABLE;
        }
        if over != 0 && !root.chain.contains(&over) {
            return DDERR_INVALIDPARAMS;
        }
        // Walking back from the last, the one swap with the screen is all a turn
        // needs: `[P, A, B]` swaps with B then A, leaving `[A, B, P]`.
        let turned = if over == 0 {
            &root.chain[..]
        } else {
            core::slice::from_ref(&over)
        };
        for member in turned.iter().rev() {
            if let Some(Surface {
                pixels: Pixels::Bitmap(handle),
                ..
            }) = state.surfaces.get(member)
            {
                self.easel.swap_screen(*handle);
            }
        }
        DD_OK
    }

    /// `Blt`: a colour fill, `colour`'s low byte over `to` clipped (its low word
    /// at 16 bits), a depth fill (`DDBLT_DEPTHFILL`), `colour`'s low word, the
    /// fill depth, over `to` of a depth buffer, or a copy of `from` of `source`
    /// scaled onto `to`, each null rectangle the whole picture; a copy is plain
    /// or by `DDBLT_ROP` with `rop` `SRCCOPY`. A target that is the primary
    /// presents. `DDERR_INVALIDPARAMS`, as Wine's, for a depth fill onto any
    /// but a depth buffer or with a source, or a colour fill onto a depth
    /// buffer; `DDERR_UNSUPPORTED` for any other flag or raster operation, a
    /// colour key, an effect or a copy not of one format, 8 bits or 16 of the
    /// same masks, on both sides; `DDERR_INVALIDOBJECT` for no such surface. A
    /// 3D setup's clear is a depth fill each frame, 0 or `0xffff` over its
    /// view, the reading of its code.
    #[must_use]
    pub fn blt(
        &self,
        target: u32,
        to: Option<[i32; 4]>,
        source: (u32, Option<[i32; 4]>),
        flags: u32,
        colour: u32,
        rop: u32,
    ) -> u32 {
        let answer = self.place(target, to, source, flags, colour, rop);
        let [left, top, right, bottom] = rect_words(to);
        let [from_left, from_top, from_right, from_bottom] = rect_words(source.1);
        let numbers = [
            target,
            left,
            top,
            right,
            bottom,
            source.0,
            from_left,
            from_top,
            from_right,
            from_bottom,
            flags,
            colour,
            rop,
        ];
        self.line("IDirectDrawSurface::Blt", &numbers, &[], answer);
        answer
    }

    fn place(
        &self,
        target: u32,
        to: Option<[i32; 4]>,
        source: (u32, Option<[i32; 4]>),
        flags: u32,
        colour: u32,
        rop: u32,
    ) -> u32 {
        let Some((pixels, dc)) = self.found(target) else {
            return DDERR_INVALIDOBJECT;
        };
        let fills = flags & !DDBLT_WAIT;
        if fills == DDBLT_COLORFILL || fills == DDBLT_DEPTHFILL {
            // Wine's: a depth fill onto a depth buffer alone, of no source; a
            // colour fill onto any surface but one.
            let depth = fills == DDBLT_DEPTHFILL;
            let onto_depth = self.caps(target).unwrap_or(0) & DDSCAPS_ZBUFFER != 0;
            if onto_depth != depth || (depth && source.0 != 0) {
                return DDERR_INVALIDPARAMS;
            }
            let filled = self.lend(pixels, |buffer| {
                let whole = (buffer.width, buffer.height);
                fill(buffer, area(to, whole), colour);
            });
            if filled.is_none() {
                return DDERR_INVALIDOBJECT;
            }
            if pixels == Pixels::Screen {
                self.easel.present();
            }
            return DD_OK;
        }
        let copies = match fills {
            0 => true,
            DDBLT_ROP => rop == SRCCOPY,
            _ => false,
        };
        if !copies {
            return DDERR_UNSUPPORTED;
        }
        self.copy((target, pixels, dc), to, source)
    }

    fn caps(&self, surface: u32) -> Option<u32> {
        self.state
            .borrow()
            .surfaces
            .get(&surface)
            .map(|kept| kept.caps)
    }

    /// Whether both surfaces are of one format, the copies the easel's blit
    /// makes: 8 bits both, or 16 with the same masks.
    fn alike(&self, one: u32, other: u32) -> bool {
        let shape = |surface| {
            let bits = self.with_surface(surface, |buffer| buffer.bits)?;
            let state = self.state.borrow();
            Some((bits, state.surfaces.get(&surface)?.masks))
        };
        match (shape(one), shape(other)) {
            (Some((8, _)), Some((8, _))) => true,
            (Some((16, one)), Some((16, other))) => one == other,
            _ => false,
        }
    }

    fn copy(
        &self,
        (target, pixels, dc): (u32, Pixels, u32),
        to: Option<[i32; 4]>,
        (source, from): (u32, Option<[i32; 4]>),
    ) -> u32 {
        let Some((from_pixels, from_dc)) = self.found(source) else {
            return DDERR_INVALIDOBJECT;
        };
        if !self.alike(target, source) {
            return DDERR_UNSUPPORTED;
        }
        let sizes = self.size(pixels).zip(self.size(from_pixels));
        let Some((whole, from_whole)) = sizes else {
            return DDERR_INVALIDOBJECT;
        };
        let (to, from) = (area(to, whole), area(from, from_whole));
        match self.easel.blit(dc, to, from_dc, from) {
            Some(()) => DD_OK,
            None => DDERR_INVALIDOBJECT,
        }
    }

    /// `BltFast`: `from` of `source` at `x`, `y`, unscaled; onto itself nothing
    /// and 0, the 1,626 the trace held. A target that is the primary presents.
    /// `DDERR_UNSUPPORTED` for any flag but `DDBLTFAST_WAIT`, a colour key, or a
    /// copy not of one format, as `Blt`'s, on both sides;
    /// `DDERR_INVALIDOBJECT` for no such surface. No run measured a 16-bit
    /// copy: its caller's code, a font made on an off-screen surface, saves
    /// that surface onto the back before and puts it back after.
    #[must_use]
    pub fn blt_fast(
        &self,
        (target, x, y): (u32, u32, u32),
        source: u32,
        from: Option<[i32; 4]>,
        flags: u32,
    ) -> u32 {
        let answer = self.place_fast((target, x, y), source, from, flags);
        let [left, top, right, bottom] = rect_words(from);
        let numbers = [target, x, y, source, left, top, right, bottom, flags];
        self.line("IDirectDrawSurface::BltFast", &numbers, &[], answer);
        answer
    }

    fn place_fast(
        &self,
        (target, x, y): (u32, u32, u32),
        source: u32,
        from: Option<[i32; 4]>,
        flags: u32,
    ) -> u32 {
        if flags & !DDBLTFAST_WAIT != 0 {
            return DDERR_UNSUPPORTED;
        }
        let found = self.found(target).zip(self.found(source));
        let Some(((_, dc), (from_pixels, from_dc))) = found else {
            return DDERR_INVALIDOBJECT;
        };
        if target == source {
            return DD_OK;
        }
        if !self.alike(target, source) {
            return DDERR_UNSUPPORTED;
        }
        let Some(from_whole) = self.size(from_pixels) else {
            return DDERR_INVALIDOBJECT;
        };
        let from = area(from, from_whole);
        let to = Area {
            x: signed(x),
            y: signed(y),
            ..from
        };
        match self.easel.blit(dc, to, from_dc, from) {
            Some(()) => DD_OK,
            None => DDERR_INVALIDOBJECT,
        }
    }

    /// `GetDC`: 0, `out` a context of its own on the surface's pixels, as
    /// `draw`'s fronts draw on one: the screen's for the primary, a memory
    /// context holding the surface's bitmap for any other, each with a fresh
    /// context's selections and mode. `DDERR_DCALREADYCREATED` while one is
    /// out, `DDERR_UNSUPPORTED` for a 16-bit surface of masks but 5-6-5, the
    /// one format `draw`'s fronts write, `DDERR_INVALIDOBJECT` for no such
    /// surface; `out` then left. No
    /// run reached it: its callers' code draws text and one pixel through
    /// the context and reads the pixels back by `Lock`.
    #[must_use]
    pub fn get_dc(&self, surface: u32, out: &mut u32) -> u32 {
        let call = "IDirectDrawSurface::GetDC";
        let found = {
            let state = self.state.borrow();
            state
                .surfaces
                .get(&surface)
                .map(|kept| (kept.pixels, kept.lent))
        };
        // `draw`'s fronts write 5-6-5 at 16 bits.
        let drawn = self.format_of(surface).unwrap_or(Masks::FIVE_SIX_FIVE);
        let answer = match found {
            None => DDERR_INVALIDOBJECT,
            Some((_, lent)) if lent != 0 => DDERR_DCALREADYCREATED,
            Some(_) if drawn != Masks::FIVE_SIX_FIVE => DDERR_UNSUPPORTED,
            Some((pixels, _)) => {
                let dc = match pixels {
                    Pixels::Screen => self.easel.window_context(0),
                    Pixels::Bitmap(handle) => {
                        let dc = self.easel.memory_context();
                        self.easel.select(dc, handle);
                        dc
                    }
                };
                if let Some(kept) = self.state.borrow_mut().surfaces.get_mut(&surface) {
                    kept.lent = dc;
                }
                *out = dc;
                DD_OK
            }
        };
        let wrote = if answer == DD_OK { &[*out][..] } else { &[] };
        self.line(call, &[surface], wrote, answer);
        answer
    }

    /// `ReleaseDC`: 0, the context `GetDC` lent let go. `DDERR_INVALIDPARAMS`
    /// for a context it did not lend, or none out; `DDERR_INVALIDOBJECT` for
    /// no such surface. No run reached it, as [`Self::get_dc`].
    #[must_use]
    pub fn release_dc(&self, surface: u32, dc: u32) -> u32 {
        let answer = {
            let mut state = self.state.borrow_mut();
            match state.surfaces.get_mut(&surface) {
                None => DDERR_INVALIDOBJECT,
                Some(kept) if kept.lent == 0 || kept.lent != dc => DDERR_INVALIDPARAMS,
                Some(kept) => {
                    kept.lent = 0;
                    DD_OK
                }
            }
        };
        if answer == DD_OK {
            self.easel.delete_context(dc);
        }
        self.line("IDirectDrawSurface::ReleaseDC", &[surface, dc], &[], answer);
        answer
    }

    /// `SetPalette`: 0, `palette` attached and counted, the one it had let go; on
    /// the primary its colours show at once and present. `palette` 0 detaches.
    /// `DDERR_INVALIDOBJECT` for no such surface or palette.
    #[must_use]
    pub fn set_palette(&self, surface: u32, palette: u32) -> u32 {
        let answer = self.attach(surface, palette);
        self.line(
            "IDirectDrawSurface::SetPalette",
            &[surface, palette],
            &[],
            answer,
        );
        answer
    }

    fn attach(&self, surface: u32, palette: u32) -> u32 {
        let (old, shows) = {
            let state = &mut *self.state.borrow_mut();
            if palette != 0 && !state.palettes.contains_key(&palette) {
                return DDERR_INVALIDOBJECT;
            }
            let Some(kept) = state.surfaces.get_mut(&surface) else {
                return DDERR_INVALIDOBJECT;
            };
            let old = core::mem::replace(&mut kept.palette, palette);
            let shows = palette != 0 && kept.pixels == Pixels::Screen;
            if let Some(refs) = state.palettes.get_mut(&palette) {
                *refs += 1;
            }
            (old, shows)
        };
        self.drop_palette(old);
        if shows {
            self.easel.show_palette(palette);
            self.easel.present();
        }
        DD_OK
    }

    /// A surface's `Release`: the count left, 0 for no such. A chain's back never
    /// goes alone; a root at 0 frees its whole chain, as a caller's one `Release`
    /// of the primary expects; a plain surface at 0 goes. A surface that goes
    /// lets its depth buffer's count down; an attached depth buffer holds a
    /// count, so it stays until it is parted or its surface goes.
    #[must_use]
    pub fn release_surface(&self, surface: u32) -> u32 {
        let left = self.drop_surface(surface);
        self.line("IDirectDrawSurface::Release", &[surface], &[], left);
        left
    }

    /// `AddAttachedSurface`: 0, the depth buffer `attached` put on `surface`
    /// and counted. `DDERR_CANNOTATTACHSURFACE` for a surface onto itself, a
    /// depth buffer as `surface`, or anything but a depth buffer as
    /// `attached` (a flip chain is `CreateSurface`'s alone);
    /// `DDERR_SURFACEALREADYATTACHED` for a depth buffer already on a surface,
    /// as Wine's; `DDERR_UNSUPPORTED` for a second onto one surface, one being
    /// kept a surface; `DDERR_INVALIDOBJECT` for no such surface. No run
    /// reached it: the reading of its one caller, who attaches a new depth
    /// buffer to its render target and reads the answer alone.
    #[must_use]
    pub fn add_attached_surface(&self, surface: u32, attached: u32) -> u32 {
        let answer = self.put_on(surface, attached);
        let call = "IDirectDrawSurface::AddAttachedSurface";
        self.line(call, &[surface, attached], &[], answer);
        answer
    }

    fn put_on(&self, surface: u32, attached: u32) -> u32 {
        let state = &mut *self.state.borrow_mut();
        let caps = |id| state.surfaces.get(&id).map(|kept| kept.caps);
        let (Some(on), Some(depth)) = (caps(surface), caps(attached)) else {
            return DDERR_INVALIDOBJECT;
        };
        if surface == attached || on & DDSCAPS_ZBUFFER != 0 || depth & DDSCAPS_ZBUFFER == 0 {
            return DDERR_CANNOTATTACHSURFACE;
        }
        if state.surfaces.values().any(|kept| kept.depth == attached) {
            return DDERR_SURFACEALREADYATTACHED;
        }
        let Some(kept) = state.surfaces.get_mut(&surface) else {
            return DDERR_INVALIDOBJECT;
        };
        if kept.depth != 0 {
            return DDERR_UNSUPPORTED;
        }
        kept.depth = attached;
        if let Some(depth) = state.surfaces.get_mut(&attached) {
            depth.refs += 1;
        }
        DD_OK
    }

    /// `DeleteAttachedSurface`: 0, the depth buffer `attached` parted from
    /// `surface` and its count let down; at 0 it goes. `flags` are shown and
    /// not read. `DDERR_CANNOTDETACHSURFACE` for none handed or one not on
    /// `surface`, as Wine's; `DDERR_INVALIDOBJECT` for no such surface. A flip
    /// chain's back never parts. No run reached it: the reading of its one
    /// caller, who parts the depth buffer from its render target, then
    /// releases it, reading nothing back.
    #[must_use]
    pub fn delete_attached_surface(&self, surface: u32, flags: u32, attached: u32) -> u32 {
        let answer = self.part(surface, attached);
        let call = "IDirectDrawSurface::DeleteAttachedSurface";
        self.line(call, &[surface, flags, attached], &[], answer);
        answer
    }

    fn part(&self, surface: u32, attached: u32) -> u32 {
        {
            let mut state = self.state.borrow_mut();
            let Some(kept) = state.surfaces.get_mut(&surface) else {
                return DDERR_INVALIDOBJECT;
            };
            if attached == 0 || kept.depth != attached {
                return DDERR_CANNOTDETACHSURFACE;
            }
            kept.depth = 0;
        }
        self.drop_surface(attached);
        DD_OK
    }

    /// The depth buffer attached to `target`; `None` for none or no such
    /// surface. What a `Direct3D` stand-in tests a device's depth against.
    #[must_use]
    pub fn depth_of(&self, target: u32) -> Option<u32> {
        let state = self.state.borrow();
        let kept = state.surfaces.get(&target)?;
        Some(kept.depth).filter(|depth| *depth != 0)
    }

    /// The masks of 16-bit surface `surface`, as its description asked or
    /// 5-6-5; `None` for an 8-bit one, a depth buffer or no such surface.
    /// What a `Direct3D` stand-in reads a texture's pixels and draws a
    /// target's by.
    #[must_use]
    pub fn format_of(&self, surface: u32) -> Option<Masks> {
        let bits = self.with_surface(surface, |buffer| buffer.bits)?;
        let state = self.state.borrow();
        let kept = state.surfaces.get(&surface)?;
        let colour = bits == 16 && kept.caps & DDSCAPS_ZBUFFER == 0;
        colour.then_some(kept.masks)
    }

    /// The answer of a slot with no front: `DDERR_UNSUPPORTED` and one
    /// `surfaces.absent` line, the slot's offset as `ddraw.h` numbers it.
    #[must_use]
    pub fn absent(&self, interface: &str, slot: u32) -> u32 {
        let i = oxide_trace::__shown!(slot);
        self.desk.quiet(|| {
            log::debug!(c = interface, i:% = i; "surfaces.absent");
        });
        DDERR_UNSUPPORTED
    }

    /// A `QueryInterface` no stand-in serves, of the object (`surface`
    /// `None`) or a surface: `E_NOINTERFACE`, the IID shown as its 4 words.
    #[must_use]
    pub fn query_refused(&self, surface: Option<u32>, iid: [u32; 4]) -> u32 {
        let [a, b, c, d] = iid;
        match surface {
            None => self.line(
                "IDirectDraw::QueryInterface",
                &[a, b, c, d],
                &[],
                E_NOINTERFACE,
            ),
            Some(surface) => self.line(
                "IDirectDrawSurface::QueryInterface",
                &[surface, a, b, c, d],
                &[],
                E_NOINTERFACE,
            ),
        }
        E_NOINTERFACE
    }

    /// Writes `line` around whatever the desk keeps across a line: for a
    /// stand-in over these surfaces, whose lines need the same.
    pub fn quiet(&self, line: impl FnOnce()) {
        self.desk.quiet(line);
    }
}
