// SPDX-License-Identifier: MIT
//! The library's string and character calls in the C locale: `strncpy`,
//! `_strcmpi` (the library's older name for `_stricmp`), `_strnicmp`,
//! `_isctype`, `tolower`, and the copy `memcpy`.
//!
//! The C locale is the only one a program runs in when it never calls
//! `setlocale`. The 1990s library tested the locale on each of these calls
//! and took a short road when it found the C locale; that road alone is
//! written here. In it, case is `A` to `Z` against `a` to `z` and nothing
//! else, and a byte above `0x7f` has no class and no case.
//!
//! The walks take raw pointers, as the C calls do, and read no byte past
//! the one where the library's walk stops: the first NUL, the count, or
//! the first difference.
#![expect(
    unsafe_code,
    reason = "the C calls walk the caller's memory by raw pointer, as the library did"
)]

use core::cmp::Ordering;

/// `_UPPER`: a capital letter.
pub const UPPER: u16 = 0x1;
/// `_LOWER`: a small letter.
pub const LOWER: u16 = 0x2;
/// `_DIGIT`: a decimal digit.
pub const DIGIT: u16 = 0x4;
/// `_SPACE`: white space, the space and tab through carriage return.
pub const SPACE: u16 = 0x8;
/// `_PUNCT`: a printing byte that is no letter, digit or space.
pub const PUNCT: u16 = 0x10;
/// `_CONTROL`: a control byte, `0x00` to `0x1f` and `0x7f`.
pub const CONTROL: u16 = 0x20;
/// `_BLANK`: the space alone. The 1990s library's header calls it the space
/// character, and its `isprint` asks for it, so tab does not carry it.
pub const BLANK: u16 = 0x40;
/// `_HEX`: a hexadecimal digit, `0` to `9`, `A` to `F`, `a` to `f`.
pub const HEX: u16 = 0x80;
/// The alphabetic bit, Windows' `C1_ALPHA`. The library's header builds its
/// `_ALPHA` mask from this bit with `UPPER` and `LOWER` (0x103), so a letter
/// answers `isalpha` by its case bit. The C locale's table gives no byte
/// this bit; a locale's table built from Windows' classes would.
pub const ALPHA: u16 = 0x100;

/// The C locale's class table, the library's `_ctype`: 257 entries, the
/// first for `EOF` (-1, no class), then one for each byte from 0 to 255.
/// The library's `_pctype` points at the second entry, so `_pctype[c]` is
/// `CLASSES[c + 1]`.
pub const CLASSES: [u16; 257] = table();

/// Builds [`CLASSES`].
const fn table() -> [u16; 257] {
    let mut table = [0; 257];
    let mut byte: u8 = 0;
    loop {
        table[byte as usize + 1] = class(byte);
        if byte == u8::MAX {
            return table;
        }
        byte += 1;
    }
}

/// One byte's classes in the C locale.
const fn class(byte: u8) -> u16 {
    match byte {
        0x09..=0x0d => SPACE | CONTROL,
        0x00..=0x1f | 0x7f => CONTROL,
        b' ' => SPACE | BLANK,
        b'0'..=b'9' => DIGIT | HEX,
        b'A'..=b'F' => UPPER | HEX,
        b'G'..=b'Z' => UPPER,
        b'a'..=b'f' => LOWER | HEX,
        b'g'..=b'z' => LOWER,
        0x21..=0x7e => PUNCT,
        0x80..=0xff => 0,
    }
}

/// `_isctype(c, mask)`: `c`'s classes in the C locale, kept to the bits of
/// `mask`; 0 when `c` has none of them. `EOF` (-1) answers 0 for every
/// mask.
///
/// For `c` from -1 to 255 the library read its table, as this does. For a
/// `c` outside that range it asked Windows (`GetStringTypeA`) about `c`'s
/// low byte alone, since in the C locale no byte leads a two-byte
/// character; this answers that low byte's class from the C locale's
/// table instead, since the crate asks the system nothing. The two agree
/// for a low byte below `0x80` but for two bits Windows adds: `BLANK` on
/// tab and `ALPHA` on a letter. They differ for a low byte above `0x7f`,
/// which Windows classes by the system's code page and the table leaves
/// with none. A caller widening a byte never meets this road.
#[must_use]
pub fn isctype(c: i32, mask: i32) -> i32 {
    let entry = match usize::try_from(c.wrapping_add(1)) {
        Ok(at) if at < CLASSES.len() => CLASSES[at],
        _ => CLASSES[usize::from(c.to_le_bytes()[0]) + 1],
    };
    i32::from(entry) & mask
}

