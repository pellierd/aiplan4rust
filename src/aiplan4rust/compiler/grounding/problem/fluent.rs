use crate::aiplan4rust::compiler::grounding::problem::named_argument_list::NamedArgumentList;
use crate::aiplan4rust::support::lang::id::PredicateSymbolId;
use crate::aiplan4rust::support::lang::ObjectId;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Represents a fluent in a grounded PDDL problem.
///
/// A `Fluent` is a grounded predicate relation or property that can hold
/// in a given state, backed by a `NamedArgumentList<PredicateSymbolId>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fluent {
    skeleton: NamedArgumentList<PredicateSymbolId>,
}

impl Fluent {
    /// Creates a new `Fluent` with the specified `symbol` and `parameters`.
    pub fn new(symbol: PredicateSymbolId, parameters: impl IntoIterator<Item = ObjectId>) -> Self {
        Self {
            skeleton: NamedArgumentList::new(symbol, parameters),
        }
    }

    /// Returns the symbolic identifier of the fluent.
    #[inline]
    pub fn symbol(&self) -> PredicateSymbolId {
        self.skeleton.symbol()
    }

    /// Sets the symbolic identifier of the fluent.
    #[inline]
    pub fn set_symbol(&mut self, symbol: PredicateSymbolId) {
        self.skeleton.set_symbol(symbol);
    }

    /// Returns a slice over the parameters of the fluent.
    #[inline]
    pub fn parameters(&self) -> &[ObjectId] {
        self.skeleton.arguments()
    }

    /// Returns a mutable slice over the parameters of the fluent.
    #[inline]
    pub fn parameters_mut(&mut self) -> &mut [ObjectId] {
        self.skeleton.arguments_mut()
    }

    /// Sets the parameters of the fluent.
    #[inline]
    pub fn set_parameters(&mut self, parameters: impl IntoIterator<Item = ObjectId>) {
        self.skeleton.set_arguments(parameters);
    }
}

impl fmt::Display for Fluent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.skeleton)
    }
}
