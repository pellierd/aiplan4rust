//! Bit indexing abstractions for mapping typed identifiers to dense bit positions.
//!
//! Types implementing [`BitSetIndex`] provide a bidirectional conversion between a
//! domain or semantic identifier and a zero-based `usize` bit offset used by
//! bitset structures. Conversions are expected to target dense, contiguous
//! indices (`0..n`) so bitsets remain compact and fast to evaluate.

/// Index type that can map to and from a dense `usize` bit position.
///
/// Implementing [`BitSetIndex`] allows bitset data structures to remain generic
/// over strongly typed identifiers (such as `FluentId` or `ActionId`) without
/// coupling them to a specific identifier framework or exposing raw bit
/// manipulation outside the bitset.
///
/// # Invariants
///
/// * `to_bit_index` and `from_bit_index` must form a bijection over the valid
///   dense range `0..n` for the target bitset capacity.
/// * Any metadata flags or sentinel encodings stored in the underlying type
///   must be stripped or validated so `to_bit_index` always returns a clean,
///   zero-based dense index.
pub trait BitSetIndex: Copy + Eq {
    /// Converts this identifier into its dense zero-based bit index.
    ///
    /// # Panics
    ///
    /// Implementations may panic in debug or release builds if the value is
    /// invalid, uninitialized, or represents a sentinel (such as `NONE`).
    fn to_bit_index(self) -> usize;

    /// Reconstructs this identifier from a dense zero-based bit index.
    ///
    /// # Panics
    ///
    /// Implementations may panic if `index` is out of range for the target
    /// identifier type.
    fn from_bit_index(index: usize) -> Self;
}

impl BitSetIndex for usize {
    /// Returns `self` unchanged as the bit index.
    #[inline(always)]
    fn to_bit_index(self) -> usize {
        self
    }

    /// Returns `index` unchanged as a `usize` value.
    #[inline(always)]
    fn from_bit_index(index: usize) -> Self {
        index
    }
}
