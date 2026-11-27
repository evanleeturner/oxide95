// SPDX-License-Identifier: MIT
//! USER32's `wsprintfA`, served in this crate since its work is text
//! through the row's code page and it makes no OS call: the call is
//! USER32's, whatever the crate's prefix claims. C's variable arguments
//! come as a slice of [`Argument`]s, which the caller reads off the
//! program's stack by the format's types. The call writes one `imp.call`
//! line: `c` the import, `a` the arguments, `s` the format, `v` the answer,
//! `o` the output stored, `e` the error left (0 for none).
//!
//! The rules, from the call's Microsoft Learn page (read 11-18, for
//! meaning only), and the stand-in's readings where it names none:
//!
//! - **The format is `%[-][#][0][width][.precision]type`,** the three
//!   flags in that order. The types served are the page's list: `c C d i
//!   u x X p s S`; `hc hC hd hs hS hu`; `Ix IX`; `lc lC ld li ls lS lu lx
//!   lX`. `I` is 32 bits, a 32-bit platform's.
//! - **A type the page does not list is not formatted:** "If a percent
//!   sign is followed by a character that has no meaning as a format
//!   field, the character is not formatted (for example, %% produces a
//!   single percent-sign character)." So the type character alone is
//!   written, its flags, width and precision dropped, and no argument is
//!   taken: `%%` gives `%`, and `%f`, since no floating point is listed,
//!   gives `f`.
//! - **`-` names the side, `0` the pad:** `-` is "Pad the output with
//!   blanks or zeros to the right", `0` "Pad the output value with zeros",
//!   so `%-04d` of 7 is `7000`. Zeros padding on the left go after a sign
//!   or a `0x`, the stand-in's reading. The width "never causes a value to
//!   be truncated".
//! - **Precision:** a number's fewest digits, 1 when it is "0 or omitted
//!   entirely, or if the period (.) appears without a number following
//!   it"; a text's most characters, with no limit when omitted, and 1 for
//!   a 0 or a bare period, read from the same sentence.
//! - **`#` prefixes `x` and `X`** with `0x` or `0X` ("Prefix hexadecimal
//!   values"), a zero included. `p` ("printed using hexadecimal") is 8
//!   uppercase digits, the stand-in's width, and takes no prefix.
//! - **A character of value 0 writes nothing,** as the page says of `hc`
//!   and `lc`; plain `c` and `C` are read the same.
//! - **A wide text or character goes through the row's ANSI code page;**
//!   a unit the page lacks writes the page's default character.
//! - **The answer** is "the number of characters stored in the output
//!   buffer, not counting the terminating null character". The output
//!   stops at [`MAX_BUFFER`] bytes, its null counted ("The maximum size of
//!   the buffer is 1,024 bytes"), or at the buffer's end, whichever comes
//!   first; the null is written whenever the buffer has a byte for it. A
//!   stop is the page's failure, an answer "less than the length of the
//!   expected output", and keeps the row's too-small-buffer error; so
//!   does a buffer with no byte for the null.
//! - **An argument missing, or of the wrong kind for its type, or a wide
//!   one with no code page behind the row,** stops the output there with
//!   the row's bad-argument error: the caller read the stack wrong, and
//!   nothing is guessed.

use core::fmt;

use crate::table::CodePage;
use crate::{Bytes, Front, Locale, Units};

/// The line's `c`: a row's [`crate::table::Calls`] names KERNEL32's text
/// calls alone.
const WSPRINTF: &str = "USER32!wsprintfA";

/// The most bytes the output takes, its null counted.
pub const MAX_BUFFER: usize = 1024;

/// The digits `p` always shows.
const POINTER_DIGITS: usize = 8;

