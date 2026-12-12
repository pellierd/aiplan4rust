//! Error definitions for grounded problem structures.

use crate::aiplan4rust::error::Traceable;
use crate::aiplan4rust::support::bitset::error::BitSetError;
use thiserror::Error;

/// Represents errors that can occur when constructing or manipulating grounded problem elements.
#[derive(Debug, Error)]
pub enum ProblemError {
    /// Underlying error originating from a [`BitSet`](crate::aiplan4rust::support::bitset::BitSet) operation.
    #[error(transparent)]
    BitSet(#[from] BitSetError),

    /// The `positive` and `negative` bitsets of a condition do not have the same bit length.
    #[error(
        "Condition bitset length mismatch: positive has {positive_len} bits, negative has {negative_len} bits"
    )]
    ConditionLengthMismatch {
        /// Bit length of the `positive` bitset.
        positive_len: usize,

        /// Bit length of the `negative` bitset.
        negative_len: usize,
    },

    /// An effect bitset length does not match the expected bit length.
    #[error("Effect bitset length mismatch: expected {expected_len} bits, got {actual_len} bits")]
    EffectLengthMismatch {
        /// Expected bit length.
        expected_len: usize,

        /// Actual bit length found on the effect bitset.
        actual_len: usize,
    },

    /// A condition contains mutually contradictory positive and negative requirements.
    #[error("Condition is contradictory: overlapping positive and negative requirements")]
    ConditionContradiction,

    /// An effect simultaneously adds and deletes the same grounded fact.
    #[error("Effect is contradictory: overlapping positive and negative effects")]
    EffectContradiction,
}

impl ProblemError {
    /// Creates a [`ProblemError::ConditionLengthMismatch`] error with caller trace information.
    #[track_caller]
    pub fn condition_length_mismatch(positive_len: usize, negative_len: usize) -> Self {
        Self::ConditionLengthMismatch {
            positive_len,
            negative_len,
        }
        .trace()
    }

    /// Creates a [`ProblemError::EffectLengthMismatch`] error with caller trace information.
    #[track_caller]
    pub fn effect_length_mismatch(expected_len: usize, actual_len: usize) -> Self {
        Self::EffectLengthMismatch {
            expected_len,
            actual_len,
        }
        .trace()
    }

    /// Creates a [`ProblemError::ConditionContradiction`] error with caller trace information.
    #[track_caller]
    pub fn condition_contradiction() -> Self {
        Self::ConditionContradiction.trace()
    }

    /// Creates a [`ProblemError::EffectContradiction`] error with caller trace information.
    #[track_caller]
    pub fn effect_contradiction() -> Self {
        Self::EffectContradiction.trace()
    }
}

impl Traceable for ProblemError {}
