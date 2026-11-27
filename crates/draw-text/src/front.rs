// SPDX-License-Identifier: MIT
//! The fronts: one file's text calls over its program's [`Easel`], the
//! settings and fonts [`TextState`] keeps beside it, and its [`Windows`],
//! each answering in the file's numbers with one `imp.call` line.
//!
//! A line equals the layer's less `from` and `tid`, handles apart: `a` the
//! numbers, a rectangle as its 4 and a null one none, `s` the text the call
//! was given, `o` what it wrote, `v` the answer. Never a glyph's pixels.
//!
//! A front reached while the easel's state is lent out changes nothing: one
//! `draw.frozen` line, and the answer each front's doc names. A context is a
//! handle the easel holds a font slot for, which every context it makes has.

use alloc::vec::Vec;

use draw::easel::{Back, Easel};
use draw::front::Windows;
use window::{Bytes, Numbers, bits};

use crate::face::Cell;
use crate::format::{
    DT_BOTTOM, DT_CALCRECT, DT_CENTER, DT_NOCLIP, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
};
use crate::ink::{Clip, Placed, fill, ink, signed};
use crate::state::{Font, OPAQUE, Settings, TRANSPARENT, TextState};
use crate::table::Row;

/// `CLR_INVALID`: a colour setter's failure.
const CLR_INVALID: u32 = 0xffff_ffff;
/// `SetTextCharacterExtra`'s failure, `0x80000000`.
const EXTRA_INVALID: u32 = 0x8000_0000;
/// `ExtTextOutA`'s `ETO_OPAQUE`: the rectangle filled with the background.
pub const ETO_OPAQUE: u32 = 0x2;
/// `ExtTextOutA`'s `ETO_CLIPPED`: the ink clipped to the rectangle.
pub const ETO_CLIPPED: u32 = 0x4;
/// The face name's bytes a font keeps, `LF_FACESIZE` less its NUL.
const FACE_KEPT: usize = 31;

/// A string a call was handed: the bytes the layer read, and the count the
/// program gave.
#[derive(Clone, Copy, Debug)]
pub struct Chars<'t> {
    pub bytes: &'t [u8],
    pub count: u32,
}

impl<'t> Chars<'t> {
    /// The characters counted: at most those handed.
    fn counted(self) -> &'t [u8] {
        let count = usize::try_from(self.count).unwrap_or(usize::MAX);
        &self.bytes[..count.min(self.bytes.len())]
    }

    /// The characters as `DrawTextA` reads them: a count of -1 to the first
    /// NUL, else [`Self::counted`].
    fn to_nul(self) -> &'t [u8] {
        if self.count == u32::MAX {
            self.bytes.split(|byte| *byte == 0).next().unwrap_or(&[])
        } else {
            self.counted()
        }
    }
}

/// A sum in pixels as the file reads it: saturated to an `i32`, its bits.
fn pixels(value: i64) -> u32 {
    let clamped = value.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
    bits(i32::try_from(clamped).unwrap_or(i32::MAX))
}

/// One file's text calls: its row, its program's easel and text, and its
/// windows.
pub struct Front<'e, B, W> {
    file: &'static Row,
    easel: &'e Easel<B>,
    text: &'e TextState,
    windows: &'e W,
    from: Option<u32>,
}

impl<'e, B: Back, W: Windows> Front<'e, B, W> {
    pub const fn new(
        file: &'static Row,
        easel: &'e Easel<B>,
        text: &'e TextState,
        windows: &'e W,
    ) -> Self {
        Self {
            file,
            easel,
            text,
            windows,
            from: None,
        }
    }

    /// The same front, its lines naming `from`, the address the call returns
    /// to, as the layer's own lines do. A desk has no caller to name.
    #[must_use]
    pub const fn from(mut self, from: u32) -> Self {
        self.from = Some(from);
        self
    }

    /// Whether the easel's state is lent out now, `answer` then being the
    /// call's whole answer; its one `draw.frozen` line written.
    fn frozen(&self, call: &str, answer: u32) -> bool {
        let held = self.easel.held();
        if held {
            let v = oxide_trace::__shown!(answer);
            self.windows.quiet(|| {
                log::warn!(c = call, v:% = v, by = "draw-text"; "draw.frozen");
            });
        }
        held
    }

    /// Whether `dc` is a context the easel holds.
    fn is_context(&self, dc: u32) -> bool {
        self.easel.font(dc).is_some()
    }

    /// The face `dc` draws in: its font's numbers made a cell, or the stock
    /// cell for a stock font.
    fn cell(&self, dc: u32) -> Cell {
        let made = self.easel.font(dc).and_then(|font| self.text.font(font));
        made.map_or(Cell::of(0, 0, 0, (false, false, false)), |font| {
            let n = font.numbers.map(signed);
            Cell::of(n[0], n[1], n[4], (n[5] != 0, n[6] != 0, n[7] != 0))
        })
    }

