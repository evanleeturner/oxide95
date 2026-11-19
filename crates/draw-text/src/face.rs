// SPDX-License-Identifier: MIT
//! The one face: each printable character, `0x20` to `0x7e`, a few strokes on
//! a grid 5 columns by 9 rows, written by hand for this crate and copied from
//! no font; every other byte draws the default character, a box. It is drawn
//! with a round pen at any size, so every face name a program asks for takes
//! it. Proportional widths are a later face's: one advance serves them all.
//!
//! The grid's rows: 0 the capitals' top, 2 the small letters', 6 the
//! baseline, 8 the descenders' foot. A glyph is polylines apart by a space,
//! each point two digits, its column then its row; one point is a dot.

/// The glyphs of `0x20` to `0x7e`, in order.
const GLYPHS: [&str; 95] = [
    "",                                    // space
    "2024 26",                             // !
    "1012 3032",                           // "
    "1115 3135 0242 0444",                 // #
    "4111021333443505 2026",               // $
    "0640 0010110100 3545463635",          // %
    "4613112031320405162644",              // &
    "2022",                                // '
    "30121436",                            // (
    "10323416",                            // )
    "2125 0244 0442",                      // *
    "2125 0343",                           // +
    "252617",                              // ,
    "0343",                                // -
    "26",                                  // .
    "0640",                                // /
    "103041453616050110 0541",             // 0
    "112026 1636",                         // 1
    "01103041420646",                      // 2
    "01103041423313 334445361605",         // 3
    "36300444",                            // 4
    "4000033344453606",                    // 5
    "30100105163645443303",                // 6
    "004016",                              // 7
    "103041423313020110 1304051636454433", // 8
    "43130201103041453616",                // 9
    "22 26",                               // :
    "22 252617",                           // ;
    "410345",                              // <
    "0242 0444",                           // =
    "014305",                              // >
    "01103041422324 26",                   // ?
    "4616050110304144242242",              // @
    "0602204246 0444",                     // A
    "003041423303 334445360600",           // B
    "4130100105163645",                    // C
    "00204244260600",                      // D
    "40000646 0333",                       // E
    "400006 0333",                         // F
    "41301001051636454323",                // G
    "0006 4046 0343",                      // H
    "1030 2026 1636",                      // I
    "2040 3035261605",                     // J
    "0006 4004 1346",                      // K
    "000646",                              // L
    "0600234046",                          // M
    "06004640",                            // N
    "103041453616050110",                  // O
    "06003041423303",                      // P
    "103041453616050110 2446",             // Q
    "06003041423303 2346",                 // R
    "413010010213334445361605",            // S
    "0040 2026",                           // T
    "000516364540",                        // U
    "0003264340",                          // V
    "0006234640",                          // W
    "0046 4006",                           // X
    "002340 2326",                         // Y
    "00400646",                            // Z
    "30101636",                            // [
    "0046",                                // backslash
    "10303616",                            // ]
    "022042",                              // ^
    "0747",                                // _
    "1021",                                // `
    "12324346 441405163645",               // a
    "0006 0312324345361605",               // b
    "421203051646",                        // c
    "4046 4332120305163645",               // d
    "044443321203051646",                  // e
    "4130201116 0232",                     // f
    "4247381807 4332120304153544",         // g
    "0006 0312324346",                     // h
    "2226 20",                             // i
    "3237281807 30",                       // j
    "0006 4205 1446",                      // k
    "102026 1636",                         // l
    "0602 03122326 23324346",              // m
    "0602 0312324346",                     // n
    "123243453616050312",                  // o
    "0208 0312324345361605",               // p
    "4248 4332120305163645",               // q
    "0206 042242",                         // r
    "4212031434453606",                    // s
    "10152646 0232",                       // t
    "0205163645 4246",                     // u
    "022642",                              // v
    "0216243642",                          // w
    "0246 4206",                           // x
    "0226 4218",                           // y
    "02420646",                            // z
    "30212213242536",                      // {
    "2027",                                // |
    "10212233242516",                      // }
    "03123443",                            // ~
];

/// The default character: a box the capitals' height.
const BOX: &str = "0040460600";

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
    line.as_bytes().chunks_exact(2).map(|pair| {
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
