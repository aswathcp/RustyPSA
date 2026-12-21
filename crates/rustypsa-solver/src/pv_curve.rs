use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::loadflow::run_load_flow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PvPoint {
    pub lambda: f64,
    pub total_load_mw: f64,
    pub min_voltage_pu: f64,
    pub critical_bus_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PvCurveResult {
    pub points: Vec<PvPoint>,
    pub max_loading_factor: f64,
    pub load_margin_mw: f64,
    pub critical_bus: String,
}

/// Voltage stability margin (P-V Nose Curve) via progressive load continuation using AC Load Flow.
pub fn run_pv_curve(project: &Project) -> PvCurveResult {
    let base_load_mw: f64 = project.loads.iter().filter(|l| l.in_service).map(|l| l.p_mw).sum();
    let mut points = Vec::new();
    let mut max_lambda = 1.0_f64;
    let mut crit_bus = String::new();

    for step in 0..=28 {
        let lambda = 0.6 + step as f64 * 0.12;
        let mut p = project.clone();
        for l in &mut p.loads {
            l.p_mw *= lambda;
            l.q_mvar *= lambda;
        }
        match run_load_flow(&p) {
            Ok(lf) if lf.converged => {
                if let Some(min_b) = lf.buses.iter().min_by(|a, b| a.v_pu.partial_cmp(&b.v_pu).unwrap()) {
                    if min_b.v_pu < 0.55 {
                        break;
                    }
                    max_lambda = lambda;
                    crit_bus = min_b.bus_name.clone();
                    points.push(PvPoint {
                        lambda,
                        total_load_mw: lf.total_load_mw,
                        min_voltage_pu: min_b.v_pu,
                        critical_bus_name: min_b.bus_name.clone(),
                    });
                }
            }
            _ => break,
        }
    }

    PvCurveResult {
        points,
        max_loading_factor: max_lambda,
        load_margin_mw: (max_lambda - 1.0).max(0.0) * base_load_mw,
        critical_bus: crit_bus,
    }
}
