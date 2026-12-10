//! # HTN Task Network Encoding
//!
//! Encodes HTN task network syntax subtrees into [`TaskNetwork`] representations
//! using [`EncodingRegistry`] and [`ExprBuilder`].
//!
//! ## Encoding Pipeline
//! 1. **Label Collection**: Scans subtask definitions (`PartiallyOrderedSubtaskDef` and
//!    `OrderedSubtaskDef`) and registers task label [`SymbolId`]s in [`EncodingRegistry`]
//!    so `:ordering` and logical constraints resolve labels consistently across AST subtrees.
//! 2. **Expression Encoding**: Encodes subtasks, ordering constraints, and logical
//!    constraints into LIR expression IDs via [`expr::encode`].
//! 3. **Finalization**: Traverses the task expression tree in preorder to pair each
//!    task label index with its corresponding [`TaskSkeletonId`] and expression [`ExprId`].

use crate::aiplan4rust::compiler::lir::encoding::registry::EncodingRegistry;
use crate::aiplan4rust::compiler::lir::encoding::{expr, EncodingError};
use crate::aiplan4rust::compiler::lir::expr::iter::TreePreorderIter;
use crate::aiplan4rust::compiler::lir::expr::{ExprBuilder, ExprId, ExprKind};
use crate::aiplan4rust::compiler::lir::problem::TaskNetwork;
use crate::aiplan4rust::compiler::syntax::ast::arena::ArenaNode;
use crate::aiplan4rust::compiler::syntax::ast::tree::SyntaxSubtree;
use crate::aiplan4rust::compiler::syntax::ast::{AstKind, AstNode};
use crate::aiplan4rust::support::lang::TaskSkeletonId;

/// Encodes an HTN task network syntax subtree into a [`TaskNetwork`] representation.
///
/// Encoding runs in two sequential passes over the task network subtree:
/// 1. **Label Collection**: Gathers task label symbols from subtask definitions into
///    [`EncodingRegistry`] so ordering and logical constraints can resolve them consistently.
/// 2. **Content Encoding**: Builds expressions for subtasks, ordering constraints, and
///    logical constraints using [`ExprBuilder`], then finalizes the [`TaskNetwork`].
///
/// # Arguments
///
/// * `subtree` - The syntax subtree representing the task network definition.
/// * `registry` - The mutable [`EncodingRegistry`] storing symbol bindings and task labels.
/// * `builder` - The mutable [`ExprBuilder`] used to construct LIR expressions.
///
/// # Returns
///
/// * `Ok(TaskNetwork)` - The encoded task network structure.
/// * `Err(EncodingError)` - If label collection, expression encoding, or finalization fails.
pub fn encode(
    subtree: &SyntaxSubtree<AstNode>,
    registry: &mut EncodingRegistry,
    builder: &mut ExprBuilder,
) -> Result<TaskNetwork, EncodingError> {
    // Pass 1: collect task label symbols before encoding constraints.
    collect_task_labels(subtree, registry)?;

    // Pass 2: encode tasks, ordering, and constraints into a TaskNetwork.
    encode_task_network_content(subtree, registry, builder)
}

/// Collects task label identifiers from subtask definitions within a task network subtree.
///
/// This first pass inspects `PartiallyOrderedSubtaskDef` and `OrderedSubtaskDef`
/// children, extracts the label identifier [`SymbolId`] from each tagged subtask entry,
/// and registers it in [`EncodingRegistry`] so ordering and logical constraints can
/// resolve labels consistently across distinct AST subtrees.
///
/// # Arguments
///
/// * `subtree` - The syntax subtree representing the task network definition.
/// * `registry` - The mutable [`EncodingRegistry`] where discovered task label symbols
///   are registered.
///
/// # Returns
///
/// * `Ok(())` - If all task labels in the subtree were collected and registered.
/// * `Err(EncodingError)` - If an expected AST child, node, or identifier is missing
///   or invalid.
fn collect_task_labels(
    subtree: &SyntaxSubtree<AstNode>,
    registry: &mut EncodingRegistry,
) -> Result<(), EncodingError> {
    let node = subtree.node();
    let ast = subtree.tree();

    for &child_id in node.children() {
        let child_node = ast.try_node(child_id)?;
        if matches!(
            child_node.kind(),
            AstKind::PartiallyOrderedSubtaskDef | AstKind::OrderedSubtaskDef
        ) {
            // Child 0 holds the list of labeled/tagged subtask entries.
            let tasks_node_id = child_node.try_child(0)?;
            let tasks_node = ast.try_node(tasks_node_id)?;

            for &tagged_task_node_id in tasks_node.children() {
                let tagged_task_node = ast.try_node(tagged_task_node_id)?;
                // Child 0 of a tagged task entry is the label identifier node.
                let tag_node_id = tagged_task_node.try_child(0)?;
                let tag_node = ast.try_node(tag_node_id)?;

                // Register by canonical SymbolId so references in :ordering match
                // regardless of their AST NodeId.
                registry.register_task_label(tag_node.try_ident()?);
            }
        }
    }
    Ok(())
}

