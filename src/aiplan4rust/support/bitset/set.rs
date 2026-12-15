//! Dense bitset backed by `u64` words and indexed by [`BitSetIndex`] types.

use crate::aiplan4rust::support::bitset::error::BitSetError;
use crate::aiplan4rust::support::bitset::index::BitSetIndex;
use crate::aiplan4rust::support::bitset::iter::BitSetIter;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::marker::PhantomData;

pub(crate) const WORD_SHIFT: usize = 6;
pub(crate) const WORD_BITS: usize = 64;
pub(crate) const WORD_MASK: usize = WORD_BITS - 1;

/// Dense bitset storing bits in `0..len` and indexed by a [`BitSetIndex`] type.
///
/// Each bit corresponds to a dense index produced by [`BitSetIndex::to_bit_index`]
/// and can be mapped back via [`BitSetIndex::from_bit_index`]. Bitwise operations
/// mutate `self` in place word-by-word over `u64` blocks using bit shifts and
/// masks. Use `.clone()` before calling an operation if you need to preserve
/// the original bitset.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BitSet<I: BitSetIndex> {
    words: Vec<u64>,
    len: usize,
    _marker: PhantomData<fn() -> I>,
}

impl<I: BitSetIndex> Default for BitSet<I> {
    /// Creates an empty bitset with zero bit capacity (`0..0`) and no heap allocation.
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<I: BitSetIndex> BitSet<I> {
    /// Creates an empty bitset with capacity for bit indices in `0..len`.
    #[inline]
    pub fn new() -> Self {
        Self {
            words: Vec::new(),
            len: 0,
            _marker: PhantomData,
        }
    }

    /// Creates an empty bitset with capacity for bit indices in `0..len`.
    #[inline]
    pub fn with_capacity(len: usize) -> Self {
        Self {
            words: vec![0; (len + WORD_MASK) >> WORD_SHIFT],
            len,
            _marker: PhantomData,
        }
    }

    /// Returns the total bit capacity (`0..len`) of this bitset.
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub(crate) fn words(&self) -> &[u64] {
        &self.words
    }

    #[inline]
    pub(crate) fn words_mut(&mut self) -> &mut [u64] {
        &mut self.words
    }

    #[inline]
    fn check_index(&self, idx: usize) -> Result<(), BitSetError> {
        let len = self.len();
        if idx >= len {
            return Err(BitSetError::index_out_of_bounds(idx, len));
        }
        Ok(())
    }

    #[inline]
    fn check_same_len(&self, other: &Self, operation: &'static str) -> Result<(), BitSetError> {
        let left_len = self.len();
        let right_len = other.len();
        if left_len != right_len {
            return Err(BitSetError::length_mismatch(operation, left_len, right_len));
        }
        Ok(())
    }

    /// Returns `true` if no bits are currently set to `1` in this bitset.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.words().iter().all(|&word| word == 0)
    }

