// SPDX-License-Identifier: MIT
//! The float-to-integer helper `_ftol`, the call the 1990s Visual C++
//! compiler wrote for every cast of a floating value to an integer type
//! (decompilers spell it `__ftol`, the leading underscore of its 32-bit
//! decoration kept).
//!
//! The helper takes its value in the x87's top register, ST(0), not on
//! the stack. It saves the x87 control word, sets the word's rounding
//! field to chop (round toward zero), stores ST(0) as a 64-bit integer
//! with `fistp`, which pops it, puts the saved control word back, and
//! answers the integer in EDX:EAX. A cast to a 32-bit `int` keeps the
//! low word, EAX.
//!
//! The value it reads is the x87's 80-bit extended value, at whatever
//! precision the caller's arithmetic left it. [`Extended`] is that value
//! as it lies in memory, and [`Extended::truncate`] is the helper's
//! answer for it. [`ftol`] is the same answer for a value held as an
//! `f64`, which the x87 loads exactly ([`Extended::from_f64`]). On an
//! x86-64 host the tests hold both against the x87 itself: its `fld` of
//! 200,000 doubles, and its chopped `fistp` of 400,000 extended patterns,
//! the unsupported ones among them.
//!
//! A value whose truncation does not fit a 64-bit integer, an infinity,
//! a NaN, or an 80-bit pattern the x87 no longer supports (an unnormal, a
//! pseudo-infinity or a pseudo-NaN) meets the x87's invalid-operation
//! exception. The library's start code leaves that exception masked, so
//! the store writes the integer indefinite, `0x8000_0000_0000_0000`
//! ([`INDEFINITE`]), and the program goes on. The indefinite's low word
//! is 0, so an out-of-range value cast to a 32-bit `int` answers 0. That
//! is odd, and kept as found: Rust's own `as` saturates instead, so
//! `1e300 as i64 as i32` is -1. The one 64-bit integer the indefinite's
//! bits also spell, -2^63, fits, and answers the same bits.
//!
//! The precision control does not touch `fistp`, and the rounding
//! control is chop for the store alone, so the answer depends on the
//! operand only, never on the precision or rounding the program ran at.
//!
//! Not here: the x87's own FSIN, FCOS and FSQRT. Decompilers show them as
//! calls named `sinf`, `cosf`, `sinl` or `sqrtf`, but they are
//! instructions the compiler wrote in place, never calls into this
//! library, so a program's own fronts answer them with the instructions
//! themselves.

/// The x87's integer indefinite for a 64-bit store: the answer for a
/// value that does not fit, an infinity, a NaN or an unsupported pattern.
pub const INDEFINITE: i64 = i64::MIN;

/// 2^63 as an `f64`: the first magnitude past the 64-bit range above,
/// and, negative, the last one inside it below.
const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;

/// The extended format's exponent bias.
const BIAS: u16 = 16_383;

/// The double format's exponent bias.
const DOUBLE_BIAS: u16 = 1_023;

/// The extended format's sign, the top bit of its last two bytes.
const SIGN: u16 = 0x8000;

/// The extended format's exponent field, all ones for an infinity or a NaN.
const EXPONENT: u16 = 0x7fff;

/// The significand's explicit integer bit, which the double format leaves
/// implicit.
const INTEGER_BIT: u64 = 1 << 63;

/// A NaN's quiet bit, the significand's bit after the integer bit.
const QUIET_BIT: u64 = 1 << 62;

/// The x87's 80-bit extended value as `fstp tbyte` lays it in memory:
/// 8 bytes of significand, then 2 bytes of sign and exponent, both
/// little-endian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extended {
    /// The 64-bit significand. Bit 63 is the integer bit, set in every
    /// normal value.
    pub significand: u64,
    /// The sign in bit 15, and below it the exponent biased by 16,383.
    pub sign_exponent: u16,
}

impl Extended {
    /// The value from its 10 bytes in memory.
    #[must_use]
    pub const fn from_le_bytes(bytes: [u8; 10]) -> Self {
        let [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9] = bytes;
        Extended {
            significand: u64::from_le_bytes([b0, b1, b2, b3, b4, b5, b6, b7]),
            sign_exponent: u16::from_le_bytes([b8, b9]),
        }
    }

