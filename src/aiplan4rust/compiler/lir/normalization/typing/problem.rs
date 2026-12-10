//! # Problem-Wide Type Normalization
//!
//! This module orchestrates the complete normalization pass across a [`LiftedProblem`].
//!
//! ## Overview
//! The normalization process is divided into two main phases to ensure data integrity
//! and performance within the Lifted IR (LIR):
//!
//! 1. **Discovery & Propagation**: The entire problem structure is traversed to
//!    identify all unique type signatures. These signatures are unified into
//!    atomic "Pivot" IDs within the [`TypeRegistry`].
//! 2. **Materialization**: Any virtual Pivot ID created during the first phase
//!    is transformed into a formal **anonymous type** within the problem's
//!    official symbol tables.
//!
//! ## Anonymous Types (Pivots)
//! When a variable or parameter uses a composite type (e.g., `(either truck airplane)`),
//! this module generates a stable, deterministic anonymous type (e.g.,
//! `anonymous_either_airplane_truck`).
//!
//! This transformation is essential for the **Grounding engine**, as it replaces
//! complex runtime type-union checks with simple, direct atomic identifier comparisons.
//! By the end of this pass, the LIR is guaranteed to have a flat, non-hierarchical
//! type system where every symbol points to a single canonical [`TypeId`].

use crate::aiplan4rust::compiler::lir::expr::iter::Scratchpad;
use crate::aiplan4rust::compiler::lir::expr::ExprStore;
use crate::aiplan4rust::compiler::lir::normalization::typing::registry::TypeRegistry;
use crate::aiplan4rust::compiler::lir::normalization::typing::{
    action, derived_predicate, expr, method, skeleton, typed_list, typed_symbol,
};
use crate::aiplan4rust::compiler::lir::normalization::NormalizationError;
use crate::aiplan4rust::compiler::lir::problem::LiftedProblem;
use crate::aiplan4rust::compiler::lir::problem::{ROOT_TYPE_ID, ROOT_TYPE_NAME};
use crate::aiplan4rust::support::lang::{Type, TypeId, TypedSymbol};

/// Prefix used for the generation of unified anonymous type symbols.
const ANONYMOUS_PREFIX: &str = "anonymous_either";
/// Separator used between member names in anonymous type symbols.
const ANONYMOUS_SEP: &str = "_";

/// Normalizes the problem's type hierarchy by resolving composite `either` types
/// and root/untyped definitions into stable, unified atomic [`TypeId`]s.
///
/// This transformation is a prerequisite for the grounding phase. It eliminates
/// overlapping type definitions by ensuring that every variable, object, skeleton,
/// and expression in the problem refers to a single canonical atomic [`TypeId`].
///
/// # Arguments
/// * `problem` - A mutable reference to the [`LiftedProblem`] to be normalized.
/// * `store` - A mutable reference to the [`ExprStore`] containing expressions and typed lists.
/// * `pad` - A mutable reference to a reusable [`Scratchpad`] for expression traversal.
///
/// # Returns
/// * `Ok(())` if type normalization completed successfully.
/// * `Err(NormalizationError)` if type resolution or registration fails.
///
/// # Pipeline
/// 1. **Root Initialization**: Ensures a root type exists at [`ROOT_TYPE_ID`] when
///    no type definitions are present yet.
/// 2. **Discovery & Propagation**: Traverses problem components and resolves
///    composite type signatures into unified IDs via [`TypeRegistry`].
/// 3. **Materialization**: Materializes newly discovered union types into formal
///    anonymous type symbols and definitions within `problem`.
pub fn normalize(
    problem: &mut LiftedProblem,
    store: &mut ExprStore,
    pad: &mut Scratchpad,
) -> Result<(), NormalizationError> {
    // Ensure that even untyped problems have a formal 'object' root at ID 0.
    if problem.type_defs().is_empty() {
        create_root_type(problem)?;
    }

    // Initialize the registry with the current state of the problem's type definitions.
    // This registry acts as the source of truth for mapping unions to atomic IDs.
    let mut registry = TypeRegistry::new(problem.type_defs());

    // Pre-allocate buffers to optimize performance during the pass.
    let mut pivot_name_buffer = String::with_capacity(64);

    // --- PHASE 1: DISCOVERY & PROPAGATION ---
    // Traverse all problem components (actions, methods, predicates) and resolve
    // their types. This step populates the registry with any needed anonymous pivots.
    normalize_problem(problem, store, &mut registry, pad)?;

    // --- PHASE 2: MATERIALIZATION ---
    // Inject the new anonymous type definitions into the LiftedProblem.
    // We consume the registry's new type cache to finalize the transformation.
    // This ensures that new TypeIds are backed by real definitions in the LIR.
    for (id, members) in registry.into_new_types() {
        create_anonymous_either_type(problem, id, members, &mut pivot_name_buffer)?;
    }

    Ok(())
}

