//! Grounded counterpart to `NamedTypedList`, pairing a symbol identifier
//! with concrete bound object arguments.

use crate::aiplan4rust::support::lang::ObjectId;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use std::fmt;

/// Default inline argument capacity before spilling onto the heap.
pub const DEFAULT_ARGUMENTS_INLINE_LEN: usize = 4;

/// Represents a named symbol paired with grounded object arguments.
///
/// Used as the ground-level counterpart to `NamedTypedList<ID>`, for example
/// for grounded actions (`ActionSymbolId`), fluents (`PredicateSymbolId`),
/// or tasks (`TaskSymbolId`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct NamedArgumentList<ID> {
    symbol: ID,
    arguments: SmallVec<[ObjectId; DEFAULT_ARGUMENTS_INLINE_LEN]>,
}

impl<ID: Copy> NamedArgumentList<ID> {
    /// Creates a new `NamedArgumentList` from a symbol identifier and arguments.
    pub fn new(symbol: ID, arguments: impl IntoIterator<Item = ObjectId>) -> Self {
        Self {
            symbol,
            arguments: arguments.into_iter().collect(),
        }
    }

    /// Creates a new `NamedArgumentList` with preallocated inline or heap argument capacity.
    pub fn with_capacity(symbol: ID, capacity: usize) -> Self {
        Self {
            symbol,
            arguments: SmallVec::with_capacity(capacity),
        }
    }

    /// Returns the symbol identifier.
    #[inline]
    pub fn symbol(&self) -> ID {
        self.symbol
    }

    /// Sets the symbol identifier.
    #[inline]
    pub fn set_symbol(&mut self, symbol: ID) {
        self.symbol = symbol;
    }

    /// Returns a slice over the bound object arguments.
    #[inline]
    pub fn arguments(&self) -> &[ObjectId] {
        self.arguments.as_slice()
    }

    /// Returns a mutable slice over the bound object arguments.
    #[inline]
    pub fn arguments_mut(&mut self) -> &mut [ObjectId] {
        self.arguments.as_mut_slice()
    }

    /// Replaces the bound object arguments.
    pub fn set_arguments(&mut self, arguments: impl IntoIterator<Item = ObjectId>) {
        self.arguments = arguments.into_iter().collect();
    }

    /// Returns the number of arguments.
    #[inline]
    pub fn arity(&self) -> usize {
        self.arguments.len()
    }

    /// Returns `true` if the list has no arguments.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.arguments.is_empty()
    }
}

impl<ID: fmt::Display> fmt::Display for NamedArgumentList<ID> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}", self.symbol)?;
        for arg in &self.arguments {
            write!(f, " {arg}")?;
        }
        write!(f, ")")
    }
}
