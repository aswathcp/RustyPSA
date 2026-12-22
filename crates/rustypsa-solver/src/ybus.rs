use std::collections::HashMap;

use num_complex::Complex64;
use rustypsa_core::{ElementId, Project};

use crate::SolverError;

pub struct NetworkIndex {
    pub n: usize,
    pub id_to_idx: HashMap<ElementId, usize>,
}

impl NetworkIndex {
    pub fn build(project: &Project) -> Result<Self, SolverError> {
        if project.buses.is_empty() {
            return Err(SolverError::EmptyNetwork);
        }
        let mut id_to_idx = HashMap::with_capacity(project.buses.len());
        for (i, b) in project.buses.iter().enumerate() {
            id_to_idx.insert(b.id, i);
        }
        Ok(Self {
            n: project.buses.len(),
            id_to_idx,
        })
    }

    pub fn idx(&self, id: ElementId) -> Result<usize, SolverError> {
        self.id_to_idx
            .get(&id)
            .copied()
            .ok_or(SolverError::InvalidBusRef(id))
    }
}

/// Build positive-sequence bus admittance matrix Y-bus for Load Flow.
/// Includes transformer off-nominal tap ratio and phase shift, line pi-charging, and bus shunts.
pub fn build_ybus(project: &Project, index: &NetworkIndex) -> Result<Vec<Complex64>, SolverError> {
    let n = index.n;
    let mut y = vec![Complex64::new(0.0, 0.0); n * n];
    let base_mva = project.settings.base_mva.max(1e-6);

    for (i, bus) in project.buses.iter().enumerate() {
        if bus.shunt_b_mvar.abs() > 1e-12 {
            y[i * n + i] += Complex64::new(0.0, bus.shunt_b_mvar / base_mva);
        }
    }

    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let i = index.idx(br.from_bus)?;
        let j = index.idx(br.to_bus)?;
        // Separate AC and DC networks: do not couple BusSystem::DC buses into the AC Y-bus
        if project.buses[i].system == rustypsa_core::BusSystem::DC
            || project.buses[j].system == rustypsa_core::BusSystem::DC
        {
            continue;
        }
        let z = Complex64::new(br.r_pu, br.x_pu);
        if z.norm() < 1e-12 {
            continue;
        }
        let y_series = Complex64::new(1.0, 0.0) / z;
        let y_shunt = Complex64::new(0.0, br.b_pu * 0.5);

        let tap_mag = if br.tap_ratio.abs() > 1e-6 {
            br.tap_ratio
        } else {
            1.0
        };
        let theta = br.phase_shift_deg.to_radians();
        let a = Complex64::from_polar(tap_mag, theta);
        let a_conj = a.conj();

        y[i * n + i] += (y_series + y_shunt) / (a * a_conj);
        y[j * n + j] += y_series + y_shunt;
        y[i * n + j] -= y_series / a_conj;
        y[j * n + i] -= y_series / a;
    }

    Ok(y)
}

#[derive(Clone, Copy)]
pub enum Sequence {
    Positive,
    Negative,
    Zero,
}

