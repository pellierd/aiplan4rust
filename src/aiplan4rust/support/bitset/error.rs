//! Error types for dense bitset operations and range validation.

use crate::aiplan4rust::error::Traceable;
use thiserror::Error;

/// Errors that can occur when operating on or slicing a [`super::set::BitSet`].
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BitSetError {
    /// Bit index is outside the valid range `0..len`.
    #[error("BitSet index out of bounds: {index} >= {len}")]
    IndexOutOfBounds { index: usize, len: usize },

    /// Bit range `[start..end)` is invalid or exceeds `len`.
    #[error("BitSet range out of bounds: {start}..{end} (len = {len})")]
    RangeOutOfBounds {
        start: usize,
        end: usize,
        len: usize,
    },

    /// Two bitsets have different lengths for a binary operation.
    #[error(
        "BitSet length mismatch in {operation}: left len = {left_len}, right len = {right_len}"
    )]
    LengthMismatch {
        operation: &'static str,
        left_len: usize,
        right_len: usize,
    },
}

impl BitSetError {
    /// Creates an [`BitSetError::IndexOutOfBounds`] error with trace metadata.
    #[track_caller]
    pub fn index_out_of_bounds(index: usize, len: usize) -> Self {
        Self::IndexOutOfBounds { index, len }.trace()
    }

    /// Creates an [`BitSetError::RangeOutOfBounds`] error with trace metadata.
    #[track_caller]
    pub fn range_out_of_bounds(start: usize, end: usize, len: usize) -> Self {
        Self::RangeOutOfBounds { start, end, len }.trace()
    }

    /// Creates an [`BitSetError::LengthMismatch`] error with trace metadata.
    #[track_caller]
    pub fn length_mismatch(operation: &'static str, left_len: usize, right_len: usize) -> Self {
        Self::LengthMismatch {
            operation,
            left_len,
            right_len,
        }
        .trace()
    }
}

impl Traceable for BitSetError {}
