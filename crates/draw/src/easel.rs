// SPDX-License-Identifier: MIT
//! The portable part every target shares: the buffers, the palettes, the
//! contexts and the objects they hold, and the screen. A blit, a fill of bits
//! and the palette's lookup are here; a back sees [`Shown`] alone, once a
//! present.
//!
//! A palette entry is kept as `0RGB`, Windows' `RGBQUAD` as memory holds it,
//! so the two conversions a back needs are one read away.
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::ops::Range;

pub use window::Fit;

/// `DEFAULT_PALETTE`, a context's palette before any is selected.
const STOCK_PALETTE: u32 = 15;
/// `STOCK_LAST`: the highest index `GetStockObject` knows.
const STOCK_LAST: u32 = 19;
/// One past `STOCK_LAST`: a memory context's first bitmap, which no caller
/// can ask for by index.
const STOCK_BITMAP: u32 = STOCK_LAST + 1;
/// `WHITE_BRUSH`, a context's brush before any is selected, as Microsoft
/// names a new context's.
const STOCK_BRUSH: u32 = 0;
/// `BLACK_PEN`, a context's pen before any is selected.
const STOCK_PEN: u32 = 7;
/// The stock pens' indexes: `WHITE_PEN`, `BLACK_PEN`, `NULL_PEN`, `DC_PEN`.
const STOCK_PENS: [u32; 4] = [6, 7, 8, 19];
/// `MM_TEXT`, a context's mapping mode before any is set: one unit a pixel.
const MM_TEXT: u32 = 1;
/// `MM_ANISOTROPIC`, the last mapping mode.
const MM_LAST: u32 = 8;
/// `SYSTEM_FONT`, a context's font before any is selected.
const STOCK_FONT: u32 = 13;
/// The stock fonts' indexes: `OEM_FIXED_FONT` to `DEVICE_DEFAULT_FONT`, then
/// `SYSTEM_FIXED_FONT` and `DEFAULT_GUI_FONT`; 15 between them is the palette.
const STOCK_FONTS: [u32; 7] = [10, 11, 12, 13, 14, 16, 17];
/// Where stock handles begin; handles made begin past them all.
const STOCK_BASE: u32 = 0x80;
/// The first handle made.
const FIRST: u32 = 0x100;
/// The most bytes a picture holds: a wild header is refused, never allocated.
const MOST_BYTES: u64 = 1 << 30;

/// The handle of the stock object at `index`.
const fn stock(index: u32) -> u32 {
    STOCK_BASE + index
}

/// The `COLORREF` a stock brush or pen draws: `DC_BRUSH` white and `DC_PEN`
/// black, their colours before any is set; `None` for the null brush and
/// pen, and for a handle not a stock brush or pen.
const fn stock_color(object: u32) -> Option<u32> {
    match object.wrapping_sub(STOCK_BASE) {
        0 | 6 | 18 => Some(0x00ff_ffff),
        1 => Some(0x00c0_c0c0),
        2 => Some(0x0080_8080),
        3 => Some(0x0040_4040),
        4 | 7 | 19 => Some(0),
        _ => None,
    }
}

/// One palette: 256 entries, each `0RGB`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette(pub [u32; 256]);

impl Palette {
    /// All black.
    #[must_use]
    pub const fn black() -> Self {
        Self([0; 256])
    }

    /// `entries` of Windows' `PALETTEENTRY`, each 32 bits as memory holds it
    /// (red in the low byte, its flags high), set from `start`; the count set.
    pub fn set_entries(&mut self, start: u32, entries: &[u32]) -> u32 {
        self.set(start, entries, |word| {
            ((word & 0xff) << 16) | (word & 0xff00) | ((word >> 16) & 0xff)
        })
    }

    /// `quads` of Windows' `RGBQUAD`, each 32 bits as memory holds it (blue
    /// in the low byte), set from `start`; the count set.
    pub fn set_quads(&mut self, start: u32, quads: &[u32]) -> u32 {
        self.set(start, quads, |word| word & 0x00ff_ffff)
    }

    fn set(&mut self, start: u32, words: &[u32], convert: impl Fn(u32) -> u32) -> u32 {
        let mut count = 0;
        let slots = self.0.iter_mut().skip(start as usize);
        for (slot, word) in slots.zip(words) {
            *slot = convert(*word);
            count += 1;
        }
        count
    }

    /// The entry at `index` as `u32` `0RGB`: softbuffer's pixel.
    #[must_use]
    pub const fn zero_rgb(&self, index: u8) -> u32 {
        self.0[index as usize]
    }

    /// The entry at `index` as RGBA bytes, opaque: `ImageData`'s pixel.
    #[must_use]
    pub const fn rgba(&self, index: u8) -> [u8; 4] {
        let [blue, green, red, _] = self.0[index as usize].to_le_bytes();
        [red, green, blue, 0xff]
    }

    /// The entry at `index` as Windows' `PALETTEENTRY`, flags 0, which is
    /// also its `COLORREF`.
    #[must_use]
    pub const fn entry(&self, index: u8) -> u32 {
        let [blue, green, red, _] = self.0[index as usize].to_le_bytes();
        u32::from_le_bytes([red, green, blue, 0])
    }

