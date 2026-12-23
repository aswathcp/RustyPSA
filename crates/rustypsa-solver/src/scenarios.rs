use std::collections::HashMap;

use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::{
    loadflow::run_load_flow,
    shortcircuit::run_short_circuit,
    SolverError,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusComparisonDelta {
    pub bus_name: String,
    pub v_base_pu: f64,
    pub v_alt_pu: f64,
    pub dv_pu: f64,
    pub ik_base_ka: f64,
    pub ik_alt_ka: f64,
    pub dik_ka: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchComparisonDelta {
    pub branch_name: String,
    pub loading_base_pct: f64,
    pub loading_alt_pct: f64,
    pub dloading_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioComparison {
    pub base_name: String,
    pub alt_name: String,
    pub loss_base_mw: f64,
    pub loss_alt_mw: f64,
    pub loss_delta_mw: f64,
    pub min_v_base_pu: f64,
    pub min_v_alt_pu: f64,
    pub min_v_delta_pu: f64,
    pub max_ik_base_ka: f64,
    pub max_ik_alt_ka: f64,
    pub max_ik_delta_ka: f64,
    pub bus_deltas: Vec<BusComparisonDelta>,
    pub branch_deltas: Vec<BranchComparisonDelta>,
}

/// Compare two project scenarios or revisions side-by-side across Load Flow and Short Circuit.
/// Matches buses and branches by name so copied/edited revisions compare cleanly.
pub fn compare_scenarios(
    base: &Project,
    alt: &Project,
) -> Result<ScenarioComparison, SolverError> {
    let lf_b = run_load_flow(base)?;
    let lf_a = run_load_flow(alt)?;
    let sc_b = run_short_circuit(base)?;
    let sc_a = run_short_circuit(alt)?;

    let sc_b_map: HashMap<&str, f64> = sc_b
        .buses
        .iter()
        .map(|b| (b.bus_name.as_str(), b.ik_3ph_ka))
        .collect();
    let sc_a_map: HashMap<&str, f64> = sc_a
        .buses
        .iter()
        .map(|b| (b.bus_name.as_str(), b.ik_3ph_ka))
        .collect();
    let lf_a_bus_map: HashMap<&str, f64> = lf_a
        .buses
        .iter()
        .map(|b| (b.bus_name.as_str(), b.v_pu))
        .collect();

    let mut bus_deltas = Vec::with_capacity(lf_b.buses.len());
    for bb in &lf_b.buses {
        let nm = bb.bus_name.as_str();
        let v_alt = lf_a_bus_map.get(nm).copied().unwrap_or(f64::NAN);
        let ik_b = sc_b_map.get(nm).copied().unwrap_or(0.0);
        let ik_a = sc_a_map.get(nm).copied().unwrap_or(0.0);
        bus_deltas.push(BusComparisonDelta {
            bus_name: bb.bus_name.clone(),
            v_base_pu: bb.v_pu,
            v_alt_pu: v_alt,
            dv_pu: v_alt - bb.v_pu,
            ik_base_ka: ik_b,
            ik_alt_ka: ik_a,
            dik_ka: ik_a - ik_b,
        });
    }

    let br_a_map: HashMap<&str, f64> = lf_a
        .branches
        .iter()
        .map(|br| (br.branch_name.as_str(), br.loading_pct))
        .collect();
    let mut branch_deltas = Vec::with_capacity(lf_b.branches.len());
    for brb in &lf_b.branches {
        let l_a = br_a_map
            .get(brb.branch_name.as_str())
            .copied()
            .unwrap_or(0.0);
        branch_deltas.push(BranchComparisonDelta {
            branch_name: brb.branch_name.clone(),
            loading_base_pct: brb.loading_pct,
            loading_alt_pct: l_a,
            dloading_pct: l_a - brb.loading_pct,
        });
    }

    let min_v_base = lf_b.buses.iter().map(|b| b.v_pu).fold(f64::INFINITY, f64::min);
    let min_v_alt = lf_a.buses.iter().map(|b| b.v_pu).fold(f64::INFINITY, f64::min);
    let max_ik_base = sc_b.buses.iter().map(|b| b.ik_3ph_ka).fold(0.0_f64, f64::max);
    let max_ik_alt = sc_a.buses.iter().map(|b| b.ik_3ph_ka).fold(0.0_f64, f64::max);

    Ok(ScenarioComparison {
        base_name: base.name.clone(),
        alt_name: alt.name.clone(),
        loss_base_mw: lf_b.total_loss_mw,
        loss_alt_mw: lf_a.total_loss_mw,
        loss_delta_mw: lf_a.total_loss_mw - lf_b.total_loss_mw,
        min_v_base_pu: min_v_base,
        min_v_alt_pu: min_v_alt,
        min_v_delta_pu: min_v_alt - min_v_base,
        max_ik_base_ka: max_ik_base,
        max_ik_alt_ka: max_ik_alt,
        max_ik_delta_ka: max_ik_alt - max_ik_base,
        bus_deltas,
        branch_deltas,
    })
}
