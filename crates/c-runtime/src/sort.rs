// SPDX-License-Identifier: MIT
//! `qsort`: the library's own quicksort, kept step for step, since the
//! order it leaves equal items in and the order it calls the caller's
//! compare in are both behavior a program can see.
//!
//! The C standard promises only a sorted array: equal items may land in
//! any order, and the compare may be called any number of times in any
//! order. The 1990s library's sort is one fixed algorithm, kept as found:
//!
//! - An array of fewer than 2 items, or of items 0 bytes wide, is left
//!   alone and the compare is never called.
//! - A run of 8 items or fewer is a selection sort from the top: the
//!   largest item, found by a pass that keeps the first of equal largest
//!   ones, is swapped to the run's last place, and the run shrinks by one.
//!   Each pass calls the compare as (candidate, largest so far) and moves
//!   on only for an answer above 0.
//! - A longer run swaps its middle item (index `lo + size / 2`) to its
//!   front as the pivot, then walks one index up from the front past items
//!   that compare at or below the pivot and one down from the back past
//!   items that compare at or above it, swapping the two where both stop,
//!   until they cross; the pivot is then swapped to where the downward
//!   walk ended. Every compare in a partition is (item, pivot), the pivot
//!   in place at the run's front.
//! - Of the two parts left, the smaller is sorted first and the larger
//!   waits on a fixed stack of 30 runs; equal parts count as the left one
//!   larger. A part of fewer than 2 items is never pushed.
//!
//! So the sort is not stable: equal items change places (three equal items
//! end in the order 2nd, 3rd, 1st), and a program that sorted records
//! with equal keys sees them in the order this algorithm leaves.
//!
//! The library worked on raw memory, a width and a compare. Here the
//! array is the caller's [`Items`], compared and swapped by index, so a
//! front can hand a program's own memory and compare on without this
//! crate touching either; [`qsort`] is the same sort over a byte slice.

/// A run of this many items or fewer is sorted by selection.
pub const CUTOFF: usize = 8;

/// The fixed stack's runs: no array that fits a 32-bit address space
/// needs more, since each run pushed is the larger part of a run longer
/// than [`CUTOFF`] and the sort goes on in a part at most half as long.
pub const STACK_RUNS: usize = 30;

/// The array `qsort` orders, by index: items `0` to `count - 1`.
pub trait Items {
    /// The caller's compare of item `a` with item `b`: below 0 when `a`
    /// sorts first, 0 when they are equal, above 0 when `b` sorts first.
    fn compare(&mut self, a: usize, b: usize) -> i32;

    /// Exchanges items `a` and `b`, two different indexes.
    fn swap(&mut self, a: usize, b: usize);
}

/// `qsort` over `count` items of `items`: the library's algorithm, its
/// compares and swaps made in the library's order.
pub fn qsort_items(count: usize, items: &mut impl Items) {
    if count < 2 {
        return;
    }
    let mut stack = [(0_usize, 0_usize); STACK_RUNS];
    let mut waiting = 0;
    let (mut lo, mut hi) = (0, count - 1);
    loop {
        let size = hi - lo + 1;
        if size <= CUTOFF {
            short_sort(items, lo, hi);
        } else {
            let (left_end, right_start) = partition(items, lo, hi);
            // The left part is lo..left_end, the right right_start..=hi.
            let left = left_end - lo;
            let right = hi + 1 - right_start;
            if left >= right {
                if left >= 2 {
                    stack[waiting] = (lo, left_end - 1);
                    waiting += 1;
                }
                if right >= 2 {
                    lo = right_start;
                    continue;
                }
            } else {
                if right >= 2 {
                    stack[waiting] = (right_start, hi);
                    waiting += 1;
                }
                if left >= 2 {
                    hi = left_end - 1;
                    continue;
                }
            }
        }
        if waiting == 0 {
            return;
        }
        waiting -= 1;
        (lo, hi) = stack[waiting];
    }
}

/// `qsort` over `bytes`, its items `width` bytes each: the library's
/// `qsort(base, num, width, compare)` with `num` the whole items `bytes`
/// holds. The compare is handed the two items' bytes.
pub fn qsort(bytes: &mut [u8], width: usize, compare: impl FnMut(&[u8], &[u8]) -> i32) {
    if width == 0 {
        return;
    }
    let count = bytes.len() / width;
    qsort_items(
        count,
        &mut Bytes {
            memory: bytes,
            width,
            compare,
        },
    );
}

/// A byte slice as [`Items`].
struct Bytes<'a, F> {
    memory: &'a mut [u8],
    width: usize,
    compare: F,
}

impl<F: FnMut(&[u8], &[u8]) -> i32> Items for Bytes<'_, F> {
    fn compare(&mut self, a: usize, b: usize) -> i32 {
        let width = self.width;
        (self.compare)(
            &self.memory[a * width..][..width],
            &self.memory[b * width..][..width],
        )
    }

    fn swap(&mut self, a: usize, b: usize) {
        let width = self.width;
        let (low, high) = (a.min(b) * width, a.max(b) * width);
        let (front, back) = self.memory.split_at_mut(high);
        front[low..low + width].swap_with_slice(&mut back[..width]);
    }
}