    /// The index `color`, a `COLORREF`, draws with: `PALETTEINDEX`, high
    /// byte 1, its low byte; any other, RGB and `PALETTERGB` alike, the entry
    /// nearest by squared distance, the lowest on a tie. Windows maps plain
    /// RGB on a palette device to its 20 static colours; the page and the
    /// desktop have none, so all 256 are searched.
    #[must_use]
    pub fn nearest(&self, color: u32) -> u8 {
        let [red, green, blue, kind] = color.to_le_bytes();
        if kind == 1 {
            return red;
        }
        let distance = |at: u8| {
            let [b, g, r, _] = self.zero_rgb(at).to_le_bytes();
            let square = |one: u8, other: u8| (i32::from(one) - i32::from(other)).pow(2);
            square(r, red) + square(g, green) + square(b, blue)
        };
        (0..=u8::MAX).min_by_key(|at| distance(*at)).unwrap_or(0)
    }
}

/// `0RGB` as a `COLORREF`, red in the low byte.
const fn colorref(zero_rgb: u32) -> u32 {
    let [blue, green, red, _] = zero_rgb.to_le_bytes();
    u32::from_le_bytes([red, green, blue, 0])
}

/// A picture's pixels: `bits` each, `pitch` bytes a row, the rows in memory
/// top first unless `bottom_up`. An 8-bit pixel is a palette's index; a
/// 16-bit pixel is a word, low byte first, its colour 5-6-5 red, green,
/// blue. A blit of a program's bits draws on 8-bit pictures alone; a
/// pixel, a rectangle and text draw at either depth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buffer {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub bottom_up: bool,
    /// 8 or 16.
    pub bits: u32,
    pub pixels: Vec<u8>,
    /// Its own colours, a DIB section's; `None` reads through the palette
    /// last realized.
    pub table: Option<Palette>,
}

impl Buffer {
    /// All index 0; each row rounded up to 4 bytes, as a DIB's; `None` past
    /// `MOST_BYTES`.
    #[must_use]
    pub fn sized(width: u32, height: u32, bottom_up: bool) -> Option<Self> {
        Self::sized_bits(width, height, bottom_up, 8)
    }

    /// [`Self::sized`] at `bits` a pixel, all 0; `None` past `MOST_BYTES` or
    /// for a depth but 8 or 16.
    #[must_use]
    pub fn sized_bits(width: u32, height: u32, bottom_up: bool, bits: u32) -> Option<Self> {
        if bits != 8 && bits != 16 {
            return None;
        }
        let pitch = (u64::from(width) * u64::from(bits / 8) + 3) & !3;
        let bytes = pitch * u64::from(height);
        if bytes > MOST_BYTES {
            return None;
        }
        Some(Self {
            width,
            height,
            pitch: u32::try_from(pitch).ok()?,
            bottom_up,
            bits,
            pixels: vec![0; usize::try_from(bytes).ok()?],
            table: None,
        })
    }

    /// [`Self::sized`], or a picture of no pixels past `MOST_BYTES`.
    #[must_use]
    pub fn new(width: u32, height: u32, bottom_up: bool) -> Self {
        Self::sized(width, height, bottom_up).unwrap_or(Self {
            width: 0,
            height: 0,
            pitch: 0,
            bottom_up,
            bits: 8,
            pixels: Vec::new(),
            table: None,
        })
    }

    /// Where the picture's row `y` starts in `pixels`.
    fn row(&self, y: u32) -> usize {
        let row = if self.bottom_up {
            self.height - 1 - y
        } else {
            y
        };
        (row * self.pitch) as usize
    }

    /// The pixel at `x`, `y` of the picture, whichever way its rows lie.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> u8 {
        self.pixels[self.row(y) + x as usize]
    }

    /// Sets the pixel at `x`, `y` of the picture, whichever way its rows lie;
    /// it panics outside the picture, so a caller clips first.
    pub fn put(&mut self, x: u32, y: u32, index: u8) {
        let at = self.row(y) + x as usize;
        self.pixels[at] = index;
    }

    /// Where the pixel at `x`, `y` starts in `pixels`, at either depth.
    fn at(&self, x: u32, y: u32) -> usize {
        self.row(y) + (x * (self.bits / 8)) as usize
    }

    /// The pixel at `x`, `y` as a number: an 8-bit picture's index, a 16-bit
    /// picture's word, low byte first.
    fn value(&self, x: u32, y: u32) -> u16 {
        let at = self.at(x, y);
        if self.bits == 16 {
            u16::from_le_bytes([self.pixels[at], self.pixels[at + 1]])
        } else {
            u16::from(self.pixels[at])
        }
    }

    /// Sets the pixel at `x`, `y` to `value`, an 8-bit picture its low byte; it
    /// panics outside the picture, as [`Self::put`].
    pub fn set_value(&mut self, x: u32, y: u32, value: u16) {
        let at = self.at(x, y);
        let [low, high] = value.to_le_bytes();
        self.pixels[at] = low;
        if self.bits == 16 {
            self.pixels[at + 1] = high;
        }
    }

    /// The pixel `color`, a `COLORREF`, draws as here: at 8 bits the index
    /// [`Palette::nearest`] finds in `colors`; at 16 the 5-6-5 word of its
    /// red, green and blue each cut to its top bits, a `PALETTEINDEX` first
    /// read through `colors`.
    #[must_use]
    pub fn value_of(&self, color: u32, colors: &Palette) -> u16 {
        if self.bits != 16 {
            return u16::from(colors.nearest(color));
        }
        let [kind, low] = [color >> 24, color & 0xff];
        let rgb = if kind == 1 {
            colors.entry(u8::try_from(low).unwrap_or(0))
        } else {
            color
        };
        let [red, green, blue, _] = rgb.to_le_bytes();
        (u16::from(red >> 3) << 11) | (u16::from(green >> 2) << 5) | u16::from(blue >> 3)
    }

    /// The pixel at `x`, `y` as a `COLORREF`: an index's entry in `colors`,
    /// a 5-6-5 word each part widened by its own top bits; `None` outside
    /// the picture.
    #[must_use]
    pub fn color_at(&self, x: u32, y: u32, colors: &Palette) -> Option<u32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let value = self.value(x, y);
        Some(if self.bits == 16 {
            colorref(five_six_five(value))
        } else {
            colors.entry(u8::try_from(value).unwrap_or(0))
        })
    }

    /// The low 32 bits of the pixels' address, the number a program is
    /// answered. On a 32-bit target, the page's and Windows', it is the
    /// pointer; on a 64-bit host, a number that is not 0 and nothing more:
    /// the ports build for 32 bits alone, and a host test writes through
    /// [`Easel::with_buffer`].
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the answer is the address's low 32 bits, at every width"
    )]
    pub fn address(&self) -> u32 {
        self.pixels.as_ptr().addr() as u32
    }
}

