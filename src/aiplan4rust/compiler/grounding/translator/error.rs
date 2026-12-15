use crate::aiplan4rust::compiler::grounding::problem::ProblemError;
use crate::aiplan4rust::error::Traceable;
use crate::aiplan4rust::support::lang::{ActionDefId, AtomSkeletonId, FluentId, VariableId};
use thiserror::Error;

/// Errors related to translating reachable tuples into grounded problem entities.
#[derive(Debug, Error)]
pub enum TranslatorError {
    /// Propagates an error from constructing or mutating problem entities.
    ///
    /// ### Parameters
    /// * `0`: The underlying [`ProblemError`].
    #[error(transparent)]
    Problem(#[from] ProblemError),

    /// The provided [`AtomSkeletonId`] is out of bounds for the skeleton-to-predicate lookup table.
    ///
    /// ### Parameters
    /// * `0`: The [`AtomSkeletonId`] that was requested.
    /// * `1`: The length of the lookup table.
    #[error("Atom skeleton ID {0:?} is out of bounds (max: {1})")]
    SkeletonIdOutOfBounds(AtomSkeletonId, usize),

    /// No rule was found for the given [`ActionDefId`].
    ///
    /// ### Parameters
    /// * `0`: The missing [`ActionDefId`].
    #[error("Action rule not found for action definition {0:?}")]
    ActionRuleNotFound(ActionDefId),

    /// An unbound variable remained where a grounded fluent was expected.
    ///
    /// ### Parameters
    /// * `0`: The unbound [`VariableId`].
    #[error("Unbound variable {0:?} in expected grounded fluent")]
    UnboundVariable(VariableId),

    /// A duplicate grounded fluent tuple was encountered during lookup insertion.
    ///
    /// ### Parameters
    /// * `0`: The existing [`FluentId`] already registered for the tuple.
    /// * `1`: The duplicate [`FluentId`] encountered later.
    #[error("Duplicate fluent: existing {0:?} collided with {1:?}")]
    DuplicateFluent(FluentId, FluentId),
}

impl TranslatorError {
    /// Creates a traced error for an out-of-bounds [`AtomSkeletonId`].
    ///
    /// * `skeleton_id`: The requested skeleton identifier.
    /// * `max`: The total number of entries in the lookup table.
    pub fn skeleton_id_out_of_bounds(skeleton_id: AtomSkeletonId, max: usize) -> Self {
        Self::SkeletonIdOutOfBounds(skeleton_id, max).trace()
    }

    /// Creates a traced error when no rule matches `action_def_id`.
    ///
    /// * `action_def_id`: The missing action definition identifier.
    pub fn action_rule_not_found(action_def_id: ActionDefId) -> Self {
        Self::ActionRuleNotFound(action_def_id).trace()
    }

    /// Creates a traced error for an unbound variable where a grounded fluent was expected.
    ///
    /// * `variable_id`: The unbound variable identifier.
    pub fn unbound_fluent_variable(variable_id: VariableId) -> Self {
        Self::UnboundVariable(variable_id).trace()
    }

    /// Creates a traced error for a duplicate grounded fluent.
    ///
    /// * `existing_id`: The [`FluentId`] already present in the lookup table.
    /// * `duplicate_id`: The conflicting [`FluentId`] encountered during insertion.
    pub fn duplicate_fluent(existing_id: FluentId, duplicate_id: FluentId) -> Self {
        Self::DuplicateFluent(existing_id, duplicate_id).trace()
    }
}

impl Traceable for TranslatorError {}
