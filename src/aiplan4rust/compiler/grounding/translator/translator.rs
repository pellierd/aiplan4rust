use crate::aiplan4rust::compiler::grounding::binding::Bindings;
use crate::aiplan4rust::compiler::grounding::problem::{Action, Condition, Effect, Fluent};
use crate::aiplan4rust::compiler::grounding::translator::error::TranslatorError;
use crate::aiplan4rust::compiler::grounding::translator::TupleRef;
use crate::aiplan4rust::compiler::lir::problem::skeleton::AtomicFormulaSkeleton;
use crate::aiplan4rust::support::lang::{
    ActionDefId, ActionSymbolId, AtomSkeletonId, FluentId, ObjectId,
};
use crate::analysis::reachability::datalog::core::{Atom, Rule, Term, Tuple};
use crate::DatalogEngine;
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
    engine: &DatalogEngine<'_>,
    fluent_lookup: &mut FxHashMap<TupleRef<'a, AtomSkeletonId>, FluentId>,
) -> Result<Vec<Fluent>, TranslatorError> {
    let predicate_defs = engine.problem().predicate_defs();
    let mut fluents: Vec<Fluent> = Vec::with_capacity(tuples.len());

    for (idx, tuple) in tuples.iter().enumerate() {
        let skeleton_id = tuple.symbol();
        let clean_skeleton = skeleton_id.strip_negation();

        if skeleton_id.is_negated() {
            log::debug!(
                "Fluent tuple #{idx} is negative (skeleton={skeleton_id:?}, raw={}, clean={}, args={:?})",
                skeleton_id.as_raw_usize(),
                clean_skeleton.as_usize(),
                tuple.arguments(),
            );
        }

        // À adapter au constructeur réel de TupleRef si TupleRef ne prend pas (AtomSkeletonId, &[ObjectId])
        let clean_key = TupleRef::new(clean_skeleton, tuple.arguments());

        if !fluent_lookup.contains_key(&clean_key) {
            let fluent = translate_fluent(tuple, predicate_defs)?;
            let fluent_id = FluentId::from(fluents.len());
            fluent_lookup.insert(clean_key, fluent_id);
            fluents.push(fluent);
        }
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
fn collect_atoms_into_condition(
    atoms: &[Atom],
    bindings: &Bindings,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
    engine: &DatalogEngine<'_>,
    condition: &mut Condition,
    visited_aux: &mut Vec<AtomSkeletonId>,
) -> Result<(), TranslatorError> {
    let mut grounded_args: SmallVec<[ObjectId; 8]> = SmallVec::new();

    for atom in atoms {
        if atom.is_equality() {
            continue;
        }

        grounded_args.clear();
        grounded_args.reserve(atom.arity());

        for term in atom.arguments() {
            let obj_id = match *term {
                Term::Constant(obj_id) => obj_id,
                Term::Variable(var_id) => bindings
                    .get(var_id)
                    .ok_or_else(|| TranslatorError::unbound_fluent_variable(var_id))?,
            };
            grounded_args.push(obj_id);
        }

        let skeleton_id = atom.symbol();
        let clean_skeleton = skeleton_id.strip_negation();

        if engine.is_fluent(clean_skeleton) {
            let key = TupleRef::new(clean_skeleton, &grounded_args);
            let &fluent_id = fluent_lookup
                .get(&key)
                .ok_or_else(|| TranslatorError::fluent_not_found(skeleton_id, &grounded_args))?;

            if atom.is_negated() {
                condition.set_negative(fluent_id)?;
            } else {
                condition.set_positive(fluent_id)?;
            }
        } else if engine.is_auxiliary(clean_skeleton) {
            if visited_aux.contains(&clean_skeleton) {
                continue;
            }
            visited_aux.push(clean_skeleton);

            if let Ok(aux_rule) = engine.get_rule_for_auxiliary(clean_skeleton) {
                let mut aux_bindings = Bindings::new();
                for (head_term, &arg_obj) in
                    aux_rule.head().arguments().iter().zip(grounded_args.iter())
                {
                    if let Term::Variable(var_id) = *head_term {
                        aux_bindings.insert(var_id, arg_obj);
                    }
                }

                collect_atoms_into_condition(
                    aux_rule.body(),
                    &aux_bindings,
                    fluent_lookup,
                    engine,
                    condition,
                    visited_aux,
                )?;
            }

            visited_aux.pop();
        }
        // Les prédicats de type / action / built-in sont ignorés pour la Condition PDDL
    }

    Ok(())
}

pub fn translate_condition(
    rule: &Rule,
    bindings: &Bindings,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
    engine: &DatalogEngine<'_>,
) -> Result<Condition, TranslatorError> {
    let mut condition = Condition::with_capacity(fluent_lookup.len());
    let mut visited_aux = Vec::new();

    collect_atoms_into_condition(
        rule.body(),
        bindings,
        fluent_lookup,
        engine,
        &mut condition,
        &mut visited_aux,
    )?;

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
    bindings: &Bindings,
    action_id: ActionSymbolId,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
    engine: &DatalogEngine<'_>,
) -> Result<Action, TranslatorError> {
    let params: SmallVec<[ObjectId; 8]> = rule
        .head()
        .arguments()
        .iter()
        .map(|term| match *term {
            Term::Constant(obj_id) => Ok(obj_id),
            Term::Variable(var_id) => bindings
                .get(var_id)
                .ok_or_else(|| TranslatorError::unbound_fluent_variable(var_id)),
        })
        .collect::<Result<_, _>>()?;

    let precondition = translate_condition(rule, bindings, fluent_lookup, engine)?;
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
    engine: &DatalogEngine<'_>,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
) -> Result<Vec<Action>, TranslatorError> {
    let mut actions = Vec::with_capacity(tuples.len());
    let mut bindings = Bindings::new();

    for tuple in tuples {
        let def_id = tuple.symbol();
        let rule = engine
            .get_rule_for_action(def_id)
            .map_err(|_| TranslatorError::action_rule_not_found(def_id))?;

        bindings.clear();
        bind_head_variables(rule, tuple, &mut bindings);

        let action_symbol_id = ActionSymbolId::from(def_id.as_usize());
        let action = translate_action(rule, &bindings, action_symbol_id, fluent_lookup, engine)?;

        actions.push(action);
    }

    Ok(actions)
}

fn bind_head_variables(rule: &Rule, tuple: &Tuple<ActionDefId>, bindings: &mut Bindings) {
    for (term, &obj_id) in rule.head().arguments().iter().zip(tuple.arguments().iter()) {
        if let Term::Variable(var_id) = *term {
            bindings.insert(var_id, obj_id);
        }
    }
}

/*pub fn translate_actions(
    tuples: &[Tuple<ActionDefId>],
    engine: &DatalogEngine<'_>,
    fluent_lookup: &FxHashMap<TupleRef<'_, AtomSkeletonId>, FluentId>,
) -> Result<Vec<Action>, TranslatorError> {
    let mut actions = Vec::with_capacity(tuples.len());

    #[cfg(debug_assertions)]
    let mut seen: FxHashMap<TupleRef<'_, ActionSymbolId>, usize> = FxHashMap::default();

    for tuple in tuples {
        let def_id = tuple.symbol();
        let rule = engine
            .rules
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
}*/