    /// Returns the number of bits set to `1` in this bitset.
    #[inline]
    pub fn count_ones(&self) -> usize {
        self.words()
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    /// Sets the bit corresponding to `id` to `1`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::IndexOutOfBounds`] if the bit index is outside `0..self.len`.
    #[inline]
    pub fn set(&mut self, id: I) -> Result<(), BitSetError> {
        let idx = id.to_bit_index();
        self.check_index(idx)?;
        self.words_mut()[idx >> WORD_SHIFT] |= 1u64 << (idx & WORD_MASK);
        Ok(())
    }

    /// Clears the bit corresponding to `id` to `0`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::IndexOutOfBounds`] if the bit index is outside `0..self.len`.
    #[inline]
    pub fn clear(&mut self, id: I) -> Result<(), BitSetError> {
        let idx = id.to_bit_index();
        self.check_index(idx)?;
        self.words_mut()[idx >> WORD_SHIFT] &= !(1u64 << (idx & WORD_MASK));
        Ok(())
    }

    /// Clears all bits in `start..end` to `0` while preserving capacity.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::RangeOutOfBounds`] if `start > end` or `end > self.len`.
    #[inline]
    pub fn clear_range(&mut self, start: usize, end: usize) -> Result<(), BitSetError> {
        self.fill(false, start, end)
    }

    /// Clears all bits in this bitset to `0` while preserving its capacity.
    #[inline]
    pub fn clear_all(&mut self) {
        let len = self.len();
        let _ = self.fill(false, 0, len);
    }

    /// Returns `true` if the bit corresponding to `id` is set to `1`.
    ///
    /// Returns `false` if the bit index is outside `0..self.len`.
    #[inline]
    pub fn contains(&self, id: I) -> bool {
        let idx = id.to_bit_index();
        if idx >= self.len() {
            return false;
        }
        (self.words()[idx >> WORD_SHIFT] & (1u64 << (idx & WORD_MASK))) != 0
    }

    /// Returns `true` if all bits set in `self` are also set in `other`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::LengthMismatch`] if `self.len != other.len`.
    #[inline]
    pub fn is_subset(&self, other: &Self) -> Result<bool, BitSetError> {
        self.check_same_len(other, "is_subset")?;
        Ok(self
            .words()
            .iter()
            .zip(other.words().iter())
            .all(|(&a, &b)| (a & !b) == 0))
    }

    /// Returns `true` if `self` and `other` share at least one bit set to `1`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::LengthMismatch`] if `self.len != other.len`.
    #[inline]
    pub fn intersects(&self, other: &Self) -> Result<bool, BitSetError> {
        self.check_same_len(other, "intersects")?;
        Ok(self
            .words()
            .iter()
            .zip(other.words().iter())
            .any(|(&a, &b)| (a & b) != 0))
    }

    /// Performs an in-place bitwise AND (`self &= other`).
    ///
    /// Returns `Ok(true)` if at least one bit changed from `1` to `0`,
    /// or `Ok(false)` if `self` had no bits cleared by `other`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::LengthMismatch`] if `self.len != other.len`.
    #[inline]
    pub fn and(&mut self, other: &Self) -> Result<bool, BitSetError> {
        self.check_same_len(other, "and")?;
        let other_words = other.words();
        let mut changed = false;
        for (a, &b) in self.words_mut().iter_mut().zip(other_words.iter()) {
            let cleared = *a & !b;
            if cleared != 0 {
                *a &= b;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Clears all bits in `self` whose corresponding bit is set to `1` in `other`
    /// (`self &= !other`).
    ///
    /// Returns `Ok(true)` if at least one bit changed from `1` to `0`,
    /// or `Ok(false)` if no bits in `self` overlapped with `other`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::LengthMismatch`] if `self.len != other.len`.
    #[inline]
    pub fn and_not(&mut self, other: &Self) -> Result<bool, BitSetError> {
        self.check_same_len(other, "and_not")?;
        let other_words = other.words();
        let mut changed = false;
        for (a, &b) in self.words_mut().iter_mut().zip(other_words.iter()) {
            let cleared = *a & b;
            if cleared != 0 {
                *a &= !b;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Performs an in-place bitwise OR (`self |= other`).
    ///
    /// Returns `Ok(true)` if at least one bit changed from `0` to `1`,
    /// or `Ok(false)` if `self` already contained all bits set in `other`.
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::LengthMismatch`] if `self.len != other.len`.
    #[inline]
    pub fn or(&mut self, other: &Self) -> Result<bool, BitSetError> {
        self.check_same_len(other, "or")?;
        let other_words = other.words();
        let mut changed = false;
        for (a, &b) in self.words_mut().iter_mut().zip(other_words.iter()) {
            let added = b & !*a;
            if added != 0 {
                *a |= added;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Performs an in-place bitwise XOR (`self ^= other`).
    ///
    /// Returns `Ok(true)` if at least one bit changed, or `Ok(false)` if
    /// `other` had no bits set (`b == 0` across all words).
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::LengthMismatch`] if `self.len != other.len`.
    #[inline]
    pub fn xor(&mut self, other: &Self) -> Result<bool, BitSetError> {
        self.check_same_len(other, "xor")?;
        let other_words = other.words();
        let mut changed = false;
        for (a, &b) in self.words_mut().iter_mut().zip(other_words.iter()) {
            if b != 0 {
                *a ^= b;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Performs an in-place bitwise NOT (`self = !self`) within `0..self.len`.
    ///
    /// Returns `true` if `self.len() > 0` (at least one bit was inverted),
    /// or `false` if the bitset is empty.
    #[inline]
    pub fn not(&mut self) -> bool {
        let len = self.len();
        if len == 0 {
            return false;
        }
        let rem = len & WORD_MASK;
        let last_idx = self.words().len().saturating_sub(1);
        for (i, word) in self.words_mut().iter_mut().enumerate() {
            *word = !*word;
            if i == last_idx && rem != 0 {
                *word &= (1u64 << rem) - 1;
            }
        }
        true
    }

    /// Sets all bits in `0..self.len` to `value` (`true` for `1`, `false` for `0`).
    #[inline]
    pub fn fill_all(&mut self, value: bool) {
        let len = self.len();
        let _ = self.fill(value, 0, len);
    }

    /// Sets all bits in `start..end` to `value` (`true` for `1`, `false` for `0`).
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::RangeOutOfBounds`] if `start > end` or `end > self.len`.
    pub fn fill(&mut self, value: bool, start: usize, end: usize) -> Result<(), BitSetError> {
        let Some((first_word, last_word, start_mask, end_mask)) = self.range_masks(start, end)?
        else {
            return Ok(());
        };

        let full_val = if value { !0u64 } else { 0u64 };
        let words = self.words_mut();

        if first_word == last_word {
            let range_mask = start_mask & end_mask;
            if value {
                words[first_word] |= range_mask;
            } else {
                words[first_word] &= !range_mask;
            }
            return Ok(());
        }

        if value {
            words[first_word] |= start_mask;
        } else {
            words[first_word] &= !start_mask;
        }

        for word in &mut words[(first_word + 1)..last_word] {
            *word = full_val;
        }

        if value {
            words[last_word] |= end_mask;
        } else {
            words[last_word] &= !end_mask;
        }

        Ok(())
    }

    /// Flips (inverts) the bit corresponding to `id` (`0 -> 1` or `1 -> 0`).
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::IndexOutOfBounds`] if the bit index is outside `0..self.len`.
    #[inline]
    pub fn flip(&mut self, id: I) -> Result<(), BitSetError> {
        let idx = id.to_bit_index();
        self.check_index(idx)?;
        self.words_mut()[idx >> WORD_SHIFT] ^= 1u64 << (idx & WORD_MASK);
        Ok(())
    }

    /// Flips (inverts) all bits in `start..end` (`0 -> 1` or `1 -> 0`).
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::RangeOutOfBounds`] if `start > end` or `end > self.len`.
    pub fn flip_range(&mut self, start: usize, end: usize) -> Result<(), BitSetError> {
        let Some((first_word, last_word, start_mask, end_mask)) = self.range_masks(start, end)?
        else {
            return Ok(());
        };

        let words = self.words_mut();

        if first_word == last_word {
            words[first_word] ^= start_mask & end_mask;
            return Ok(());
        }

        words[first_word] ^= start_mask;
        for word in &mut words[(first_word + 1)..last_word] {
            *word = !*word;
        }
        words[last_word] ^= end_mask;

        Ok(())
    }

    /// Computes `(first_word, last_word, start_mask, end_mask)` for `start..end`,
    /// or `Ok(None)` if the range is empty (`start == end`).
    #[inline]
    fn range_masks(
        &self,
        start: usize,
        end: usize,
    ) -> Result<Option<(usize, usize, u64, u64)>, BitSetError> {
        let len = self.len();
        if start > end || end > len {
            return Err(BitSetError::range_out_of_bounds(start, end, len));
        }
        if start == end {
            return Ok(None);
        }

        let first_word = start >> WORD_SHIFT;
        let last_word = (end - 1) >> WORD_SHIFT;
        let start_bit = start & WORD_MASK;
        let end_bit = ((end - 1) & WORD_MASK) + 1; // 1..=64

        let start_mask = !0u64 << start_bit;
        let end_mask = if end_bit == WORD_BITS {
            !0u64
        } else {
            (1u64 << end_bit) - 1
        };

        Ok(Some((first_word, last_word, start_mask, end_mask)))
    }

    /// Returns a new bitset of length `end - start` containing the bits from
    /// `start` (inclusive) to `end` (exclusive).
    ///
    /// # Errors
    ///
    /// Returns [`BitSetError::RangeOutOfBounds`] if `start > end` or `end > self.len`.
    pub fn slice_range(&self, start: usize, end: usize) -> Result<Self, BitSetError> {
        let len = self.len();
        if start > end || end > len {
            return Err(BitSetError::range_out_of_bounds(start, end, len));
        }

        let out_len = end - start;
        let mut result = Self::with_capacity(out_len);
        if out_len == 0 {
            return Ok(result);
        }

        let src_words = self.words();
        let dst_words = result.words_mut();
        let dst_len = dst_words.len();

        let word_offset = start >> WORD_SHIFT;
        let bit_shift = start & WORD_MASK;

        if bit_shift == 0 {
            dst_words.copy_from_slice(&src_words[word_offset..word_offset + dst_len]);
        } else {
            let inv_shift = WORD_BITS - bit_shift;
            if let Some((last_dst, body_dst)) = dst_words.split_last_mut() {
                for (dst_idx, dst_word) in body_dst.iter_mut().enumerate() {
                    let src_idx = word_offset + dst_idx;
                    *dst_word =
                        (src_words[src_idx] >> bit_shift) | (src_words[src_idx + 1] << inv_shift);
                }

                let last_src_idx = word_offset + body_dst.len();
                let mut last_w = src_words[last_src_idx] >> bit_shift;
                if last_src_idx + 1 < src_words.len() {
                    last_w |= src_words[last_src_idx + 1] << inv_shift;
                }
                *last_dst = last_w;
            }
        }

        let rem = out_len & WORD_MASK;
        if rem != 0 {
            if let Some(last) = dst_words.last_mut() {
                *last &= (1u64 << rem) - 1;
            }
        }

        Ok(result)
    }

    /// Returns the highest-indexed element whose bit is set to `1`,
    /// or `None` if no bits are set in this bitset.
    pub fn last_one(&self) -> Option<I> {
        let len = self.len();
        for (word_idx, &word) in self.words().iter().enumerate().rev() {
            if word != 0 {
                let msb = (WORD_BITS - 1) - word.leading_zeros() as usize;
                let bit_idx = (word_idx << WORD_SHIFT) | msb;
                if bit_idx < len {
                    return Some(I::from_bit_index(bit_idx));
                }
            }
        }
        None
    }

    /// Returns a bitset iterator supporting `.ones()` and `.zeros()`.
    #[inline]
    pub fn iter(&self) -> BitSetIter<'_, I> {
        BitSetIter { bitset: self }
    }
}

impl<I: BitSetIndex + fmt::Display> fmt::Display for BitSet<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{")?;
        let mut first = true;
        for item in self.iter().ones() {
            if !first {
                write!(f, ", ")?;
            }
            write!(f, "{item}")?;
            first = false;
        }
        write!(f, "}}")
    }
}

impl<I: BitSetIndex> PartialOrd for BitSet<I> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<I: BitSetIndex> Ord for BitSet<I> {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.words
            .cmp(&other.words)
            .then_with(|| self.len.cmp(&other.len))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    struct TestIdx(usize);

    impl BitSetIndex for TestIdx {
        fn to_bit_index(self) -> usize {
            self.0
        }

        fn from_bit_index(index: usize) -> Self {
            Self(index)
        }
    }

    impl fmt::Display for TestIdx {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "id({})", self.0)
        }
    }

    /// Objective: Verify initial state, `set`, `clear`, `contains`, `flip`,
    /// `count_ones`, `is_empty`, and `last_one` across word boundaries.
    ///
    /// Input: A `BitSet<TestIdx>` of length `130` (spanning 3 `u64` words),
    /// setting bits `0`, `63`, `64`, and `129`, flipping bit `63`, and clearing
    /// bit `64`.
    ///
    /// Expected output: Active bits are `{0, 64, 129}` after flip/clear,
    /// `count_ones() == 3`, `is_empty() == false`, `last_one() == Some(TestIdx(129))`,
    /// and out-of-bounds `contains(TestIdx(130)) == false`.
    #[test]
    fn test_basic_bit_operations_and_last_one() {
        let mut bs = BitSet::<TestIdx>::with_capacity(130);
        assert!(bs.is_empty());
        assert_eq!(bs.len(), 130);
        assert_eq!(bs.count_ones(), 0);
        assert_eq!(bs.last_one(), None);

        bs.set(TestIdx(0)).unwrap();
        bs.set(TestIdx(63)).unwrap();
        bs.set(TestIdx(64)).unwrap();
        bs.set(TestIdx(129)).unwrap();
        assert_eq!(bs.count_ones(), 4);
        assert_eq!(bs.last_one(), Some(TestIdx(129)));

        bs.flip(TestIdx(63)).unwrap();
        assert!(!bs.contains(TestIdx(63)));

        bs.clear(TestIdx(64)).unwrap();
        assert!(!bs.contains(TestIdx(64)));

        assert!(bs.contains(TestIdx(0)));
        assert!(bs.contains(TestIdx(129)));
        assert!(!bs.contains(TestIdx(130)));
        assert_eq!(bs.count_ones(), 2);
        assert_eq!(bs.last_one(), Some(TestIdx(129)));
    }

    /// Objective: Verify zero-length bitsets behave safely without panicking
    /// across queries, mutations, bitwise operations, and iterators.
    ///
    /// Input: Two empty `BitSet<TestIdx>` instances of length `0`.
    ///
    /// Expected output: `is_empty() == true`, `count_ones() == 0`,
    /// `last_one() == None`, `and`/`or`/`xor`/`and_not`/`not`/`is_subset`/
    /// `intersects` succeed, and `ones()`/`zeros()` yield empty sequences.
    #[test]
    fn test_zero_length_bitset() {
        let mut a = BitSet::<TestIdx>::new();
        let mut b = BitSet::<TestIdx>::new();

        assert!(a.is_empty());
        assert_eq!(a.count_ones(), 0);
        assert_eq!(a.last_one(), None);
        assert!(!a.contains(TestIdx(0)));
        assert_eq!(a.is_subset(&b).unwrap(), true);
        assert_eq!(a.intersects(&b).unwrap(), false);

        a.and(&b).unwrap();
        a.or(&b).unwrap();
        a.xor(&b).unwrap();
        a.and_not(&b).unwrap();
        a.not();
        b.clear_all();
        b.fill_all(true);

        assert_eq!(a.iter().ones().count(), 0);
        assert_eq!(a.iter().zeros().count(), 0);
    }

    /// Objective: Verify set-algebra operations (`and`, `or`, `xor`, `and_not`,
    /// `not`, `is_subset`, `intersects`) on non-word-aligned lengths.
    ///
    /// Input: Two `BitSet<TestIdx>` instances of length `70` (greater than 64),
    /// `a` with bits `{1, 2, 64, 69}` and `b` with bits `{2, 3, 64}`.
    ///
    /// Expected output: Exact resulting bitsets for `or`, `and`, `xor`,
    /// `and_not`, subset/intersection predicates, and `not` keeping only bits
    /// in `0..70` set.
    #[test]
    fn test_bitwise_algebra_and_not_padding() {
        let mut a = BitSet::<TestIdx>::with_capacity(70);
        let mut b = BitSet::<TestIdx>::with_capacity(70);

        for idx in [1, 2, 64, 69] {
            a.set(TestIdx(idx)).unwrap();
        }
        for idx in [2, 3, 64] {
            b.set(TestIdx(idx)).unwrap();
        }

        assert_eq!(a.intersects(&b).unwrap(), true);
        assert_eq!(a.is_subset(&b).unwrap(), false);

        let mut or_set = a.clone();
        or_set.or(&b).unwrap();
        let or_ones: Vec<usize> = or_set.iter().ones().map(|i| i.0).collect();
        assert_eq!(or_ones, vec![1, 2, 3, 64, 69]);

        let mut and_set = a.clone();
        and_set.and(&b).unwrap();
        let and_ones: Vec<usize> = and_set.iter().ones().map(|i| i.0).collect();
        assert_eq!(and_ones, vec![2, 64]);

        let mut xor_set = a.clone();
        xor_set.xor(&b).unwrap();
        let xor_ones: Vec<usize> = xor_set.iter().ones().map(|i| i.0).collect();
        assert_eq!(xor_ones, vec![1, 3, 69]);

        let mut diff_set = a.clone();
        diff_set.and_not(&b).unwrap();
        let diff_ones: Vec<usize> = diff_set.iter().ones().map(|i| i.0).collect();
        assert_eq!(diff_ones, vec![1, 69]);

        let mut inv_set = BitSet::<TestIdx>::with_capacity(70);
        inv_set.set(TestIdx(0)).unwrap();
        inv_set.not();
        assert_eq!(inv_set.count_ones(), 69);
        assert!(!inv_set.contains(TestIdx(0)));
        assert!(inv_set.contains(TestIdx(69)));
        assert_eq!(inv_set.last_one(), Some(TestIdx(69)));
    }

    /// Objective: Verify `fill`, `clear_range`, `clear_all`, `fill_all`, and
    /// `flip_range` across single-word and multi-word ranges.
    ///
    /// Input: A `BitSet<TestIdx>` of length `140`, filling `10..20` with `true`,
    /// flipping `15..75`, clearing `12..18`, and testing `fill_all(true)` /
    /// `clear_all()`.
    ///
    /// Expected output: Every bit in `0..140` matches the expected state after
    /// each range operation, with no bits leaked outside `0..140`.
    #[test]
    fn test_range_fill_and_flip_operations() {
        let mut bs = BitSet::<TestIdx>::with_capacity(140);

        bs.fill(true, 10, 20).unwrap();
        assert_eq!(bs.count_ones(), 10);

        bs.flip_range(15, 75).unwrap();
        // 10..15 stay 1 (5 bits), 15..20 flip to 0, 20..75 flip to 1 (55 bits) -> 60 ones
        assert_eq!(bs.count_ones(), 60);
        assert!(bs.contains(TestIdx(14)));
        assert!(!bs.contains(TestIdx(15)));
        assert!(bs.contains(TestIdx(74)));
        assert!(!bs.contains(TestIdx(75)));

        bs.clear_range(12, 18).unwrap();
        assert!(!bs.contains(TestIdx(12)));
        assert!(!bs.contains(TestIdx(17)));

        bs.fill_all(true);
        assert_eq!(bs.count_ones(), 140);
        assert_eq!(bs.last_one(), Some(TestIdx(139)));

        bs.clear_all();
        assert!(bs.is_empty());
        assert_eq!(bs.count_ones(), 0);
    }

    /// Objective: Verify `slice_range` for empty ranges, word-aligned slices,
    /// and unaligned multi-word slices.
    ///
    /// Input: A `BitSet<TestIdx>` of length `150` with bits set at `5`, `64`,
    /// `66`, `129`, and `135`; slicing `0..0`, `64..128` (aligned), and
    /// `66..136` (unaligned across words).
    ///
    /// Expected output: Sliced bitsets have lengths `0`, `64`, and `70` with
    /// bit indices shifted relative to `start`.
    #[test]
    fn test_slice_range_aligned_and_unaligned() {
        let mut bs = BitSet::<TestIdx>::with_capacity(150);
        for idx in [5, 64, 66, 129, 135] {
            bs.set(TestIdx(idx)).unwrap();
        }

        let empty_slice = bs.slice_range(20, 20).unwrap();
        assert_eq!(empty_slice.len(), 0);
        assert!(empty_slice.is_empty());

        let aligned = bs.slice_range(64, 128).unwrap();
        assert_eq!(aligned.len(), 64);
        let aligned_ones: Vec<usize> = aligned.iter().ones().map(|i| i.0).collect();
        assert_eq!(aligned_ones, vec![0, 2]);

        let unaligned = bs.slice_range(66, 136).unwrap();
        assert_eq!(unaligned.len(), 70);
        let unaligned_ones: Vec<usize> = unaligned.iter().ones().map(|i| i.0).collect();
        assert_eq!(unaligned_ones, vec![0, 63, 69]);
    }

    /// Objective: Verify `BitSetIter::ones` and `BitSetIter::zeros` when the
    /// bitset length is not a multiple of 64.
    ///
    /// Input: A `BitSet<TestIdx>` of length `67` with bits `0`, `1`, and `66`
    /// set to `1`.
    ///
    /// Expected output: `ones()` yields `[0, 1, 66]`; `zeros()` yields all
    /// indices in `2..66` (`64` items) and stops strictly before `67`.
    #[test]
    fn test_iter_ones_and_zeros_non_multiple_of_64() {
        let mut bs = BitSet::<TestIdx>::with_capacity(67);
        bs.set(TestIdx(0)).unwrap();
        bs.set(TestIdx(1)).unwrap();
        bs.set(TestIdx(66)).unwrap();

        let ones: Vec<usize> = bs.iter().ones().map(|i| i.0).collect();
        assert_eq!(ones, vec![0, 1, 66]);

        let zeros: Vec<usize> = bs.iter().zeros().map(|i| i.0).collect();
        let expected_zeros: Vec<usize> = (2..66).collect();
        assert_eq!(zeros, expected_zeros);
        assert!(!zeros.contains(&0));
        assert!(!zeros.contains(&1));
        assert!(!zeros.contains(&66));
        assert!(!zeros.contains(&67));
    }

    /// Objective: Verify `BitSetError` variants are returned for out-of-bounds
    /// indices, invalid or out-of-bounds ranges, and length mismatches.
    ///
    /// Input: A `BitSet<TestIdx>` of length `10` and another of length `12`,
    /// calling out-of-range index, reversed/overflowing range, and mismatched
    /// binary operations.
    ///
    /// Expected output: `BitSetError::IndexOutOfBounds`,
    /// `BitSetError::RangeOutOfBounds`, and `BitSetError::LengthMismatch`
    /// are returned respectively.
    #[test]
    fn test_error_variants() {
        let mut a = BitSet::<TestIdx>::with_capacity(10);
        let b = BitSet::<TestIdx>::with_capacity(12);

        let err_idx = a.set(TestIdx(10)).unwrap_err();
        assert!(matches!(err_idx, BitSetError::IndexOutOfBounds { .. }));

        let err_clear = a.clear(TestIdx(10)).unwrap_err();
        assert!(matches!(err_clear, BitSetError::IndexOutOfBounds { .. }));

        let err_flip = a.flip(TestIdx(10)).unwrap_err();
        assert!(matches!(err_flip, BitSetError::IndexOutOfBounds { .. }));

        let err_rev_range = a.fill(true, 6, 4).unwrap_err();
        assert!(matches!(
            err_rev_range,
            BitSetError::RangeOutOfBounds { .. }
        ));

        let err_oob_range = a.slice_range(0, 11).unwrap_err();
        assert!(matches!(
            err_oob_range,
            BitSetError::RangeOutOfBounds { .. }
        ));

        let err_len = a.and(&b).unwrap_err();
        assert!(matches!(err_len, BitSetError::LengthMismatch { .. }));

        let err_subset = a.is_subset(&b).unwrap_err();
        assert!(matches!(err_subset, BitSetError::LengthMismatch { .. }));
    }

    /// Objective: Verify single-word (`first_word == last_word`) `fill` and
    /// `flip_range` behavior with both `true` and `false` values.
    ///
    /// Input: A `BitSet<TestIdx>` of length `64`, filling `4..12` with `true`,
    /// flipping `8..16`, and clearing `10..14` via `fill(false, 10, 14)`.
    ///
    /// Expected output: Active bits are `{4, 5, 6, 7, 8, 9, 14, 15}` (`8` bits)
    /// and `last_one()` is `Some(TestIdx(15))`.
    #[test]
    fn test_single_word_range_operations() {
        let mut bs = BitSet::<TestIdx>::with_capacity(64);

        bs.fill(true, 4, 12).unwrap();
        assert_eq!(bs.count_ones(), 8);

        bs.flip_range(8, 16).unwrap();
        // 4..8 stays 1 (4 bits), 8..12 flips to 0, 12..16 flips to 1 (4 bits) -> 8 bits
        assert_eq!(bs.count_ones(), 8);

        bs.fill(false, 10, 14).unwrap();
        // 12..14 becomes 0 -> remaining bits are 4..8 (4 bits) and 14..16 (2 bits) -> 6 bits
        let ones: Vec<usize> = bs.iter().ones().map(|i| i.0).collect();
        assert_eq!(ones, vec![4, 5, 6, 7, 14, 15]);
        assert_eq!(bs.last_one(), Some(TestIdx(15)));
    }

    /// Objective: Verify `slice_range` when an unaligned slice reaches the final
    /// `u64` word of the source bitset (`last_src_idx + 1 == src_words.len()`).
    ///
    /// Input: A `BitSet<TestIdx>` of length `70` (2 words) with bits set at
    /// `65` and `69`, sliced over `65..70`.
    ///
    /// Expected output: Sliced bitset has length `5` with active bits at `0`
    /// and `4`.
    #[test]
    fn test_slice_range_at_source_end() {
        let mut bs = BitSet::<TestIdx>::with_capacity(70);
        bs.set(TestIdx(65)).unwrap();
        bs.set(TestIdx(69)).unwrap();

        let sliced = bs.slice_range(65, 70).unwrap();
        assert_eq!(sliced.len(), 5);
        let ones: Vec<usize> = sliced.iter().ones().map(|i| i.0).collect();
        assert_eq!(ones, vec![0, 4]);
    }

    /// Objective: Verify `is_subset` and `intersects` across equal sets, strict
    /// subsets, and disjoint sets.
    ///
    /// Input: Three `BitSet<TestIdx>` instances of length `64`: `sub` with
    /// `{2, 10}`, `sup` with `{2, 10, 30}`, and `disjoint` with `{1, 11}`.
    ///
    /// Expected output: `sub.is_subset(&sup) == true`, `sup.is_subset(&sub) == false`,
    /// `sub.is_subset(&sub) == true`, `sub.intersects(&sup) == true`, and
    /// `sub.intersects(&disjoint) == false`.
    #[test]
    fn test_subset_and_intersects_cases() {
        let mut sub = BitSet::<TestIdx>::with_capacity(64);
        let mut sup = BitSet::<TestIdx>::with_capacity(64);
        let mut disjoint = BitSet::<TestIdx>::with_capacity(64);

        sub.set(TestIdx(2)).unwrap();
        sub.set(TestIdx(10)).unwrap();

        sup.set(TestIdx(2)).unwrap();
        sup.set(TestIdx(10)).unwrap();
        sup.set(TestIdx(30)).unwrap();

        disjoint.set(TestIdx(1)).unwrap();
        disjoint.set(TestIdx(11)).unwrap();

        assert!(sub.is_subset(&sup).unwrap());
        assert!(!sup.is_subset(&sub).unwrap());
        assert!(sub.is_subset(&sub).unwrap());
        assert!(sub.intersects(&sup).unwrap());
        assert!(!sub.intersects(&disjoint).unwrap());
    }

    /// Objective: Verify `fmt::Display` formatting for empty, single-element,
    /// and multi-element bitsets.
    ///
    /// Input: A `BitSet<TestIdx>` of length `16` formatted empty, with bit `3`
    /// set, and with bits `3` and `7` set.
    ///
    /// Expected output: `"{}"`, `"{id(3)}"`, and `"{id(3), id(7)}"`.
    #[test]
    fn test_display_formatting() {
        let mut bs = BitSet::<TestIdx>::with_capacity(16);
        assert_eq!(format!("{bs}"), "{}");

        bs.set(TestIdx(3)).unwrap();
        assert_eq!(format!("{bs}"), "{id(3)}");

        bs.set(TestIdx(7)).unwrap();
        assert_eq!(format!("{bs}"), "{id(3), id(7)}");
    }

    /// Objective: Verify remaining `BitSetError` cases across range operations
    /// and binary bitset operations with mismatched lengths.
    ///
    /// Input: Two `BitSet<TestIdx>` instances of lengths `8` and `12`,
    /// invoking `clear_range` and `flip_range` out of bounds and `or`, `xor`,
    /// `and_not`, and `intersects` across different lengths.
    ///
    /// Expected output: `BitSetError::RangeOutOfBounds` for invalid ranges
    /// and `BitSetError::LengthMismatch` for mismatched binary operations.
    #[test]
    fn test_remaining_error_cases() {
        let mut a = BitSet::<TestIdx>::with_capacity(8);
        let b = BitSet::<TestIdx>::with_capacity(12);

        assert!(matches!(
            a.clear_range(5, 9).unwrap_err(),
            BitSetError::RangeOutOfBounds { .. }
        ));
        assert!(matches!(
            a.flip_range(7, 3).unwrap_err(),
            BitSetError::RangeOutOfBounds { .. }
        ));

        let mut a_or = a.clone();
        assert!(matches!(
            a_or.or(&b).unwrap_err(),
            BitSetError::LengthMismatch { .. }
        ));

        let mut a_xor = a.clone();
        assert!(matches!(
            a_xor.xor(&b).unwrap_err(),
            BitSetError::LengthMismatch { .. }
        ));

        let mut a_diff = a.clone();
        assert!(matches!(
            a_diff.and_not(&b).unwrap_err(),
            BitSetError::LengthMismatch { .. }
        ));

        assert!(matches!(
            a.intersects(&b).unwrap_err(),
            BitSetError::LengthMismatch { .. }
        ));
    }

    /// Objective: Verify that empty ranges (`start == end`) in `fill` and
    /// `flip_range` return `Ok(())` and leave the bitset unchanged.
    ///
    /// Input: A `BitSet<TestIdx>` of length `32` with bit `3` set, calling
    /// `fill(true, 10, 10)` and `flip_range(10, 10)`.
    ///
    /// Expected output: Both calls return `Ok(())`, bit `10` remains unset,
    /// and only bit `3` remains set.
    #[test]
    fn test_empty_range_fill_and_flip_noop() {
        let mut bs = BitSet::<TestIdx>::with_capacity(32);
        bs.set(TestIdx(3)).unwrap();

        assert!(bs.fill(true, 10, 10).is_ok());
        assert!(bs.flip_range(10, 10).is_ok());

        let ones: Vec<usize> = bs.iter().ones().map(|i| i.0).collect();
        assert_eq!(ones, vec![3]);
    }

    /// Objective: Verify `last_one` ignores non-zero bits at or above `len` in
    /// the final `u64` word and returns `None` when no bits in `0..len` are set.
    ///
    /// Input: A `BitSet<TestIdx>` of length `65` (2 `u64` words) with `words_mut()[1]`
    /// manually set to `1u64 << 10` (index `74 >= 65`), while all bits in
    /// `0..65` remain `0`.
    ///
    /// Expected output: `last_one()` returns `None` because no valid bit in
    /// `0..65` is set.
    #[test]
    fn test_last_one_ignores_bits_at_or_above_len() {
        let mut bs = BitSet::<TestIdx>::with_capacity(65);
        bs.words_mut()[1] = 1u64 << 10;

        assert_eq!(bs.last_one(), None);
    }

    /// Objective: Verify `Clone` and `PartialEq` behavior on mutated bitsets and
    /// sliced ranges.
    ///
    /// Input: A `BitSet<TestIdx>` of length `80` with bits `5` and `70` set,
    /// cloned into `cloned`, mutated by setting bit `12`, and sliced over
    /// `64..75` into `sliced` and `sliced_eq`.
    ///
    /// Expected output: `cloned != original` after mutation, `cloned == original`
    /// after clearing bit `12`, and `sliced == sliced_eq` with active bit `6`.
    #[test]
    fn test_clone_and_partial_eq_on_mutated_and_sliced() {
        let mut original = BitSet::<TestIdx>::with_capacity(80);
        original.set(TestIdx(5)).unwrap();
        original.set(TestIdx(70)).unwrap();

        let mut cloned = original.clone();
        assert_eq!(cloned, original);

        cloned.set(TestIdx(12)).unwrap();
        assert_ne!(cloned, original);

        cloned.clear(TestIdx(12)).unwrap();
        assert_eq!(cloned, original);

        let sliced = original.slice_range(64, 75).unwrap();
        let mut sliced_eq = BitSet::<TestIdx>::with_capacity(11);
        sliced_eq.set(TestIdx(6)).unwrap();

        assert_eq!(sliced, sliced_eq);
    }
}
