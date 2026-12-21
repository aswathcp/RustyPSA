use rustypsa_core::{LoadFlowMethod, Project};
use serde::{Deserialize, Serialize};

use crate::loadflow::run_load_flow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusParity {
    pub bus_name: String,
    pub v_nr_pu: f64,
    pub v_gs_pu: f64,
    pub delta_v_pu: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossCheckResult {
    pub buses_compared: usize,
    pub within_tol_count: usize,
    pub max_delta_v_pu: f64,
    pub max_delta_v_bus: String,
    pub mean_delta_v_pu: f64,
    pub max_loading_gap_pp: f64,
    pub converged_both: bool,
    pub matches: bool,
    pub bus_parity: Vec<BusParity>,
}

/// Independent Solver Cross-Check: runs Newton-Raphson vs Gauss-Seidel on the exact same network
/// and compares bus voltages and branch loadings (parity verification).
pub fn run_solver_crosscheck(project: &Project) -> CrossCheckResult {
    let mut p_nr = project.clone();
    p_nr.settings.load_flow_method = LoadFlowMethod::NewtonRaphson;
    p_nr.settings.lf_tolerance = 1e-7;
    let nr = run_load_flow(&p_nr).ok();

    let mut p_gs = project.clone();
    p_gs.settings.load_flow_method = LoadFlowMethod::GaussSeidel;
    p_gs.settings.lf_tolerance = 1e-7;
    p_gs.settings.lf_max_iter = 400;
    let gs = run_load_flow(&p_gs).ok();

    let (Some(r_nr), Some(r_gs)) = (nr, gs) else {
        return CrossCheckResult {
            buses_compared: 0,
            within_tol_count: 0,
            max_delta_v_pu: 0.0,
            max_delta_v_bus: "-".to_string(),
            mean_delta_v_pu: 0.0,
            max_loading_gap_pp: 0.0,
            converged_both: false,
            matches: false,
            bus_parity: Vec::new(),
        };
    };

    let mut bus_parity = Vec::new();
    let mut max_dv = 0.0_f64;
    let mut max_bus = "-".to_string();
    let mut sum_dv = 0.0_f64;
    let mut within = 0_usize;

    for (bn, bg) in r_nr.buses.iter().zip(r_gs.buses.iter()) {
        let dv = bn.v_pu - bg.v_pu;
        if dv.abs() <= 0.005 {
            within += 1;
        }
        if dv.abs() > max_dv {
            max_dv = dv.abs();
            max_bus = bn.bus_name.clone();
        }
        sum_dv += dv.abs();
        bus_parity.push(BusParity {
            bus_name: bn.bus_name.clone(),
            v_nr_pu: bn.v_pu,
            v_gs_pu: bg.v_pu,
            delta_v_pu: dv,
        });
    }

    let mut max_gap = 0.0_f64;
    for (ln, lg) in r_nr.branches.iter().zip(r_gs.branches.iter()) {
        max_gap = max_gap.max((ln.loading_pct - lg.loading_pct).abs());
    }

    let n = bus_parity.len();
    let mean_dv = if n > 0 { sum_dv / n as f64 } else { 0.0 };
    let converged_both = r_nr.converged && r_gs.converged;

    CrossCheckResult {
        buses_compared: n,
        within_tol_count: within,
        max_delta_v_pu: max_dv,
        max_delta_v_bus: max_bus,
        mean_delta_v_pu: mean_dv,
        max_loading_gap_pp: max_gap,
        converged_both,
        matches: converged_both && max_dv <= 0.005,
        bus_parity,
    }
}