/// Encodes subtasks, ordering constraints, and logical constraints from a task network
/// AST node and builds the resulting [`TaskNetwork`].
///
/// Iterates over the children of the task network node, encoding each section into
/// expression IDs via [`expr::encode`] while tracking whether subtasks are totally
/// ordered and enabling contradiction checks on logical constraints before delegating
/// construction to [`finalize_task_network`].
///
/// # Arguments
///
/// * `subtree` - The syntax subtree representing the task network definition.
/// * `registry` - The mutable [`EncodingRegistry`] storing symbol bindings and task labels.
/// * `builder` - The mutable [`ExprBuilder`] used to construct LIR expressions.
///
/// # Returns
///
/// * `Ok(TaskNetwork)` - The finalized task network representation.
/// * `Err(EncodingError)` - If an unsupported child node kind is encountered or if
///   expression encoding or finalization fails.
fn encode_task_network_content(
    subtree: &SyntaxSubtree<AstNode>,
    registry: &mut EncodingRegistry,
    builder: &mut ExprBuilder,
) -> Result<TaskNetwork, EncodingError> {
    let node = subtree.node();
    let ast = subtree.tree();

    // Default to empty conjunctions when a task network omits tasks, ordering, or constraints.
    let mut tasks_id = builder.empty_and();
    let mut ordering_id = builder.empty_and();
    let mut constraints_id = builder.empty_and();
    let mut total_ordered = false;

    for &child_id in node.children() {
        let child_node = ast.try_node(child_id)?;

        match child_node.kind() {
            AstKind::PartiallyOrderedSubtaskDef => {
                let tasks_node_id = child_node.try_child(0)?;
                tasks_id = expr::encode(
                    &SyntaxSubtree::new(ast.try_node(tasks_node_id)?, tasks_node_id, ast),
                    registry,
                    builder,
                    false,
                )?;
            }
            AstKind::OrderedSubtaskDef => {
                let tasks_node_id = child_node.try_child(0)?;
                tasks_id = expr::encode(
                    &SyntaxSubtree::new(ast.try_node(tasks_node_id)?, tasks_node_id, ast),
                    registry,
                    builder,
                    false,
                )?;
                total_ordered = true;
            }
            AstKind::TaskOrderingConstraintDef => {
                let ordering_node_id = child_node.try_child(0)?;
                ordering_id = expr::encode(
                    &SyntaxSubtree::new(ast.try_node(ordering_node_id)?, ordering_node_id, ast),
                    registry,
                    builder,
                    false,
                )?;
            }
            AstKind::TaskLogicalConstraintDef => {
                let logical_node_id = child_node.try_child(0)?;
                constraints_id = expr::encode(
                    &SyntaxSubtree::new(ast.try_node(logical_node_id)?, logical_node_id, ast),
                    registry,
                    builder,
                    true,
                )?;
            }
            _ => return Err(EncodingError::unsupported_ast_node_kind(child_node.kind())),
        }
    }

    finalize_task_network(
        tasks_id,
        ordering_id,
        constraints_id,
        total_ordered,
        registry,
        builder,
    )
}

/// Finalizes a [`TaskNetwork`] by pairing each task label index with its corresponding
/// task expression node ID and task skeleton ID.
///
/// Performs a preorder traversal of the `tasks_id` expression tree using
/// [`TreePreorderIter`]. Each [`ExprKind::TaskLabel`] sets the active label index
/// (`label_symbol_id.as_usize()`), which is consumed by the immediately following
/// [`ExprKind::Task`] node to populate `task_defs` and `task_nodes` before resetting
/// the pending index.
///
/// # Arguments
///
/// * `tasks_id` - Root [`ExprId`] of the subtasks expression tree.
/// * `ordering_id` - Root [`ExprId`] of the ordering constraints expression tree.
/// * `constraints_id` - Root [`ExprId`] of the logical constraints expression tree.
/// * `total_ordered` - Whether subtasks are declared as totally ordered (`:ordered-tasks`).
/// * `registry` - The [`EncodingRegistry`] providing the expected task label count.
/// * `builder` - The mutable [`ExprBuilder`] owning the expression store traversed.
///
/// # Returns
///
/// * `Ok(TaskNetwork)` - The constructed [`TaskNetwork`] instance.
/// * `Err(EncodingError)` - If task network construction fails.
fn finalize_task_network(
    tasks_id: ExprId,
    ordering_id: ExprId,
    constraints_id: ExprId,
    total_ordered: bool,
    registry: &EncodingRegistry,
    builder: &mut ExprBuilder,
) -> Result<TaskNetwork, EncodingError> {
    let num_tasks = registry.task_labels_count();

    // Indexed by task label symbol ID (0..num_tasks).
    let mut task_nodes = vec![ExprId::default(); num_tasks];
    let mut task_defs = vec![TaskSkeletonId::default(); num_tasks];

    let iter = TreePreorderIter::new(builder.store_mut(), tasks_id);

    // Tracks the label slot to fill when the next task node is visited.
    let mut current_index: Option<usize> = None;

    for (node_id, _depth, _is_last, entry) in iter {
        match entry.kind() {
            // Record the target slot index from the label node.
            ExprKind::TaskLabel(label_symbol_id) => {
                let index = label_symbol_id.as_usize();
                current_index = Some(index);
            }

            // Populate both skeleton and expression node ID for the active label slot.
            ExprKind::Task(skeleton_id) => {
                if let Some(index) = current_index {
                    task_defs[index] = *skeleton_id;
                    task_nodes[index] = node_id;

                    // Clear so an unlabelled task cannot overwrite a previous slot.
                    current_index = None;
                }
            }

            // Descend into children (TaskLabel followed by Task).
            ExprKind::LabeledTask => {}

            _ => {}
        }
    }

    Ok(TaskNetwork::new(
        tasks_id,
        ordering_id,
        constraints_id,
        total_ordered,
        task_defs,
        task_nodes,
    ))
}
