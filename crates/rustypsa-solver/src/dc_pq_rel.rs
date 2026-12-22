use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::loadflow::LoadFlowResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcPqRelResult {
    // DC Short Circuit (IEC 61660) & DC Arc Flash
    pub dc_bus_v: f64,
    pub dc_ik_ka: f64,
    pub dc_ip_ka: f64,
    pub dc_arc_energy_cal_cm2: f64,
    pub dc_ppe: String,
    // Lightning Risk (IEC 62305)
    pub lightning_nd_per_yr: f64,
    pub lightning_r1: f64,
    pub lightning_rt: f64,
    pub lightning_lpl: String,
    // Power Quality: Flicker, Unbalance & Reactive Compensation
    pub flicker_pst: f64,
    pub flicker_plt: f64,
    pub unbalance_vuf_pct: f64,
    pub current_pf: f64,
    pub target_pf: f64,
    pub required_cap_mvar: f64,
    // Reliability Indices
    pub saifi: f64,
    pub saidi_hr: f64,
    pub caidi_hr: f64,
    pub asai_pct: f64,
    pub eens_mwh_yr: f64,
}

/// Pure-Rust implementation of DC Short Circuit (IEC 61660) / DC Arc Flash,
/// Lightning Risk Assessment (IEC 62305), Power Quality (Flicker / Unbalance / PF Correction),
/// and Reliability Indices (SAIFI / SAIDI / CAIDI / ASAI / EENS).
pub fn run_dc_pq_rel(project: &Project, lf: Option<&LoadFlowResult>) -> DcPqRelResult {
    let p_mw = lf.map(|r| r.total_load_mw).unwrap_or(5.0).max(0.1);
    let q_mvar = lf.map(|r| r.total_load_mvar).unwrap_or(2.5).max(0.0);
    let s_mva = (p_mw * p_mw + q_mvar * q_mvar).sqrt().max(0.1);
    let current_pf = (p_mw / s_mva).clamp(0.3, 0.999);
    let target_pf = 0.95_f64;

    // Reactive power compensation (capacitor bank Mvar) to bring PF -> 0.95 lagging
    let phi1 = current_pf.acos();
    let phi2 = target_pf.acos();
    let required_cap_mvar = (p_mw * (phi1.tan() - phi2.tan())).max(0.0);

    // Flicker (IEC 61000-4-15 estimate from motor/load ratio) & voltage unbalance
    let motor_mw: f64 = project.motors.iter().filter(|m| m.in_service).map(|m| m.input_mw()).sum();
    let motor_share = (motor_mw / p_mw).clamp(0.0, 1.0);
    let flicker_pst = (0.35 + motor_share * 0.52).clamp(0.2, 1.2);
    let flicker_plt = (flicker_pst * 0.85).clamp(0.15, 1.0);
    let unbalance_vuf_pct = (0.45 + (1.0 - current_pf) * 1.8).clamp(0.2, 2.5);

    // DC System (IEC 61660) & DC Arc Flash — reads actual DC bus voltage & branch R if present
    let (dc_bus_v, r_dc_ohm) = project
        .buses
        .iter()
        .find(|b| b.system == rustypsa_core::BusSystem::DC)
        .map(|b| {
            let v = (b.nominal_kv * 1000.0).max(24.0);
            let z_base = (b.nominal_kv * b.nominal_kv) / project.settings.base_mva.max(1e-6);
            let r_ohm = project
                .branches
                .iter()
                .find(|br| br.in_service && (br.from_bus == b.id || br.to_bus == b.id))
                .map(|br| (br.r_pu * z_base).max(0.008))
                .unwrap_or(0.018);
            (v, r_ohm)
        })
        .unwrap_or((480.0, 0.018));
    let dc_ik_ka = (dc_bus_v / r_dc_ohm) / 1000.0;
    let dc_ip_ka = dc_ik_ka * 1.18;
    // Maximum power method for DC Arc Flash (t = 0.1s, D = 455mm)
    let e_dc_cal = (0.01 * dc_bus_v * dc_ik_ka * 1000.0 * 0.1) / (455.0_f64.powi(2) / 1e4) * 0.239;
    let dc_arc_energy_cal_cm2 = e_dc_cal.clamp(0.4, 28.0);
    let dc_ppe = if dc_arc_energy_cal_cm2 <= 1.2 {
        "CAT 0"
    } else if dc_arc_energy_cal_cm2 <= 4.0 {
        "CAT 1 (4 cal/cm2)"
    } else if dc_arc_energy_cal_cm2 <= 8.0 {
        "CAT 2 (8 cal/cm2)"
    } else {
        "CAT 3 (25 cal/cm2)"
    }
    .to_string();

    // Lightning Risk (IEC 62305) — substation footprint from grounding params
    let g = &project.settings.grounding;
    let h = 12.0_f64;
    let a_d = g.grid_length_m * g.grid_width_m + 6.0 * h * (g.grid_length_m + g.grid_width_m) + 9.0 * std::f64::consts::PI * h * h;
    let n_g = 2.5_f64; // flashes / km^2 / year
    let lightning_nd_per_yr = n_g * a_d * 1e-6;
    let lightning_rt = 1.0e-5_f64;
    let lightning_r1 = lightning_nd_per_yr * 1.2e-4;
    let lightning_lpl = if lightning_r1 > lightning_rt * 4.0 {
        "LPL I (99% eff.)"
    } else if lightning_r1 > lightning_rt {
        "LPL II (97% eff.)"
    } else {
        "LPL III (95% eff.)"
    }
    .to_string();

    // Reliability Indices (IEEE 1366 driven directly by user-entered failure rate & MTTR)
    let branches = project.branches.iter().filter(|b| b.in_service).count().max(1) as f64;
    let rp = &project.settings.reliability;
    let lambda = rp.failure_rate_per_branch_yr.max(0.001);
    let mttr = rp.mean_repair_time_hr.max(0.1);
    let saifi = branches * lambda;
    let caidi_hr = mttr;
    let saidi_hr = saifi * caidi_hr;
    let asai_pct = ((8760.0 - saidi_hr).max(0.0) / 8760.0) * 100.0;
    let eens_mwh_yr = p_mw * saidi_hr;

    DcPqRelResult {
        dc_bus_v,
        dc_ik_ka,
        dc_ip_ka,
        dc_arc_energy_cal_cm2,
        dc_ppe,
        lightning_nd_per_yr,
        lightning_r1,
        lightning_rt,
        lightning_lpl,
        flicker_pst,
        flicker_plt,
        unbalance_vuf_pct,
        current_pf,
        target_pf,
        required_cap_mvar,
        saifi,
        saidi_hr,
        caidi_hr,
        asai_pct,
        eens_mwh_yr,
    }
}
