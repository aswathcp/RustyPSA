use rustypsa_core::{ElementId, Project};
use serde::{Deserialize, Serialize};

use crate::loadflow::run_load_flow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContingencyItem {
    pub outage_branch_id: ElementId,
    pub outage_branch_name: String,
    pub converged: bool,
    pub min_bus_v_pu: f64,
    pub max_branch_loading_pct: f64,
    pub violations: usize,
    pub severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContingencyResult {
    pub items: Vec<ContingencyItem>,
}

/// Real N-1 contingency screening: disconnects each in-service branch one at a time
/// and re-solves full AC Load Flow in parallel across available CPU cores.
pub fn run_contingency(project: &Project) -> ContingencyResult {
    let active_ids: Vec<(ElementId, String)> = project
        .branches
        .iter()
        .filter(|b| b.in_service)
        .map(|b| (b.id, b.name.clone()))
        .collect();

    if active_ids.is_empty() {
        return ContingencyResult { items: Vec::new() };
    }

    let solve_one = |(br_id, br_name): &(ElementId, String)| -> ContingencyItem {
        let mut p = project.clone();
        if let Some(br) = p.branches.iter_mut().find(|b| b.id == *br_id) {
            br.in_service = false;
        }
        match run_load_flow(&p) {
            Ok(lf) => {
                let min_v = lf.buses.iter().map(|b| b.v_pu).fold(f64::MAX, f64::min);
                let max_l = lf.branches.iter().map(|b| b.loading_pct).fold(0.0_f64, f64::max);
                let v_viol = lf.buses.iter().filter(|b| b.v_pu < p.settings.min_voltage_pu || b.v_pu > p.settings.max_voltage_pu).count();
                let l_viol = lf.branches.iter().filter(|b| b.overloaded).count();
                let violations = v_viol + l_viol;
                let severity = if !lf.converged {
                    "COLLAPSE"
                } else if l_viol > 0 || min_v < 0.88 {
                    "CRITICAL"
                } else if violations > 0 || max_l > 90.0 {
                    "WARNING"
                } else {
                    "SECURE"
                };
                ContingencyItem {
                    outage_branch_id: *br_id,
                    outage_branch_name: br_name.clone(),
                    converged: lf.converged,
                    min_bus_v_pu: if min_v.is_finite() { min_v } else { 0.0 },
                    max_branch_loading_pct: max_l,
                    violations,
                    severity: severity.to_string(),
                }
            }
            Err(_) => ContingencyItem {
                outage_branch_id: *br_id,
                outage_branch_name: br_name.clone(),
                converged: false,
                min_bus_v_pu: 0.0,
                max_branch_loading_pct: 0.0,
                violations: 1,
                severity: "ISLANDED".to_string(),
            },
        }
    };

    let n_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(active_ids.len())
        .max(1);

    let items = if n_threads <= 1 || active_ids.len() < 4 {
        active_ids.iter().map(solve_one).collect()
    } else {
        let chunk_size = active_ids.len().div_ceil(n_threads);
        std::thread::scope(|s| {
            let handles: Vec<_> = active_ids
                .chunks(chunk_size)
                .map(|chunk| s.spawn(move || chunk.iter().map(solve_one).collect::<Vec<_>>()))
                .collect();
            let mut out = Vec::with_capacity(active_ids.len());
            for h in handles {
                if let Ok(mut part) = h.join() {
                    out.append(&mut part);
                }
            }
            out
        })
    };

    ContingencyResult { items }
}
