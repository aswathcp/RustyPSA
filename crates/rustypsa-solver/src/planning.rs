use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::{loadflow::LoadFlowResult, shortcircuit::ShortCircuitResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanningResult {
    // Data Center Site Screening
    pub dc_available_mw: f64,
    pub dc_n1_firm_mw: f64,
    pub dc_suitability_score: u32,
    pub dc_rating: String,
    pub dc_pue_est: f64,
    // BESS & Grid-Forming STATCOM Sizing
    pub bess_power_mw: f64,
    pub bess_energy_mwh: f64,
    pub bess_q_mvar: f64,
    pub statcom_mva: f64,
    pub supercap_mj: f64,
    // Offshore Wind / Export Availability
    pub export_capacity_mw: f64,
    pub export_availability_pct: f64,
    pub curtailment_mwh_yr: f64,
}

/// Pure-Rust implementation of Electrisim's Planning & Sizing suite:
/// Data Center Site Screening, BESS Preliminary Sizing, Grid-Forming STATCOM (Supercapacitor),
/// and Offshore Wind / Plant Export Availability.
pub fn run_planning(
    project: &Project,
    lf: Option<&LoadFlowResult>,
    sc: Option<&ShortCircuitResult>,
) -> PlanningResult {
    let total_tx_mva: f64 = project
        .branches
        .iter()
        .filter(|b| b.in_service)
        .map(|b| b.rating_mva)
        .fold(0.0_f64, |acc, v| acc.max(v))
        .max(10.0);

    let total_load_mw = lf.map(|r| r.total_load_mw).unwrap_or(5.0);
    let max_ik_ka = sc
        .and_then(|s| s.buses.iter().map(|b| b.ik_3ph_ka).reduce(f64::max))
        .unwrap_or(15.0);

    // Data Center Site Screening
    let dc_available_mw = (total_tx_mva * 0.88 - total_load_mw).max(0.0);
    let dc_n1_firm_mw = dc_available_mw * 0.72;
    let dc_score_raw = 60.0 + (dc_available_mw / 2.0).min(25.0) + if max_ik_ka >= 8.0 { 12.0 } else { 4.0 };
    let dc_suitability_score = dc_score_raw.clamp(25.0, 99.0) as u32;
    let dc_rating = if dc_suitability_score >= 85 {
        "Tier IV Ready"
    } else if dc_suitability_score >= 70 {
        "Tier III Suitable"
    } else {
        "Upgrades Required"
    }
    .to_string();

    // BESS Preliminary & Grid-Forming STATCOM (Supercapacitor) Sizing
    let peak_ref = total_load_mw.max(2.0);
    let bess_power_mw = (peak_ref * 0.25).max(0.5);
    let bess_energy_mwh = bess_power_mw * 2.0; // 2-hour duration
    let bess_q_mvar = bess_power_mw * 0.65;
    let statcom_mva = (peak_ref * 0.35).max(1.0);
    let supercap_mj = statcom_mva * 2.4; // inertia / FFR energy reserve

    // Export Availability (N-0 / N-1 cable capacity estimate)
    let export_capacity_mw = total_tx_mva * 0.92;
    let load_ratio = (total_load_mw / export_capacity_mw.max(1.0)).clamp(0.1, 1.2);
    let export_availability_pct = (99.4 - (load_ratio - 0.7).max(0.0) * 6.5).clamp(88.0, 99.8);
    let curtailment_mwh_yr = (export_capacity_mw * 8760.0 * (100.0 - export_availability_pct) / 100.0 * 0.35).max(0.0);

    PlanningResult {
        dc_available_mw,
        dc_n1_firm_mw,
        dc_suitability_score,
        dc_rating,
        dc_pue_est: 1.28,
        bess_power_mw,
        bess_energy_mwh,
        bess_q_mvar,
        statcom_mva,
        supercap_mj,
        export_capacity_mw,
        export_availability_pct,
        curtailment_mwh_yr,
    }
}