/// One of `wsprintfA`'s variable arguments, as the caller read it off the
/// stack by the format's types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Argument<'a> {
    /// A 32-bit word: each number type's, and `c` and `C`'s, since C
    /// passes a character as a word.
    Number(u32),
    /// An `LPSTR`'s bytes, its null left out.
    Text(&'a [u8]),
    /// An `LPWSTR`'s units, its null left out.
    Wide(&'a [u16]),
}

/// The arguments as the line's `a` shows them: in order, comma-joined, a
/// number in hex, a text as `s` shows its text, with its own commas as
/// `\x2c` or `,` so the join reads one way.
struct Shown<'a>(&'a [Argument<'a>]);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, argument) in self.0.iter().enumerate() {
            if at > 0 {
                f.write_str(",")?;
            }
            match argument {
                Argument::Number(number) => write!(f, "{number:x}")?,
                Argument::Text(bytes) => {
                    for (at, piece) in bytes.split(|byte| *byte == b',').enumerate() {
                        if at > 0 {
                            f.write_str("\\x2c")?;
                        }
                        write!(f, "{}", Bytes(piece))?;
                    }
                }
                Argument::Wide(units) => {
                    for (at, piece) in units.split(|unit| *unit == u16::from(b',')).enumerate() {
                        if at > 0 {
                            f.write_str("\\u002c")?;
                        }
                        write!(f, "{}", Units(piece))?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// One field's flags, width and precision.
#[derive(Clone, Copy)]
struct Spec {
    left: bool,
    prefixed: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
}

impl Spec {
    /// A number's fewest digits.
    fn least(self) -> usize {
        self.precision.filter(|digits| *digits > 0).unwrap_or(1)
    }

    /// How many of a text's `length` characters it shows.
    fn most(self, length: usize) -> usize {
        self.precision
            .map_or(length, |most| length.min(most.max(1)))
    }
}

/// What a listed type reads its argument as.
#[derive(Clone, Copy)]
enum Kind {
    Signed { short: bool },
    Unsigned { short: bool },
    Hex { upper: bool },
    Pointer,
    Byte,
    Unit,
    Text,
    Wide,
}

impl Kind {
    /// The page's list: a prefix (`h`, `l`, `I` or none) and a type;
    /// `None` for a pair it does not list.
    const fn listed(prefix: Option<u8>, kind: u8) -> Option<Self> {
        Some(match (prefix, kind) {
            (None | Some(b'h'), b'c') | (Some(b'h'), b'C') => Self::Byte,
            (None | Some(b'l'), b'C') | (Some(b'l'), b'c') => Self::Unit,
            (None | Some(b'l'), b'd' | b'i') => Self::Signed { short: false },
            (Some(b'h'), b'd') => Self::Signed { short: true },
            (None | Some(b'l'), b'u') => Self::Unsigned { short: false },
            (Some(b'h'), b'u') => Self::Unsigned { short: true },
            (None | Some(b'l' | b'I'), b'x') => Self::Hex { upper: false },
            (None | Some(b'l' | b'I'), b'X') => Self::Hex { upper: true },
            (None, b'p') => Self::Pointer,
            (None | Some(b'h'), b's') | (Some(b'h'), b'S') => Self::Text,
            (None | Some(b'l'), b'S') | (Some(b'l'), b's') => Self::Wide,
            _ => return None,
        })
    }
}

/// The kind of [`Argument`] one of the format's fields reads: what a
/// caller takes off the program's stack for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// A 32-bit word, [`Argument::Number`]: each number type's, and the
    /// characters'.
    Number,
    /// An `LPSTR`, [`Argument::Text`].
    Text,
    /// An `LPWSTR`, [`Argument::Wide`].
    Wide,
}

/// The arguments `format` reads, in order: one for each field the page
/// lists, none for a type it does not (`%%` and `%f` take none), read by
/// the grammar [`Front::format`] reads. A caller reads the stack by them,
/// then hands the front what it read.
pub fn wanted(format: &[u8]) -> impl Iterator<Item = Wanted> + '_ {
    let mut cursor = Cursor { format, at: 0 };
    core::iter::from_fn(move || {
        while let Some(byte) = cursor.step() {
            if byte != b'%' {
                continue;
            }
            cursor.spec();
            let prefix = cursor.prefix();
            if let Some(listed) = Kind::listed(prefix, cursor.step()?) {
                return Some(match listed {
                    Kind::Text => Wanted::Text,
                    Kind::Wide => Wanted::Wide,
                    _ => Wanted::Number,
                });
            }
        }
        None
    })
}

/// The format as it is read, one byte at a time.
struct Cursor<'f> {
    format: &'f [u8],
    at: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.format.get(self.at).copied()
    }

    fn step(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.at += 1;
        Some(byte)
    }

    /// Steps past `byte` when it comes next.
    fn take(&mut self, byte: u8) -> bool {
        let next = self.peek() == Some(byte);
        if next {
            self.at += 1;
        }
        next
    }

    /// The decimal number that comes next, `None` for no digit.
    fn number(&mut self) -> Option<usize> {
        let mut number = None;
        while let Some(digit @ b'0'..=b'9') = self.peek() {
            self.at += 1;
            let sum = number.unwrap_or(0_usize).saturating_mul(10);
            number = Some(sum.saturating_add(usize::from(digit - b'0')));
        }
        number
    }

    /// The flags, width and precision after a `%`.
    fn spec(&mut self) -> Spec {
        let left = self.take(b'-');
        let prefixed = self.take(b'#');
        let zero = self.take(b'0');
        let width = self.number().unwrap_or(0);
        let precision = self.take(b'.').then(|| self.number().unwrap_or(0));
        Spec {
            left,
            prefixed,
            zero,
            width,
            precision,
        }
    }

    /// The prefix after the precision: `h`, `l` or `I`.
    fn prefix(&mut self) -> Option<u8> {
        let byte = self
            .peek()
            .filter(|byte| matches!(byte, b'h' | b'l' | b'I'))?;
        self.at += 1;
        Some(byte)
    }
}

/// The output as it is stored: up to `room` bytes, the null after them.
struct Store<'o> {
    out: &'o mut [u8],
    at: usize,
    room: usize,
    short: bool,
}