    /// The pixels from one character's left to the next: the cell's advance
    /// and `dc`'s extra, read signed.
    fn step(&self, dc: u32, cell: Cell) -> i64 {
        i64::from(cell.advance) + i64::from(signed(self.text.settings(dc).extra))
    }

    /// Writes the call's one line: `s` only when the call was given text, `o`
    /// only when it wrote, as the layer's lines show them.
    fn line(&self, call: &str, arguments: &[u32], text: Option<&[u8]>, wrote: &[u32], answer: u32) {
        let (a, o) = (Numbers(arguments), Numbers(wrote));
        let v = oxide_trace::__shown!(answer);
        let shown = text.map(Bytes);
        self.windows.quiet(|| match (shown, wrote.is_empty(), self.from) {
            (None, true, None) => log::debug!(c = call, a:% = a, v:% = v, by = "draw-text"; "imp.call"),
            (None, false, None) => {
                log::debug!(c = call, a:% = a, o:% = o, v:% = v, by = "draw-text"; "imp.call");
            }
            (None, true, Some(from)) => {
                let from = oxide_trace::__shown!(from);
                log::debug!(c = call, a:% = a, v:% = v, from:% = from, by = "draw-text"; "imp.call");
            }
            (None, false, Some(from)) => {
                let from = oxide_trace::__shown!(from);
                log::debug!(c = call, a:% = a, o:% = o, v:% = v, from:% = from, by = "draw-text"; "imp.call");
            }
            (Some(s), true, None) => {
                log::debug!(c = call, a:% = a, s:% = s, v:% = v, by = "draw-text"; "imp.call");
            }
            (Some(s), false, None) => {
                log::debug!(c = call, a:% = a, s:% = s, o:% = o, v:% = v, by = "draw-text"; "imp.call");
            }
            (Some(s), true, Some(from)) => {
                let from = oxide_trace::__shown!(from);
                log::debug!(c = call, a:% = a, s:% = s, v:% = v, from:% = from, by = "draw-text"; "imp.call");
            }
            (Some(s), false, Some(from)) => {
                let from = oxide_trace::__shown!(from);
                log::debug!(c = call, a:% = a, s:% = s, o:% = o, v:% = v, from:% = from, by = "draw-text"; "imp.call");
            }
        });
    }

    /// One setter: the value before, kept and answered; `failed` for no such
    /// context or a value not `valid`, nothing set. `field` is the setting it
    /// reads and writes.
    fn setter(
        &self,
        call: &str,
        dc: u32,
        value: u32,
        valid: bool,
        failed: u32,
        field: fn(&mut Settings) -> &mut u32,
    ) -> u32 {
        let old = *field(&mut self.text.settings(dc));
        if self.frozen(call, old) {
            return old;
        }
        let answer = if valid && self.is_context(dc) {
            self.text.change(dc, |settings| *field(settings) = value);
            old
        } else {
            failed
        };
        self.line(call, &[dc, value], None, &[], answer);
        answer
    }

    /// `SetTextColor`: the colour before, as given; `CLR_INVALID` for no such
    /// context. A colour becomes a pixel only when text is drawn, through
    /// the colours the context's pixels read through then.
    #[must_use]
    pub fn set_text_color(&self, dc: u32, color: u32) -> u32 {
        let call = self.file.calls.set_text_color;
        self.setter(call, dc, color, true, CLR_INVALID, |s| &mut s.color)
    }

    /// `SetBkColor`: the background before, as given; `CLR_INVALID` for no
    /// such context. It fills behind text drawn `OPAQUE`, and the rectangle
    /// `ExtTextOutA`'s `ETO_OPAQUE` names.
    #[must_use]
    pub fn set_bk_color(&self, dc: u32, color: u32) -> u32 {
        let call = self.file.calls.set_bk_color;
        self.setter(call, dc, color, true, CLR_INVALID, |s| &mut s.background)
    }

    /// `SetBkMode`: the mode before, `TRANSPARENT` 1 or `OPAQUE` 2; 0 for no
    /// such context or a mode not 1 or 2.
    #[must_use]
    pub fn set_bk_mode(&self, dc: u32, mode: u32) -> u32 {
        let call = self.file.calls.set_bk_mode;
        let valid = mode == TRANSPARENT || mode == OPAQUE;
        self.setter(call, dc, mode, valid, 0, |s| &mut s.mode)
    }

