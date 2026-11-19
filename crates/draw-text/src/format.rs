// SPDX-License-Identifier: MIT
//! `DrawTextA`'s format: the flags served, and a text laid in lines as they
//! say, each character placed from its line's start at 0. The `&` marks are
//! read, the lines broken at CRLF, CR and LF, the words wrapped at spaces, the
//! tabs expanded; the flags not named here are drawn as if absent.

use alloc::vec::Vec;

use crate::ink::Placed;

/// Each line centred across the rectangle.
pub const DT_CENTER: u32 = 0x1;
/// Each line against the rectangle's right.
pub const DT_RIGHT: u32 = 0x2;
/// With [`DT_SINGLELINE`], the line centred down the rectangle.
pub const DT_VCENTER: u32 = 0x4;
/// With [`DT_SINGLELINE`], the line against the rectangle's bottom.
pub const DT_BOTTOM: u32 = 0x8;
/// A line broken between words where the next would pass the rectangle.
pub const DT_WORDBREAK: u32 = 0x10;
/// One line: CR and LF are characters, and no word wraps.
pub const DT_SINGLELINE: u32 = 0x20;
/// A tab to the next stop, every 8 advances from the line's start.
pub const DT_EXPANDTABS: u32 = 0x40;
/// The ink not clipped to the rectangle, only to the picture.
pub const DT_NOCLIP: u32 = 0x100;
/// The rectangle's right and bottom written to bound the text; nothing drawn.
pub const DT_CALCRECT: u32 = 0x400;
/// An `&` is a character like any other.
pub const DT_NOPREFIX: u32 = 0x800;

/// One line laid out: its characters, placed from the line's start, and its
/// width, where the last one ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub placed: Vec<Placed>,
    pub width: i64,
}

/// One character read: its byte, and whether an `&` marked it.
#[derive(Clone, Copy, Debug)]
struct Mark {
    byte: u8,
    underline: bool,
}

/// `text`'s characters as `format` reads them: an `&` underlines the next,
/// `&&` is one `&`, and a last lone `&` is none, unless [`DT_NOPREFIX`].
fn marks(text: &[u8], format: u32) -> Vec<Mark> {
    let plain = |byte| Mark {
        byte,
        underline: false,
    };
    if format & DT_NOPREFIX != 0 {
        return text.iter().copied().map(plain).collect();
    }
    let mut read = Vec::with_capacity(text.len());
    let mut bytes = text.iter().copied();
    while let Some(byte) = bytes.next() {
        match (byte == b'&').then(|| bytes.next()) {
            None => read.push(plain(byte)),
            Some(Some(b'&')) => read.push(plain(b'&')),
            Some(Some(next)) => read.push(Mark {
                byte: next,
                underline: true,
            }),
            Some(None) => {}
        }
    }
    read
}

/// The pieces between the breaks, CRLF, CR or LF, unless [`DT_SINGLELINE`]
/// keeps the one. A break at the end leaves a last empty piece, and no text is
/// one empty piece: each piece is a line.
fn pieces(marks: &[Mark], format: u32) -> Vec<&[Mark]> {
    if format & DT_SINGLELINE != 0 {
        return alloc::vec![marks];
    }
    let mut cut = Vec::new();
    let (mut start, mut at) = (0, 0);
    while let Some(mark) = marks.get(at) {
        let taken = match mark.byte {
            b'\r' if marks.get(at + 1).is_some_and(|next| next.byte == b'\n') => 2,
            b'\r' | b'\n' => 1,
            _ => {
                at += 1;
                continue;
            }
        };
        cut.push(&marks[start..at]);
        at += taken;
        start = at;
    }
    cut.push(&marks[start..]);
    cut
}

/// The next tab stop after `x`, stops every `tabs` pixels from 0, `tabs`
/// above 0; saturated, as every sum of pixels here.
fn next_stop(x: i64, tabs: i64) -> i64 {
    x.div_euclid(tabs).saturating_add(1).saturating_mul(tabs)
}

/// Places `marks` onto `line` from `x`, each `step` on, a tab to the next of
/// `tabs` when tabs expand; the end answered.
fn place(line: &mut Vec<Placed>, marks: &[Mark], mut x: i64, step: i64, tabs: Option<i64>) -> i64 {
    for mark in marks {
        if let (b'\t', Some(tabs)) = (mark.byte, tabs) {
            x = next_stop(x, tabs);
            continue;
        }
        line.push(Placed {
            byte: mark.byte,
            left: x,
            advance: step,
            underline: mark.underline,
        });
        x = x.saturating_add(step);
    }
    x
}

/// One piece wrapped greedily at its spaces into lines no wider than `room`:
/// the spaces at a break are dropped, a word too long for any line stands
/// alone on its own, and the piece's first and last spaces are kept.
fn wrapped(piece: &[Mark], step: i64, tabs: Option<i64>, room: i64) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut line = Vec::new();
    let (mut end, mut words, mut spaces): (i64, bool, &[Mark]) = (0, false, &[]);
    for run in piece.chunk_by(|a, b| (a.byte == b' ') == (b.byte == b' ')) {
        if run.first().is_some_and(|mark| mark.byte == b' ') {
            spaces = run;
            continue;
        }
        let mut trial = Vec::new();
        let gap = place(&mut trial, spaces, end, step, tabs);
        let reach = place(&mut trial, run, gap, step, tabs);
        if words && reach > room {
            lines.push(Line {
                placed: core::mem::take(&mut line),
                width: end,
            });
            end = place(&mut line, run, 0, step, tabs);
        } else {
            line.append(&mut trial);
            end = reach;
        }
        (words, spaces) = (true, &[]);
    }
    end = place(&mut line, spaces, end, step, tabs);
    lines.push(Line {
        placed: line,
        width: end,
    });
    lines
}

/// `text` laid in lines as `format` says, each character `step` on from the
/// last, `advance` the face's own: a tab stop every 8 advances with
/// [`DT_EXPANDTABS`], else a tab is a character; with [`DT_WORDBREAK`] and no
/// [`DT_SINGLELINE`], each line no wider than `room` but for a long word.
#[must_use]
pub fn lines(text: &[u8], format: u32, advance: i64, step: i64, room: i64) -> Vec<Line> {
    let marks = marks(text, format);
    let tabs = (format & DT_EXPANDTABS != 0).then_some(8 * advance.max(1));
    let wrap = format & DT_WORDBREAK != 0 && format & DT_SINGLELINE == 0;
    let mut laid = Vec::new();
    for piece in pieces(&marks, format) {
        if wrap {
            laid.append(&mut wrapped(piece, step, tabs, room));
        } else {
            let mut placed = Vec::new();
            let width = place(&mut placed, piece, 0, step, tabs);
            laid.push(Line { placed, width });
        }
    }
    laid
}
