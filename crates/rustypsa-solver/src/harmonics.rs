use num_complex::Complex64;
use rustypsa_core::{ElementId, Project};
use serde::{Deserialize, Serialize};

use crate::{
    loadflow::LoadFlowResult,
    matrix::invert_complex,
    ybus::{build_sequence_ybus, NetworkIndex, Sequence},
    SolverError,
};

const HARMONIC_ORDERS: &[(usize, f64)] = &[
    // (order h, typical 6-pulse/mixed nonlinear load harmonic current fraction of fundamental)
    (3, 0.045),
    (5, 0.145),
    (7, 0.095),
    (11, 0.052),
    (13, 0.038),
    (17, 0.021),
    (19, 0.016),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusHarmonicResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub nominal_kv: f64,
    pub thd_v_pct: f64,
    pub thd_i_pct: f64,
    pub limit_thd_v_pct: f64,
    pub compliant: bool,
    /// (order, V_h % of fundamental)
    pub spectrum: Vec<(usize, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarmonicsResult {
    pub buses: Vec<BusHarmonicResult>,
}

/// IEEE 519 harmonic distortion & frequency-scaled impedance scan.
pub fn run_harmonics(project: &Project, lf: Option<&LoadFlowResult>) -> Result<HarmonicsResult, SolverError> {
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let base_mva = project.settings.base_mva.max(1e-6);

    let y1 = build_sequence_ybus(project, &index, Sequence::Positive)?;
    let z1 = invert_complex(&y1, n)?;

    let mut buses = Vec::with_capacity(n);
    for (i, bus) in project.buses.iter().enumerate() {
        let z_base = z1[i * n + i];
        let p_load = lf
            .and_then(|r| r.buses.iter().find(|b| b.bus_id == bus.id))
            .map(|b| b.p_load_mw)
            .unwrap_or(0.5);
        let i_fund_pu = (p_load.max(0.05) / base_mva).min(5.0);

        let mut sum_v2 = 0.0;
        let mut sum_i2 = 0.0;
        let mut spectrum = Vec::with_capacity(HARMONIC_ORDERS.len());

        // Approximate nonlinear load mix ratio
        let nl_share = if bus.nominal_kv <= 1.0 {
            0.35
        } else if bus.nominal_kv <= 35.0 {
            0.22
        } else {
            0.10
        };

        for &(h, frac) in HARMONIC_ORDERS {
            // Frequency-scaled driving point impedance Z(h) = R*sqrt(h) + j*h*X
            let z_h = Complex64::new(z_base.re * (h as f64).sqrt(), z_base.im * h as f64);
            let i_h_pu = i_fund_pu * nl_share * frac;
            let v_h_pct = (z_h.norm() * i_h_pu * 100.0).min(25.0);
            sum_v2 += v_h_pct * v_h_pct;
            sum_i2 += (nl_share * frac * 100.0).powi(2);
            spectrum.push((h, v_h_pct));
        }

        let thd_v_pct = sum_v2.sqrt();
        let thd_i_pct = sum_i2.sqrt();
        // IEEE 519-2022 voltage THD limits
        let limit_thd_v_pct = if bus.nominal_kv <= 1.0 {
            8.0
        } else if bus.nominal_kv <= 69.0 {
            5.0
        } else if bus.nominal_kv <= 161.0 {
            2.5
        } else {
            1.5
        };

        buses.push(BusHarmonicResult {
            bus_id: bus.id,
            bus_name: bus.name.clone(),
            nominal_kv: bus.nominal_kv,
            thd_v_pct,
            thd_i_pct,
            limit_thd_v_pct,
            compliant: thd_v_pct <= limit_thd_v_pct,
            spectrum,
        });
    }

    Ok(HarmonicsResult { buses })
}
