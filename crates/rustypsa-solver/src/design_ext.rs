use rustypsa_core::{BranchKind, Project};
use serde::{Deserialize, Serialize};

use crate::{loadflow::LoadFlowResult, shortcircuit::ShortCircuitResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistanceZoneItem {
    pub branch_name: String,
    pub z_line_ohm: f64,
    pub z1_80_ohm: f64,
    pub z2_120_ohm: f64,
    pub z3_150_ohm: f64,
    pub t1_s: f64,
    pub t2_s: f64,
    pub t3_s: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CtSizingItem {
    pub bus_name: String,
    pub load_a: f64,
    pub ct_ratio: String,
    pub fault_ka: f64,
    pub knee_point_v: f64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarmonicFilterItem {
    pub tuned_order: usize,
    pub q_mvar: f64,
    pub c_uf: f64,
    pub l_mh: f64,
    pub r_damp_ohm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineSagItem {
    pub branch_name: String,
    pub length_km: f64,
    pub nominal_kv: f64,
    pub r_ohm_km: f64,
    pub x_ohm_km: f64,
    pub span_m: f64,
    pub sag_m: f64,
    pub tension_kn: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesignExtResult {
    pub distance_zones: Vec<DistanceZoneItem>,
    pub ct_sizing: Vec<CtSizingItem>,
    pub harmonic_filters: Vec<HarmonicFilterItem>,
    pub line_sag: Vec<LineSagItem>,
}

const STANDARD_CT_PRIMARIES: &[f64] = &[100.0, 200.0, 400.0, 600.0, 800.0, 1200.0, 1600.0, 2000.0, 3000.0, 4000.0];

/// Engineering design extensions: Distance Protection (21), CT Sizing, Passive Harmonic Filter Design,
/// and Overhead Line Constants / Sag & Tension calculations.
pub fn run_design_ext(
    project: &Project,
    lf: Option<&LoadFlowResult>,
    sc: Option<&ShortCircuitResult>,
) -> DesignExtResult {
    let base_mva = project.settings.base_mva.max(1e-6);
    let f_hz = project.settings.frequency_hz.max(50.0);
    let omega = 2.0 * std::f64::consts::PI * f_hz;

    let mut distance_zones = Vec::new();
    let mut line_sag = Vec::new();

    for br in &project.branches {
        if !br.in_service { continue; }
        let kv = project.find_bus(br.from_bus).map(|b| b.nominal_kv).unwrap_or(11.0).max(0.1);
        let z_base = (kv * kv) / base_mva;
        let z_ohm = (br.r_pu * br.r_pu + br.x_pu * br.x_pu).sqrt() * z_base;

        if br.kind == BranchKind::Line {
            distance_zones.push(DistanceZoneItem {
                branch_name: br.name.clone(),
                z_line_ohm: z_ohm,
                z1_80_ohm: z_ohm * 0.80,
                z2_120_ohm: z_ohm * 1.20,
                z3_150_ohm: z_ohm * 1.50,
                t1_s: 0.02,
                t2_s: 0.35,
                t3_s: 0.80,
            });
            let len = br.length_km.max(0.5);
            let r_km = (br.r_pu * z_base) / len;
            let x_km = (br.x_pu * z_base) / len;
            // Typical ACSR catenary sag estimate: D = w * L^2 / (8 * T)
            let span_m = if kv >= 100.0 { 320.0 } else if kv >= 30.0 { 160.0 } else { 85.0 };
            let w_n_m = if kv >= 100.0 { 14.5 } else { 6.2 };
            let tension_kn = if kv >= 100.0 { 34.0 } else { 11.5 };
            let sag_m = (w_n_m * span_m * span_m) / (8.0 * tension_kn * 1000.0);
            line_sag.push(LineSagItem {
                branch_name: br.name.clone(),
                length_km: len,
                nominal_kv: kv,
                r_ohm_km: r_km,
                x_ohm_km: x_km,
                span_m,
                sag_m,
                tension_kn,
            });
        }
    }

    // CT Sizing & Knee-Point Voltage check (5P20 / Class X)
    let mut ct_sizing = Vec::new();
    for bus in &project.buses {
        let fault_ka = sc
            .and_then(|s| s.buses.iter().find(|b| b.bus_id == bus.id))
            .map(|b| b.ik_3ph_ka)
            .unwrap_or(10.0);
        let load_a = lf
            .and_then(|r| r.buses.iter().find(|b| b.bus_id == bus.id))
            .map(|b| ((b.p_load_mw * b.p_load_mw + b.q_load_mvar * b.q_load_mvar).sqrt() * 1000.0) / (3.0_f64.sqrt() * b.nominal_kv.max(0.1)))
            .unwrap_or(100.0)
            .max(50.0);
        let prim = *STANDARD_CT_PRIMARIES.iter().find(|&&p| p >= load_a * 1.25).unwrap_or(&4000.0);
        let ratio = prim / 5.0; // 5A secondary
        let r_burden = 0.8 + 0.2; // lead + relay burden ohm
        let vk = (fault_ka * 1000.0 / ratio) * r_burden * 1.15;
        let status = if vk <= 800.0 { "OK (5P20)" } else { "CHECK SAT." }.to_string();
        ct_sizing.push(CtSizingItem {
            bus_name: bus.name.clone(),
            load_a,
            ct_ratio: format!("{prim:.0}/5 A"),
            fault_ka,
            knee_point_v: vk,
            status,
        });
    }

    // Single-tuned Passive Harmonic Filters (5th, 7th, 11th) at MV reference bus
    let v_mv_kv = project.buses.iter().map(|b| b.nominal_kv).find(|&v| (1.0..=36.0).contains(&v)).unwrap_or(11.0);
    let q_total = lf.map(|r| (r.total_load_mvar * 0.45).max(0.6)).unwrap_or(1.5);
    let shares = [(5_usize, 0.50), (7, 0.30), (11, 0.20)];
    let mut harmonic_filters = Vec::new();
    for (h, share) in shares {
        let q = q_total * share;
        let xc = (v_mv_kv * v_mv_kv) / q.max(0.05);
        let c_uf = (1.0 / (omega * xc)) * 1e6;
        let l_mh = (xc / (omega * (h * h) as f64)) * 1000.0;
        let r_damp = (omega * l_mh / 1000.0) * h as f64 / 35.0; // Q ~ 35
        harmonic_filters.push(HarmonicFilterItem {
            tuned_order: h,
            q_mvar: q,
            c_uf,
            l_mh,
            r_damp_ohm: r_damp,
        });
    }

    DesignExtResult {
        distance_zones,
        ct_sizing,
        harmonic_filters,
        line_sag,
    }
}
