use crate::aiplan4rust::compiler::grounding::problem::named_argument_list::NamedArgumentList;
use crate::aiplan4rust::compiler::grounding::problem::{Condition, Effect};
use crate::aiplan4rust::support::lang::{ActionSymbolId, ObjectId};
use std::fmt;

/// Grounded body distinguishing instantaneous (`Snap`) and durative (`Durative`) actions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ActionBody {
    /// Instantaneous grounded action.
    Snap {
        precondition: Condition,
        effect: Effect,
    },
    /// Durative grounded action.
    Durative {
        duration: Condition,
        condition: Condition,
        effect: Effect,
    },
}

/// Represents a grounded PDDL action (snap or durative) with a signature and body.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Action {
    signature: NamedArgumentList<ActionSymbolId>,
    body: ActionBody,
}

impl Action {
    /// Creates a new instantaneous grounded action.
    pub fn new_snap(
        name: ActionSymbolId,
        parameters: impl IntoIterator<Item = ObjectId>,
        len: usize,
    ) -> Self {
        Self {
            signature: NamedArgumentList::new(name, parameters),
            body: ActionBody::Snap {
                precondition: Condition::new(len),
                effect: Effect::new(),
            },
        }
    }

    /// Creates a new durative grounded action.
    pub fn new_durative(
        name: ActionSymbolId,
        parameters: impl IntoIterator<Item = ObjectId>,
        len: usize,
    ) -> Self {
        Self {
            signature: NamedArgumentList::new(name, parameters),
            body: ActionBody::Durative {
                duration: Condition::new(len),
                condition: Condition::new(len),
                effect: Effect::new(),
            },
        }
    }

    /// Returns a reference to the action's signature.
    #[inline]
    pub fn signature(&self) -> &NamedArgumentList<ActionSymbolId> {
        &self.signature
    }

    /// Returns a mutable reference to the action's signature.
    #[inline]
    pub fn signature_mut(&mut self) -> &mut NamedArgumentList<ActionSymbolId> {
        &mut self.signature
    }

    /// Returns the action name identifier.
    #[inline]
    pub fn name(&self) -> ActionSymbolId {
        self.signature.symbol()
    }

    /// Sets the action name identifier.
    #[inline]
    pub fn set_name(&mut self, name: ActionSymbolId) {
        self.signature.set_symbol(name);
    }

    /// Returns the slice of bound parameter objects.
    #[inline]
    pub fn parameters(&self) -> &[ObjectId] {
        self.signature.arguments()
    }

    /// Returns a mutable slice of bound parameter objects.
    #[inline]
    pub fn parameters_mut(&mut self) -> &mut [ObjectId] {
        self.signature.arguments_mut()
    }

    /// Returns the number of bound parameters.
    #[inline]
    pub fn arity(&self) -> usize {
        self.signature.arity()
    }

    /// Returns `true` if this action is durative.
    #[inline]
    pub fn is_durative(&self) -> bool {
        matches!(self.body, ActionBody::Durative { .. })
    }

    /// Returns the precondition (for `Snap`) or condition (for `Durative`).
    #[inline]
    pub fn precondition(&self) -> &Condition {
        match &self.body {
            ActionBody::Snap { precondition, .. } => precondition,
            ActionBody::Durative { condition, .. } => condition,
        }
    }

    /// Returns a mutable reference to the precondition or condition.
    #[inline]
    pub fn precondition_mut(&mut self) -> &mut Condition {
        match &mut self.body {
            ActionBody::Snap { precondition, .. } => precondition,
            ActionBody::Durative { condition, .. } => condition,
        }
    }

    /// Replaces the precondition or condition.
    #[inline]
    pub fn set_precondition(&mut self, condition: Condition) {
        match &mut self.body {
            ActionBody::Snap { precondition, .. } => *precondition = condition,
            ActionBody::Durative { condition: c, .. } => *c = condition,
        }
    }

    /// Returns the action's effects.
    #[inline]
    pub fn effect(&self) -> &Effect {
        match &self.body {
            ActionBody::Snap { effect, .. } | ActionBody::Durative { effect, .. } => effect,
        }
    }

    /// Returns a mutable reference to the action's effects.
    #[inline]
    pub fn effect_mut(&mut self) -> &mut Effect {
        match &mut self.body {
            ActionBody::Snap { effect, .. } | ActionBody::Durative { effect, .. } => effect,
        }
    }

    /// Replaces the action's effects.
    #[inline]
    pub fn set_effect(&mut self, effect: Effect) {
        match &mut self.body {
            ActionBody::Snap { effect: e, .. } | ActionBody::Durative { effect: e, .. } => {
                *e = effect
            }
        }
    }

    /// Returns the duration constraint if durative, or `None` if instantaneous.
    #[inline]
    pub fn duration(&self) -> Option<&Condition> {
        match &self.body {
            ActionBody::Durative { duration, .. } => Some(duration),
            ActionBody::Snap { .. } => None,
        }
    }

    /// Returns a mutable reference to the duration constraint if durative.
    #[inline]
    pub fn duration_mut(&mut self) -> Option<&mut Condition> {
        match &mut self.body {
            ActionBody::Durative { duration, .. } => Some(duration),
            ActionBody::Snap { .. } => None,
        }
    }

    /// Returns a reference to the action body.
    #[inline]
    pub fn body(&self) -> &ActionBody {
        &self.body
    }

    /// Returns a mutable reference to the action body.
    #[inline]
    pub fn body_mut(&mut self) -> &mut ActionBody {
        &mut self.body
    }
}

impl From<(NamedArgumentList<ActionSymbolId>, ActionBody)> for Action {
    #[inline]
    fn from((signature, body): (NamedArgumentList<ActionSymbolId>, ActionBody)) -> Self {
        Self { signature, body }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GroundedAction({}, {:?})", self.signature, self.body)
    }
}
