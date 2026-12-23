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

/// Real N-1 contingency screening: disconnects each in-service branch AND each non-sole-slack
/// in-service generator one at a time, re-solving full AC Load Flow in parallel.
pub fn run_contingency(project: &Project) -> ContingencyResult {
    let mut cases: Vec<(bool, ElementId, String)> = project
        .branches
        .iter()
        .filter(|b| b.in_service)
        .map(|b| (false, b.id, b.name.clone()))
        .collect();

    let active_gens: Vec<_> = project.generators.iter().filter(|g| g.in_service).collect();
    if active_gens.len() > 1 {
        for g in active_gens {
            let is_slack_bus = project
                .find_bus(g.bus_id)
                .map(|b| b.bus_type == rustypsa_core::BusType::Slack)
                .unwrap_or(false);
            if is_slack_bus {
                continue;
            }
            cases.push((true, g.id, format!("GEN: {}", g.name)));
        }
    }

    if cases.is_empty() {
        return ContingencyResult { items: Vec::new() };
    }

    let solve_one = |(is_gen, elem_id, elem_name): &(bool, ElementId, String)| -> ContingencyItem {
        let mut p = project.clone();
        if *is_gen {
            if let Some(g) = p.generators.iter_mut().find(|g| g.id == *elem_id) {
                g.in_service = false;
            }
        } else if let Some(br) = p.branches.iter_mut().find(|b| b.id == *elem_id) {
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
                    outage_branch_id: *elem_id,
                    outage_branch_name: elem_name.clone(),
                    converged: lf.converged,
                    min_bus_v_pu: if min_v.is_finite() { min_v } else { 0.0 },
                    max_branch_loading_pct: max_l,
                    violations,
                    severity: severity.to_string(),
                }
            }
            Err(_) => ContingencyItem {
                outage_branch_id: *elem_id,
                outage_branch_name: elem_name.clone(),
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
        .min(cases.len())
        .max(1);

    let items = if n_threads <= 1 || cases.len() < 4 {
        cases.iter().map(solve_one).collect()
    } else {
        let chunk_size = cases.len().div_ceil(n_threads);
        std::thread::scope(|s| {
            let handles: Vec<_> = cases
                .chunks(chunk_size)
                .map(|chunk| s.spawn(move || chunk.iter().map(solve_one).collect::<Vec<_>>()))
                .collect();
            let mut out = Vec::with_capacity(cases.len());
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
