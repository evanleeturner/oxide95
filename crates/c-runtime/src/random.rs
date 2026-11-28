// SPDX-License-Identifier: MIT
//! `rand` and `srand`: the library's linear congruential sequence.
//!
//! Each `rand` moves a 32-bit seed to `seed * 214013 + 2531011`, wrapping
//! at 32 bits, and answers the new seed's bits 16 to 30, a number from 0
//! to `RAND_MAX` (`0x7fff`). From the seed 1 the answers run 41, 18467,
//! 6334, 26500, 19169, and on. `srand` sets the seed itself, so `srand(1)`
//! starts the sequence over and every other seed starts its own.
//!
//! The C standard leaves the sequence to the library and speaks of one
//! seed for the whole program. The multithreaded library (LIBCMT) kept the
//! seed in each thread's own data block instead, made the first time the
//! thread needed it with the seed 1, so every thread starts the sequence
//! at 41 and no thread's calls move another's. That is kept as found: the
//! seed here is a plain number the caller holds, and a program's front
//! keeps one per thread, starting at [`START`].

/// The seed a thread's sequence starts from before any `srand`.
pub const START: u32 = 1;

/// The largest number `rand` answers, the library's `RAND_MAX`.
pub const RAND_MAX: i32 = 0x7fff;

/// The step's multiplier.
const MULTIPLIER: u32 = 214_013;

/// The step's increment.
const INCREMENT: u32 = 2_531_011;

/// `rand`: moves `seed` one step and answers its bits 16 to 30.
pub fn rand(seed: &mut u32) -> i32 {
    *seed = seed.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
    // Fifteen bits always fit.
    i32::try_from((*seed >> 16) & 0x7fff).unwrap_or(RAND_MAX)
}

/// `srand`: the next `rand` steps from `value`, the library's `srand`
/// storing its argument whole.
pub fn srand(seed: &mut u32, value: u32) {
    *seed = value;
}

#[cfg(test)]
mod tests {
    use super::{RAND_MAX, START, rand, srand};

    /// The sequence from the start seed, the library's well-known first
    /// twelve answers.
    #[test]
    fn sequence_from_the_start() {
        let mut seed = START;
        let answers: Vec<i32> = (0..12).map(|_| rand(&mut seed)).collect();
        assert_eq!(
            answers,
            [
                41, 18467, 6334, 26500, 19169, 15724, 11478, 29358, 26962, 24464, 5705, 28145
            ]
        );
    }

    /// `srand(1)` starts the sequence over, as the start seed does.
    #[test]
    fn srand_one_restarts() {
        let mut seed = START;
        for _ in 0..5 {
            rand(&mut seed);
        }
        srand(&mut seed, 1);
        assert_eq!(rand(&mut seed), 41);
        assert_eq!(rand(&mut seed), 18467);
    }

    /// The seed wraps at 32 bits, and every answer lies in 0 to `RAND_MAX`.
    #[test]
    fn answers_stay_in_range() {
        let mut seed = u32::MAX;
        rand(&mut seed);
        // From u32::MAX the step is 2531011 - 214013, wrapped.
        assert_eq!(seed, 2_316_998);
        for _ in 0..10_000 {
            let answer = rand(&mut seed);
            assert!((0..=RAND_MAX).contains(&answer));
        }
    }

    /// Two seeds held apart move apart, as two threads' do.
    #[test]
    fn seeds_held_apart() {
        let mut first = START;
        let mut second = START;
        assert_eq!(rand(&mut first), 41);
        assert_eq!(rand(&mut first), 18467);
        assert_eq!(rand(&mut second), 41);
    }
}