/// Materializes the root type at [`ROOT_TYPE_ID`] (`0`).
///
/// This is the first operation called at the beginning of the normalization pass.
/// It ensures that even in STRIPS-style or untyped domains (where no explicit
/// types are declared), there is a valid root type available for objects and
/// variables to reference.
///
/// # Mechanism
/// 1. **Interning**: Interns [`ROOT_TYPE_NAME`] to obtain a unique [`SymbolId`].
/// 2. **Registration**: Registers the symbol in the problem's type symbols.
/// 3. **Definition**: Registers a [`Type::root()`] definition associated with the
///    resulting [`TypeId`].
///
/// # Safety and Invariants
/// * **Order Dependence**: This function **must** be called before any other types
///   are registered so that the root type receives [`ROOT_TYPE_ID`] (`0`).
/// * **Synchronization**: Uses a `debug_assert_eq!` to catch any mismatch
///   between the registered identifier and [`ROOT_TYPE_ID`].
///
/// # Arguments
/// * `problem` - A mutable reference to the [`LiftedProblem`] being initialized.
///
/// # Returns
/// * `Ok(TypeId)` - The identifier of the root type (`ROOT_TYPE_ID`).
/// * `Err(NormalizationError)` - If the root type definition cannot be added.
fn create_root_type(problem: &mut LiftedProblem) -> Result<TypeId, NormalizationError> {
    // 1. Intern the root sentinel name to obtain a canonical SymbolId.
    let name_id = problem
        .interner_mut()
        .intern_symbol(ROOT_TYPE_NAME.to_string());

    // 2. Register the root type symbol; in a clean LIR state, it gets ID 0.
    let registered_id = problem.add_type_symbol(name_id);

    // Guard against registering other types before the root sentinel.
    debug_assert_eq!(
        registered_id, ROOT_TYPE_ID,
        "Root type desynchronized. Expected {:?}, got {:?}",
        ROOT_TYPE_ID, registered_id
    );

    // 3. Register Type::root() as the top-level sentinel definition.
    problem.add_type_defs(TypedSymbol::new(registered_id, Type::root()))?;

    Ok(registered_id)
}

/// Materializes a new anonymous union (`either`) type and registers it in the problem.
///
/// This function creates the symbol and type definition for a unified union type.
/// It builds a deterministic name from the sorted member names using
/// [`ANONYMOUS_PREFIX`] and [`ANONYMOUS_SEP`] (for example,
/// `anonymous_either_airplane_truck`) and updates the problem's type registries.
///
/// # Arguments
/// * `problem` - A mutable reference to the [`LiftedProblem`] being normalized.
/// * `id` - The expected [`TypeId`] assigned by the [`TypeRegistry`].
/// * `members` - The [`Type`] definition (member type IDs) to materialize.
/// * `name_buffer` - A reusable [`String`] buffer used to build the generated type
///   name without repeated allocations.
///
/// # Returns
/// * `Ok(TypeId)` - The identifier of the newly registered type.
/// * `Err(NormalizationError)` - If a member symbol/name cannot be resolved or
///   type registration fails.
///
/// # Determinism & Performance
/// Member names are sorted before formatting so equivalent unions always produce
/// the same symbol name, while `name_buffer` reuses capacity across calls.
fn create_anonymous_either_type(
    problem: &mut LiftedProblem,
    id: TypeId,
    members: Type<TypeId>,
    name_buffer: &mut String,
) -> Result<TypeId, NormalizationError> {
    // --- 1. Symbol Resolution ---
    // Resolve the string representation of each member to construct a composite name.
    let mut member_names: Vec<&str> = Vec::with_capacity(members.len());

    for member_id in members.iter() {
        let string_id = problem.type_symbols().try_get_ident(*member_id)?;
        let name = problem.interner().try_resolve_symbol(*string_id)?;
        member_names.push(name);
    }

    // Sort to ensure determinism (e.g., 'a_b' and 'b_a' always produce the same name).
    member_names.sort_unstable();

    // --- 2. Name Construction ---
    // Build the anonymous identifier in the reusable buffer.
    name_buffer.clear();
    name_buffer.push_str(ANONYMOUS_PREFIX);
    name_buffer.push_str(ANONYMOUS_SEP);

    for (i, name) in member_names.iter().enumerate() {
        if i > 0 {
            name_buffer.push_str(ANONYMOUS_SEP);
        }
        name_buffer.push_str(name);
    }

    // --- 3. Symbol Registration ---
    // Intern the constructed name and register it in the problem's type symbol table.
    let name_id = problem.interner_mut().intern_symbol(name_buffer.clone());

    // Register the symbol and retrieve the allocated TypeId.
    let registered_id = problem.add_type_symbol(name_id);

    // Safety Check: Ensure the registry counter remains synchronized with the problem's state.
    debug_assert_eq!(
        id, registered_id,
        "Desynchronization between TypeRegistry and Problem TypeTable"
    );

    // --- 4. Definition Registration ---
    // Inject the new TypedSymbol (the actual Type definition) into the problem's registry.
    problem.add_type_defs(TypedSymbol::new(registered_id, members))?;

    Ok(registered_id)
}

