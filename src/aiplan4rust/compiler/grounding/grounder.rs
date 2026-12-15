use crate::aiplan4rust::compiler::grounding::analysis::inertia::evaluator::InertiaEvaluator;
use crate::aiplan4rust::compiler::grounding::analysis::inertia::table::InertiaTable;
use crate::aiplan4rust::compiler::grounding::error::GroundingError;
use crate::aiplan4rust::compiler::grounding::passes::{pnf, qnf};
use crate::aiplan4rust::compiler::grounding::problem::registry::value::ValueRegistry;
use crate::aiplan4rust::compiler::grounding::problem::{Action, Condition, Fluent};
use crate::aiplan4rust::compiler::grounding::translator::{translator, TupleRef};
use crate::aiplan4rust::compiler::grounding::{config, GroundingResult, Problem};
use crate::aiplan4rust::compiler::lir::expr::Expr;
use crate::aiplan4rust::compiler::lir::problem::{LiftedProblem, SymbolRegistry};
use crate::aiplan4rust::support::interner::SymbolInterner;
use crate::aiplan4rust::support::lang::{AtomSkeletonId, Id};
use crate::{DatalogEngine, DiagnosticManager};

/// The `Grounder` is responsible for converting a lifted planning problem
/// into a fully grounded problem, instantiating all types, objects, predicates,
/// functions, and actions. It maintains a diagnostic manager to collect
/// warnings, errors, or other messages encountered during the grounding process.
#[derive(Debug, Default)]
pub struct Grounder {
    diagnostic_manager: DiagnosticManager,
}

impl Grounder {
    /// Creates a new `Grounder` with an empty diagnostic manager.
    pub fn new() -> Self {
        Grounder {
            diagnostic_manager: DiagnosticManager::new(),
        }
    }

    /// Returns a reference to the internal diagnostic manager.
    ///
    /// # Example
    /// ```
    /// let grounder = Grounder::new();
    /// let diag = grounder.diagnostic_manager();
    /// ```
    pub fn diagnostic_manager(&self) -> &DiagnosticManager {
        &self.diagnostic_manager
    }

    /// Performs grounding on a lifted problem, returning a `GroundingResult`
    /// that contains the grounded problem and all collected diagnostics.
    ///
    /// # Arguments
    /// * `lifted_problem` - The lifted planning problem to ground.
    ///
    /// # Returns
    /// * `Ok(GroundingResult)` on success.
    /// * `Err(GroundingError)` if grounding fails.
    ///
    /// # Example
    /// ```
    /// let mut grounder = Grounder::new();
    /// let grounded = grounder.ground(lifted_problem)?;
    /// ```
    /// Performs grounding on a lifted problem, returning a `GroundingResult`
    /// that contains the grounded problem and all collected diagnostics.
    ///
    /// # Arguments
    /// * `lifted_problem` - The lifted planning problem to ground.
    ///
    /// # Returns
    /// * `Ok(GroundingResult)` on success.
    /// * `Err(GroundingError)` if grounding fails.
    ///
    /// # Example
    /// ```
    /// let mut grounder = Grounder::new();
    /// let grounded = grounder.ground(lifted_problem)?;
    /// ```
    pub fn ground(
        &mut self,
        mut lifted_problem: LiftedProblem,
    ) -> Result<GroundingResult, GroundingError> {
        // 1. OBJECT FLUENT FLATTENING
        // TO DO

        // 2. ANALYSE D'INERTIE : On identifie ce qui ne change jamais.
        let table = InertiaTable::build(&lifted_problem)?;

        // 3. VALUE REGISTRY CONSTRUCTION
        // We pass typing/object definitions separately and inject the initial size config.
        let registry = ValueRegistry::build(
            lifted_problem.type_defs().as_slice(),
            lifted_problem.object_defs().as_slice(),
        )?;

        let init = Expr::new(lifted_problem.init(), lifted_problem.store());
        let evaluator = InertiaEvaluator::build(
            lifted_problem.predicate_defs(),
            lifted_problem.function_defs(),
            init,
            &table,
            &registry,
            config::DEFAULT_MAX_ARITY,
            config::DEFAULT_MAX_PROJECTION,
        )?;

        // 5. QUANTIFIER EXPANSION : On déploie les forall/exists.
        // Il doit arriver APRES le flattening des types pour que le forall
        // sache exactement sur quels objets itérer.
        qnf::problem::expand_with(&mut lifted_problem, &registry, Some(&evaluator))?;

        // 6. PNF
        let negated_atoms = pnf::problem::to_pnf(&mut lifted_problem)?;
        let action_len = lifted_problem.action_defs().len();

        // 7.REACHABILITY(DATALOG) & TRANSLATION
        let mut datalog = DatalogEngine::encode(lifted_problem, &registry, &table, &negated_atoms)?;
        datalog.run();

        let reachable_fluents = datalog.get_reachable_fluents();
        let reachable_actions = datalog.get_reachable_actions();

        let mut fluent_lookup: rustc_hash::FxHashMap<TupleRef<'_, AtomSkeletonId>, _> =
            rustc_hash::FxHashMap::default();

        let fluents = translator::translate_fluents(
            reachable_fluents.as_slice(),
            &datalog,
            &mut fluent_lookup,
        )?;

        let lifted_problem = datalog.problem();
        println!("--- FLUENTS EXTRAITS ({}) ---", fluents.len());
        for (idx, fluent) in fluents.iter().enumerate() {
            println!("[{idx}] {}", format_fluent(fluent, lifted_problem));
        }

        let actions =
            translator::translate_actions(reachable_actions.as_slice(), &datalog, &fluent_lookup)?;

        println!("--- ACTIONS EXTRAITES ({}) ---", actions.len());
        for (idx, action) in actions.iter().enumerate() {
            println!(
                "[{}] {} — pre: {}",
                idx,
                format_action(action, lifted_problem),
                format_condition(action.precondition(), &fluents, lifted_problem), // adapter selon le getter de précondition sur Action
            );
        }

        // selon son API réelle (constructeur ou setters dédiés).
        let problem = Problem::from(datalog.problem().clone());

        Ok(GroundingResult::success(
            problem,
            std::mem::take(&mut self.diagnostic_manager),
        ))
    }