    /// `SetTextCharacterExtra`: the extra before, the pixels added after each
    /// character as the text is measured and drawn; `0x80000000` for no such
    /// context.
    #[must_use]
    pub fn set_text_character_extra(&self, dc: u32, extra: u32) -> u32 {
        let call = self.file.calls.set_text_character_extra;
        self.setter(call, dc, extra, true, EXTRA_INVALID, |s| &mut s.extra)
    }

    /// `CreateFontA`: a font's handle, its 13 numbers and its face name, to
    /// the NUL and at most 31 bytes, kept; 0 met frozen. `face` is `None` for
    /// a null name. Every name takes the one face, and the numbers are read
    /// as [`Cell::of`] reads them only when text is drawn: escapement and
    /// orientation are drawn level, the character set and the precisions,
    /// quality and pitch kept and never read.
    #[must_use]
    pub fn create_font(&self, numbers: [u32; 13], face: Option<&[u8]>) -> u32 {
        let call = self.file.calls.create_font;
        if self.frozen(call, 0) {
            return 0;
        }
        let named = face.map(|face| face.split(|byte| *byte == 0).next().unwrap_or(&[]));
        let kept = named.unwrap_or(&[]);
        let handle = self.easel.create_font();
        let font = Font {
            numbers,
            face: kept[..kept.len().min(FACE_KEPT)].to_vec(),
        };
        self.text.keep_font(handle, font);
        self.line(call, &numbers, named, &[], handle);
        handle
    }

    /// `GetTextExtentPoint32A`: 1, `size` written with the text's width,
    /// each character its advance and the context's extra, and the cell's
    /// height; 0 for no such context, or met frozen, nothing written.
    #[must_use]
    pub fn get_text_extent_point(&self, dc: u32, chars: Chars<'_>, size: &mut [u32; 2]) -> u32 {
        let name = self.file.calls.get_text_extent_point;
        if self.frozen(name, 0) {
            return 0;
        }
        let text = chars.counted();
        let arguments = [dc, chars.count];
        if !self.is_context(dc) {
            self.line(name, &arguments, Some(text), &[], 0);
            return 0;
        }
        let cell = self.cell(dc);
        let count = i64::try_from(text.len()).unwrap_or(i64::MAX);
        *size = [
            pixels(count.saturating_mul(self.step(dc, cell))),
            cell.height,
        ];
        self.line(name, &arguments, Some(text), &size[..], 1);
        1
    }

    /// `ExtTextOutA`: 1, the text drawn with its first cell's top left at
    /// `at`, `TA_TOP | TA_LEFT`; 0 for no such context, or met frozen.
    /// `ETO_OPAQUE` fills `rect` with the background first, `ETO_CLIPPED`
    /// clips the ink to it, and `advances`, `lpDx`, are the characters'
    /// advances, the rest each its cell's and the extra; the other options
    /// are drawn as if absent. A context holding no pixels answers 1 with
    /// nothing drawn.
    #[must_use]
    pub fn ext_text_out(
        &self,
        dc: u32,
        at: [u32; 2],
        options: u32,
        rect: Option<[u32; 4]>,
        chars: Chars<'_>,
        advances: Option<&[u32]>,
    ) -> u32 {
        let name = self.file.calls.ext_text_out;
        if self.frozen(name, 0) {
            return 0;
        }
        let text = chars.counted();
        let mut arguments = alloc::vec![dc, at[0], at[1], options];
        arguments.extend(rect.iter().flatten());
        arguments.push(chars.count);
        arguments.extend(advances.into_iter().flatten());
        if !self.is_context(dc) {
            self.line(name, &arguments, Some(text), &[], 0);
            return 0;
        }
        let (cell, settings) = (self.cell(dc), self.text.settings(dc));
        let step = self.step(dc, cell);
        let [x, y] = at.map(|n| i64::from(signed(n)));
        let mut placed = Vec::with_capacity(text.len());
        let mut left = x;
        for (nth, byte) in text.iter().enumerate() {
            let given = advances.and_then(|advances| advances.get(nth));
            let advance = given.map_or(step, |given| i64::from(signed(*given)));
            placed.push(Placed {
                byte: *byte,
                left,
                advance,
                underline: false,
            });
            left = left.saturating_add(advance);
        }
        let _ = self.easel.draw_on(dc, |buffer, colors| {
            let mut clip = Clip::picture(buffer);
            if let Some(rect) = rect.map(Clip::of) {
                if options & ETO_OPAQUE != 0 {
                    let back = buffer.value_of(settings.background, colors);
                    fill(buffer, rect, back);
                }
                if options & ETO_CLIPPED != 0 {
                    clip = clip.and(rect);
                }
            }
            if settings.mode == OPAQUE {
                let cells = Clip {
                    left: x.min(left),
                    top: y,
                    right: x.max(left),
                    bottom: y.saturating_add(i64::from(cell.height)),
                };
                let back = buffer.value_of(settings.background, colors);
                fill(buffer, cells.and(clip), back);
            }
            let inked = buffer.value_of(settings.color, colors);
            ink(buffer, cell, y, &placed, inked, clip);
        });
        self.line(name, &arguments, Some(text), &[], 1);
        1
    }

