//! Typed bitset primitives for dense bit manipulation over `u64` words.
//!
//! This module provides [`BitSet`], a dense bitset indexed by strongly typed
//! domain identifiers implementing [`BitSetIndex`], along with [`BitSetIter`]
//! for iterating over set (`1`) and unset (`0`) elements and [`BitSetError`]
//! for explicit bounds and length validation.
//!
//! # Design Overview
//!
//! - **Typed indexing**: [`BitSet<I>`] maps indices in `0..len` to and from
//!   domain types `I: BitSetIndex` (such as fluent or action identifiers in
//!   `aiplan4rust`), preventing accidental mixing of distinct ID spaces.
//! - **Word-aligned execution**: Bits are stored in `u64` words with hardware
//!   intrinsics (`trailing_zeros`, `leading_zeros`, `count_ones`) and
//!   word-level bulk operations for set algebra (`and`, `or`, `xor`, `and_not`,
//!   `not`), range operations (`fill`, `flip_range`, `slice_range`), and
//!   subset/intersection checks.
//! - **Explicit error reporting**: Out-of-bounds indices, invalid ranges, and
//!   mismatched bitset lengths return [`BitSetError`] rather than panicking.

pub mod error;
pub mod index;
pub mod iter;
pub mod set;

pub use error::BitSetError;
pub use index::BitSetIndex;
pub use iter::BitSetIter;
pub use set::BitSet;