/// The library's swap: nothing when both indexes name one item.
fn exchange(items: &mut impl Items, a: usize, b: usize) {
    if a != b {
        items.swap(a, b);
    }
}

/// The selection sort of a short run `lo..=hi`, from the top.
fn short_sort(items: &mut impl Items, lo: usize, mut hi: usize) {
    while hi > lo {
        let mut largest = lo;
        for candidate in lo + 1..=hi {
            if items.compare(candidate, largest) > 0 {
                largest = candidate;
            }
        }
        exchange(items, largest, hi);
        hi -= 1;
    }
}

/// Partitions `lo..=hi` around its middle item; answers where the upward
/// walk and the downward walk ended: the left part is `lo..down`, the
/// pivot sits at `down`, the right part is `up..=hi`, and any items
/// between `down` and `up` equal the pivot.
fn partition(items: &mut impl Items, lo: usize, hi: usize) -> (usize, usize) {
    let size = hi - lo + 1;
    exchange(items, lo + size / 2, lo);
    let mut up = lo;
    let mut down = hi + 1;
    loop {
        loop {
            up += 1;
            if up > hi || items.compare(up, lo) > 0 {
                break;
            }
        }
        loop {
            down -= 1;
            if down <= lo || items.compare(down, lo) < 0 {
                break;
            }
        }
        if down < up {
            break;
        }
        exchange(items, up, down);
    }
    exchange(items, lo, down);
    (down, up)
}

#[cfg(test)]
mod tests {
    use super::{Items, qsort, qsort_items};

    /// Items with a key and a label, logging each compare by index.
    struct Logged {
        items: Vec<(i32, usize)>,
        compares: Vec<(usize, usize)>,
        swaps: usize,
    }

    impl Logged {
        fn new(keys: &[i32]) -> Self {
            let items = keys.iter().copied().zip(0..).collect();
            Logged {
                items,
                compares: Vec::new(),
                swaps: 0,
            }
        }

        fn labels(&self) -> String {
            self.items
                .iter()
                .map(|&(_, label)| char::from(b'a' + u8::try_from(label % 26).unwrap_or(0)))
                .collect()
        }

        fn keys(&self) -> Vec<i32> {
            self.items.iter().map(|&(key, _)| key).collect()
        }
    }

    impl Items for Logged {
        fn compare(&mut self, a: usize, b: usize) -> i32 {
            self.compares.push((a, b));
            self.items[a].0.cmp(&self.items[b].0) as i32
        }

        fn swap(&mut self, a: usize, b: usize) {
            assert_ne!(a, b, "the library never swaps an item with itself");
            self.swaps += 1;
            self.items.swap(a, b);
        }
    }

    /// A compare sequence written as `a:b` index pairs, a line a phase.
    fn pairs(lines: &[&str]) -> Vec<(usize, usize)> {
        let index = |text: &str| text.parse().unwrap_or(usize::MAX);
        lines
            .iter()
            .flat_map(|line| line.split_whitespace())
            .filter_map(|pair| pair.split_once(':'))
            .map(|(a, b)| (index(a), index(b)))
            .collect()
    }

    fn sorted(keys: &[i32]) -> Logged {
        let mut logged = Logged::new(keys);
        qsort_items(keys.len(), &mut logged);
        logged
    }

    /// Fewer than 2 items: no compare, no swap.
    #[test]
    fn short_arrays_are_left_alone() {
        for keys in [&[][..], &[7][..]] {
            let logged = sorted(keys);
            assert_eq!(logged.compares, Vec::new());
            assert_eq!(logged.swaps, 0);
        }
    }

    /// Three equal items by selection: each pass keeps the first item as
    /// the largest and swaps it to the top, so they end 2nd, 3rd, 1st.
    #[test]
    fn three_equal_items() {
        let logged = sorted(&[0, 0, 0]);
        assert_eq!(logged.labels(), "bca");
        assert_eq!(logged.compares, [(1, 0), (2, 0), (1, 0)]);
    }

    /// Equal keys among others: of the two 1s, the later lands first.
    #[test]
    fn equal_keys_by_selection() {
        let logged = sorted(&[1, 0, 1]);
        assert_eq!(logged.labels(), "bca");
        assert_eq!(logged.compares, [(1, 0), (2, 0), (1, 0)]);
    }

    /// Eight equal items, the longest run sorted by selection: 28 compares
    /// (7 + 6 + ... + 1), and the first item ends last.
    #[test]
    fn eight_equal_items() {
        let logged = sorted(&[0; 8]);
        assert_eq!(logged.labels(), "bcdefgha");
        assert_eq!(logged.compares.len(), 28);
    }

