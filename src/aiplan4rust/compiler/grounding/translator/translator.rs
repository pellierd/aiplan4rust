use crate::aiplan4rust::compiler::grounding::problem::Fluent;
use crate::aiplan4rust::support::lang::id::PredicateSymbolId;
use crate::aiplan4rust::support::lang::AtomSkeletonId;
use crate::analysis::reachability::datalog::core::Tuple;

/// Converts a single reachable fluent tuple into a grounded `Fluent`
/// using an explicit concrete lookup table (`AtomSkeletonId` -> `PredicateSymbolId`).
pub fn translate_fluent(
    tuple: &Tuple<AtomSkeletonId>,
    skeleton_to_predicate: &[PredicateSymbolId],
) -> Option<Fluent> {
    let predicate_id = *skeleton_to_predicate.get(tuple.symbol().as_usize())?;
    Some(Fluent::new(predicate_id, tuple.arguments().iter().copied()))
}

pub fn translate_fluents(
    tuples: &[Tuple<AtomSkeletonId>],
    skeleton_to_predicate: &[PredicateSymbolId],
) -> Vec<Fluent> {
    let mut fluents = Vec::with_capacity(tuples.len());

    for tuple in tuples {
        if let Some(fluent) = translate_fluent(tuple, skeleton_to_predicate) {
            fluents.push(fluent);
        }
    }

    fluents
}
