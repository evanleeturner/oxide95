// SPDX-License-Identifier: MIT
//! Ink on a context's pixels: a colour made an index through the colours the
//! pixels read through, a box filled, and a run of glyphs inked, each clipped
//! to a box and to the picture, so a wild size costs the pixels that land and
//! no more.

use draw::easel::{Buffer, Palette};

use crate::face::Cell;

/// A number's bits as a signed number, two's complement: `cast_signed` is
/// newer than the crate's Rust.
pub(crate) const fn signed(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

/// A box of a picture's pixels: `left` and `top` inside it, `right` and
/// `bottom` just past it; empty when a side meets or passes its other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

impl Clip {
    /// A `RECT`'s four numbers, left, top, right and bottom, each read signed.
    #[must_use]
    pub fn of(rect: [u32; 4]) -> Self {
        let [left, top, right, bottom] = rect.map(|n| i64::from(signed(n)));
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The whole of `buffer`'s picture.
    #[must_use]
    pub fn picture(buffer: &Buffer) -> Self {
        Self {
            left: 0,
            top: 0,
            right: i64::from(buffer.width),
            bottom: i64::from(buffer.height),
        }
    }

    /// The pixels inside both.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// Calls `visit` with each pixel inside, row by row, as a picture's
    /// numbers; a pixel left of or above the picture is skipped, so a caller
    /// ands the picture in first.
    fn each(self, mut visit: impl FnMut(u32, u32)) {
        for y in self.top..self.bottom {
            for x in self.left..self.right {
                if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
                    visit(x, y);
                }
            }
        }
    }
}

/// One character placed on a line: its byte, its cell's left column, the
/// pixels to the next character's, and whether it is underlined alone, as
/// `DrawTextA`'s `&` marks one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub byte: u8,
    pub left: i64,
    pub advance: i64,
    pub underline: bool,
}

/// The index `color`, a `COLORREF`, draws with through `colors`:
/// `PALETTEINDEX`, high byte 1, its low byte; any other, RGB and `PALETTERGB`
/// alike, the entry nearest by squared distance, the lowest on a tie.
/// Windows maps plain RGB on a palette device to its 20 static colours; the
/// page and the desktop have none, so all 256 are searched.
#[must_use]
pub fn index(color: u32, colors: &Palette) -> u8 {
    let [red, green, blue, kind] = color.to_le_bytes();
    if kind == 1 {
        return red;
    }
    let distance = |at: u8| {
        let [b, g, r, _] = colors.zero_rgb(at).to_le_bytes();
        let square = |one: u8, other: u8| (i32::from(one) - i32::from(other)).pow(2);
        square(r, red) + square(g, green) + square(b, blue)
    };
    (0..=u8::MAX).min_by_key(|at| distance(*at)).unwrap_or(0)
}

/// Fills the pixels of `area` inside the picture with `index`.
pub fn fill(buffer: &mut Buffer, area: Clip, index: u8) {
    let inside = area.and(Clip::picture(buffer));
    inside.each(|x, y| buffer.put(x, y, index));
}

/// Inks each of `placed` in `cell`'s face, the cells' top at `top`, with
/// `index`, inside `clip` and the picture: a glyph tested over its own box
/// widened by the cell's overhang, then the font's underline and strikeout,
/// or a character's own underline, across its advance, the pen's width tall.
pub fn ink(buffer: &mut Buffer, cell: Cell, top: i64, placed: &[Placed], index: u8, clip: Clip) {
    let inside = clip.and(Clip::picture(buffer));
    let reach = cell.overhang();
    let (height, pen) = (i64::from(cell.height), i64::from(cell.pen));
    for glyph in placed {
        let corner = (glyph.left, top);
        let around = Clip {
            left: glyph.left.saturating_sub(reach),
            top: top.saturating_sub(reach),
            right: glyph.left.saturating_add(i64::from(cell.advance) + reach),
            bottom: top.saturating_add(height + reach),
        };
        around.and(inside).each(|x, y| {
            if cell.inks(glyph.byte, corner, (i64::from(x), i64::from(y))) {
                buffer.put(x, y, index);
            }
        });
        let (from, to) = (glyph.left, glyph.left.saturating_add(glyph.advance));
        let line = |row: i64| Clip {
            left: from.min(to),
            top: row,
            right: from.max(to),
            bottom: row.saturating_add(pen),
        };
        if cell.underline || glyph.underline {
            fill(buffer, line(cell.row(top, 7)).and(inside), index);
        }
        if cell.strikeout {
            fill(buffer, line(cell.row(top, 4)).and(inside), index);
        }
    }
}