/// `tolower(c)` in the C locale: `A` to `Z` answered as their small
/// letters, every other value as given, a byte above `0x7f`, a negative
/// value and one above 255 among them.
#[must_use]
pub fn tolower(c: i32) -> i32 {
    u8::try_from(c).map_or(c, |byte| i32::from(byte.to_ascii_lowercase()))
}

/// `strncpy(dst, src, count)`: the bytes of `src` before its NUL, at most
/// `count` of them, copied to `dst`, then zeros written to fill `dst` to
/// `count` bytes; `dst` answered. A source of `count` bytes or more fills
/// `dst` with no NUL, as the C standard says. `count` 0 writes nothing.
///
/// The copy runs forward a byte at a time. C leaves an overlap undefined;
/// the library's own copy moved four bytes at a time, so an overlap of
/// fewer than four bytes might copy otherwise.
///
/// # Safety
/// `src` is readable to its NUL or to `count` bytes, whichever comes
/// first, and `dst` holds `count` writable bytes.
pub unsafe fn strncpy(dst: *mut u8, src: *const u8, count: usize) -> *mut u8 {
    let mut at = 0;
    while at < count {
        // SAFETY: `at` is below `count` and no NUL came before it, so it
        // lies inside what the caller vouches for of `src`.
        let byte = unsafe { src.add(at).read() };
        if byte == 0 {
            break;
        }
        // SAFETY: `at` is below `count`, inside `dst`'s bytes.
        unsafe { dst.add(at).write(byte) };
        at += 1;
    }
    // SAFETY: `at` is at most `count`, so it lies inside `dst`'s `count`
    // bytes or at their end, and the `count - at` bytes from it end there.
    unsafe { dst.add(at).write_bytes(0, count - at) };
    dst
}

/// `_strcmpi(first, second)`, the library's `_stricmp`: the two strings
/// compared byte by byte with `A` to `Z` lowered, as unsigned bytes, to the
/// first difference or the NUL that ends both.
///
/// The answer is -1, 0 or 1, the sign of the first difference. The C
/// standard has no such call; the library's C-locale road on x86 answered
/// the sign alone, and its other road answered the difference of the two
/// lowered bytes. Lowering, not raising, decides where `[` to `` ` `` fall
/// against a letter: `_` comes before `A` here.
///
/// # Safety
/// Each string is readable to its NUL.
#[must_use]
pub unsafe fn strcmpi(first: *const u8, second: *const u8) -> i32 {
    // SAFETY: by the contract; the walk stops at the first NUL met, before
    // any count this large.
    unsafe { compare_folded(first, second, usize::MAX) }
}

/// `_strnicmp(first, second, count)`: [`strcmpi`]'s comparison over at most
/// `count` bytes; 0 when `count` is 0. The answer is -1, 0 or 1, as
/// [`strcmpi`]'s is.
///
/// # Safety
/// Each string is readable to its NUL or to `count` bytes, whichever comes
/// first.
#[must_use]
pub unsafe fn strnicmp(first: *const u8, second: *const u8, count: usize) -> i32 {
    // SAFETY: by the contract.
    unsafe { compare_folded(first, second, count) }
}

/// The walk under [`strcmpi`] and [`strnicmp`]: both bytes at one offset
/// read, lowered and compared, until they differ, both are NUL, or `count`
/// offsets are done.
///
/// # Safety
/// As [`strnicmp`].
unsafe fn compare_folded(first: *const u8, second: *const u8, count: usize) -> i32 {
    let mut at = 0;
    while at < count {
        // SAFETY: `at` is below `count`, and every earlier offset held the
        // same nonzero byte in both strings, so neither has ended before it.
        let (one, two) = unsafe { (first.add(at).read(), second.add(at).read()) };
        match one.to_ascii_lowercase().cmp(&two.to_ascii_lowercase()) {
            Ordering::Less => return -1,
            Ordering::Greater => return 1,
            Ordering::Equal if one == 0 => return 0,
            Ordering::Equal => at += 1,
        }
    }
    0
}