/// A number's bits as a signed number, two's complement: `cast_signed` is
/// newer than the crate's Rust.
pub(crate) const fn signed(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

/// A signed number's bits as a number, the file's way of reading an answer.
pub(crate) const fn unsigned(value: i32) -> u32 {
    u32::from_ne_bytes(value.to_ne_bytes())
}

/// A rectangle in a picture's pixels, its corner and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    #[must_use]
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x: signed(x),
            y: signed(y),
            width: signed(width),
            height: signed(height),
        }
    }
}

/// The buffer last shown, and the palette its indexes read through: all that
/// crosses to a back. Named apart from the call fronts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    /// 8, each pixel an index through `palette`; or 16, each a 5-6-5 word.
    pub bits: u32,
    pub pixels: Vec<u8>,
    pub palette: Palette,
}

/// A 5-6-5 word as `0RGB`, each part widened by its own top bits, so 0 is
/// black and `0xffff` white.
fn five_six_five(word: u16) -> u32 {
    let word = u32::from(word);
    let widen = |part: u32, size: u32| (part << (8 - size)) | (part >> (2 * size - 8));
    let (red, green, blue) = (word >> 11, (word >> 5) & 0x3f, word & 0x1f);
    (widen(red, 5) << 16) | (widen(green, 6) << 8) | widen(blue, 5)
}

/// How a back fills a surface sized other than the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scale {
    /// The largest whole factor, centred, black around: [`Fit::whole`].
    #[default]
    Whole,
    /// The picture at its own size from the top left corner, the rest black:
    /// [`Shown::to_zero_rgb`].
    Corner,
}

/// What [`Shown::to_zero_rgb_sized`] or [`Shown::to_zero_rgb_cornered`]
/// wrote: its words' width and height, and the fit they were drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Painted {
    pub width: u32,
    pub height: u32,
    /// [`Fit::whole`] of the picture on the surface, `None` when no whole
    /// factor fits it or its size is not known; a cornered paint's factor at
    /// 0,0.
    pub fit: Option<Fit>,
}

impl Shown {
    /// The pixel at `x` of `row` as `0RGB`, by the picture's depth.
    fn zero_rgb_at(&self, row: &[u8], x: usize) -> u32 {
        if self.bits == 16 {
            five_six_five(u16::from_le_bytes([row[2 * x], row[2 * x + 1]]))
        } else {
            self.palette.zero_rgb(row[x])
        }
    }

    /// The picture as `0RGB` into rows `width` words wide, what fits from the
    /// top left corner, the rest of `into` 0: a window sized other than the
    /// picture, never scaled and never sheared.
    pub fn to_zero_rgb(&self, into: &mut [u32], width: u32) {
        into.fill(0);
        let rows = self.pixels.chunks_exact(self.pitch.max(1) as usize);
        for (slots, row) in into.chunks_exact_mut(width.max(1) as usize).zip(rows) {
            for (x, slot) in slots.iter_mut().take(self.width as usize).enumerate() {
                *slot = self.zero_rgb_at(row, x);
            }
        }
    }

    /// The picture as `0RGB` into rows `width` words wide, filled by `scale`;
    /// the surface's height is the whole rows `into` holds. The fit drawn, or
    /// `None` when [`Scale::Corner`] was asked or no whole factor fits (a
    /// surface smaller than the picture on either side), each of which fills
    /// as [`Shown::to_zero_rgb`]. Every word outside the drawn box is 0; a
    /// surface the picture's own size gets the words `to_zero_rgb` writes.
    pub fn to_zero_rgb_scaled(&self, into: &mut [u32], width: u32, scale: Scale) -> Option<Fit> {
        let height = u32::try_from(into.len() / width.max(1) as usize).unwrap_or(u32::MAX);
        let fit = match scale {
            Scale::Whole => Fit::whole((self.width, self.height), (width, height)),
            Scale::Corner => None,
        };
        let Some(fit) = fit else {
            self.to_zero_rgb(into, width);
            return None;
        };
        let (line, factor) = (width as usize, fit.factor as usize);
        let (left, drawn) = (fit.x as usize, factor * self.width as usize);
        let (above, mut rest) = into.split_at_mut(line * fit.y as usize);
        above.fill(0);
        let rows = self.pixels.chunks_exact(self.pitch.max(1) as usize);
        for row in rows.take(self.height as usize) {
            let (block, after) = rest.split_at_mut(line * factor);
            let (first, copies) = block.split_at_mut(line);
            let (strip, picture) = first.split_at_mut(left);
            let (picture, right) = picture.split_at_mut(drawn);
            strip.fill(0);
            right.fill(0);
            for (x, slots) in picture.chunks_exact_mut(factor).enumerate() {
                slots.fill(self.zero_rgb_at(row, x));
            }
            for copy in copies.chunks_exact_mut(line) {
                copy.copy_from_slice(first);
            }
            rest = after;
        }
        rest.fill(0);
        Some(fit)
    }

