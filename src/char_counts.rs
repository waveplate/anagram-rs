use std::convert::Infallible;
use std::ops::Add;
use std::str::FromStr;

/// Corpus-tuned prime assignment from David Andersen's "11 nanoseconds per word"
/// (https://wiredream.com/anagram-fun/), guaranteeing collision-free 64-bit Gödel
/// products for standard dictionary words up to 15 letters.
pub const LETTER_PRIMES: [u64; 26] = [
    5,   // A
    61,  // B
    37,  // C
    53,  // D
    2,   // E
    71,  // F
    47,  // G
    41,  // H
    3,   // I
    101, // J
    73,  // K
    23,  // L
    59,  // M
    19,  // N
    7,   // O
    43,  // P
    97,  // Q
    11,  // R
    17,  // S
    29,  // T
    31,  // U
    89,  // V
    67,  // W
    83,  // X
    13,  // Y
    79,  // Z
];

const fn is_high_freq_letter(idx: usize) -> bool {
    // 12 highest-frequency English letters get 5 bits (max count 15 + 1 borrow bit).
    // Remaining 14 letters get 4 bits (max count 7 + 1 borrow bit).
    // Total: 12 * 5 + 14 * 4 = 116 bits, leaving 12 bits (116..128) for total length.
    matches!(
        idx,
        0 | 3 | 4 | 7 | 8 | 11 | 13 | 14 | 17 | 18 | 19 | 20 // a, d, e, h, i, l, n, o, r, s, t, u
    )
}

const fn compute_field_widths() -> [u8; 26] {
    let mut widths = [4u8; 26];
    let mut i = 0;
    while i < 26 {
        if is_high_freq_letter(i) {
            widths[i] = 5;
        }
        i += 1;
    }
    widths
}

const FIELD_WIDTHS: [u8; 26] = compute_field_widths();

const fn compute_field_offsets() -> [u8; 26] {
    let mut offsets = [0u8; 26];
    let mut acc = 0u8;
    let mut i = 0;
    while i < 26 {
        offsets[i] = acc;
        acc += FIELD_WIDTHS[i];
        i += 1;
    }
    assert!(acc == 116);
    offsets
}

const FIELD_OFFSETS: [u8; 26] = compute_field_offsets();
const TOTAL_SHIFT: u32 = 116;

const fn compute_field_max() -> [u8; 26] {
    let mut maxes = [0u8; 26];
    let mut i = 0;
    while i < 26 {
        maxes[i] = (1u8 << (FIELD_WIDTHS[i] - 1)) - 1;
        i += 1;
    }
    maxes
}

const FIELD_MAX: [u8; 26] = compute_field_max();

const fn compute_borrow_mask() -> u128 {
    let mut mask = 0u128;
    let mut i = 0;
    while i < 26 {
        let guard_bit = FIELD_OFFSETS[i] + FIELD_WIDTHS[i] - 1;
        mask |= 1u128 << guard_bit;
        i += 1;
    }
    mask
}

const SWAR_BORROW_MASK: u128 = compute_borrow_mask();

const fn compute_field_value_masks() -> [u128; 26] {
    let mut masks = [0u128; 26];
    let mut i = 0;
    while i < 26 {
        let val_bits = FIELD_WIDTHS[i] - 1;
        masks[i] = ((1u128 << val_bits) - 1) << FIELD_OFFSETS[i];
        i += 1;
    }
    masks
}

const FIELD_VALUE_MASKS: [u128; 26] = compute_field_value_masks();

/// SWAR-packed letter counts + total length in a single `u128`.
/// Enables single-instruction-sequence branchless multiset subtraction and O(1) hashing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PackedCounts(pub u128);

impl PackedCounts {
    #[inline(always)]
    pub fn try_from_counts(c: &CharCounts) -> Option<Self> {
        let mut packed = 0u128;
        for i in 0..26 {
            let count = c.counts[i];
            if count > FIELD_MAX[i] {
                return None;
            }
            if count != 0 {
                packed |= (count as u128) << FIELD_OFFSETS[i];
            }
        }
        packed |= (c.total as u128) << TOTAL_SHIFT;
        Some(Self(packed))
    }

