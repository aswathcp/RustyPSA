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

/// Compute IEC 60909 voltage factor `c` (or IEEE pre-fault factor) for a bus.
pub fn bus_c_factor(project: &Project, nominal_kv: f64) -> f64 {
    let scp = &project.settings.short_circuit;
    match (project.settings.standard, scp.case) {
        (rustypsa_core::Standard::IEC, rustypsa_core::ShortCircuitCase::Maximum) => {
            if nominal_kv <= 1.0 {
                if scp.lv_tolerance_pct >= 9.0 { 1.10 } else { 1.05 }
            } else {
                1.10
            }
        }
        (rustypsa_core::Standard::IEC, rustypsa_core::ShortCircuitCase::Minimum) => {
            if nominal_kv <= 1.0 { 0.95 } else { 1.00 }
        }
        (rustypsa_core::Standard::IEEE, rustypsa_core::ShortCircuitCase::Maximum) => 1.05,
        (rustypsa_core::Standard::IEEE, rustypsa_core::ShortCircuitCase::Minimum) => 0.95,
    }
}

/// Build sequence admittance matrix (Y1, Y2, or Y0) for Short Circuit & Motor Starting studies.
/// Adds source admittances from utility grids, synchronous generators, and induction motors.
pub fn build_sequence_ybus(
    project: &Project,
    index: &NetworkIndex,
    seq: Sequence,
) -> Result<Vec<Complex64>, SolverError> {
    build_sequence_ybus_inner(project, index, seq, true)
}

/// Build positive-sequence admittance matrix WITHOUT IEC `c`, `K_T`, or `K_G` correction factors.
/// Used by IEEE 1584-2018 arc flash calculations for bolted 3-phase fault current.
pub fn build_bolted_y1(project: &Project, index: &NetworkIndex) -> Result<Vec<Complex64>, SolverError> {
    build_sequence_ybus_inner(project, index, Sequence::Positive, false)
}