    /// The picture as `0RGB` into `into`, sized here, for a back whose host
    /// takes words of their own size: on a `surface` sized other than the
    /// picture that a whole factor fits, the surface's words at
    /// [`Scale::Whole`]; else the picture's own words as
    /// [`Shown::to_zero_rgb`] writes them, which the host clips to a smaller
    /// surface. `surface` is `None` when its size is not known.
    pub fn to_zero_rgb_sized(&self, into: &mut Vec<u32>, surface: Option<(u32, u32)>) -> Painted {
        let picture = (self.width, self.height);
        let fit = surface.and_then(|surface| Fit::whole(picture, surface));
        match (surface, fit) {
            (Some((width, height)), Some(_)) if (width, height) != picture => {
                into.resize(width as usize * height as usize, 0);
                let fit = self.to_zero_rgb_scaled(into, width, Scale::Whole);
                Painted { width, height, fit }
            }
            _ => {
                into.resize(self.width as usize * self.height as usize, 0);
                self.to_zero_rgb(into, self.width);
                Painted {
                    width: self.width,
                    height: self.height,
                    fit,
                }
            }
        }
    }

    /// The picture as `0RGB` into `into`, sized to `surface`: the picture at
    /// `factor` from the surface's top left corner, clipped to it, every
    /// other word 0. For a back whose world is told a smaller screen than the
    /// real one, on a surface no whole factor fits: the world's factor, never
    /// a factor of one. The fit is `factor` at 0,0 whether or not the picture
    /// reaches the surface's edges; a factor of 0 is taken as 1. Where
    /// [`Fit::whole`] lands at 0,0 at the same factor the words are
    /// [`Shown::to_zero_rgb_scaled`]'s; at factor 1 they are
    /// [`Shown::to_zero_rgb`]'s, cropped.
    pub fn to_zero_rgb_cornered(
        &self,
        into: &mut Vec<u32>,
        surface: (u32, u32),
        factor: u32,
    ) -> Painted {
        let (width, height) = surface;
        let factor = factor.max(1);
        into.clear();
        into.resize(width as usize * height as usize, 0);
        let (line, step) = (width as usize, factor as usize);
        let drawn = line.min(step * self.width as usize);
        let rows = self.pixels.chunks_exact(self.pitch.max(1) as usize);
        let scaled_rows = rows
            .take(self.height as usize)
            .flat_map(|row| core::iter::repeat_n(row, step));
        for (slots, row) in into.chunks_exact_mut(line.max(1)).zip(scaled_rows) {
            for (x, slot) in slots[..drawn].iter_mut().enumerate() {
                *slot = self.zero_rgb_at(row, x / step);
            }
        }
        let fit = Fit { factor, x: 0, y: 0 };
        Painted {
            width,
            height,
            fit: Some(fit),
        }
    }

    /// The picture as RGBA, 4 bytes a pixel, row by row with no gap, into `into`;
    /// a smaller `into` takes what fits, a larger keeps its rest.
    pub fn to_rgba(&self, into: &mut [u8]) {
        let rows = self.pixels.chunks_exact(self.pitch.max(1) as usize);
        let words =
            rows.flat_map(|row| (0..self.width as usize).map(move |x| self.zero_rgb_at(row, x)));
        for (slot, word) in into.chunks_exact_mut(4).zip(words) {
            let [blue, green, red, _] = word.to_le_bytes();
            slot.copy_from_slice(&[red, green, blue, 0xff]);
        }
    }
}

/// Where the program's pictures are shown: the seam between the calls and a
/// target. The page's, softbuffer's, and under Wine a real window's.
pub trait Back {
    /// `shown` is the picture now: the back shows it or keeps it to show.
    fn present(&self, shown: &Shown);
}

/// A borrowed back: each of a program's files keeps its own front and all
/// share the one back.
impl<B: Back> Back for &B {
    fn present(&self, shown: &Shown) {
        (**self).present(shown);
    }
}

/// One context: the window it draws on, or a memory context's buffer, what
/// it has selected, and its mapping mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Context {
    /// `Some` a window's (0 the whole screen), whose pixels are the screen.
    window: Option<u32>,
    bitmap: u32,
    palette: u32,
    /// A font made by [`Easel::create_font`], or a stock font.
    font: u32,
    /// A stock brush, or another stock object no slot below names.
    brush: u32,
    /// A stock pen.
    pen: u32,
    /// `SetMapMode`'s mode, kept and never read: every context draws in
    /// pixels.
    mode: u32,
}

/// What a handle names, past the contexts and the stock.
#[derive(Clone, Debug)]
enum Object {
    Palette(Palette),
    Bitmap(Buffer),
    /// A font: its record is the text crate's, kept by this handle.
    Font,
}

