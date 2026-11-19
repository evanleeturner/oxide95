// SPDX-License-Identifier: MIT
//! The one face: each printable character, `0x20` to `0x7e`, a few strokes on
//! a grid 5 columns by 9 rows, written by hand for this crate and copied from
//! no font; every other byte draws the default character, a box. It is drawn
//! with a round pen at any size, so every face name a program asks for takes
//! it. Proportional widths are a later face's: one advance serves them all.
//!
//! The grid's rows: 0 the capitals' top, 2 the small letters', 6 the
//! baseline, 8 the descenders' foot. A glyph is polylines apart by a space,
//! each a run of points apart by a `-`, each point two digits, its column
//! then its row; one point is a dot. The `-` keeps a long stroke from
//! reading as a program's address.

/// The glyphs of `0x20` to `0x7e`, in order.
const GLYPHS: [&str; 95] = [
    "",                                                   // space
    "20-24 26",                                           // !
    "10-12 30-32",                                        // "
    "11-15 31-35 02-42 04-44",                            // #
    "41-11-02-13-33-44-35-05 20-26",                      // $
    "06-40 00-10-11-01-00 35-45-46-36-35",                // %
    "46-13-11-20-31-32-04-05-16-26-44",                   // &
    "20-22",                                              // '
    "30-12-14-36",                                        // (
    "10-32-34-16",                                        // )
    "21-25 02-44 04-42",                                  // *
    "21-25 03-43",                                        // +
    "25-26-17",                                           // ,
    "03-43",                                              // -
    "26",                                                 // .
    "06-40",                                              // /
    "10-30-41-45-36-16-05-01-10 05-41",                   // 0
    "11-20-26 16-36",                                     // 1
    "01-10-30-41-42-06-46",                               // 2
    "01-10-30-41-42-33-13 33-44-45-36-16-05",             // 3
    "36-30-04-44",                                        // 4
    "40-00-03-33-44-45-36-06",                            // 5
    "30-10-01-05-16-36-45-44-33-03",                      // 6
    "00-40-16",                                           // 7
    "10-30-41-42-33-13-02-01-10 13-04-05-16-36-45-44-33", // 8
    "43-13-02-01-10-30-41-45-36-16",                      // 9
    "22 26",                                              // :
    "22 25-26-17",                                        // ;
    "41-03-45",                                           // <
    "02-42 04-44",                                        // =
    "01-43-05",                                           // >
    "01-10-30-41-42-23-24 26",                            // ?
    "46-16-05-01-10-30-41-44-24-22-42",                   // @
    "06-02-20-42-46 04-44",                               // A
    "00-30-41-42-33-03 33-44-45-36-06-00",                // B
    "41-30-10-01-05-16-36-45",                            // C
    "00-20-42-44-26-06-00",                               // D
    "40-00-06-46 03-33",                                  // E
    "40-00-06 03-33",                                     // F
    "41-30-10-01-05-16-36-45-43-23",                      // G
    "00-06 40-46 03-43",                                  // H
    "10-30 20-26 16-36",                                  // I
    "20-40 30-35-26-16-05",                               // J
    "00-06 40-04 13-46",                                  // K
    "00-06-46",                                           // L
    "06-00-23-40-46",                                     // M
    "06-00-46-40",                                        // N
    "10-30-41-45-36-16-05-01-10",                         // O
    "06-00-30-41-42-33-03",                               // P
    "10-30-41-45-36-16-05-01-10 24-46",                   // Q
    "06-00-30-41-42-33-03 23-46",                         // R
    "41-30-10-01-02-13-33-44-45-36-16-05",                // S
    "00-40 20-26",                                        // T
    "00-05-16-36-45-40",                                  // U
    "00-03-26-43-40",                                     // V
    "00-06-23-46-40",                                     // W
    "00-46 40-06",                                        // X
    "00-23-40 23-26",                                     // Y
    "00-40-06-46",                                        // Z
    "30-10-16-36",                                        // [
    "00-46",                                              // backslash
    "10-30-36-16",                                        // ]
    "02-20-42",                                           // ^
    "07-47",                                              // _
    "10-21",                                              // `
    "12-32-43-46 44-14-05-16-36-45",                      // a
    "00-06 03-12-32-43-45-36-16-05",                      // b
    "42-12-03-05-16-46",                                  // c
    "40-46 43-32-12-03-05-16-36-45",                      // d
    "04-44-43-32-12-03-05-16-46",                         // e
    "41-30-20-11-16 02-32",                               // f
    "42-47-38-18-07 43-32-12-03-04-15-35-44",             // g
    "00-06 03-12-32-43-46",                               // h
    "22-26 20",                                           // i
    "32-37-28-18-07 30",                                  // j
    "00-06 42-05 14-46",                                  // k
    "10-20-26 16-36",                                     // l
    "06-02 03-12-23-26 23-32-43-46",                      // m
    "06-02 03-12-32-43-46",                               // n
    "12-32-43-45-36-16-05-03-12",                         // o
    "02-08 03-12-32-43-45-36-16-05",                      // p
    "42-48 43-32-12-03-05-16-36-45",                      // q
    "02-06 04-22-42",                                     // r
    "42-12-03-14-34-45-36-06",                            // s
    "10-15-26-46 02-32",                                  // t
    "02-05-16-36-45 42-46",                               // u
    "02-26-42",                                           // v
    "02-16-24-36-42",                                     // w
    "02-46 42-06",                                        // x
    "02-26 42-18",                                        // y
    "02-42-06-46",                                        // z
    "30-21-22-13-24-25-36",                               // {
    "20-27",                                              // |
    "10-21-22-33-24-25-16",                               // }
    "03-12-34-43",                                        // ~
];