    #[inline(always)]
    pub fn total(self) -> usize {
        (self.0 >> TOTAL_SHIFT) as usize
    }

    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline(always)]
    pub fn can_subtract(self, other: Self) -> bool {
        let diff = (self.0 | SWAR_BORROW_MASK).wrapping_sub(other.0);
        (diff & SWAR_BORROW_MASK) == SWAR_BORROW_MASK
    }

    #[inline(always)]
    pub fn subtract(self, other: Self) -> Option<Self> {
        let diff = (self.0 | SWAR_BORROW_MASK).wrapping_sub(other.0);
        if (diff & SWAR_BORROW_MASK) == SWAR_BORROW_MASK {
            Some(Self(diff & !SWAR_BORROW_MASK))
        } else {
            None
        }
    }

    /// Builds a `u128` mask covering the count bits of all letters NOT present in `possible_mask`.
    /// If `(remaining.0 & impossible_mask) != 0`, remaining letters cannot be satisfied.
    #[inline]
    pub fn impossible_mask(possible_mask: u32) -> u128 {
        let mut mask = 0u128;
        for (i, &field_mask) in FIELD_VALUE_MASKS.iter().enumerate() {
            if (possible_mask & (1u32 << i)) == 0 {
                mask |= field_mask;
            }
        }
        mask
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CharCounts {
    pub counts: [u8; 26],
    pub total: u16,
    pub mask: u32,
}

impl Default for CharCounts {
    fn default() -> Self {
        Self::new()
    }
}

impl CharCounts {
    pub fn new() -> Self {
        Self {
            counts: [0; 26],
            total: 0,
            mask: 0,
        }
    }

    /// Fast constructor for already-normalized lowercase ASCII alphabetic bytes (`b'a'..=b'z'`).
    #[inline]
    pub fn from_lowercase_ascii(bytes: &[u8]) -> Self {
        let mut counts = [0u8; 26];
        let mut total = 0u16;
        let mut mask = 0u32;
        for &b in bytes {
            let idx = (b - b'a') as usize;
            debug_assert!(idx < 26);
            if idx < 26 && counts[idx] < 255 {
                counts[idx] += 1;
                total += 1;
                mask |= 1u32 << idx;
            }
        }
        Self {
            counts,
            total,
            mask,
        }
    }

    /// Computes the collision-free 64-bit Gödel prime product if it fits in `u64`.
    #[inline]
    pub fn godel_product(&self) -> Option<u64> {
        let mut prod = 1u64;
        for (i, &count) in self.counts.iter().enumerate() {
            if count > 0 {
                let prime = LETTER_PRIMES[i];
                for _ in 0..count {
                    prod = prod.checked_mul(prime)?;
                }
            }
        }
        Some(prod)
    }

    #[inline(always)]
    pub fn can_subtract(&self, other: &Self) -> bool {
        if self.total < other.total || (other.mask & !self.mask) != 0 {
            return false;
        }
        let mut underflow = false;
        for i in 0..26 {
            underflow |= self.counts[i] < other.counts[i];
        }
        !underflow
    }

    #[inline(always)]
    pub fn subtract(&self, other: &Self) -> Option<Self> {
        if self.total < other.total || (other.mask & !self.mask) != 0 {
            return None;
        }
        let mut res = [0u8; 26];
        let mut res_mask = 0u32;
        let mut underflow = false;
        for i in 0..26 {
            let s = self.counts[i];
            let o = other.counts[i];
            underflow |= s < o;
            let diff = s.wrapping_sub(o);
            res[i] = diff;
            res_mask |= u32::from(diff > 0) << i;
        }
        if underflow {
            None
        } else {
            Some(Self {
                counts: res,
                total: self.total - other.total,
                mask: res_mask,
            })
        }
    }
}

impl FromStr for CharCounts {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut counts = [0u8; 26];
        let mut total = 0u16;
        let mut mask = 0u32;
        for &b in s.as_bytes() {
            if b.is_ascii_alphabetic() {
                let idx = (b.to_ascii_lowercase() - b'a') as usize;
                if counts[idx] < 255 {
                    counts[idx] += 1;
                    total += 1;
                    mask |= 1u32 << idx;
                }
            }
        }
        Ok(Self {
            counts,
            total,
            mask,
        })
    }
}

impl Add for CharCounts {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        let mut res = [0u8; 26];
        for i in 0..26 {
            res[i] = self.counts[i].saturating_add(other.counts[i]);
        }
        Self {
            counts: res,
            total: self.total + other.total,
            mask: self.mask | other.mask,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packed_swar_subtraction_and_bounds() {
        let phrase: CharCounts = "listensilent".parse().unwrap();
        let word_ok: CharCounts = "silent".parse().unwrap();
        let word_bad: CharCounts = "silentz".parse().unwrap();
        let word_too_many_i: CharCounts = "iii".parse().unwrap();

        let p_phrase = PackedCounts::try_from_counts(&phrase).unwrap();
        let p_ok = PackedCounts::try_from_counts(&word_ok).unwrap();
        let p_bad = PackedCounts::try_from_counts(&word_bad).unwrap();
        let p_i3 = PackedCounts::try_from_counts(&word_too_many_i).unwrap();

        assert_eq!(p_phrase.total(), 12);
        assert!(p_phrase.can_subtract(p_ok));
        assert!(!p_phrase.can_subtract(p_bad));
        assert!(!p_phrase.can_subtract(p_i3));

        let rem = p_phrase.subtract(p_ok).unwrap();
        let expected_rem: CharCounts = "listen".parse().unwrap();
        assert_eq!(rem, PackedCounts::try_from_counts(&expected_rem).unwrap());
        assert_eq!(rem.total(), 6);

        let zero = rem
            .subtract(PackedCounts::try_from_counts(&expected_rem).unwrap())
            .unwrap();
        assert!(zero.is_empty());
        assert_eq!(zero.total(), 0);
    }

    #[test]
    fn test_packed_max_counts_high_and_low_freq() {
        // 15 'e's and 7 'z's fit in PackedCounts
        let fits: CharCounts = "eeeeeeeeeeeeeezzzzzzz".parse().unwrap(); // 14 e, 7 z
        let fits_15: CharCounts = ("e".repeat(15) + &"z".repeat(7)).parse().unwrap();
        let overflows_e: CharCounts = "e".repeat(16).parse().unwrap();
        let overflows_z: CharCounts = "z".repeat(8).parse().unwrap();

        assert!(PackedCounts::try_from_counts(&fits).is_some());
        let p15 = PackedCounts::try_from_counts(&fits_15).unwrap();
        assert_eq!(p15.total(), 22);
        assert_eq!(p15.subtract(p15), Some(PackedCounts(0)));
        assert!(PackedCounts::try_from_counts(&overflows_e).is_none());
        assert!(PackedCounts::try_from_counts(&overflows_z).is_none());
    }

    #[test]
    fn test_godel_product_matches_blog_post() {
        let psycho: CharCounts = "psychopathology".parse().unwrap();
        assert_eq!(psycho.godel_product(), Some(17_763_551_150_644_031_915));

        let spot: CharCounts = "spot".parse().unwrap();
        let post: CharCounts = "post".parse().unwrap();
        assert_eq!(spot.godel_product(), post.godel_product());
    }
}