    /// `DrawTextA`: the text's height, its lines laid in `rect` as `format`
    /// says (the flags of [`crate::format`]), each clipped to `rect` unless `DT_NOCLIP`;
    /// with `DT_VCENTER` or `DT_BOTTOM` and `DT_SINGLELINE`, the rectangle's
    /// top to the text's bottom. `DT_CALCRECT` writes `rect`'s right and
    /// bottom to bound the text, the widest line and every line's height, and
    /// draws nothing. 0 for no such context, no rectangle, or met frozen.
    /// `DT_RIGHT` wins over `DT_CENTER`, `DT_BOTTOM` over `DT_VCENTER`; the
    /// ellipses, `DT_MODIFYSTRING`, `DT_RTLREADING`, `DT_TABSTOP`,
    /// `DT_EDITCONTROL`, `DT_EXTERNALLEADING` and `DT_INTERNAL` are drawn as
    /// if absent.
    #[must_use]
    pub fn draw_text(
        &self,
        dc: u32,
        chars: Chars<'_>,
        rect: Option<&mut [u32; 4]>,
        format: u32,
    ) -> u32 {
        let name = self.file.calls.draw_text;
        if self.frozen(name, 0) {
            return 0;
        }
        let text = chars.to_nul();
        let mut arguments = alloc::vec![dc, chars.count];
        arguments.extend(rect.iter().flat_map(|rect| rect.iter().copied()));
        arguments.push(format);
        let rect = match rect {
            Some(rect) if self.is_context(dc) => rect,
            _ => {
                self.line(name, &arguments, Some(text), &[], 0);
                return 0;
            }
        };
        let (cell, settings) = (self.cell(dc), self.text.settings(dc));
        let bounds = Clip::of(*rect);
        let room = bounds.right - bounds.left;
        let advance = i64::from(cell.advance);
        let lines = crate::format::lines(text, format, advance, self.step(dc, cell), room);
        let height = i64::from(cell.height);
        let tall = i64::try_from(lines.len()).map_or(i64::MAX, |n| n.saturating_mul(height));
        let single = format & DT_SINGLELINE != 0;
        let top = if single && format & DT_BOTTOM != 0 {
            bounds.bottom - tall
        } else if single && format & DT_VCENTER != 0 {
            bounds.top + (bounds.bottom - bounds.top - tall).div_euclid(2)
        } else {
            bounds.top
        };
        let answer = pixels(top.saturating_add(tall) - bounds.top);
        if format & DT_CALCRECT != 0 {
            let widest = lines.iter().map(|line| line.width).max().unwrap_or(0);
            rect[2] = pixels(bounds.left.saturating_add(widest));
            rect[3] = pixels(bounds.top.saturating_add(tall));
            self.line(name, &arguments, Some(text), &rect[..], answer);
            return answer;
        }
        let _ = self.easel.draw_on(dc, |buffer, colors| {
            let picture = Clip::picture(buffer);
            let clip = if format & DT_NOCLIP == 0 {
                picture.and(bounds)
            } else {
                picture
            };
            let (inked, back) = (
                buffer.value_of(settings.color, colors),
                buffer.value_of(settings.background, colors),
            );
            for (row, line) in (0_i64..).zip(&lines) {
                let y = top.saturating_add(row.saturating_mul(height));
                let spare = room.saturating_sub(line.width);
                let x = bounds.left.saturating_add(if format & DT_RIGHT != 0 {
                    spare
                } else if format & DT_CENTER != 0 {
                    spare.div_euclid(2)
                } else {
                    0
                });
                let placed: Vec<Placed> = line
                    .placed
                    .iter()
                    .map(|glyph| Placed {
                        left: glyph.left.saturating_add(x),
                        ..*glyph
                    })
                    .collect();
                if settings.mode == OPAQUE {
                    let end = x.saturating_add(line.width);
                    let cells = Clip {
                        left: x.min(end),
                        top: y,
                        right: x.max(end),
                        bottom: y.saturating_add(height),
                    };
                    fill(buffer, cells.and(clip), back);
                }
                ink(buffer, cell, y, &placed, inked, clip);
            }
        });
        self.line(name, &arguments, Some(text), &[], answer);
        answer
    }
}
