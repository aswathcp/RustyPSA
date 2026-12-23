use num_complex::Complex64;
use rustypsa_core::{ElementId, Project};
use serde::{Deserialize, Serialize};

use crate::{
    loadflow::LoadFlowResult,
    matrix::{invert_complex, invert_complex_diag_sparse},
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

/// IEEE 519 harmonic distortion with true frequency-dependent `Y(h)` admittance matrix scan.
/// Models series skin-effect (`R * sqrt(h)`), inductive reactance (`j * h * X`),
/// and shunt capacitive susceptance (`j * h * B`) to capture real network resonance!
pub fn run_harmonics(project: &Project, lf: Option<&LoadFlowResult>) -> Result<HarmonicsResult, SolverError> {
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let base_mva = project.settings.base_mva.max(1e-6);

    // Precompute true harmonic driving-point impedance Z_hh for each harmonic order h
    let mut z_diag_by_h: Vec<(usize, f64, Vec<Complex64>)> = Vec::with_capacity(HARMONIC_ORDERS.len());
    for &(h, frac) in HARMONIC_ORDERS {
        let hf = h as f64;
        let sqrt_h = hf.sqrt();
        let mut yh = vec![Complex64::new(0.0, 0.0); n * n];
        for (i, bus) in project.buses.iter().enumerate() {
            if bus.shunt_b_mvar.abs() > 1e-12 {
                // Capacitive susceptance scales linearly with frequency h
                yh[i * n + i] += Complex64::new(0.0, (bus.shunt_b_mvar / base_mva) * hf);
            }
        }
        for br in &project.branches {
            if !br.in_service {
                continue;
            }
            let i = index.idx(br.from_bus)?;
            let j = index.idx(br.to_bus)?;
            if project.buses[i].system == rustypsa_core::BusSystem::DC
                || project.buses[j].system == rustypsa_core::BusSystem::DC
            {
                continue;
            }
            let z_h = Complex64::new(br.r_pu * sqrt_h, br.x_pu * hf);
            if z_h.norm() < 1e-12 {
                continue;
            }
            let y_s = Complex64::new(1.0, 0.0) / z_h;
            let y_sh = Complex64::new(0.0, br.b_pu * 0.5 * hf);
            yh[i * n + i] += y_s + y_sh;
            yh[j * n + j] += y_s + y_sh;
            yh[i * n + j] -= y_s;
            yh[j * n + i] -= y_s;
        }
        // Add harmonic-scaled generator/grid source admittances
        for g in &project.generators {
            if !g.in_service {
                continue;
            }
            let i = index.idx(g.bus_id)?;
            let (r_g, x_g) = if g.is_utility_grid && g.sc_mva > 1e-3 {
                let z_mag = base_mva / g.sc_mva;
                let xr = 1.0 / g.rx_ratio.max(0.01);
                let xv = z_mag * xr / (1.0 + xr * xr).sqrt();
                (xv * g.rx_ratio, xv)
            } else {
                let s_scale = base_mva / g.s_rated_mva.max(0.1);
                let xv = g.x_d_pp_pu * s_scale;
                (xv * g.rx_ratio, xv.max(1e-5))
            };
            let z_gh = Complex64::new(r_g * sqrt_h, x_g * hf);
            if z_gh.norm() > 1e-12 {
                yh[i * n + i] += Complex64::new(1.0, 0.0) / z_gh;
            }
        }
        // Keep decoupled DC buses non-singular
        for i in 0..n {
            if yh[i * n + i].norm() < 1e-10 {
                yh[i * n + i] = Complex64::new(1.0, 1.0);
            }
        }
        let inv_diag = |mat: &[Complex64]| -> Result<Vec<Complex64>, SolverError> {
            if n >= 40 {
                invert_complex_diag_sparse(mat, n)
            } else {
                invert_complex(mat, n).map(|zh| (0..n).map(|i| zh[i * n + i]).collect())
            }
        };
        let z_diag = match inv_diag(&yh) {
            Ok(zd) => zd,
            Err(_) => {
                // Fallback to scaled positive-sequence Y1 diagonal if singular at resonance
                let y1 = build_sequence_ybus(project, &index, Sequence::Positive)?;
                let zd1 = inv_diag(&y1)?;
                zd1.into_iter().map(|z| Complex64::new(z.re * sqrt_h, z.im * hf)).collect()
            }
        };
        z_diag_by_h.push((h, frac, z_diag));
    }

    let mut buses = Vec::with_capacity(n);
    for (i, bus) in project.buses.iter().enumerate() {
        let bus_loads: Vec<_> = project
            .loads
            .iter()
            .filter(|l| l.in_service && l.bus_id == bus.id)
            .collect();
        let has_custom = bus_loads.iter().any(|l| !l.harmonic_spectrum.is_empty());

        let p_load = lf
            .and_then(|r| r.buses.iter().find(|b| b.bus_id == bus.id))
            .map(|b| b.p_load_mw)
            .unwrap_or(0.5);
        let i_fund_pu = (p_load.max(0.05) / base_mva).min(5.0);

        let mut sum_v2 = 0.0;
        let mut sum_i2 = 0.0;
        let mut spectrum = Vec::with_capacity(HARMONIC_ORDERS.len());

        let nl_share = if bus.nominal_kv <= 1.0 {
            0.35
        } else if bus.nominal_kv <= 35.0 {
            0.22
        } else {
            0.10
        };

        for (h, frac, z_diag) in &z_diag_by_h {
            let z_h = z_diag[i];
            let i_h_pu = if has_custom {
                let mut sum_ih = 0.0_f64;
                for l in &bus_loads {
                    for &(ord, l_frac) in &l.harmonic_spectrum {
                        if ord == *h {
                            sum_ih += (l.p_mw.max(0.0) / base_mva) * l_frac;
                        }
                    }
                }
                sum_ih
            } else {
                i_fund_pu * nl_share * frac
            };
            let v_h_pct = (z_h.norm() * i_h_pu * 100.0).min(25.0);
            sum_v2 += v_h_pct * v_h_pct;
            if has_custom {
                if i_fund_pu > 1e-6 {
                    sum_i2 += ((i_h_pu / i_fund_pu) * 100.0).powi(2);
                }
            } else {
                sum_i2 += (nl_share * frac * 100.0).powi(2);
            }
            spectrum.push((*h, v_h_pct));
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