    /// Nine equal items, the shortest run partitioned: the middle item is
    /// swapped to the front, both walks cross the whole run, and nothing
    /// else moves.
    #[test]
    fn nine_equal_items() {
        let logged = sorted(&[0; 9]);
        assert_eq!(logged.labels(), "ebcdafghi");
        let up: Vec<(usize, usize)> = (1..=8).map(|index| (index, 0)).collect();
        let down: Vec<(usize, usize)> = (1..=8).rev().map(|index| (index, 0)).collect();
        assert_eq!(logged.compares, [up, down].concat());
        assert_eq!(logged.swaps, 1);
    }

    /// Ten equal items: the middle (index 5) swapped to the front.
    #[test]
    fn ten_equal_items() {
        let logged = sorted(&[0; 10]);
        assert_eq!(logged.labels(), "fbcdeaghij");
        assert_eq!(logged.compares.len(), 18);
    }

    /// Nine distinct keys: the partition's pivot (9, the middle) is the
    /// largest, so the left part of 8 waits, is popped, and sorted by
    /// selection; 37 compares in the library's order.
    #[test]
    fn nine_distinct_keys() {
        let logged = sorted(&[5, 3, 8, 1, 9, 2, 7, 4, 6]);
        assert_eq!(logged.keys(), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let expected = pairs(&[
            // The partition: up past all 8, down stops at once.
            "1:0 2:0 3:0 4:0 5:0 6:0 7:0 8:0 8:0",
            // The left part's 7 selection passes.
            "1:0 2:0 3:2 4:2 5:2 6:2 7:2",
            "1:0 2:0 3:0 4:0 5:0 6:0",
            "1:0 2:0 3:0 4:0 5:0",
            "1:0 2:1 3:2 4:2",
            "1:0 2:1 3:2",
            "1:0 2:1",
            "1:0",
        ]);
        assert_eq!(logged.compares, expected);
    }

    /// Twelve items with repeated keys: a partition, both parts by
    /// selection, the equal keys in the order the library leaves them.
    #[test]
    fn twelve_items_with_repeats() {
        let logged = sorted(&[3, 1, 3, 2, 1, 3, 2, 1, 2, 3, 1, 2]);
        assert_eq!(logged.keys(), [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3]);
        assert_eq!(logged.labels(), "bkehdgiljcfa");
        let expected = pairs(&[
            // The partition around the middle item, a 2 at index 6.
            "1:0 2:0 11:0 10:0 3:0 4:0 5:0 9:0 8:0 7:0 6:0 6:0 5:0",
            // The left part, 0 to 4, by selection.
            "1:0 2:0 3:0 4:3 1:0 2:0 3:0 1:0 2:0 1:0",
            // The right part, 6 to 11, by selection, after the left.
            "7:6 8:6 9:6 10:6 11:6 7:6 8:7 9:7 10:7 7:6 8:7 9:7 7:6 8:7 7:6",
        ]);
        assert_eq!(logged.compares, expected);
    }

    /// Longer arrays of every shape come out sorted, the stack never full.
    #[test]
    fn longer_arrays_sort() {
        let mut seed = 1_u32;
        for count in [16, 33, 100, 257, 1000, 4096] {
            let shapes: [Vec<i32>; 4] = [
                (0..count).collect(),
                (0..count).rev().collect(),
                vec![5; usize::try_from(count).unwrap_or(0)],
                (0..count)
                    .map(|_| crate::random::rand(&mut seed) % 50)
                    .collect(),
            ];
            for keys in shapes {
                let logged = sorted(&keys);
                let mut expected = keys.clone();
                expected.sort_unstable();
                assert_eq!(logged.keys(), expected);
            }
        }
    }

    /// The byte-slice form: 4-byte little-endian items, the compare handed
    /// each item's bytes, equal keys as the index form leaves them.
    #[test]
    fn byte_slice_form() {
        let keys: [u16; 3] = [1, 0, 1];
        let labels: [u16; 3] = [10, 11, 12];
        let mut bytes: Vec<u8> = keys
            .iter()
            .zip(labels)
            .flat_map(|(key, label)| [key.to_le_bytes(), label.to_le_bytes()].concat())
            .collect();
        let mut calls = 0;
        qsort(&mut bytes, 4, |a, b| {
            calls += 1;
            i32::from(u16::from_le_bytes([a[0], a[1]]))
                - i32::from(u16::from_le_bytes([b[0], b[1]]))
        });
        let order: Vec<u16> = bytes
            .chunks(4)
            .map(|item| u16::from_le_bytes([item[2], item[3]]))
            .collect();
        assert_eq!(order, [11, 12, 10]);
        assert_eq!(calls, 3);
    }

    /// Items 0 bytes wide: left alone.
    #[test]
    fn zero_width_is_left_alone() {
        let mut bytes = [3_u8, 2, 1];
        qsort(&mut bytes, 0, |_, _| {
            unreachable!("no compare for 0-byte items")
        });
        assert_eq!(bytes, [3, 2, 1]);
    }
}
