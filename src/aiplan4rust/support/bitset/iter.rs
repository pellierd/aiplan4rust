use crate::aiplan4rust::support::bitset::set::{WORD_MASK, WORD_SHIFT};
use crate::aiplan4rust::support::bitset::{BitSet, BitSetIndex};

/// Borrowed iterator view over a [`BitSet`] supporting traversal of set (`1`)
/// and unset (`0`) bits mapped back to index type `I`.
///
/// Created by [`BitSet::iter`]. This struct does not implement [`Iterator`]
/// directly; call [`ones`](Self::ones) or [`zeros`](Self::zeros) to obtain
/// a concrete iterator over `I`.
pub struct BitSetIter<'a, I: BitSetIndex> {
    pub(crate) bitset: &'a BitSet<I>,
}

impl<'a, I: BitSetIndex> BitSetIter<'a, I> {
    /// Yields indices mapped to `I` for each set bit in `bits` within
    /// `word_idx`, stopping once `bits` is zero or the bit position reaches
    /// `bit_len`.
    ///
    /// Uses Brian Kernighan's bit-clearing trick (`bits &= bits - 1`) paired
    /// with [`u64::trailing_zeros`] to skip zero bits in constant time per set
    /// bit.
    fn word_ones_from(
        word_idx: usize,
        mut bits: u64,
        bit_len: usize,
    ) -> impl Iterator<Item = I> + 'a {
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let tz = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let bit_idx = (word_idx << WORD_SHIFT) | tz;
            (bit_idx < bit_len).then(|| I::from_bit_index(bit_idx))
        })
    }

    /// Returns an iterator over all elements whose bit is set to `1` in
    /// `0..self.bitset.len()`, yielded in ascending bit-index order.
    ///
    /// # Examples
    ///
    /// ```rust,ignore
    /// let active: Vec<FluentId> = bitset.iter().ones().collect();
    /// ```
    pub fn ones(self) -> impl Iterator<Item = I> + 'a {
        let bitset = self.bitset;
        let bit_len = bitset.len();
        bitset
            .words()
            .iter()
            .enumerate()
            .flat_map(move |(word_idx, &word)| Self::word_ones_from(word_idx, word, bit_len))
    }

    /// Returns an iterator over all elements whose bit is unset (`0`) in
    /// `0..self.bitset.len()`, yielded in ascending bit-index order.
    ///
    /// Padding bits beyond `self.bitset.len()` in the final `u64` word are
    /// masked out so out-of-bounds indices are never emitted.
    ///
    /// # Examples
    ///
    /// ```rust,ignore
    /// let inactive: Vec<FluentId> = bitset.iter().zeros().collect();
    /// ```
    pub fn zeros(self) -> impl Iterator<Item = I> + 'a {
        let bitset = self.bitset;
        let bit_len = bitset.len();
        let num_words = bitset.words().len();
        let rem = bit_len & WORD_MASK;
        let last_mask = if rem != 0 { (1u64 << rem) - 1 } else { !0u64 };

        bitset
            .words()
            .iter()
            .enumerate()
            .flat_map(move |(word_idx, &word)| {
                let mut inv = !word;
                if word_idx + 1 == num_words {
                    inv &= last_mask;
                }
                Self::word_ones_from(word_idx, inv, bit_len)
            })
    }
}
