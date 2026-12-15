use crate::aiplan4rust::compiler::grounding::problem::{Condition, ProblemError};
use crate::aiplan4rust::support::bitset::BitSet;
use crate::aiplan4rust::support::lang::FluentId;
use std::fmt;

/// Represents a conditional effect over grounded [`FluentId`]s:
/// when `condition` holds in a state, `positive` fluents become `1` and `negative` fluents become `0`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct ConditionalEffect {
    condition: Condition,
    positive: BitSet<FluentId>,
    negative: BitSet<FluentId>,
}

impl ConditionalEffect {
    /// Creates an empty conditional effect with zero capacity for its
    /// [`Condition`] and [`BitSet`] fields and no heap allocation.
    #[inline]
    pub fn new() -> Self {
        Self {
            condition: Condition::new(),
            positive: BitSet::new(),
            negative: BitSet::new(),
        }
    }

    /// Creates an empty conditional effect with a fixed capacity of `len` bits
    /// for its [`Condition`] and [`BitSet`] fields.
    pub fn with_capacity(len: usize) -> Self {
        Self {
            condition: Condition::with_capacity(len),
            positive: BitSet::with_capacity(len),
            negative: BitSet::with_capacity(len),
        }
    }

    /// Returns a reference to the trigger condition.
    #[inline]
    pub fn condition(&self) -> &Condition {
        &self.condition
    }

    /// Returns a mutable reference to the trigger condition.
    #[inline]
    pub fn condition_mut(&mut self) -> &mut Condition {
        &mut self.condition
    }

    /// Returns a reference to the bitset of fluents set to `1` when triggered.
    #[inline]
    pub fn positive(&self) -> &BitSet<FluentId> {
        &self.positive
    }

    /// Returns a mutable reference to the bitset of fluents set to `1` when triggered.
    #[inline]
    pub fn positive_mut(&mut self) -> &mut BitSet<FluentId> {
        &mut self.positive
    }

    /// Returns a reference to the bitset of fluents cleared to `0` when triggered.
    #[inline]
    pub fn negative(&self) -> &BitSet<FluentId> {
        &self.negative
    }

    /// Returns a mutable reference to the bitset of fluents cleared to `0` when triggered.
    #[inline]
    pub fn negative_mut(&mut self) -> &mut BitSet<FluentId> {
        &mut self.negative
    }

    /// Adds a fluent to the positive effect set (`1` when triggered).
    #[inline]
    pub fn set_positive(&mut self, id: FluentId) -> Result<(), ProblemError> {
        self.positive.set(id)?;
        Ok(())
    }

    /// Adds a fluent to the negative effect set (`0` when triggered).
    #[inline]
    pub fn set_negative(&mut self, id: FluentId) -> Result<(), ProblemError> {
        self.negative.set(id)?;
        Ok(())
    }

    /// Returns `true` if the condition and both effect bitsets are empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.condition.is_empty() && self.positive.is_empty() && self.negative.is_empty()
    }

    /// Returns `true` if the same fluent appears in both `positive` and `negative` effects.
    pub fn is_contradictory(&self) -> Result<bool, ProblemError> {
        Ok(self.positive.intersects(&self.negative)?)
    }
}

impl TryFrom<(Condition, BitSet<FluentId>, BitSet<FluentId>)> for ConditionalEffect {
    type Error = ProblemError;

    /// Creates a conditional effect from an existing `condition`, `positive` bitset,
    /// and `negative` bitset after verifying their bit lengths match.
    fn try_from(
        (condition, positive, negative): (Condition, BitSet<FluentId>, BitSet<FluentId>),
    ) -> Result<Self, Self::Error> {
        let expected = condition.positive().len();
        if positive.len() != expected {
            return Err(ProblemError::effect_length_mismatch(
                expected,
                positive.len(),
            ));
        }
        if negative.len() != expected {
            return Err(ProblemError::effect_length_mismatch(
                expected,
                negative.len(),
            ));
        }

        Ok(Self {
            condition,
            positive,
            negative,
        })
    }
}

impl fmt::Display for ConditionalEffect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ConditionalEffect(when: {}, pos: [", self.condition)?;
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