    /// Sets a custom diagnostic manager and performs grounding on a lifted problem.
    ///
    /// # Arguments
    /// * `lifted_problem` - The lifted problem to ground.
    /// * `diagnostic_manager` - A diagnostic manager to replace the internal one.
    ///
    /// # Returns
    /// * `Ok(GroundingResult)` on success.
    /// * `Err(GroundingError)` if grounding fails.
    ///
    /// # Example
    /// ```
    /// let mut grounder = Grounder::new();
    /// let diag_manager = DiagnosticManager::new();
    /// let grounded = grounder.build_with_diagnostic_manager(lifted_problem, diag_manager)?;
    /// ```
    pub fn build_with_diagnostic_manager(
        &mut self,
        lifted_problem: LiftedProblem,
        diagnostic_manager: DiagnosticManager,
    ) -> Result<GroundingResult, GroundingError> {
        self.diagnostic_manager = diagnostic_manager;
        self.ground(lifted_problem)
    }
}

fn format_fluent(fluent: &Fluent, problem: &LiftedProblem) -> String {
    let interner = problem.interner();

    let pred_name = problem
        .predicate_symbols()
        .get_ident(fluent.symbol())
        .and_then(|sym_id| interner.try_resolve_symbol(*sym_id).ok())
        .unwrap_or("?");

    let args: Vec<&str> = fluent
        .parameters()
        .iter()
        .filter_map(|obj_id| {
            problem
                .object_symbols()
                .get_ident(*obj_id)
                .and_then(|sym_id| interner.try_resolve_symbol(*sym_id).ok())
        })
        .collect();

    if args.is_empty() {
        format!("({pred_name})")
    } else {
        format!("({pred_name} {})", args.join(" "))
    }
}

fn format_condition(cond: &Condition, fluents: &[Fluent], problem: &LiftedProblem) -> String {
    let mut parts: Vec<String> = Vec::new();

    for fluent_id in cond.positive().iter().ones() {
        // à adapter selon l'itérateur de BitSet / Condition
        if let Some(f) = fluents.get(fluent_id.as_usize()) {
            parts.push(format_fluent(f, problem));
        }
    }

    for fluent_id in cond.negative().iter().ones() {
        if let Some(f) = fluents.get(fluent_id.as_usize()) {
            parts.push(format!("(not {})", format_fluent(f, problem)));
        }
    }

    if parts.is_empty() {
        "()".to_string()
    } else {
        format!("(and {})", parts.join(" "))
    }
}

fn format_action(action: &Action, problem: &LiftedProblem) -> String {
    let interner = problem.interner();

    let action_name = resolve_symbol(
        action.name(),
        problem.action_symbols(), // à adapter si le getter a un autre nom
        interner,
    );

    let args: Vec<&str> = action
        .parameters()
        .iter()
        .map(|&obj_id| resolve_symbol(obj_id, problem.object_symbols(), interner))
        .collect();

    if args.is_empty() {
        format!("({action_name})")
    } else {
        format!("({action_name} {})", args.join(" "))
    }
}

fn resolve_symbol<'a, ID: Id>(
    id: ID,
    registry: &SymbolRegistry<ID>,
    interner: &'a SymbolInterner,
) -> &'a str {
    registry
        .get_ident(id)
        .and_then(|sym_id| interner.try_resolve_symbol(*sym_id).ok())
        .unwrap_or("?")
}
