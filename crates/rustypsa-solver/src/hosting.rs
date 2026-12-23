use rustypsa_core::{ElementId, Generator, Project};
use serde::{Deserialize, Serialize};

use crate::{loadflow::run_load_flow, SolverError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostingCapacityResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub max_der_mw: f64,
    pub limiting_constraint: String,
}

/// Real physics-based DER hosting capacity via binary search over AC load flow.
/// Finds the largest active power injection (MW) at `bus_id` that converges without
/// violating `max_voltage_pu` or overloading any in-service branch (> 100%).
pub fn run_hosting_capacity(
    project: &Project,
    bus_id: ElementId,
    max_search_mw: f64,
) -> Result<HostingCapacityResult, SolverError> {
    let bus_name = project.bus_name(bus_id).to_string();
    let check = |p_mw: f64| -> (bool, String) {
        let mut test_p = project.clone();
        let gid = test_p.alloc_id();
        let mut der = Generator::new(gid, "HC-Probe", bus_id, p_mw, (p_mw * 1.1).max(1.0), 1.0);
        der.q_mvar = 0.0;
        test_p.generators.push(der);
        // Keep target bus as PQ so voltage rise is actually measured!
        let Ok(lf) = run_load_flow(&test_p) else {
            return (false, "Load flow failed to solve".to_string());
        };
        if !lf.converged {
            return (false, "Non-convergence".to_string());
        }
        let max_v = lf.buses.iter().map(|b| b.v_pu).fold(0.0_f64, f64::max);
        if max_v > project.settings.max_voltage_pu + 1e-4 {
            return (
                false,
                format!("Overvoltage ({max_v:.3} pu > {:.3} pu)", project.settings.max_voltage_pu),
            );
        }
        if let Some(ov) = lf.branches.iter().find(|br| br.overloaded) {
            return (
                false,
                format!("Thermal overload on {} ({:.1}%)", ov.branch_name, ov.loading_pct),
            );
        }
        (true, "Within limits".to_string())
    };

    let (ok0, reason0) = check(0.0);
    if !ok0 {
        return Ok(HostingCapacityResult {
            bus_id,
            bus_name,
            max_der_mw: 0.0,
            limiting_constraint: reason0,
        });
    }

    let mut lo = 0.0_f64;
    let mut hi = max_search_mw.max(0.1);
    let mut limit_reason = "Search cap reached".to_string();
    let (ok_hi, reason_hi) = check(hi);
    if ok_hi {
        return Ok(HostingCapacityResult {
            bus_id,
            bus_name,
            max_der_mw: hi,
            limiting_constraint: limit_reason,
        });
    }
    limit_reason = reason_hi;

    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        let (ok, reason) = check(mid);
        if ok {
            lo = mid;
        } else {
            hi = mid;
            limit_reason = reason;
        }
    }

    Ok(HostingCapacityResult {
        bus_id,
        bus_name,
        max_der_mw: lo,
        limiting_constraint: limit_reason,
    })
}