/// Build sequence admittance matrix (Y1, Y2, or Y0) for Short Circuit & Motor Starting studies.
/// Adds source admittances from utility grids, synchronous generators, and induction motors.
pub fn build_sequence_ybus(
    project: &Project,
    index: &NetworkIndex,
    seq: Sequence,
) -> Result<Vec<Complex64>, SolverError> {
    let n = index.n;
    let mut y = vec![Complex64::new(0.0, 0.0); n * n];
    let base_mva = project.settings.base_mva.max(1e-6);

    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let i = index.idx(br.from_bus)?;
        let j = index.idx(br.to_bus)?;
        let mut z = match seq {
            Sequence::Positive | Sequence::Negative => Complex64::new(br.r_pu, br.x_pu),
            Sequence::Zero => Complex64::new(br.r0_pu.max(br.r_pu), br.x0_pu.max(br.x_pu * 0.85)),
        };
        // IEC 60909 Eq. (12b) impedance correction factor K_T for network transformers
        if br.kind == rustypsa_core::BranchKind::Transformer {
            let x_t_own = (br.x_pu * br.rating_mva / base_mva).clamp(0.01, 0.30);
            let k_t = (0.95 * 1.10) / (1.0 + 0.6 * x_t_own);
            z *= k_t;
        }
        if z.norm() < 1e-12 {
            continue;
        }
        let y_s = Complex64::new(1.0, 0.0) / z;
        // Model transformer vector-group zero-sequence connections (IEC 60909 / symmetric components)
        if matches!(seq, Sequence::Zero) && br.kind == rustypsa_core::BranchKind::Transformer {
            let vg = br.vector_group.to_uppercase();
            let hv_grounded = vg.starts_with("YN");
            let lv_grounded = vg.contains("YN") && !vg.starts_with("YN")
                || vg.starts_with("YN") && vg[2..].contains("YN");
            let has_delta_hv = vg.starts_with('D');
            let has_delta_lv = vg.contains('D') && !vg.starts_with('D');

            if hv_grounded && lv_grounded {
                // YNyn: zero-sequence passes directly between i and j
                y[i * n + i] += y_s;
                y[j * n + j] += y_s;
                y[i * n + j] -= y_s;
                y[j * n + i] -= y_s;
            } else if hv_grounded && has_delta_lv {
                // YNd: shunt to ground on HV side only (blocked to LV)
                y[i * n + i] += y_s;
            } else if has_delta_hv && lv_grounded {
                // Dyn: shunt to ground on LV side only (blocked to HV)
                y[j * n + j] += y_s;
            } else if hv_grounded {
                y[i * n + i] += y_s;
            } else if lv_grounded {
                y[j * n + j] += y_s;
            }
            // Yy / Dd: completely open in zero sequence
        } else {
            y[i * n + i] += y_s;
            y[j * n + j] += y_s;
            y[i * n + j] -= y_s;
            y[j * n + i] -= y_s;
        }
    }

    // Add generator & utility grid subtransient / sequence admittances
    for g in &project.generators {
        if !g.in_service {
            continue;
        }
        let i = index.idx(g.bus_id)?;
        let z_pu = if g.is_utility_grid && g.sc_mva > 1e-3 {
            let z_mag = base_mva / g.sc_mva;
            let xr = 1.0 / g.rx_ratio.max(0.01);
            let x_val = z_mag * xr / (1.0 + xr * xr).sqrt();
            let r_val = x_val * g.rx_ratio;
            match seq {
                Sequence::Positive | Sequence::Negative => Complex64::new(r_val, x_val),
                Sequence::Zero => Complex64::new(r_val * 1.2, x_val * 1.35),
            }
        } else {
            let s_scale = base_mva / g.s_rated_mva.max(0.1);
            // IEC 60909 Eq. (18) generator impedance correction factor K_G
            let c_max = if project.buses[i].nominal_kv > 1.0 { 1.10 } else { 1.05 };
            let sin_phi_rg = (1.0 - (0.85_f64).powi(2)).sqrt(); // typical rated PF = 0.85
            let k_g = c_max / (1.0 + g.x_d_pp_pu.max(0.01) * sin_phi_rg);
            let x_seq = match seq {
                Sequence::Positive => g.x_d_pp_pu,
                Sequence::Negative => g.x2_pu,
                Sequence::Zero => g.x0_pu,
            } * s_scale * k_g;
            let r_seq = x_seq * g.rx_ratio;
            Complex64::new(r_seq, x_seq.max(1e-5))
        };
        y[i * n + i] += Complex64::new(1.0, 0.0) / z_pu;
    }

    // Induction motor subtransient contribution (positive & negative seq only)
    if !matches!(seq, Sequence::Zero) {
        for m in &project.motors {
            if !m.in_service {
                continue;
            }
            let i = index.idx(m.bus_id)?;
            let mva = m.rated_mva().max(1e-4);
            let x_m_on_own = 1.0 / m.lrc_multiplier.max(1.0);
            let x_pu = x_m_on_own * (base_mva / mva);
            let r_pu = x_pu * 0.12;
            y[i * n + i] += Complex64::new(1.0, 0.0) / Complex64::new(r_pu, x_pu);
        }
    }

    // Tiny grounding shunt on zero sequence to prevent floating islands
    if matches!(seq, Sequence::Zero) {
        for i in 0..n {
            if y[i * n + i].norm() < 1e-10 {
                y[i * n + i] += Complex64::new(1e-6, -1e-6);
            }
        }
    }

    Ok(y)
}
