//! # Type Normalization
//!
//! This module implements normalization logic for simplifying the Lifted IR (LIR) type system.
//! It ensures that every type is reduced to a single, atomic primitive representation.
//!
//! ## Core Logic
//! The normalization process handles two main cases to produce a uniform type structure:
//!
//! 1. **ADL Resolution**: Identifies union (`either`) types and resolves their members
//!    into a unique atomic [`TypeId`] managed by the [`TypeRegistry`].
//! 2. **STRIPS Rooting**: Detects root/untyped definitions (empty members) and maps them
//!    to [`ROOT_TYPE_ID`], ensuring every entity has a valid root type.
//!
//! This ensures that downstream components, such as the Grounder, can operate on a uniform
//! space of atomic [`TypeId`]s without handling logical unions or unrooted types.

use crate::aiplan4rust::compiler::lir::normalization::error::NormalizationError;
use crate::aiplan4rust::compiler::lir::normalization::typing::TypeRegistry;
use crate::aiplan4rust::compiler::lir::problem::problem::ROOT_TYPE_ID;
use crate::aiplan4rust::support::lang::{Type, TypeId};

/// Normalizes a [`Type`] into an atomic primitive type.
///
/// This function transforms union (`either`) or root/untyped types into a single
/// primitive [`Type<TypeId>`] representation.
///
/// # Mechanism
/// 1. **ADL Resolution**: If `ty.is_either()` is true, the [`TypeRegistry`] resolves
///    the type members into a single atomic [`TypeId`].
/// 2. **Root Resolution**: If `ty.is_root()` is true (empty members), the type is
///    mapped to [`ROOT_TYPE_ID`].
/// 3. **Idempotency**: If the type is already a primitive type, it is cloned as-is.
///
/// # Arguments
/// * `ty` - The [`Type`] to normalize.
/// * `registry` - The [`TypeRegistry`] used to resolve composite union types and
///   allocate atomic type IDs.
///
/// # Returns
/// * `Ok(Type<TypeId>)` - The normalized primitive type.
/// * `Err(NormalizationError)` - If an error occurs during type normalization.
pub fn normalize(
    ty: &Type<TypeId>,
    registry: &mut TypeRegistry,
) -> Result<Type<TypeId>, NormalizationError> {
    if ty.is_either() {
        // ADL case: resolve the union into a single atomic TypeId.
        let target_id = registry.resolve(ty.members());
        Ok(Type::primitive(target_id))
    } else if ty.is_root() {
        // Root/STRIPS case: map empty/root type to ROOT_TYPE_ID.
        Ok(Type::primitive(ROOT_TYPE_ID))
    } else {
        // Primitive case: already normalized, clone as-is.
        Ok(ty.clone())
    }
}