/// The slot of a context an object is selected into.
#[derive(Clone, Copy)]
enum Slot {
    Bitmap,
    Palette,
    Font,
    Brush,
    Pen,
}

struct State {
    next: u32,
    contexts: BTreeMap<u32, Context>,
    objects: BTreeMap<u32, Object>,
    /// The pixels every window's context draws on.
    screen: Buffer,
    /// The colours last realized: what a table-less picture reads through.
    realized: Palette,
    /// The colours the screen is showing.
    colors: Palette,
}

impl State {
    fn handle(&mut self) -> u32 {
        let handle = self.next;
        self.next += 1;
        handle
    }

    /// The pixels `dc` draws on; `None` for a memory context holding no
    /// buffer, or no such context.
    fn pixels(&self, dc: u32) -> Option<&Buffer> {
        let context = self.contexts.get(&dc)?;
        if context.window.is_some() {
            return Some(&self.screen);
        }
        match self.objects.get(&context.bitmap) {
            Some(Object::Bitmap(buffer)) => Some(buffer),
            _ => None,
        }
    }

    fn pixels_mut(&mut self, dc: u32) -> Option<&mut Buffer> {
        let context = self.contexts.get(&dc)?;
        if context.window.is_some() {
            return Some(&mut self.screen);
        }
        match self.objects.get_mut(&context.bitmap) {
            Some(Object::Bitmap(buffer)) => Some(buffer),
            _ => None,
        }
    }

    fn is_window(&self, dc: u32) -> bool {
        self.contexts.get(&dc).is_some_and(|c| c.window.is_some())
    }

    fn selected(&self, object: u32) -> bool {
        self.contexts.values().any(|c| {
            c.bitmap == object
                || c.palette == object
                || c.font == object
                || c.brush == object
                || c.pen == object
        })
    }
}

/// The columns and rows of `to`, counted from its corner, that land on a
/// picture `width` by `height`: a wild rectangle costs what lands and no more,
/// and a negative size, a mirror, lands nothing.
fn landing(to: Area, width: u32, height: u32) -> (Range<i64>, Range<i64>) {
    let cut = |at: i32, size: i32, whole: u32| {
        let (at, size) = (i64::from(at), i64::from(size));
        (-at).max(0)..size.min(i64::from(whole) - at)
    };
    (cut(to.x, to.width, width), cut(to.y, to.height, height))
}

/// The source pixels `from` of `source`, scaled by nearest pixel to `to`'s
/// size, for what lands on a picture of `size`, each its index or word; a pixel
/// outside reads `None`.
fn scaled(source: &Buffer, from: Area, to: Area, size: (u32, u32)) -> Vec<Option<u16>> {
    let inside = |x: i64, y: i64| {
        (0..i64::from(source.width)).contains(&x) && (0..i64::from(source.height)).contains(&y)
    };
    let (columns, rows) = landing(to, size.0, size.1);
    let mut taken = Vec::new();
    for row in rows {
        let y = i64::from(from.y) + row * i64::from(from.height) / i64::from(to.height);
        for column in columns.clone() {
            let x = i64::from(from.x) + column * i64::from(from.width) / i64::from(to.width);
            taken.push(inside(x, y).then(|| {
                let (x, y) = (u32::try_from(x).unwrap_or(0), u32::try_from(y).unwrap_or(0));
                source.value(x, y)
            }));
        }
    }
    taken
}

/// `taken`, what lands of `to` row by row, onto `target`, of its depth.
fn paste(target: &mut Buffer, to: Area, taken: &[Option<u16>]) {
    let (columns, rows) = landing(to, target.width, target.height);
    let mut pixels = taken.iter();
    for row in rows {
        for column in columns.clone() {
            let value = pixels.next().copied().flatten();
            let (x, y) = (i64::from(to.x) + column, i64::from(to.y) + row);
            if let (Some(value), Ok(x), Ok(y)) = (value, u32::try_from(x), u32::try_from(y)) {
                target.set_value(x, y, value);
            }
        }
    }
}

/// One program's drawing: its objects, its contexts, its screen, and the back
/// that shows it.
pub struct Easel<B> {
    back: B,
    state: RefCell<State>,
}

impl<B: Back> Easel<B> {
    /// A screen `width` by `height`, all index 0, all black.
    pub fn new(back: B, width: u32, height: u32) -> Self {
        Self {
            back,
            state: RefCell::new(State {
                next: FIRST,
                contexts: BTreeMap::new(),
                objects: BTreeMap::new(),
                screen: Buffer::new(width, height, false),
                realized: Palette::black(),
                colors: Palette::black(),
            }),
        }
    }

    /// The back this easel shows on, for an owner that must aim it.
    #[must_use]
    pub const fn back(&self) -> &B {
        &self.back
    }

    /// Whether the state is lent out now, a front having come back in from
    /// inside [`Self::with_buffer`] or [`Self::with_screen`]. One thread's
    /// answer: this type is not `Sync`, so a second thread is its owner's to
    /// keep out.
    #[must_use]
    pub fn held(&self) -> bool {
        self.state.try_borrow_mut().is_err()
    }

    /// The buffer's fields and pixels `run` is handed, a bitmap's by its
    /// handle: what a program's write through the bits pointer stands for
    /// where that pointer is not one. `None` for no such bitmap.
    pub fn with_buffer<T>(&self, bitmap: u32, run: impl FnOnce(&mut Buffer) -> T) -> Option<T> {
        match self.state.borrow_mut().objects.get_mut(&bitmap) {
            Some(Object::Bitmap(buffer)) => Some(run(buffer)),
            _ => None,
        }
    }

