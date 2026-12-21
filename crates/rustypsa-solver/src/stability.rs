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
pub struct StabilityResult {
    pub stable: bool,
    pub max_angle_deg: f64,
    pub critical_clearing_est_s: f64,
    pub fault_clearing_time_s: f64,
    pub points: Vec<StabilityPoint>,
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

    // Mechanical power derived from total generation / base MVA (capped cleanly)
    let p_m = lf
        .map(|r| (r.total_gen_mw / project.settings.base_mva.max(1.0)).clamp(0.2, 1.35))
        .unwrap_or(0.8);
    let p_max_pre = 1.95;
    let p_max_fault = 0.35; // severe 3-phase fault close to bus
    let p_max_post = 1.65;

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

    StabilityResult {
        stable,
        max_angle_deg: max_angle,
        critical_clearing_est_s: cct_est,
        fault_clearing_time_s: t_clear,
        points,
    }
}