    /// The value's 10 bytes in memory.
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 10] {
        let [b0, b1, b2, b3, b4, b5, b6, b7] = self.significand.to_le_bytes();
        let [b8, b9] = self.sign_exponent.to_le_bytes();
        [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9]
    }

    /// `value` as the x87 loads a double (`fld qword`): exactly, a
    /// subnormal double made normal, since the extended exponent reaches
    /// far lower. A signaling NaN comes back quiet, as the load quiets it.
    #[must_use]
    pub fn from_f64(value: f64) -> Self {
        let bits = value.to_bits();
        let sign = if bits >> 63 == 0 { 0 } else { SIGN };
        let exponent = u16::try_from((bits >> 52) & 0x7ff).unwrap_or(0);
        let fraction = bits & ((1 << 52) - 1);
        if exponent == 0x7ff {
            let quiet = if fraction == 0 { 0 } else { QUIET_BIT };
            return Extended {
                significand: INTEGER_BIT | quiet | (fraction << 11),
                sign_exponent: sign | EXPONENT,
            };
        }
        if exponent == 0 {
            if fraction == 0 {
                return Extended {
                    significand: 0,
                    sign_exponent: sign,
                };
            }
            // The value is `fraction` times 2^-1074. Shifted until its top
            // bit is the integer bit, it is the significand times
            // 2^(-1074 - shift), which the biased exponent
            // 16,383 + 63 - 1074 - shift spells.
            let shift = u16::try_from(fraction.leading_zeros()).unwrap_or(0);
            let biased = BIAS + 63 - 1074 - shift;
            return Extended {
                significand: fraction << shift,
                sign_exponent: sign | biased,
            };
        }
        Extended {
            significand: INTEGER_BIT | (fraction << 11),
            sign_exponent: sign | (exponent + BIAS - DOUBLE_BIAS),
        }
    }

    /// The helper's answer for this value: truncated toward zero to a
    /// 64-bit integer, or [`INDEFINITE`] where the x87's store meets its
    /// invalid operation.
    #[must_use]
    pub fn truncate(self) -> i64 {
        let exponent = self.sign_exponent & EXPONENT;
        let normal = self.significand & INTEGER_BIT != 0;
        if exponent == EXPONENT || (exponent != 0 && !normal) {
            // An infinity or a NaN, or an unnormal, a pseudo-infinity or a
            // pseudo-NaN, which the x87 has refused since the 387.
            return INDEFINITE;
        }
        // Zero, a denormal and a pseudo-denormal (exponent 0) are all
        // below 1 in magnitude, as is every exponent below the bias.
        if exponent < BIAS {
            return 0;
        }
        // The value is the significand times 2^(power - 63).
        let power = exponent - BIAS;
        if power >= 63 {
            // 2^63 and past it. -2^63 itself fits, and its answer is the
            // same bits as the indefinite.
            return INDEFINITE;
        }
        let magnitude = i64::try_from(self.significand >> (63 - power)).unwrap_or(INDEFINITE);
        if self.sign_exponent & SIGN == 0 {
            magnitude
        } else {
            -magnitude
        }
    }
}