    /// The screen's buffer lent to `run`, as [`Self::with_buffer`] lends a
    /// bitmap's. `run` must not call this easel. Presents nothing.
    pub fn with_screen<T>(&self, run: impl FnOnce(&mut Buffer) -> T) -> T {
        run(&mut self.state.borrow_mut().screen)
    }

    /// A new screen `width` by `height`, all index 0, as a mode's change
    /// leaves it; `false`, the screen as it was, past `MOST_BYTES`. Presents
    /// nothing, and contexts on the screen draw on the new one.
    pub fn resize_screen(&self, width: u32, height: u32) -> bool {
        self.resize_screen_bits(width, height, 8)
    }

    /// [`Self::resize_screen`] at `bits` a pixel, 8 or 16; `false`, the
    /// screen as it was, for any other depth.
    pub fn resize_screen_bits(&self, width: u32, height: u32, bits: u32) -> bool {
        let Some(screen) = Buffer::sized_bits(width, height, false, bits) else {
            return false;
        };
        self.state.borrow_mut().screen = screen;
        true
    }

    /// Swaps the screen's pixels with the bitmap's, no copy, so each pixels'
    /// address moves with them; `false`, nothing moved, for no such bitmap or
    /// one of another shape. Presents nothing; a table stays where it was.
    pub fn swap_screen(&self, bitmap: u32) -> bool {
        let state = &mut *self.state.borrow_mut();
        let Some(Object::Bitmap(buffer)) = state.objects.get_mut(&bitmap) else {
            return false;
        };
        let screen = &mut state.screen;
        let same = (
            buffer.width,
            buffer.height,
            buffer.pitch,
            buffer.bottom_up,
            buffer.bits,
        ) == (
            screen.width,
            screen.height,
            screen.pitch,
            screen.bottom_up,
            screen.bits,
        );
        if same {
            core::mem::swap(&mut buffer.pixels, &mut screen.pixels);
        }
        same
    }

    /// `palette` becomes the colours the screen shows and a table-less picture
    /// reads through, as a hardware palette's load; `false` for no such
    /// palette. Presents nothing: what the screen shows takes the new colours
    /// at the next present.
    pub fn show_palette(&self, palette: u32) -> bool {
        let state = &mut *self.state.borrow_mut();
        let Some(Object::Palette(kept)) = state.objects.get(&palette) else {
            return false;
        };
        state.realized = kept.clone();
        state.colors = kept.clone();
        true
    }

    /// What the screen shows now.
    #[must_use]
    pub fn shown(&self) -> Shown {
        let state = self.state.borrow();
        Shown {
            width: state.screen.width,
            height: state.screen.height,
            pitch: state.screen.pitch,
            bits: state.screen.bits,
            pixels: state.screen.pixels.clone(),
            palette: state.colors.clone(),
        }
    }

    /// Hands what the screen shows to the back.
    pub fn present(&self) {
        self.back.present(&self.shown());
    }

    fn context(&self, window: Option<u32>) -> u32 {
        let state = &mut *self.state.borrow_mut();
        let handle = state.handle();
        state.contexts.insert(
            handle,
            Context {
                window,
                bitmap: stock(STOCK_BITMAP),
                palette: stock(STOCK_PALETTE),
                font: stock(STOCK_FONT),
                brush: stock(STOCK_BRUSH),
                pen: stock(STOCK_PEN),
                mode: MM_TEXT,
            },
        );
        handle
    }

    /// A context on `window`, 0 the whole screen.
    pub fn window_context(&self, window: u32) -> u32 {
        self.context(Some(window))
    }

    /// A memory context, every context being 8 bits.
    pub fn memory_context(&self) -> u32 {
        self.context(None)
    }

    /// Lets `dc` go; whether it was one.
    pub fn delete_context(&self, dc: u32) -> bool {
        self.state.borrow_mut().contexts.remove(&dc).is_some()
    }

    /// A palette of `entries`; its handle.
    pub fn create_palette(&self, entries: &[u32]) -> u32 {
        let mut palette = Palette::black();
        palette.set_entries(0, entries);
        let state = &mut *self.state.borrow_mut();
        let handle = state.handle();
        state.objects.insert(handle, Object::Palette(palette));
        handle
    }

    /// A bitmap, its handle.
    pub fn create_bitmap(&self, buffer: Buffer) -> u32 {
        let state = &mut *self.state.borrow_mut();
        let handle = state.handle();
        state.objects.insert(handle, Object::Bitmap(buffer));
        handle
    }

    /// Selects `palette` into `dc`; the one it had, 0 for no such context.
    pub fn select_palette(&self, dc: u32, palette: u32) -> u32 {
        self.state
            .borrow_mut()
            .contexts
            .get_mut(&dc)
            .map_or(0, |context| {
                core::mem::replace(&mut context.palette, palette)
            })
    }

    /// `entries` set in `palette` from `start`; the count set, 0 for no such
    /// palette.
    pub fn set_palette_entries(&self, palette: u32, start: u32, entries: &[u32]) -> u32 {
        match self.state.borrow_mut().objects.get_mut(&palette) {
            Some(Object::Palette(kept)) => kept.set_entries(start, entries),
            _ => 0,
        }
    }