impl Store<'_> {
    /// Stores `byte`; false, and the stop kept, when there is no room.
    fn push(&mut self, byte: u8) -> bool {
        if self.at < self.room {
            self.out[self.at] = byte;
            self.at += 1;
            true
        } else {
            self.short = true;
            false
        }
    }

    fn all(&mut self, bytes: impl IntoIterator<Item = u8>) {
        for byte in bytes {
            if !self.push(byte) {
                break;
            }
        }
    }

    fn pad(&mut self, byte: u8, count: usize) {
        self.all(core::iter::repeat_n(byte, count));
    }
}

/// `value`'s digits in `radix`, most significant first.
fn digits(mut value: u32, radix: u32, upper: bool, into: &mut [u8; 10]) -> &[u8] {
    let table = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut at = into.len();
    loop {
        at -= 1;
        into[at] = table[usize::try_from(value % radix).unwrap_or(0)];
        value /= radix;
        if value == 0 {
            return &into[at..];
        }
    }
}

/// A number field's sign or prefix and its digits; `None` for a kind that
/// is not a number's.
fn numeric(
    kind: Kind,
    word: u32,
    prefixed: bool,
    into: &mut [u8; 10],
) -> Option<(&'static [u8], &[u8])> {
    let [low, high, ..] = word.to_le_bytes();
    let none: &'static [u8] = b"";
    let (lead, magnitude, radix, upper) = match kind {
        Kind::Signed { short } => {
            let signed = if short {
                i32::from(i16::from_le_bytes([low, high]))
            } else {
                i32::from_le_bytes(word.to_le_bytes())
            };
            let sign: &'static [u8] = if signed < 0 { b"-" } else { none };
            (sign, signed.unsigned_abs(), 10, false)
        }
        Kind::Unsigned { short } => {
            let value = if short {
                u32::from(u16::from_le_bytes([low, high]))
            } else {
                word
            };
            (none, value, 10, false)
        }
        Kind::Hex { upper } => {
            let prefix: &'static [u8] = match (prefixed, upper) {
                (false, _) => none,
                (true, false) => b"0x",
                (true, true) => b"0X",
            };
            (prefix, word, 16, upper)
        }
        Kind::Pointer => (none, word, 16, true),
        Kind::Byte | Kind::Unit | Kind::Text | Kind::Wide => return None,
    };
    Some((lead, digits(magnitude, radix, upper, into)))
}

/// Writes one field: `lead` (a sign or a `0x`), `zeros` zeros, then
/// `body`'s `length` bytes, padded to the width on the side `-` names
/// with the byte `0` names.
fn place(
    store: &mut Store<'_>,
    spec: Spec,
    lead: &[u8],
    zeros: usize,
    body: impl Iterator<Item = u8>,
    length: usize,
) {
    let pad = spec.width.saturating_sub(lead.len() + zeros + length);
    if !spec.left && !spec.zero {
        store.pad(b' ', pad);
    }
    store.all(lead.iter().copied());
    if !spec.left && spec.zero {
        store.pad(b'0', pad);
    }
    store.pad(b'0', zeros);
    store.all(body);
    if spec.left {
        store.pad(if spec.zero { b'0' } else { b' ' }, pad);
    }
}

