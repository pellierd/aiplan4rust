use crate::aiplan4rust::compiler::grounding::analysis::inertia::evaluator::InertiaEvaluator;
use crate::aiplan4rust::compiler::grounding::analysis::inertia::table::InertiaTable;
use crate::aiplan4rust::compiler::grounding::error::GroundingError;
use crate::aiplan4rust::compiler::grounding::passes::{pnf, qnf};
use crate::aiplan4rust::compiler::grounding::problem::registry::value::ValueRegistry;
use crate::aiplan4rust::compiler::grounding::problem::Problem;
use crate::aiplan4rust::compiler::grounding::{config, GroundingResult};
use crate::aiplan4rust::compiler::lir::expr::Expr;
use crate::aiplan4rust::compiler::lir::problem::LiftedProblem;
use crate::DiagnosticManager;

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
        /*let mut datalog =
            DatalogEngine::encode(&mut lifted_problem, &registry, &table, &negated_atoms)?;
        datalog.run();

        let reachable_fluents = datalog.get_reachable_fluents();
        let reachable_actions = datalog.get_reachable_actions();

        // TODO: remplace par la table/tranche des règles Datalog indexées par `ActionDefId`
        // exposée par ton moteur / encodage Datalog.
        let rules_by_def: Vec<&Rule> = datalog.get_rules_by_action_def(action_len)?;

        let mut fluent_lookup: rustc_hash::FxHashMap<TupleRef<'_, AtomSkeletonId>, _> =
            rustc_hash::FxHashMap::default();

        let fluents = translator::translate_fluents(
            reachable_fluents.as_slice(),
            lifted_problem.predicate_defs(),
            &mut fluent_lookup,
        )?;

        let actions = translator::translate_actions(
            reachable_actions.as_slice(),
            &rules_by_def,
            &fluent_lookup,
        )?;

        println!("--- ACTIONS EXTRAITES ({}) ---", actions.len());
        for (idx, action) in actions.iter().enumerate() {
            println!("[{idx}] {:?}", action);
        }*/

        // selon son API réelle (constructeur ou setters dédiés).
        let problem = Problem::from(lifted_problem);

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