    /// `dc`'s palette becomes the colours a table-less picture reads through,
    /// the page and the desktop having no hardware palette to load.
    pub fn realize(&self, dc: u32) {
        let state = &mut *self.state.borrow_mut();
        let palette = state.contexts.get(&dc).map(|context| context.palette);
        if let Some(Object::Palette(kept)) = palette.and_then(|at| state.objects.get(&at)) {
            state.realized = kept.clone();
        }
    }

    /// `quads` set in the table of the buffer `dc` holds, from `start`; the
    /// count set, 0 for a context holding none or a window's, as Windows
    /// answers one with no section selected.
    pub fn set_table(&self, dc: u32, start: u32, quads: &[u32]) -> u32 {
        let mut state = self.state.borrow_mut();
        if state.is_window(dc) {
            return 0;
        }
        state.pixels_mut(dc).map_or(0, |buffer| {
            buffer
                .table
                .get_or_insert_with(Palette::black)
                .set_quads(start, quads)
        })
    }

    /// The realized colours from `start`, as Windows' `PALETTEENTRY`, into
    /// `into`; the count written.
    pub fn system_entries(&self, start: u32, into: &mut [u32]) -> u32 {
        let state = self.state.borrow();
        let mut count = 0;
        for (slot, at) in into.iter_mut().zip(start..256) {
            *slot = state.realized.entry(u8::try_from(at).unwrap_or(0));
            count += 1;
        }
        count
    }

    /// Selects `object` into `dc`, a bitmap, a palette, a font, a pen or
    /// another stock object, a brush, each in its own slot; the one it had, 0
    /// for no such context, or for no such object.
    pub fn select(&self, dc: u32, object: u32) -> u32 {
        let state = &mut *self.state.borrow_mut();
        let slot = match state.objects.get(&object) {
            Some(Object::Bitmap(_)) => Slot::Bitmap,
            Some(Object::Palette(_)) => Slot::Palette,
            Some(Object::Font) => Slot::Font,
            None if object == stock(STOCK_BITMAP) => Slot::Bitmap,
            None if object == stock(STOCK_PALETTE) => Slot::Palette,
            None if STOCK_FONTS.iter().any(|index| stock(*index) == object) => Slot::Font,
            None if STOCK_PENS.iter().any(|index| stock(*index) == object) => Slot::Pen,
            None if (STOCK_BASE..FIRST).contains(&object) => Slot::Brush,
            None => return 0,
        };
        let Some(context) = state.contexts.get_mut(&dc) else {
            return 0;
        };
        let kept = match slot {
            Slot::Bitmap => &mut context.bitmap,
            Slot::Palette => &mut context.palette,
            Slot::Font => &mut context.font,
            Slot::Brush => &mut context.brush,
            Slot::Pen => &mut context.pen,
        };
        core::mem::replace(kept, object)
    }

    /// A font with no record here, its handle: the text crate keeps what it
    /// was made with by this handle. [`Self::delete_object`] lets it go as it
    /// does any object, and refuses it while it is selected.
    pub fn create_font(&self) -> u32 {
        let state = &mut *self.state.borrow_mut();
        let handle = state.handle();
        state.objects.insert(handle, Object::Font);
        handle
    }

    /// The font selected into `dc`, a stock font's handle or one made; `None`
    /// for no such context.
    #[must_use]
    pub fn font(&self, dc: u32) -> Option<u32> {
        self.state
            .borrow()
            .contexts
            .get(&dc)
            .map(|context| context.font)
    }

    /// Sets `dc`'s mapping mode to `mode`; the mode before, `None` for no
    /// such context or a mode not `MM_TEXT` to `MM_ANISOTROPIC`, nothing set.
    pub fn map_mode(&self, dc: u32, mode: u32) -> Option<u32> {
        if !(MM_TEXT..=MM_LAST).contains(&mode) {
            return None;
        }
        let state = &mut *self.state.borrow_mut();
        let context = state.contexts.get_mut(&dc)?;
        Some(core::mem::replace(&mut context.mode, mode))
    }

    /// The pixel at `x`, `y` of `dc`'s pixels as a `COLORREF`, through the
    /// colours they read through; `None` outside them, for a context holding
    /// none, or for no such context. Presents nothing.
    #[must_use]
    pub fn color_at(&self, dc: u32, x: i32, y: i32) -> Option<u32> {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        let state = self.state.borrow();
        let buffer = state.pixels(dc)?;
        let colors = buffer.table.as_ref().unwrap_or(&state.realized);
        buffer.color_at(x, y, colors)
    }

    /// Sets the pixel at `x`, `y` of `dc`'s pixels to `color`, a
    /// `COLORREF`, as [`Buffer::value_of`] draws it; the `COLORREF` it now
    /// reads, `None` outside the pixels, for a context holding none, or for
    /// no such context. A window's context is presented, as
    /// [`Self::draw_on`] presents one.
    pub fn set_pixel(&self, dc: u32, x: i32, y: i32, color: u32) -> Option<u32> {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        self.draw_on(dc, |buffer, colors| {
            (x < buffer.width && y < buffer.height).then(|| {
                buffer.set_value(x, y, buffer.value_of(color, colors));
                buffer.color_at(x, y, colors).unwrap_or(color)
            })
        })
        .flatten()
    }