/// Traverses and updates all components of a [`LiftedProblem`] to use normalized atomic types.
///
/// Once composite union signatures have been mapped in [`TypeRegistry`], this function
/// rewrites type references across all relevant structures in `problem` in-place.
///
/// # Arguments
/// * `problem` - A mutable reference to the [`LiftedProblem`] being normalized.
/// * `store` - A mutable reference to the [`ExprStore`] holding expressions and typed lists.
/// * `registry` - A mutable reference to the [`TypeRegistry`] mapping type signatures to
///   atomic [`TypeId`]s.
/// * `pad` - A mutable reference to a reusable [`Scratchpad`] used during expression traversal.
///
/// # Returns
/// * `Ok(())` if all problem components were normalized successfully.
/// * `Err(NormalizationError)` if normalizing any component fails.
///
/// # Scope
/// Normalizes types across:
/// 1. **Objects & Constants**: Object and constant type annotations.
/// 2. **Skeletons**: Predicate and function signatures.
/// 3. **Constraints & Goal**: Domain constraints, problem constraints, and goal expressions.
/// 4. **HTN Tasks & Initial Network**: Abstract task parameters and initial task network parameters.
/// 5. **Axioms & Operators**: Derived predicates, primitive actions, and HTN methods.

pub fn normalize_problem(
    problem: &mut LiftedProblem,
    store: &mut ExprStore,
    registry: &mut TypeRegistry,
    pad: &mut Scratchpad,
) -> Result<(), NormalizationError> {
    // --- 1. Objects & Constants ---
    // Re-type all objects and constants to match the unified type space.
    // This is the foundation of the grounding domain.
    for object in problem.object_defs_mut() {
        typed_symbol::normalize_typed_object(object, registry)?;
    }

    // --- 2. Atomic Signatures (Skeletons) ---
    // Update the parameter signatures for all predicates and functions grouped under the skeleton module.
    // This ensures that any subsequent logic referencing these symbols is consistent.
    for atomic_formula in problem.predicate_defs_mut() {
        skeleton::formula::normalize(atomic_formula, store, registry)?;
    }

    for atomic_function in problem.function_defs_mut() {
        skeleton::function::normalize(atomic_function, store, registry)?;
    }

    // --- 3. Constraints & Global Logic ---
    // Perform deep, non-recursive traversals of global expression trees.
    // We copy the IDs to bypass aliasing restrictions and invoke the hash-consed normalizer.
    let current_domain_constraints = problem.domain_constraints();
    let normalized_domain_constraints =
        expr::normalize(current_domain_constraints, store, registry, pad)?;
    problem.set_domain_constraints(normalized_domain_constraints);

    let current_problem_constraints = problem.problem_constraints();
    let normalized_problem_constraints =
        expr::normalize(current_problem_constraints, store, registry, pad)?;
    problem.set_problem_constraints(normalized_problem_constraints);

    // --- 4. HTN Abstract Tasks ---
    // Normalize the parameter interfaces of all abstract tasks in-place.
    for task in problem.task_defs_mut() {
        let current_param_id = task.parameters();
        let normalized_param_id =
            typed_list::normalize_typed_variable_list(current_param_id, store, registry)?;
        task.set_parameters(normalized_param_id);
    }

    // --- 5. Derived Predicates (Axioms) ---
    // Resolve types in both the head (signature) and body (logic) of axioms.
    for derived_predicate in problem.derived_predicate_defs_mut() {
        derived_predicate::normalize(derived_predicate, store, registry, pad)?;
    }

    // --- 6. Primitive Actions ---
    // Resolve types in action parameters, preconditions, and effects.
    // This is often the most computationally intensive part of the normalization.
    for action in problem.action_defs_mut() {
        action::normalize(action, store, registry, pad)?;
    }

    // --- 7. HTN Methods ---
    // Resolve types in method parameters and applicability conditions.
    for method in problem.method_defs_mut() {
        method::normalize(method, store, registry, pad)?;
    }

    // --- 8. Goal State ---
    // Finalize the goal expression tree.
    let current_goal = problem.goal();
    let normalized_goal = expr::normalize(current_goal, store, registry, pad)?;
    problem.set_goal(normalized_goal);

    // --- 9. Initial Task Network ---
    // Ensure the HTN entry point is consistent with the unified type registry.
    let current_param_id = problem.initial_task_network().parameters();
    let normalized_param_id =
        typed_list::normalize_typed_variable_list(current_param_id, store, registry)?;
    problem
        .initial_task_network_mut()
        .set_parameters(normalized_param_id);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aiplan4rust::compiler::lir::expr::{ExprBuilder, ExprKind, ExprStore};
    use crate::aiplan4rust::support::interner::SymbolInterner;
    use crate::aiplan4rust::support::lang::{AtomSkeletonId, PredicateSymbolId, VariableId};
    use std::collections::HashSet;

    /// ### Objective
    /// Verify that the flattening process correctly identifies and transforms ad-hoc
    /// `Either` types located inside quantified expressions (Exists/Forall).
    #[test]
    fn test_flatten_quantified_expression_types() -> Result<(), Box<dyn std::error::Error>> {
        let interner = SymbolInterner::new();

        // 1. Initialize the problem (NewLiftedProblem) and its backing stores
        let mut problem = LiftedProblem::new(HashSet::new());
        problem.set_interner(interner);

        let mut store = ExprStore::new();
        let mut pad = Scratchpad::new();

        // 2. Define the base root types
        let sym_a = problem.interner_mut().intern_symbol("a");
        let sym_b = problem.interner_mut().intern_symbol("b");

        let id_a = problem.add_type_symbol(sym_a);
        let id_b = problem.add_type_symbol(sym_b);

        problem.add_type_defs(TypedSymbol::new(id_a, Type::new()))?;
        problem.add_type_defs(TypedSymbol::new(id_b, Type::new()))?;

        // 3. Build an expression featuring an ad-hoc "Either" union type
        let mut builder = ExprBuilder::new(&mut store);

        // Define the members [a, b] directly within the variable signature
        let adhoc_members = vec![id_a.as_usize(), id_b.as_usize()];

        // Create the variable ?X (ID 1) bound to this composite typing
        let var_x = builder.typed_variable(1, &adhoc_members);
        let list_x = builder.typed_variable_list(vec![var_x]);

        // To prevent the variable from being pruned, it must be referenced inside the body
        let arg_x = builder.variable(VariableId::from(1));

        // Mock identifiers for the predicate P(?X)
        let pred_sym = PredicateSymbolId::from(3);
        let skel_id = AtomSkeletonId::from(100);

        // Expression body: P(?X)
        let atomic_p = builder.atomic_formula(pred_sym, &[arg_x], skel_id);
        let exists_x = builder.exists(list_x, atomic_p)?;

        // Inject the finalized expression into the problem constraints
        problem.set_problem_constraints(exists_x);

        // --- 4. EXECUTE STEP-BY-STEP FLATTENING PASS ---
        normalize(&mut problem, &mut store, &mut pad)?;

        // --- 5. VERIFICATIONS ---
        let final_expr = problem.problem_constraints();

        // --- BORROW CHECKER DECONFLICTION ---
        // Extract the internal `TypedListId` into an isolated, copyable local variable.
        // This allows the immutable borrow on `store` (via `store.get`) to strictly die
        // before we query the store or problem structures downstream.
        let target_vars_id = if let Some(node) = store.get(final_expr) {
            if let ExprKind::Exists(vars_id) = node.kind() {
                Some(*vars_id)
            } else {
                None
            }
        } else {
            None
        };

        // Extract and validate the quantifier's bound variables using the isolated ID
        if let Some(vars_id) = target_vars_id {
            // Now that `store` is unborrowed, fetch the actual flattened list from it
            let actual_vars = store.fetch_typed_list(vars_id).unwrap();

            assert_eq!(actual_vars.len(), 1, "Should have exactly 1 variable");
            let var_type = actual_vars[0].ty();

            // Verification 1: The ad-hoc typing [a, b] must be replaced by a single unique ID (length 1)
            assert_eq!(
                var_type.members().len(),
                1,
                "The type within the quantifier must be a redirection to the newly materialized atomic type"
            );

            // Verification 2: Retrieve the definition of the newly created materialized type
            let new_type_id = var_type.members()[0];
            let new_type_def = problem.try_get_type(new_type_id)?.ty();

            // Verification 3: The materialized type must encapsulate the original root members
            assert!(
                new_type_def.members().contains(&id_a),
                "The new materialized type must contain member 'a'"
            );
            assert!(
                new_type_def.members().contains(&id_b),
                "The new materialized type must contain member 'b'"
            );

            // Verification 4: The generated name must be deterministic and use the anonymous prefix
            let sym_id = problem.type_symbols().try_get_ident(new_type_id)?;
            let final_name = problem.interner().try_resolve_symbol(*sym_id)?;

            assert!(final_name.starts_with(ANONYMOUS_PREFIX));
            assert!(final_name.contains("a"));
            assert!(final_name.contains("b"));
        } else {
            panic!("Resulting expression root is not an Exists node or could not be found !");
        }

        Ok(())
    }
}