fn build_sequence_ybus_inner(
    project: &Project,
    index: &NetworkIndex,
    seq: Sequence,
    apply_iec_factors: bool,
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
        // Never couple DC buses into AC sequence admittance matrices
        if project.buses[i].system == rustypsa_core::BusSystem::DC
            || project.buses[j].system == rustypsa_core::BusSystem::DC
        {
            continue;
        }
        let mut z = match seq {
            Sequence::Positive | Sequence::Negative => Complex64::new(br.r_pu, br.x_pu),
            Sequence::Zero => Complex64::new(br.r0_pu.max(br.r_pu), br.x0_pu.max(br.x_pu * 0.85)),
        };
        // IEC 60909 Eq. (12b) impedance correction factor K_T for network transformers:
        // K_T = 0.95 * c_max / (1 + 0.6 * x_T), where c_max is for the LV voltage level.
        if apply_iec_factors
            && project.settings.standard == rustypsa_core::Standard::IEC
            && br.kind == rustypsa_core::BranchKind::Transformer
        {
            let lv_kv = project.buses[i].nominal_kv.min(project.buses[j].nominal_kv);
            let c_max_t = if lv_kv <= 1.0 && project.settings.short_circuit.lv_tolerance_pct < 9.0 {
                1.05
            } else {
                1.10
            };
            let x_t_own = (br.x_pu * br.rating_mva / base_mva).clamp(0.01, 0.30);
            let k_t = (0.95 * c_max_t) / (1.0 + 0.6 * x_t_own);
            z *= k_t;
        }
        if z.norm() < 1e-12 {
            continue;
        }
        let y_s = Complex64::new(1.0, 0.0) / z;
        // Model transformer vector-group zero-sequence connections & neutral earthing impedance
        // (IEC 60909 / symmetrical components: 3*Zn enters the zero-sequence path).
        if matches!(seq, Sequence::Zero) && br.kind == rustypsa_core::BranchKind::Transformer {
            let vg = br.vector_group.to_uppercase();
            let hv_grounded = vg.starts_with("YN");
            let lv_grounded = vg.contains("YN") && !vg.starts_with("YN")
                || vg.starts_with("YN") && vg[2..].contains("YN");
            let has_delta_hv = vg.starts_with('D');
            let has_delta_lv = vg.contains('D') && !vg.starts_with('D');

            // Convert neutral earthing impedance Zn (Ω) on the grounded winding to pu
            let zn_ohm = Complex64::new(br.neutral_r_ohm.max(0.0), br.neutral_x_ohm.max(0.0));
            let grounded_kv = if hv_grounded && !lv_grounded {
                project.buses[i].nominal_kv
            } else {
                project.buses[j].nominal_kv
            };
            let z_base_n = (grounded_kv.max(0.05) * grounded_kv.max(0.05)) / base_mva;
            let z_total0 = z + zn_ohm * (3.0 / z_base_n);
            let y_s0 = Complex64::new(1.0, 0.0) / z_total0;

            if hv_grounded && lv_grounded {
                // YNyn: zero-sequence passes directly between i and j
                y[i * n + i] += y_s0;
                y[j * n + j] += y_s0;
                y[i * n + j] -= y_s0;
                y[j * n + i] -= y_s0;
            } else if hv_grounded && has_delta_lv {
                // YNd: shunt to ground on HV side only (blocked to LV)
                y[i * n + i] += y_s0;
            } else if has_delta_hv && lv_grounded {
                // Dyn: shunt to ground on LV side only (blocked to HV)
                y[j * n + j] += y_s0;
            } else if hv_grounded {
                y[i * n + i] += y_s0;
            } else if lv_grounded {
                y[j * n + j] += y_s0;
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
        if project.buses[i].system == rustypsa_core::BusSystem::DC {
            continue;
        }
        let z_pu = if g.is_utility_grid && g.sc_mva > 1e-3 {
            // IEC 60909 Eq. (10): Z_Q = c * U_n^2 / S_k'' => z_Q = c * S_base / S_k''
            // Applying c consistently ensures S_k'' = 1000 MVA at 132 kV gives 4.374 kA.
            let c_scale = if apply_iec_factors && project.settings.standard == rustypsa_core::Standard::IEC {
                bus_c_factor(project, project.buses[i].nominal_kv)
            } else {
                1.0
            };
            let z_mag = (c_scale * base_mva) / g.sc_mva;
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
            let k_g = if apply_iec_factors && project.settings.standard == rustypsa_core::Standard::IEC {
                let c_max = if project.buses[i].nominal_kv > 1.0 { 1.10 } else { 1.05 };
                let sin_phi_rg = (1.0 - (0.85_f64).powi(2)).sqrt(); // typical rated PF = 0.85
                c_max / (1.0 + g.x_d_pp_pu.max(0.01) * sin_phi_rg)
            } else {
                1.0
            };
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

    // Induction motor subtransient contribution (positive & negative seq only;
    // excluded for IEC 60909 minimum short-circuit case per IEC 60909-0 §4.2).
    let include_motors = !(apply_iec_factors
        && project.settings.standard == rustypsa_core::Standard::IEC
        && project.settings.short_circuit.case == rustypsa_core::ShortCircuitCase::Minimum);
    if include_motors && !matches!(seq, Sequence::Zero) {
        for m in &project.motors {
            if !m.in_service {
                continue;
            }
            let i = index.idx(m.bus_id)?;
            if project.buses[i].system == rustypsa_core::BusSystem::DC {
                continue;
            }
            let mva = m.rated_mva().max(1e-4);
            let x_m_on_own = 1.0 / m.lrc_multiplier.max(1.0);
            let x_pu = x_m_on_own * (base_mva / mva);
            let r_pu = x_pu * m.rx_ratio.max(0.01);
            y[i * n + i] += Complex64::new(1.0, 0.0) / Complex64::new(r_pu, x_pu);
        }
    }

    // Tiny grounding shunt on DC or isolated AC buses (e.g., behind an open breaker/coupler)
    // in Y1/Y2 so the matrix stays invertible and isolated buses report ~0 kA fault current.
    if !matches!(seq, Sequence::Zero) {
        for (i, _bus) in project.buses.iter().enumerate() {
            if y[i * n + i].norm() < 1e-10 {
                y[i * n + i] += Complex64::new(1e-6, 0.0);
            }
        }
    }

    // Tiny grounding conductance on every bus in zero sequence so unearthed islands
    // (e.g., GTG-1 off or all-Dd0 transformers) remain strictly invertible without
    // distorting grounded fault currents.
    if matches!(seq, Sequence::Zero) {
        for i in 0..n {
            y[i * n + i] += Complex64::new(1e-8, 0.0);
        }
    }

    Ok(y)
}