    /// `Rectangle` on `dc`'s pixels: the box from `left`, `top` to just
    /// before `right`, `bottom`, its sides taken in either order, edged one
    /// pixel wide in the selected pen's colour and filled with the selected
    /// brush's, each a stock one; the null pen leaves the edge and draws
    /// the inside one pixel narrower and shorter, as Windows draws it, and
    /// the null brush leaves the inside. `None` for a context holding no
    /// pixels, or for no such context. A window's context is presented.
    pub fn rectangle(&self, dc: u32, [left, top, right, bottom]: [i32; 4]) -> Option<()> {
        let (brush, pen) = {
            let state = self.state.borrow();
            let context = state.contexts.get(&dc)?;
            (stock_color(context.brush), stock_color(context.pen))
        };
        let (left, right) = (i64::from(left.min(right)), i64::from(left.max(right)));
        let (top, bottom) = (i64::from(top.min(bottom)), i64::from(top.max(bottom)));
        let (right, bottom) = if pen.is_none() {
            (right - 1, bottom - 1)
        } else {
            (right, bottom)
        };
        self.draw_on(dc, |buffer, colors| {
            let within = |from: i64, to: i64, whole: u32| {
                from.clamp(0, i64::from(whole))..to.clamp(0, i64::from(whole))
            };
            let (brush, pen) = (
                brush.map(|color| buffer.value_of(color, colors)),
                pen.map(|color| buffer.value_of(color, colors)),
            );
            for y in within(top, bottom, buffer.height) {
                for x in within(left, right, buffer.width) {
                    let edge = x == left || x == right - 1 || y == top || y == bottom - 1;
                    let value = if edge && pen.is_some() { pen } else { brush };
                    if let (Some(value), Ok(x), Ok(y)) = (value, u32::try_from(x), u32::try_from(y))
                    {
                        buffer.set_value(x, y, value);
                    }
                }
            }
        })
    }

    /// The pixels `dc` draws on and the colours they read through, the
    /// buffer's own table else the palette last realized, lent to `run`; a
    /// window's context is then presented, the screen showing those colours,
    /// as a blit's landing is. `None`, `run` not called, for a context
    /// holding no pixels, or no such context. `run` must not call this easel.
    pub fn draw_on<T>(&self, dc: u32, run: impl FnOnce(&mut Buffer, &Palette) -> T) -> Option<T> {
        let (answer, shows) = {
            let state = &mut *self.state.borrow_mut();
            let shows = state.is_window(dc);
            let realized = state.realized.clone();
            let buffer = state.pixels_mut(dc)?;
            let colors = buffer.table.clone().unwrap_or(realized);
            let answer = run(buffer, &colors);
            if shows {
                state.colors = colors;
            }
            (answer, shows)
        };
        if shows {
            self.present();
        }
        Some(answer)
    }

    /// Lets `object` go; true for a stock object, never let go, and for one
    /// let go; false for one still selected, as Windows refuses, or no such.
    pub fn delete_object(&self, object: u32) -> bool {
        if (STOCK_BASE..FIRST).contains(&object) {
            return true;
        }
        let mut state = self.state.borrow_mut();
        !state.selected(object) && state.objects.remove(&object).is_some()
    }

    /// The stock object at `index`, 0 past `STOCK_LAST`.
    #[must_use]
    pub const fn stock_object(index: u32) -> u32 {
        if index > STOCK_LAST { 0 } else { stock(index) }
    }

    /// `from` of `source`'s pixels scaled onto `to` of `target`'s, each clipped
    /// to its picture; `Some(())` when both contexts hold pixels of one depth,
    /// 8 or 16 bits. A window's target is presented; at 8 bits its colours the
    /// source's table or the realized.
    pub fn blit(&self, target: u32, to: Area, source: u32, from: Area) -> Option<()> {
        let (taken, table) = {
            let state = self.state.borrow();
            let buffer = state.pixels(source)?;
            let onto = state.pixels(target)?;
            (buffer.bits == onto.bits && matches!(onto.bits, 8 | 16)).then_some(())?;
            let size = (onto.width, onto.height);
            (scaled(buffer, from, to, size), buffer.table.clone())
        };
        self.land(target, to, &taken, table)
    }

    /// `bits`, a picture of `width` by `height` with no table, its rows top
    /// first unless `bottom_up`, `from` of it onto `to` of `target`'s.
    pub fn draw_bits(
        &self,
        target: u32,
        to: Area,
        (width, height, bottom_up): (u32, u32, bool),
        bits: &[u8],
        from: Area,
    ) -> Option<()> {
        let mut source = Buffer::sized(width, height, bottom_up)?;
        let length = source.pixels.len().min(bits.len());
        source.pixels[..length].copy_from_slice(&bits[..length]);
        let size = {
            let state = self.state.borrow();
            let onto = state.pixels(target)?;
            (onto.bits == 8).then_some(())?;
            (onto.width, onto.height)
        };
        self.land(target, to, &scaled(&source, from, to, size), None)
    }

    fn land(
        &self,
        target: u32,
        to: Area,
        taken: &[Option<u16>],
        table: Option<Palette>,
    ) -> Option<()> {
        let shows = {
            let state = &mut *self.state.borrow_mut();
            let onto = state.pixels_mut(target)?;
            let indexed = onto.bits == 8;
            paste(onto, to, taken);
            let shows = state.is_window(target);
            // A 16-bit picture shows its words, 5-6-5, never a palette.
            if shows && indexed {
                state.colors = table.unwrap_or_else(|| state.realized.clone());
            }
            shows
        };
        if shows {
            self.present();
        }
        Some(())
    }
}
