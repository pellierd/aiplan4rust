use crate::aiplan4rust::compiler::grounding::problem::ProblemError;
use crate::aiplan4rust::support::bitset::BitSet;
use crate::aiplan4rust::support::lang::FluentId;
use std::fmt;

/// Represents a conjunctive condition over grounded [`FluentId`]s.
///
/// * `positive`: fluents that must hold (`1`) in a state.
/// * `negative`: fluents that must not hold (`0`) in a state.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Condition {
    positive: BitSet<FluentId>,
    negative: BitSet<FluentId>,
}
impl Condition {
    /// Creates an empty conjunctive condition with zero capacity for both
    /// positive and negative [`FluentId`] bitsets.
    #[inline]
    pub fn new() -> Self {
        Self {
            positive: BitSet::new(),
            negative: BitSet::new(),
        }
    }

    /// Creates an empty conjunctive condition with a fixed capacity of `len` bits
    /// for both positive and negative [`FluentId`] bitsets.
    pub fn with_capacity(len: usize) -> Self {
        Self {
            positive: BitSet::with_capacity(len),
            negative: BitSet::with_capacity(len),
        }
    }

    /// Returns a reference to the bitset of fluents that must hold (`1`) in a state.
    #[inline]
    pub fn positive(&self) -> &BitSet<FluentId> {
        &self.positive
    }

    /// Returns a mutable reference to the bitset of fluents that must hold (`1`) in a state.
    #[inline]
    pub fn positive_mut(&mut self) -> &mut BitSet<FluentId> {
        &mut self.positive
    }

    /// Returns a reference to the bitset of fluents that must not hold (`0`) in a state.
    #[inline]
    pub fn negative(&self) -> &BitSet<FluentId> {
        &self.negative
    }

    /// Returns a mutable reference to the bitset of fluents that must not hold (`0`) in a state.
    #[inline]
    pub fn negative_mut(&mut self) -> &mut BitSet<FluentId> {
        &mut self.negative
    }

    /// Adds a positive fluent requirement (`id` must be `1` in a state).
    #[inline]
    pub fn set_positive(&mut self, id: FluentId) -> Result<(), ProblemError> {
        self.positive.set(id)?;
        Ok(())
    }

    /// Adds a negative fluent requirement (`id` must be `0` in a state).
    #[inline]
    pub fn set_negative(&mut self, id: FluentId) -> Result<(), ProblemError> {
        self.negative.set(id)?;
        Ok(())
    }

    /// Returns `true` if no positive or negative fluent constraints are set.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.positive.is_empty() && self.negative.is_empty()
    }

    /// Returns `true` if the same fluent is required both positive and negative.
    pub fn is_contradictory(&self) -> Result<bool, ProblemError> {
        Ok(self.positive.intersects(&self.negative)?)
    }

    /// Checks whether `state` satisfies this condition in a single word-level pass.
    #[inline]
    pub fn is_satisfied(&self, state: &BitSet<FluentId>) -> Result<bool, ProblemError> {
        let len = state.len();
        if self.positive.len() != len {
            return Err(ProblemError::condition_length_mismatch(
                len,
                self.positive.len(),
            ));
        }
        if self.negative.len() != len {
            return Err(ProblemError::condition_length_mismatch(
                len,
                self.negative.len(),
            ));
        }

        let pos_words = self.positive.words();
        let neg_words = self.negative.words();
        let state_words = state.words();
        let n_words = state_words.len();

        for i in 0..n_words {
            let p = pos_words[i];
            let n = neg_words[i];
            let s = state_words[i];
            if ((p & !s) | (n & s)) != 0 {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Conjoins `other` into `self` (`self = self ∧ other`).
    pub fn conjoin(&mut self, other: &Self) -> Result<(), ProblemError> {
        self.positive_mut().or(other.positive())?;
        self.negative_mut().or(other.negative())?;
        Ok(())
    }
}

impl TryFrom<(BitSet<FluentId>, BitSet<FluentId>)> for Condition {
    type Error = ProblemError;

    /// Creates a condition from existing `positive` and `negative` bitsets
    /// after verifying they have the same bit length.
    fn try_from(
        (positive, negative): (BitSet<FluentId>, BitSet<FluentId>),
    ) -> Result<Self, Self::Error> {
        if positive.len() != negative.len() {
            return Err(ProblemError::condition_length_mismatch(
                positive.len(),
                negative.len(),
            ));
        }

        Ok(Self { positive, negative })
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Condition(pos: [")?;
        for (idx, id) in self.positive.iter().ones().enumerate() {
            if idx > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{id}")?;
        }
        write!(f, "], neg: [")?;
        for (idx, id) in self.negative.iter().ones().enumerate() {
            if idx > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{id}")?;
        }
        write!(f, "])")
    }
}
