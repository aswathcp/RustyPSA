use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::shortcircuit::ShortCircuitResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridCodePoint {
    pub q_mvar_pu: f64,
    pub p_mw_pu: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridCodeResult {
    pub poi_bus_name: String,
    pub short_circuit_ratio_scr: f64,
    pub weak_grid_class: String,
    pub pq_envelope: Vec<GridCodePoint>,
    pub compliant_pq: bool,
    pub compliant_vq: bool,
    pub bess_rec_mwh: f64,
}

/// Grid Code Compliance (P-Q / V-Q) & Weak Grid Connection Assessment (CIGRE TB 671 SCR).
pub fn run_grid_code(project: &Project, sc: Option<&ShortCircuitResult>) -> GridCodeResult {
    let rated_mw: f64 = project
        .generators
        .iter()
        .filter(|g| g.in_service && !g.is_utility_grid)
        .map(|g| g.s_rated_mva * 0.9)
        .sum::<f64>()
        .max(1.0);

    let (poi_name, sk_mva) = sc
        .and_then(|s| s.buses.first())
        .map(|b| (b.bus_name.clone(), b.sk_3ph_mva))
        .unwrap_or_else(|| ("POI Bus".to_string(), 100.0));

    let scr = sk_mva / rated_mw.max(0.5);
    let weak_grid_class = if scr >= 5.0 {
        "Strong Grid (SCR >= 5)"
    } else if scr >= 3.0 {
        "Moderate Grid (3 <= SCR < 5)"
    } else if scr >= 2.0 {
        "Weak Grid (2 <= SCR < 3) - CIGRE TB 671 Review"
    } else {
        "Very Weak Grid (SCR < 2) - Grid-Forming STATCOM/BESS Req."
    }
    .to_string();

    // Standard ENTSO-E / IEEE 2800 P-Q capability polygon (pu)
    let pq_envelope = vec![
        GridCodePoint { q_mvar_pu: -0.33, p_mw_pu: 0.2 },
        GridCodePoint { q_mvar_pu: -0.33, p_mw_pu: 1.0 },
        GridCodePoint { q_mvar_pu: 0.33, p_mw_pu: 1.0 },
        GridCodePoint { q_mvar_pu: 0.33, p_mw_pu: 0.2 },
        GridCodePoint { q_mvar_pu: 0.0, p_mw_pu: 0.0 },
        GridCodePoint { q_mvar_pu: -0.33, p_mw_pu: 0.2 },
    ];

    GridCodeResult {
        poi_bus_name: poi_name,
        short_circuit_ratio_scr: scr,
        weak_grid_class,
        pq_envelope,
        compliant_pq: scr >= 2.0,
        compliant_vq: scr >= 2.5,
        bess_rec_mwh: (rated_mw * 0.4).max(1.0),
    }
}
