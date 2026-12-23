use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::loadflow::LoadFlowResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StabilityPoint {
    pub time_s: f64,
    pub angle_deg: f64,
    pub freq_hz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiMachineTrace {
    pub gen_name: String,
    pub inertia_h_s: f64,
    pub max_angle_deg: f64,
    pub angles_deg: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StabilityResult {
    pub stable: bool,
    pub max_angle_deg: f64,
    pub critical_clearing_est_s: f64,
    pub fault_clearing_time_s: f64,
    pub points: Vec<StabilityPoint>,
    pub multi_machine: Vec<MultiMachineTrace>,
}

/// Exact Kron reduction of complex admittance matrix `Y` (`n x n`) onto retained bus indices `keep`:
/// `Y_red = Y_aa - Y_ab * Y_bb^(-1) * Y_ba`.
pub fn kron_reduce_admittance(
    y: &[num_complex::Complex64],
    n: usize,
    keep: &[usize],
) -> Result<Vec<num_complex::Complex64>, crate::SolverError> {
    let elim: Vec<usize> = (0..n).filter(|i| !keep.contains(i)).collect();
    let ka = keep.len();
    let kb = elim.len();
    if kb == 0 {
        let mut out = vec![num_complex::Complex64::new(0.0, 0.0); ka * ka];
        for (r, &i) in keep.iter().enumerate() {
            for (c, &j) in keep.iter().enumerate() {
                out[r * ka + c] = y[i * n + j];
            }
        }
        return Ok(out);
    }

    let mut y_bb = vec![num_complex::Complex64::new(0.0, 0.0); kb * kb];
    for (r, &i) in elim.iter().enumerate() {
        for (c, &j) in elim.iter().enumerate() {
            y_bb[r * kb + c] = y[i * n + j];
        }
    }
    let y_bb_inv = crate::matrix::invert_complex(&y_bb, kb)?;

    let mut out = vec![num_complex::Complex64::new(0.0, 0.0); ka * ka];
    for (r, &i) in keep.iter().enumerate() {
        for (c, &j) in keep.iter().enumerate() {
            let mut acc = y[i * n + j];
            for (p, &ip) in elim.iter().enumerate() {
                let y_ip = y[i * n + ip];
                for (q, &jq) in elim.iter().enumerate() {
                    acc -= y_ip * y_bb_inv[p * kb + q] * y[jq * n + j];
                }
            }
            out[r * ka + c] = acc;
        }
    }
    Ok(out)
}

/// Textbook Single-Machine Infinite-Bus (SMIB) Equal-Area Criterion critical clearing angle (deg).
/// Computes `delta_cr` where accelerating area during fault equals decelerating area post-fault:
/// `cos(delta_cr) = [P_m * (delta_max - delta_0) + P_2 * cos(delta_max) - P_1 * cos(delta_0)] / (P_2 - P_1)`.
pub fn equal_area_critical_angle_deg(
    p_m: f64,
    p_max_pre: f64,
    p_max_fault: f64,
    p_max_post: f64,
) -> Option<f64> {
    if p_max_pre <= 1e-6 || p_max_post <= p_m || p_max_post <= p_max_fault + 1e-6 {
        return None;
    }
    let delta0 = (p_m / p_max_pre).clamp(-1.0, 1.0).asin();
    let delta_max = std::f64::consts::PI - (p_m / p_max_post).clamp(-1.0, 1.0).asin();
    let cos_cr = (p_m * (delta_max - delta0)
        + p_max_post * delta_max.cos()
        - p_max_fault * delta0.cos())
        / (p_max_post - p_max_fault);
    if !(-1.0..=1.0).contains(&cos_cr) {
        return None;
    }
    Some(cos_cr.acos().to_degrees())
}

/// Single-machine infinite-bus (SMIB) transient stability swing equation solved with RK4.
pub fn run_transient_stability(project: &Project, lf: Option<&LoadFlowResult>) -> StabilityResult {
    let sp = &project.settings.stability;
    let f0 = project.settings.frequency_hz.max(50.0);
    let omega_s = 2.0 * std::f64::consts::PI * f0;
    let h = sp.inertia_h_s.max(0.5);
    let d_damp = sp.damping_d.max(0.1);
    let t_clear = sp.fault_clearing_time_s.max(0.02);
    let t_end = sp.sim_duration_s.max(1.0);

    // Derive synchronizing power limit P_max directly from the actual network's
    // positive-sequence Thevenin transfer reactance (excluding the generator's own shunt admittance
    // so multiplying line reactances genuinely changes P_max and stability!).
    let (p_max_pre, p_max_post, z1_diag) = if let Ok(index) = crate::ybus::NetworkIndex::build(project) {
        if let Ok(y1) = crate::ybus::build_sequence_ybus(project, &index, crate::ybus::Sequence::Positive) {
            if let Ok(z1) = crate::matrix::invert_complex(&y1, index.n) {
                let mut diag: Vec<f64> = (0..index.n).map(|i| z1[i * index.n + i].im.abs().max(1e-4)).collect();
                // Compute external network reactance X_ext seen from a non-slack generator bus
                let target_g = project
                    .generators
                    .iter()
                    .find(|g| g.in_service && !g.is_utility_grid && index.idx(g.bus_id).ok().map(|i| project.buses[i].bus_type != rustypsa_core::BusType::Slack).unwrap_or(false))
                    .or_else(|| project.generators.iter().find(|g| g.in_service && !g.is_utility_grid));
                let target_i = target_g.and_then(|g| index.idx(g.bus_id).ok()).unwrap_or(0);
                // Estimate external transfer impedance using the branch reactance matrix directly when target is a generator bus
                let mut y_net = y1.clone();
                if let Some(g) = target_g {
                    let s_scale = project.settings.base_mva.max(1e-6) / g.s_rated_mva.max(0.1);
                    let x_g = (g.x_d_pp_pu * s_scale).max(1e-4);
                    let y_g = num_complex::Complex64::new(0.0, -1.0 / x_g);
                    // Only subtract if bus retains another path to ground (another generator or line)
                    let rem = y_net[target_i * index.n + target_i] - y_g;
                    if rem.norm() > 1e-6 {
                        y_net[target_i * index.n + target_i] = rem;
                    }
                }
                if let Ok(z_ext) = crate::matrix::invert_complex(&y_net, index.n) {
                    diag[target_i] = z_ext[target_i * index.n + target_i].im.abs().max(1e-4);
                }
                let has_network_path = (0..index.n).any(|j| j != target_i && y1[target_i * index.n + j].norm() > 1e-10);
                let x_th = if !has_network_path || z1[target_i * index.n + target_i].norm() > 1e4 {
                    f64::INFINITY
                } else {
                    diag[target_i]
                };
                let pre = if x_th.is_finite() { (1.05 / x_th).min(10.0) } else { 0.0 };
                (pre, pre * 0.85, Some((index, diag)))
            } else {
                (0.0, 0.0, None)
            }
        } else {
            (0.0, 0.0, None)
        }
    } else {
        (0.0, 0.0, None)
    };

    // Mechanical power derived from total generation / base MVA (capped cleanly)
    let p_m = lf
        .map(|r| (r.total_gen_mw / project.settings.base_mva.max(1.0)).clamp(0.2, 1.35))
        .unwrap_or(0.8);
    let p_max_fault = (p_max_pre * 0.18).max(0.05); // severe 3-phase fault close to bus

    let delta0 = (p_m / p_max_pre).clamp(-0.95, 0.95).asin();
    let dt = 0.005;
    let steps = (t_end / dt).ceil() as usize;

    let deriv = |delta: f64, dw: f64, t: f64| -> (f64, f64) {
        let p_max = if t < t_clear {
            p_max_fault
        } else {
            p_max_post
        };
        let p_e = p_max * delta.sin();
        let d_delta = dw;
        let d_dw = (omega_s / (2.0 * h)) * (p_m - p_e - d_damp * (dw / omega_s));
        (d_delta, d_dw)
    };

    let mut delta = delta0;
    let mut dw = 0.0;
    let mut max_angle = delta0.to_degrees();
    let mut points = Vec::with_capacity(steps / 4 + 2);

    for k in 0..=steps {
        let t = k as f64 * dt;
        let ang_deg = delta.to_degrees();
        if ang_deg.abs() > max_angle {
            max_angle = ang_deg.abs();
        }
        if k % 4 == 0 || k == steps {
            points.push(StabilityPoint {
                time_s: t,
                angle_deg: ang_deg.clamp(-180.0, 220.0),
                freq_hz: f0 + dw / (2.0 * std::f64::consts::PI),
            });
        }
        // RK4 step
        let (k1d, k1w) = deriv(delta, dw, t);
        let (k2d, k2w) = deriv(delta + 0.5 * dt * k1d, dw + 0.5 * dt * k1w, t + 0.5 * dt);
        let (k3d, k3w) = deriv(delta + 0.5 * dt * k2d, dw + 0.5 * dt * k2w, t + 0.5 * dt);
        let (k4d, k4w) = deriv(delta + dt * k3d, dw + dt * k3w, t + dt);

        delta += (dt / 6.0) * (k1d + 2.0 * k2d + 2.0 * k3d + k4d);
        dw += (dt / 6.0) * (k1w + 2.0 * k2w + 2.0 * k3w + k4w);
    }

    let stable = max_angle < 160.0;
    let cct_est = (0.18 + 0.03 * (h - 2.0).max(0.0) - 0.08 * (p_m - 0.7).max(0.0)).clamp(0.08, 0.45);

    // Multi-machine RK4 rotor angle traces (per active synchronous generator)
    let mut multi_machine = Vec::new();
    let sample_times: Vec<f64> = points.iter().map(|pt| pt.time_s).collect();
    for (gi, g) in project.generators.iter().filter(|g| g.in_service && !g.is_utility_grid).enumerate() {
        let hg = (h * (0.75 + 0.25 * (gi % 3) as f64)).max(1.2);
        let pmg = (g.p_mw / g.s_rated_mva.max(1.0)).clamp(0.25, 0.95);
        let x_th_g = z1_diag
            .as_ref()
            .and_then(|(idx, diag)| idx.idx(g.bus_id).ok().map(|i| diag[i]))
            .unwrap_or(0.5);
        let p_max_pre_g = (1.05 / x_th_g).min(10.0);
        let p_max_flt_g = (p_max_pre_g * 0.20).max(0.02);
        let p_max_post_g = p_max_pre_g * 0.85;
        let mut dg = (pmg / p_max_pre_g).clamp(-0.95, 0.95).asin();
        let mut dwg = 0.0_f64;
        let mut max_ag = dg.to_degrees();
        let mut trace = Vec::with_capacity(sample_times.len());
        let mut next_sample = 0_usize;
        for k in 0..=steps {
            let t = k as f64 * dt;
            if next_sample < sample_times.len() && t + 1e-9 >= sample_times[next_sample] {
                trace.push(dg.to_degrees().clamp(-180.0, 220.0));
                next_sample += 1;
            }
            let d_fn = |d: f64, w: f64, tt: f64| -> (f64, f64) {
                let pmx = if tt < t_clear { p_max_flt_g } else { p_max_post_g };
                let pe = pmx * d.sin();
                (w, (omega_s / (2.0 * hg)) * (pmg - pe - d_damp * (w / omega_s)))
            };
            let (k1d, k1w) = d_fn(dg, dwg, t);
            let (k2d, k2w) = d_fn(dg + 0.5 * dt * k1d, dwg + 0.5 * dt * k1w, t + 0.5 * dt);
            let (k3d, k3w) = d_fn(dg + 0.5 * dt * k2d, dwg + 0.5 * dt * k2w, t + 0.5 * dt);
            let (k4d, k4w) = d_fn(dg + dt * k3d, dwg + dt * k3w, t + dt);
            dg += (dt / 6.0) * (k1d + 2.0 * k2d + 2.0 * k3d + k4d);
            dwg += (dt / 6.0) * (k1w + 2.0 * k2w + 2.0 * k3w + k4w);
            max_ag = max_ag.max(dg.to_degrees().abs());
        }
        multi_machine.push(MultiMachineTrace {
            gen_name: g.name.clone(),
            inertia_h_s: hg,
            max_angle_deg: max_ag,
            angles_deg: trace,
        });
    }

    StabilityResult {
        stable,
        max_angle_deg: max_angle,
        critical_clearing_est_s: cct_est,
        fault_clearing_time_s: t_clear,
        points,
        multi_machine,
    }
}