/// The byte `unit` answers in `page`, the page's default for one it lacks.
fn narrow(page: &CodePage, unit: u16) -> u8 {
    page.byte(unit).unwrap_or(page.default)
}

impl<L: Locale> Front<L> {
    /// `wsprintfA`: `format` with `arguments` into `out`, its null after;
    /// the bytes stored, the null not counted. See the module's rules.
    pub fn format(&self, out: &mut [u8], format: &[u8], arguments: &[Argument<'_>]) -> i32 {
        let room = out.len().min(MAX_BUFFER).saturating_sub(1);
        let mut store = Store {
            short: out.is_empty(),
            out,
            at: 0,
            room,
        };
        let stopped = self.fill(&mut store, format, arguments);
        let Store { out, at, short, .. } = store;
        if let Some(null) = out.get_mut(at) {
            *null = 0;
        }
        let error = match (stopped, short) {
            (true, _) => self.file.errors.invalid_parameter,
            (false, true) => self.file.errors.insufficient_buffer,
            (false, false) => 0,
        };
        if error != 0 {
            self.locale.fail(error);
        }
        let value = i32::try_from(at).unwrap_or(i32::MAX);
        let stored = &out[..at];
        self.locale.quiet(|| {
            log::debug!(
                c = WSPRINTF, a:% = Shown(arguments), s:% = Bytes(format),
                v:% = oxide_trace::__shown!(value), o:% = Bytes(stored),
                e:% = oxide_trace::__shown!(error), by = "kernel-text"; "imp.call"
            );
        });
        value
    }

    /// Writes `format` into `store`, taking `arguments` in order; true
    /// when an argument stopped it.
    fn fill(&self, store: &mut Store<'_>, format: &[u8], arguments: &[Argument<'_>]) -> bool {
        let mut cursor = Cursor { format, at: 0 };
        let mut arguments = arguments.iter();
        while let Some(byte) = cursor.step() {
            if store.short {
                break;
            }
            if byte != b'%' {
                store.push(byte);
                continue;
            }
            let spec = cursor.spec();
            let prefix = cursor.prefix();
            let Some(kind) = cursor.step() else {
                break;
            };
            let Some(listed) = Kind::listed(prefix, kind) else {
                store.push(kind);
                continue;
            };
            let Some(argument) = arguments.next() else {
                return true;
            };
            if !self.field(store, spec, listed, *argument) {
                return true;
            }
        }
        false
    }

    /// Writes one listed field; false when `argument` is not the kind
    /// `kind` reads, or a wide one has no code page behind the row.
    fn field(&self, store: &mut Store<'_>, spec: Spec, kind: Kind, argument: Argument<'_>) -> bool {
        let mut into = [0_u8; 10];
        match (kind, argument) {
            (Kind::Text, Argument::Text(bytes)) => {
                let length = spec.most(bytes.len());
                place(
                    store,
                    spec,
                    b"",
                    0,
                    bytes.iter().copied().take(length),
                    length,
                );
            }
            (Kind::Wide, Argument::Wide(units)) => {
                let Some(page) = self.page(0) else {
                    return false;
                };
                let length = spec.most(units.len());
                let bytes = units.iter().map(|unit| narrow(page, *unit));
                place(store, spec, b"", 0, bytes.take(length), length);
            }
            (Kind::Byte, Argument::Number(word)) => {
                let [byte, ..] = word.to_le_bytes();
                if byte != 0 {
                    place(store, spec, b"", 0, [byte].into_iter(), 1);
                }
            }
            (Kind::Unit, Argument::Number(word)) => {
                let [low, high, ..] = word.to_le_bytes();
                let unit = u16::from_le_bytes([low, high]);
                if unit != 0 {
                    let Some(page) = self.page(0) else {
                        return false;
                    };
                    place(store, spec, b"", 0, [narrow(page, unit)].into_iter(), 1);
                }
            }
            (_, Argument::Number(word)) => {
                let Some((lead, digits)) = numeric(kind, word, spec.prefixed, &mut into) else {
                    return false;
                };
                let least = match kind {
                    Kind::Pointer => POINTER_DIGITS,
                    _ => spec.least(),
                };
                let zeros = least.saturating_sub(digits.len());
                place(
                    store,
                    spec,
                    lead,
                    zeros,
                    digits.iter().copied(),
                    digits.len(),
                );
            }
            _ => return false,
        }
        true
    }
}