/// `memcpy(dst, src, len)`: `len` bytes from `src` to `dst`, `dst`
/// answered. The 1990s library's x86 `memcpy` is its `memmove` too: it
/// tests whether `dst` lies inside the source and copies from the top
/// down when it does, so an overlap in either direction keeps the
/// source's bytes, where the C standard leaves a `memcpy` overlap
/// undefined. This copy keeps that.
///
/// # Safety
/// `src` holds `len` readable bytes and `dst` `len` writable ones, as C's
/// `memmove` requires.
pub unsafe fn memcpy(dst: *mut u8, src: *const u8, len: usize) -> *mut u8 {
    // SAFETY: by the contract; `copy` is `memmove`'s copy, whole across an
    // overlap in either direction.
    unsafe { core::ptr::copy(src, dst, len) };
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compare(first: &[u8], second: &[u8]) -> i32 {
        assert!(
            first.contains(&0) && second.contains(&0),
            "each string ends in a NUL"
        );
        // SAFETY: each slice holds a NUL, checked above.
        unsafe { strcmpi(first.as_ptr(), second.as_ptr()) }
    }

    fn compare_n(first: &[u8], second: &[u8], count: usize) -> i32 {
        assert!(
            count <= first.len() && count <= second.len(),
            "the count stays inside"
        );
        // SAFETY: each slice holds `count` bytes, checked above.
        unsafe { strnicmp(first.as_ptr(), second.as_ptr(), count) }
    }

    fn copy_padded(src: &[u8], count: usize) -> [u8; 8] {
        let mut dst = [0xaa; 8];
        assert!(count <= dst.len(), "the count stays inside the destination");
        assert!(
            count <= src.len() || src.contains(&0),
            "the source stays inside"
        );
        // SAFETY: `dst` holds `count` bytes, and `src` holds `count` bytes or
        // ends in a NUL inside itself, checked above.
        let answer = unsafe { strncpy(dst.as_mut_ptr(), src.as_ptr(), count) };
        assert_eq!(answer, dst.as_mut_ptr());
        dst
    }

    #[test]
    fn strncpy_pads_a_short_source_with_zeros_to_the_count() {
        assert_eq!(
            copy_padded(b"ab\0", 6),
            [b'a', b'b', 0, 0, 0, 0, 0xaa, 0xaa]
        );
    }

    #[test]
    fn strncpy_leaves_a_full_copy_without_its_nul() {
        let full = [b'a', b'b', b'c', b'd', 0xaa, 0xaa, 0xaa, 0xaa];
        assert_eq!(copy_padded(b"abcdef\0", 4), full);
        assert_eq!(copy_padded(b"abcd", 4), full);
    }

    #[test]
    fn strncpy_of_count_zero_writes_nothing() {
        assert_eq!(copy_padded(b"abc\0", 0), [0xaa; 8]);
    }

    #[test]
    fn strncpy_of_an_empty_source_writes_only_zeros() {
        assert_eq!(
            copy_padded(b"\0", 3),
            [0, 0, 0, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa]
        );
    }

    #[test]
    fn strcmpi_folds_capitals_to_small_letters() {
        assert_eq!(compare(b"Data\\Level01.DAT\0", b"data\\level01.dat\0"), 0);
        assert_eq!(compare(b"\0", b"\0"), 0);
    }

    #[test]
    fn strcmpi_answers_the_sign_of_the_first_difference() {
        assert_eq!(compare(b"abc\0", b"ABD\0"), -1);
        assert_eq!(compare(b"b\0", b"A\0"), 1);
        assert_eq!(compare(b"ab\0", b"abc\0"), -1);
        assert_eq!(compare(b"abc\0", b"AB\0"), 1);
        assert_eq!(
            compare(b"a\0", b"z\0"),
            -1,
            "the sign, not the difference of 25"
        );
    }

    #[test]
    fn strcmpi_lowers_so_an_underscore_comes_before_a_letter() {
        assert_eq!(compare(b"_\0", b"A\0"), -1);
        assert_eq!(compare(b"[\0", b"a\0"), -1);
        assert_eq!(compare(b"`\0", b"A\0"), -1);
    }

    #[test]
    fn strcmpi_compares_bytes_above_0x7f_unsigned_and_unfolded() {
        assert_eq!(compare(b"\xe9\0", b"a\0"), 1);
        assert_eq!(
            compare(b"\xc9\0", b"\xe9\0"),
            -1,
            "no byte above 0x7f is folded"
        );
    }

    #[test]
    fn strnicmp_stops_at_the_count() {
        assert_eq!(compare_n(b"abcX", b"ABCY", 3), 0);
        assert_eq!(compare_n(b"abcX", b"ABCY", 4), -1);
        assert_eq!(compare_n(b"#HEADER 3", b"#header\0", 7), 0);
    }

    #[test]
    fn strnicmp_stops_at_a_nul_before_the_count() {
        assert_eq!(compare_n(b"ab\0x....", b"AB\0y....", 8), 0);
        assert_eq!(compare_n(b"ab\0.", b"abc\0", 4), -1);
    }

    #[test]
    fn strnicmp_of_count_zero_answers_zero() {
        assert_eq!(compare_n(b"a", b"b", 0), 0);
    }

    #[test]
    fn the_table_answers_eof_with_no_class() {
        assert_eq!(CLASSES[0], 0);
        assert_eq!(isctype(-1, -1), 0);
    }

    #[test]
    fn the_table_holds_the_c_locales_counts() {
        let count = |bits: u16| CLASSES.iter().filter(|&&entry| entry & bits != 0).count();
        assert_eq!(count(UPPER), 26);
        assert_eq!(count(LOWER), 26);
        assert_eq!(count(DIGIT), 10);
        assert_eq!(count(HEX), 22);
        assert_eq!(count(SPACE), 6);
        assert_eq!(count(PUNCT), 32);
        assert_eq!(count(CONTROL), 33);
        assert_eq!(count(BLANK), 1);
        assert_eq!(count(ALPHA), 0);
        assert!(
            CLASSES[0x81..].iter().all(|&entry| entry == 0),
            "no class above 0x7f"
        );
    }

    #[test]
    fn isctype_keeps_the_masks_bits() {
        assert_eq!(isctype(i32::from(b'A'), -1), i32::from(UPPER | HEX));
        assert_eq!(isctype(i32::from(b'z'), i32::from(UPPER)), 0);
        assert_eq!(isctype(i32::from(b'\t'), -1), i32::from(SPACE | CONTROL));
        assert_eq!(isctype(i32::from(b' '), -1), i32::from(SPACE | BLANK));
        assert_eq!(isctype(0x7f, -1), i32::from(CONTROL));
    }

    #[test]
    fn isctype_answers_the_isprint_and_isspace_masks() {
        let print = i32::from(BLANK | PUNCT | ALPHA | UPPER | LOWER | DIGIT);
        assert_eq!(print, 0x157);
        for c in 0..=255 {
            let space = c == 0x20 || (0x09..=0x0d).contains(&c);
            assert_eq!(
                isctype(c, print) != 0,
                (0x20..=0x7e).contains(&c),
                "isprint {c:#x}"
            );
            assert_eq!(isctype(c, i32::from(SPACE)) != 0, space, "isspace {c:#x}");
        }
    }

    #[test]
    fn isctype_outside_the_table_answers_the_low_byte() {
        assert_eq!(isctype(0x141, -1), i32::from(UPPER | HEX));
        assert_eq!(isctype(-2, -1), 0, "0xfe, a byte above 0x7f");
        assert_eq!(isctype(-0x17, -1), 0, "a signed 0xe9");
        assert_eq!(isctype(i32::MIN, -1), i32::from(CONTROL));
        assert_eq!(isctype(i32::MAX, -1), 0);
    }

    #[test]
    fn tolower_lowers_capitals_alone() {
        assert_eq!(tolower(i32::from(b'A')), i32::from(b'a'));
        assert_eq!(tolower(i32::from(b'Z')), i32::from(b'z'));
        for c in [
            i32::from(b'@'),
            i32::from(b'['),
            i32::from(b'a'),
            0xc9,
            -1,
            -0x37,
            0x141,
        ] {
            assert_eq!(tolower(c), c, "{c:#x} as given");
        }
    }

    #[test]
    fn memcpy_keeps_the_source_across_an_overlap_up() {
        let mut block = *b"abcdef..";
        let base = block.as_mut_ptr();
        // SAFETY: both ranges lie inside `block`'s 8 bytes.
        let answer = unsafe { memcpy(base.add(2), base, 6) };
        assert_eq!(answer, base.wrapping_add(2));
        assert_eq!(&block, b"ababcdef");
    }

    #[test]
    fn memcpy_keeps_the_source_across_an_overlap_down() {
        let mut block = *b"..abcdef";
        let base = block.as_mut_ptr();
        // SAFETY: both ranges lie inside `block`'s 8 bytes.
        unsafe { memcpy(base, base.add(2), 6) };
        assert_eq!(&block, b"abcdefef");
    }

    #[test]
    fn memcpy_of_length_zero_writes_nothing() {
        let mut block = *b"abcd";
        let source = *b"wxyz";
        // SAFETY: zero bytes read and written.
        unsafe { memcpy(block.as_mut_ptr(), source.as_ptr(), 0) };
        assert_eq!(&block, b"abcd");
    }
}