/// The helper's answer for a value held as an `f64`: truncated toward
/// zero to a 64-bit integer, or [`INDEFINITE`] for a NaN, an infinity or
/// a value whose truncation does not fit. The same answer as
/// `Extended::from_f64(value).truncate()`.
#[must_use]
pub fn ftol(value: f64) -> i64 {
    if value.is_nan() || value >= TWO_POW_63 || value < -TWO_POW_63 {
        INDEFINITE
    } else {
        // In range, `as` truncates toward zero, as the chopped store does.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the value is inside the 64-bit range, tested above"
        )]
        let answer = value as i64;
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::{Extended, INDEFINITE, TWO_POW_63, ftol};

    /// A small xorshift, so the sweeps are the same on every run.
    fn sweep(seed: u64, count: usize) -> impl Iterator<Item = u64> {
        let mut state = seed;
        core::iter::repeat_with(move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        })
        .take(count)
    }

    fn extended(significand: u64, sign_exponent: u16) -> Extended {
        Extended {
            significand,
            sign_exponent,
        }
    }

    #[test]
    fn truncates_toward_zero() {
        assert_eq!(ftol(2.9), 2);
        assert_eq!(ftol(-2.9), -2);
        assert_eq!(ftol(0.5), 0);
        assert_eq!(ftol(-0.5), 0);
        assert_eq!(ftol(-0.0), 0);
        assert_eq!(ftol(32_767.999), 32_767);
        assert_eq!(ftol(-32_768.0), -32_768);
        assert_eq!(ftol(4_294_967_296.5), 4_294_967_296);
    }

    #[test]
    fn the_64_bit_range_ends_at_two_to_the_63() {
        let largest_below = f64::from_bits(TWO_POW_63.to_bits() - 1);
        assert_eq!(ftol(largest_below), 9_223_372_036_854_774_784);
        assert_eq!(ftol(-largest_below), -9_223_372_036_854_774_784);
        assert_eq!(ftol(TWO_POW_63), INDEFINITE);
        assert_eq!(ftol(-TWO_POW_63), i64::MIN);
        assert_eq!(
            ftol(f64::from_bits((-TWO_POW_63).to_bits() + 1)),
            INDEFINITE
        );
        assert_eq!(ftol(f64::MAX), INDEFINITE);
        assert_eq!(ftol(f64::INFINITY), INDEFINITE);
        assert_eq!(ftol(f64::NEG_INFINITY), INDEFINITE);
        assert_eq!(ftol(f64::NAN), INDEFINITE);
        assert_eq!(ftol(-f64::NAN), INDEFINITE);
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the casts are C's to a 32-bit int, which keep the low word"
    )]
    fn an_int_cast_of_the_indefinite_is_zero() {
        // The low word the 32-bit cast keeps, where Rust's `as` saturates.
        assert_eq!(ftol(1.0e10) as i32, 1_410_065_408);
        assert_eq!(ftol(1.0e300) as i32, 0);
        assert_eq!(ftol(f64::NAN) as u32, 0);
        assert_eq!((ftol(1.0e300) >> 32) as u32, 0x8000_0000);
    }

    #[test]
    fn loads_doubles_as_the_x87_does() {
        assert_eq!(Extended::from_f64(1.0), extended(1 << 63, 0x3fff));
        assert_eq!(Extended::from_f64(-2.0), extended(1 << 63, 0xc000));
        assert_eq!(
            Extended::from_f64(1.5),
            extended(0xc000_0000_0000_0000, 0x3fff)
        );
        assert_eq!(Extended::from_f64(0.0), extended(0, 0));
        assert_eq!(Extended::from_f64(-0.0), extended(0, 0x8000));
        assert_eq!(Extended::from_f64(f64::INFINITY), extended(1 << 63, 0x7fff));
        assert_eq!(
            Extended::from_f64(f64::NEG_INFINITY),
            extended(1 << 63, 0xffff)
        );
        // The smallest subnormal double is 2^-1074, normal here.
        assert_eq!(
            Extended::from_f64(f64::from_bits(1)),
            extended(1 << 63, 16_383 - 1074)
        );
        // A signaling NaN comes back quiet; a quiet one keeps its payload.
        assert_eq!(
            Extended::from_f64(f64::from_bits(0x7ff0_0000_0000_0001)),
            extended(0xc000_0000_0000_0800, 0x7fff)
        );
        assert_eq!(
            Extended::from_f64(f64::from_bits(0xfff8_0000_0000_0000)),
            extended(0xc000_0000_0000_0000, 0xffff)
        );
    }

    #[test]
    fn the_bytes_go_both_ways() {
        let one = Extended::from_f64(1.0);
        let bytes = [0, 0, 0, 0, 0, 0, 0, 0x80, 0xff, 0x3f];
        assert_eq!(one.to_le_bytes(), bytes);
        assert_eq!(Extended::from_le_bytes(bytes), one);
    }

    #[test]
    fn extended_values_past_a_double() {
        // 2^62 + 0.5 needs all 64 significand bits.
        assert_eq!(
            extended(0x8000_0000_0000_0001, 16_383 + 62).truncate(),
            1 << 62
        );
        // 2^63 - 0.5 truncates to the largest 64-bit integer.
        assert_eq!(extended(u64::MAX, 16_383 + 62).truncate(), i64::MAX);
        // -2^63 fits; -(2^63 + 1) does not, and both answer the same bits.
        assert_eq!(
            extended(1 << 63, 0x8000 | (16_383 + 63)).truncate(),
            i64::MIN
        );
        assert_eq!(
            extended((1 << 63) | 1, 0x8000 | (16_383 + 63)).truncate(),
            INDEFINITE
        );
        // The largest finite extended value.
        assert_eq!(extended(u64::MAX, 0x7ffe).truncate(), INDEFINITE);
    }

    #[test]
    fn unsupported_patterns_are_invalid() {
        // An unnormal: a nonzero exponent with the integer bit clear.
        assert_eq!(
            extended(0x4000_0000_0000_0000, 16_383 + 1).truncate(),
            INDEFINITE
        );
        // A pseudo-infinity and a pseudo-NaN: the top exponent, the integer bit clear.
        assert_eq!(extended(0, 0x7fff).truncate(), INDEFINITE);
        assert_eq!(extended(1, 0x7fff).truncate(), INDEFINITE);
        // A denormal and a pseudo-denormal are supported, and below 1.
        assert_eq!(extended(1, 0).truncate(), 0);
        assert_eq!(extended(1 << 63, 0x8000).truncate(), 0);
    }

    #[test]
    fn the_double_rule_is_the_extended_rule() {
        for bits in sweep(0x9e37_79b9_7f4a_7c15, 200_000) {
            let value = f64::from_bits(bits);
            assert_eq!(
                ftol(value),
                Extended::from_f64(value).truncate(),
                "{bits:#018x}"
            );
            // Shrunk toward the range the casts meet: the same bits' sign,
            // a magnitude below 2^70.
            let near = f64::from_bits(
                (bits & 0x800f_ffff_ffff_ffff) | ((0x3c0 + (bits >> 52) % 0x86) << 52),
            );
            assert_eq!(
                ftol(near),
                Extended::from_f64(near).truncate(),
                "{:#018x}",
                near.to_bits()
            );
        }
    }

    /// The rule against the x87's own instructions, on a host that has one.
    #[cfg(target_arch = "x86_64")]
    #[expect(
        unsafe_code,
        reason = "the x87's own instructions are the oracle the rule is tested against"
    )]
    mod x87 {
        use super::{Extended, extended, sweep};

        /// `fld tbyte`, then `__ftol`'s sequence: the control word set to
        /// chop, `fistp qword`, the word put back.
        fn chopped_store(value: Extended) -> i64 {
            let bytes = value.to_le_bytes();
            let mut control = [0_u16; 2];
            let mut answer = 0_i64;
            // SAFETY: the asm reads `bytes` and writes `control` and
            // `answer` alone; it pushes one x87 register and `fistp` pops
            // it, and it puts the control word back as it found it.
            unsafe {
                core::arch::asm!(
                    "fld tbyte ptr [{v}]",
                    "fnstcw word ptr [{c}]",
                    "mov {t:x}, word ptr [{c}]",
                    "or {t:x}, 0x0c00",
                    "mov word ptr [{c} + 2], {t:x}",
                    "fldcw word ptr [{c} + 2]",
                    "fistp qword ptr [{a}]",
                    "fldcw word ptr [{c}]",
                    v = in(reg) bytes.as_ptr(),
                    c = in(reg) control.as_mut_ptr(),
                    a = in(reg) &raw mut answer,
                    t = out(reg) _,
                    out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                    out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                    options(nostack),
                );
            }
            answer
        }

        /// `fld qword`, then `fstp tbyte`: a double as the x87 holds it.
        fn loaded(value: f64) -> Extended {
            let mut bytes = [0_u8; 10];
            // SAFETY: the asm reads `value` and writes the 10 bytes alone;
            // it pushes one x87 register and pops it.
            unsafe {
                core::arch::asm!(
                    "fld qword ptr [{v}]",
                    "fstp tbyte ptr [{b}]",
                    v = in(reg) &raw const value,
                    b = in(reg) bytes.as_mut_ptr(),
                    out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
                    out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
                    options(nostack),
                );
            }
            Extended::from_le_bytes(bytes)
        }

        #[test]
        fn truncate_is_the_chopped_store() {
            let edges = [
                extended(1 << 63, 16_383 + 63),
                extended(1 << 63, 0x8000 | (16_383 + 63)),
                extended((1 << 63) | 1, 0x8000 | (16_383 + 63)),
                extended(u64::MAX, 16_383 + 62),
                extended(u64::MAX, 0x8000 | (16_383 + 62)),
                extended(0x4000_0000_0000_0000, 16_383 + 1),
                extended(0, 0x7fff),
                extended(1, 0x7fff),
                extended(1 << 63, 0x7fff),
                extended(0xc000_0000_0000_0000, 0xffff),
                extended(1, 0),
                extended(1 << 63, 0),
                extended(0, 0x8000),
            ];
            for value in edges {
                assert_eq!(value.truncate(), chopped_store(value), "{value:?}");
            }
            let mut pairs = sweep(0x2545_f491_4f6c_dd1d, 400_000);
            while let (Some(significand), Some(word)) = (pairs.next(), pairs.next()) {
                // Every pattern, then the exponents near the 64-bit range.
                let any = extended(significand, u16::try_from(word & 0xffff).unwrap());
                assert_eq!(any.truncate(), chopped_store(any), "{any:?}");
                let sign = u16::try_from(word & 0x8000).unwrap();
                let near = sign | u16::try_from(16_383 - 2 + (word >> 16) % 70).unwrap();
                let close = extended(significand, near);
                assert_eq!(close.truncate(), chopped_store(close), "{close:?}");
            }
        }

        #[test]
        fn from_f64_is_the_load() {
            for bits in sweep(0x853c_49e6_748f_ea9b, 200_000).chain([
                1,
                0x7ff0_0000_0000_0001,
                0x000f_ffff_ffff_ffff,
            ]) {
                let value = f64::from_bits(bits);
                assert_eq!(Extended::from_f64(value), loaded(value), "{bits:#018x}");
            }
        }
    }
}
