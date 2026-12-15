use crate::aiplan4rust::compiler::grounding::problem::{Action, Condition, Effect, Fluent};
use crate::aiplan4rust::compiler::grounding::translator::error::TranslatorError;
use crate::aiplan4rust::compiler::grounding::translator::TupleRef;
use crate::aiplan4rust::compiler::lir::problem::skeleton::AtomicFormulaSkeleton;
use crate::aiplan4rust::support::lang::{
    ActionDefId, ActionSymbolId, AtomSkeletonId, FluentId, ObjectId,
};
use crate::analysis::reachability::datalog::core::{Rule, Term, Tuple};
use rustc_hash::FxHashMap;
use smallvec::SmallVec;

/// Converts a single reachable fluent tuple into a grounded `Fluent`
/// using an explicit concrete lookup table (`AtomSkeletonId` -> `PredicateSymbolId`).
///
/// # Errors
///
/// Returns [`TranslatorError::SkeletonIdOutOfBounds`] if `tuple.symbol()` is
/// out of bounds for `skeleton_to_predicate`.
pub fn translate_fluent(
    tuple: &Tuple<AtomSkeletonId>,
    predicate_defs: &[AtomicFormulaSkeleton],
) -> Result<Fluent, TranslatorError> {
    let skeleton_id = tuple.symbol();
    let predicate_id = predicate_defs
        .get(skeleton_id.as_usize())
        .ok_or_else(|| {
            TranslatorError::skeleton_id_out_of_bounds(skeleton_id, predicate_defs.len())
        })?
        .symbol();

    Ok(Fluent::new(predicate_id, tuple.arguments().iter().copied()))
}

/// Converts a slice of reachable fluent tuples into grounded `Fluent`s
/// and populates `fluent_lookup` in a single pass without cloning keys.
///
/// # Errors
///
/// Propagates [`TranslatorError::SkeletonIdOutOfBounds`] if any tuple references
/// an out-of-bounds [`AtomSkeletonId`].
/// Converts a slice of reachable fluent tuples into grounded `Fluent`s
/// and populates `fluent_lookup` in a single pass without cloning keys.
///
/// # Errors
///
/// Propagates [`TranslatorError::SkeletonIdOutOfBounds`] if any tuple references
/// an out-of-bounds [`AtomSkeletonId`], or [`TranslatorError::DuplicateFluent`]
/// if a duplicate fluent tuple is encountered.
pub fn translate_fluents<'a>(
    tuples: &'a [Tuple<AtomSkeletonId>],
    predicate_defs: &[AtomicFormulaSkeleton],
    fluent_lookup: &mut FxHashMap<TupleRef<'a, AtomSkeletonId>, FluentId>,
) -> Result<Vec<Fluent>, TranslatorError> {
    let mut fluents = Vec::with_capacity(tuples.len());
    fluent_lookup.reserve(tuples.len());

    for (idx, tuple) in tuples.iter().enumerate() {
        let fluent = translate_fluent(tuple, predicate_defs)?;
        let fluent_id = FluentId::from(idx);
        let key = TupleRef::from(tuple);

        if let Some(existing_id) = fluent_lookup.insert(key, fluent_id) {
            return Err(TranslatorError::duplicate_fluent(existing_id, fluent_id));
        }

        fluents.push(fluent);
    }

    Ok(fluents)
}

/// Builds a grounded `Condition` from a grounded Datalog rule body.
///
/// # Errors
///
/// Returns an error if the rule body still contains an ungrounded variable
/// or if setting a fluent on `Condition` fails.
/// Builds a grounded `Condition` from a grounded Datalog rule body.
///
/// # Errors
///
/// Returns an error if the rule body still contains an ungrounded variable
/// or if setting a fluent on `Condition` fails.
pub fn translate_condition(
    rule: &Rule,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
) -> Result<Condition, TranslatorError> {
    let mut condition = Condition::with_capacity(fluent_lookup.len());
    let mut grounded_args: SmallVec<[ObjectId; 8]> = SmallVec::new();

    for atom in rule.body() {
        if atom.is_equality() {
            continue;
        }

        grounded_args.clear();
        grounded_args.reserve(atom.arity());

        for term in atom.arguments() {
            let obj_id = match *term {
                Term::Constant(obj_id) => obj_id,
                Term::Variable(var_id) => {
                    return Err(TranslatorError::unbound_fluent_variable(var_id));
                }
            };
            grounded_args.push(obj_id);
        }

        let key = TupleRef::new(atom.symbol(), &grounded_args);
        if let Some(&fluent_id) = fluent_lookup.get(&key) {
            if atom.is_negated() {
                condition.set_negative(fluent_id)?;
            } else {
                condition.set_positive(fluent_id)?;
            }
        }
    }

    Ok(condition)
}

/// Builds a grounded instantaneous `Action` (name, parameters, and preconditions)
/// from a grounded Datalog `Rule`.
///
/// # Errors
///
/// Returns [`TranslatorError::UnboundVariable`] if a parameter term or precondition
/// atom still contains a variable, or propagates errors from [`translate_condition`].
/// Builds a grounded instantaneous `Action` (name, parameters, and preconditions)
/// from a grounded Datalog `Rule`.
///
/// # Errors
///
/// Returns [`TranslatorError::UnboundVariable`] if a parameter term or precondition
/// atom still contains a variable, or propagates errors from [`translate_condition`].
/// Builds a grounded instantaneous `Action` (name, parameters, and preconditions)
/// from a grounded Datalog `Rule`.
///
/// # Errors
///
/// Returns [`TranslatorError::UnboundVariable`] if a parameter term or precondition
/// atom still contains a variable, or propagates errors from [`translate_condition`].
pub fn translate_action(
    rule: &Rule,
    action_id: ActionSymbolId,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
) -> Result<Action, TranslatorError> {
    let params: SmallVec<[ObjectId; 8]> = rule
        .head()
        .arguments()
        .iter()
        .map(|term| match *term {
            Term::Constant(obj_id) => Ok(obj_id),
            Term::Variable(var_id) => Err(TranslatorError::unbound_fluent_variable(var_id)),
        })
        .collect::<Result<_, _>>()?;

    let precondition = translate_condition(rule, fluent_lookup)?;
    Ok(Action::new_snap(
        action_id,
        params,
        precondition,
        Effect::new(),
    ))
}

/// Translates a slice of reachable action tuples into grounded `Action`s
/// using an explicit rule lookup slice indexed by `ActionDefId`.
///
/// # Errors
///
/// Propagates out-of-bounds rule lookups or errors from [`translate_action`].
pub fn translate_actions(
    tuples: &[Tuple<ActionDefId>],
    rules_by_def: &[&Rule],
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
) -> Result<Vec<Action>, TranslatorError> {
    let mut actions = Vec::with_capacity(tuples.len());

    #[cfg(debug_assertions)]
    let mut seen: FxHashMap<TupleRef<'_, ActionSymbolId>, usize> = FxHashMap::default();

    for tuple in tuples {
        let def_id = tuple.symbol();
        let rule = rules_by_def
            .get(def_id.as_usize())
            .ok_or_else(|| TranslatorError::action_rule_not_found(def_id))?;

        let action_symbol_id = ActionSymbolId::from(def_id.as_usize());
        let action = translate_action(rule, action_symbol_id, fluent_lookup)?;

        #[cfg(debug_assertions)]
        {
            let idx = actions.len();
            let key = TupleRef::new(action_symbol_id, tuple.arguments());
            debug_assert!(
                seen.insert(key, idx).is_none(),
                "Duplicate grounded action at index {idx}"
            );
        }

        actions.push(action);
    }

    Ok(actions)
}
