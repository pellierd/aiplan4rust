use crate::aiplan4rust::compiler::grounding::problem::{ConditionalEffect, ProblemError};
use smallvec::SmallVec;
use std::fmt;

/// Default inline capacity for conditional effects before spilling to the heap.
pub const DEFAULT_EFFECT_INLINE_LEN: usize = 1;

/// Represents the effects of a grounded action as a collection of [`ConditionalEffect`]s.
#[derive(Debug, Clone, PartialEq, Hash, Eq, Default)]
pub struct Effect {
    conditionals: SmallVec<[ConditionalEffect; DEFAULT_EFFECT_INLINE_LEN]>,
}

impl Effect {
    /// Creates an empty effect collection without heap allocation.
    #[inline]
    pub fn new() -> Self {
        Self {
            conditionals: SmallVec::new(),
        }
    }

    /// Creates an effect collection with preallocated inline or heap capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            conditionals: SmallVec::with_capacity(capacity),
        }
    }

    /// Appends a conditional effect, merging into an existing entry
    /// with the same trigger condition.
    ///
    /// Returns `Ok(true)` if the collection changed, `Ok(false)` if unchanged,
    /// or `Err` if a condition or effect is contradictory.
    pub fn add(&mut self, effect: ConditionalEffect) -> Result<bool, ProblemError> {
        if effect.condition().is_contradictory()? {
            return Err(ProblemError::condition_contradiction());
        }

        if effect.is_contradictory()? {
            return Err(ProblemError::effect_contradiction());
        }

        if let Some(target) = self
            .conditionals
            .iter_mut()
            .find(|existing| existing.condition() == effect.condition())
        {
            let pos_changed = target.positive_mut().or(effect.positive())?;
            let neg_changed = target.negative_mut().or(effect.negative())?;

            if target.is_contradictory()? {
                return Err(ProblemError::effect_contradiction());
            }

            return Ok(pos_changed || neg_changed);
        }

        self.conditionals.push(effect);
        Ok(true)
    }

    /// Returns a reference to the conditional effect at `index`, if within bounds.
    #[inline]
    pub fn get_conditional_effect(&self, index: usize) -> Option<&ConditionalEffect> {
        self.conditionals.get(index)
    }

    /// Returns a mutable reference to the conditional effect at `index`, if within bounds.
    #[inline]
    pub fn get_conditional_effect_mut(&mut self, index: usize) -> Option<&mut ConditionalEffect> {
        self.conditionals.get_mut(index)
    }

    /// Returns a reference to the unconditional effect, if present.
    #[inline]
    pub fn unconditional(&self) -> Option<&ConditionalEffect> {
        self.conditionals
            .iter()
            .find(|effect| effect.condition().is_empty())
    }

    /// Returns a mutable reference to the unconditional effect, if present.
    #[inline]
    pub fn unconditional_mut(&mut self) -> Option<&mut ConditionalEffect> {
        self.conditionals
            .iter_mut()
            .find(|effect| effect.condition().is_empty())
    }

    /// Returns the number of distinct effect entries.
    #[inline]
    pub fn len(&self) -> usize {
        self.conditionals.len()
    }

    /// Returns `true` if there are no effects.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.conditionals.is_empty()
    }

    /// Returns `true` if at least one effect has a non-empty trigger condition.
    #[inline]
    pub fn is_conditional(&self) -> bool {
        self.conditionals
            .iter()
            .any(|effect| !effect.condition().is_empty())
    }

    /// Returns `true` if any conditional effect has overlapping positive and negative effects.
    pub fn has_contradictory(&self) -> Result<bool, ProblemError> {
        for effect in &self.conditionals {
            if effect.is_contradictory()? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Returns a slice over the conditional effects.
    #[inline]
    pub fn as_slice(&self) -> &[ConditionalEffect] {
        self.conditionals.as_slice()
    }

    /// Returns a mutable slice over the conditional effects.
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [ConditionalEffect] {
        self.conditionals.as_mut_slice()
    }

    /// Returns an iterator over the conditional effects.
    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, ConditionalEffect> {
        self.conditionals.as_slice().iter()
    }

    /// Returns a mutable iterator over the conditional effects.
    #[inline]
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, ConditionalEffect> {
        self.conditionals.as_mut_slice().iter_mut()
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Effect([")?;
        for (idx, effect) in self.conditionals.iter().enumerate() {
            if idx > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{effect}")?;
        }
        write!(f, "])")
    }
}