/// The default character: a box the capitals' height.
const BOX: &str = "00-40-46-06-00";

/// The tallest cell drawn, in pixels: a wild height is drawn this tall, so
/// every sum of advances stays inside an `i64`.
pub const TALLEST: u32 = 0x7fff;

/// The glyph of `byte`: its own for `0x20` to `0x7e`, else the box.
pub(crate) fn strokes(byte: u8) -> &'static str {
    match byte {
        0x20..=0x7e => GLYPHS[usize::from(byte - 0x20)],
        _ => BOX,
    }
}

/// The points of one polyline, each a column and a row of the grid.
fn points(line: &str) -> impl Iterator<Item = (i64, i64)> + '_ {
    line.split('-')
        .filter(|point| !point.is_empty())
        .map(str::as_bytes)
        .map(|pair| {
            (
                i64::from(pair[0].wrapping_sub(b'0')),
                i64::from(pair[1].wrapping_sub(b'0')),
            )
        })
}

/// Whether `p` lies within `r` of the segment from `a` to `b`, all in the
/// same units; a segment of no length is its point.
fn near(p: (i64, i64), a: (i64, i64), b: (i64, i64), r: i64) -> bool {
    let (px, py) = (i128::from(p.0 - a.0), i128::from(p.1 - a.1));
    let (dx, dy) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
    let reach = i128::from(r) * i128::from(r);
    let length = dx * dx + dy * dy;
    let along = px * dx + py * dy;
    if length == 0 || along <= 0 {
        return px * px + py * py <= reach;
    }
    if along >= length {
        let (qx, qy) = (i128::from(p.0 - b.0), i128::from(p.1 - b.1));
        return qx * qx + qy * qy <= reach;
    }
    (px * px + py * py) * length - along * along <= reach * length
}

/// The face at one size and look: what a font's numbers come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The cell's height in pixels, a line's: 1 to [`TALLEST`].
    pub height: u32,
    /// Each character's advance in pixels, the extra apart: 1 or more.
    pub advance: u32,
    /// The pen's width in pixels: 1 or more.
    pub pen: u32,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
}

impl Cell {
    /// The stock fonts' cell, and a font of height 0's: 16 high, unmeasured.
    pub const STOCK_HEIGHT: u32 = 16;

    /// The cell of a font of `height` and `width`, `CreateFontA`'s first two
    /// numbers: a height above 0 is the cell's, below 0 the character's, the
    /// cell one grid row taller, 0 [`Self::STOCK_HEIGHT`]; a width not 0 is
    /// the advance, 0 the face's own at that height. A weight of 600 or more
    /// thickens the pen by a pixel.
    #[must_use]
    pub fn of(height: i32, width: i32, weight: i32, looks: (bool, bool, bool)) -> Self {
        let tall = match height {
            0 => Self::STOCK_HEIGHT,
            above if above > 0 => above.unsigned_abs(),
            below => below.unsigned_abs().min(TALLEST).saturating_mul(10) / 9,
        }
        .clamp(1, TALLEST);
        let advance = if width == 0 {
            tall * 6 / 10
        } else {
            width.unsigned_abs().min(TALLEST)
        }
        .max(1);
        let pen = (tall / 10).max(1) + u32::from(weight >= 600);
        let (italic, underline, strikeout) = looks;
        Self {
            height: tall,
            advance,
            pen,
            italic,
            underline,
            strikeout,
        }
    }

    /// The character's height in pixels: the grid's 9 rows.
    fn character(self) -> i64 {
        (i64::from(self.height) * 9 / 10).max(1)
    }

    /// The rows above the character in its cell.
    fn lead(self) -> i64 {
        i64::from(self.height) - self.character()
    }

    /// The pixel row of the grid's row `row` in a cell whose top is `top`.
    #[must_use]
    pub fn row(self, top: i64, row: i64) -> i64 {
        top + self.lead() + row * (self.character() - 1) / 8
    }

    /// The grid's point in eighths of a pixel, a pixel's centre at 4.
    fn eighths(self, (left, top): (i64, i64), (column, row): (i64, i64)) -> (i64, i64) {
        let ink = (i64::from(self.advance) * 5 / 6).max(1);
        (
            8 * left + 4 + column * 2 * (ink - 1),
            8 * (top + self.lead()) + 4 + row * (self.character() - 1),
        )
    }

    /// How far a lean or the pen reaches past the cell's sides, in pixels.
    #[must_use]
    pub fn overhang(self) -> i64 {
        let lean = if self.italic {
            i64::from(self.height) / 4 + 1
        } else {
            0
        };
        lean + i64::from(self.pen) / 2 + 1
    }

    /// Whether the glyph of `byte`, its cell's top left at `corner`, inks the
    /// pixel at `at`: the pen's centre within half its width of a stroke.
    /// Italic leans each row right by a quarter of its rise over the baseline.
    #[must_use]
    pub fn inks(self, byte: u8, corner: (i64, i64), at: (i64, i64)) -> bool {
        let (mut x, y) = at;
        if self.italic {
            x += (y - self.row(corner.1, 6)) / 4;
        }
        let p = (8 * x + 4, 8 * y + 4);
        let reach = 4 * i64::from(self.pen);
        strokes(byte).split(' ').any(|line| {
            let mut from = None;
            points(line).any(|point| {
                let here = self.eighths(corner, point);
                let a = from.unwrap_or(here);
                from = Some(here);
                near(p, a, here, reach)
            })
        })
    }
}
