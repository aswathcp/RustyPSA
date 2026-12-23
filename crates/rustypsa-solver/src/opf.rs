use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::loadflow::run_load_flow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpfGenDispatch {
    pub gen_name: String,
    pub bus_name: String,
    pub base_p_mw: f64,
    pub optimal_p_mw: f64,
    pub cost_usd_per_mwh: f64,
    pub hourly_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpfResult {
    pub base_loss_mw: f64,
    pub optimal_loss_mw: f64,
    pub total_cost_per_hr: f64,
    pub savings_pct: f64,
    pub dispatches: Vec<OpfGenDispatch>,
}

/// Constrained merit-order economic dispatch OPF:
/// dispatches cheapest in-service generators first within `[0, 0.92 * S_rated]`
/// to meet total active load, then runs full AC load flow to verify actual losses.
pub fn run_opf(project: &Project) -> OpfResult {
    let base_lf = run_load_flow(project).ok();
    let base_loss_mw = base_lf.as_ref().map(|r| r.total_loss_mw).unwrap_or(0.0);
    let total_load = base_lf.as_ref().map(|r| r.total_load_mw).unwrap_or(0.0);

    let mut active_gens: Vec<_> = project
        .generators
        .iter()
        .enumerate()
        .filter(|(_, g)| g.in_service)
        .map(|(idx, g)| {
            let cost = g.cost_usd_per_mwh.unwrap_or_else(|| {
                if g.is_utility_grid { 68.0 } else { 42.0 + (idx as f64 * 9.5) }
            });
            let p_max = (g.s_rated_mva * 0.92).max(0.0);
            (g, cost, p_max)
        })
        .collect();
    // Sort by ascending marginal cost ($/MWh)
    active_gens.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut dispatches = Vec::with_capacity(active_gens.len());
    let mut opt_proj = project.clone();
    let mut total_cost = 0.0;
    let mut remaining_load = total_load;

    for (g, cost, p_max) in active_gens {
        let opt_p = remaining_load.min(p_max).max(0.0);
        remaining_load = (remaining_load - opt_p).max(0.0);
        if let Some(og) = opt_proj.generators.iter_mut().find(|x| x.id == g.id) {
            og.p_mw = opt_p;
        }
        let hc = opt_p * cost;
        total_cost += hc;
        dispatches.push(OpfGenDispatch {
            gen_name: g.name.clone(),
            bus_name: project.bus_name(g.bus_id).to_string(),
            base_p_mw: g.p_mw,
            optimal_p_mw: opt_p,
            cost_usd_per_mwh: cost,
            hourly_cost_usd: hc,
        });
    }

    let optimal_loss_mw = run_load_flow(&opt_proj)
        .map(|r| r.total_loss_mw)
        .unwrap_or(base_loss_mw);
    let savings_pct = if base_loss_mw > 1e-6 {
        ((base_loss_mw - optimal_loss_mw) / base_loss_mw * 100.0).clamp(-20.0, 60.0)
    } else {
        0.0
    };

    OpfResult {
        base_loss_mw,
        optimal_loss_mw,
        total_cost_per_hr: total_cost,
        savings_pct,
        dispatches,
    }
}
