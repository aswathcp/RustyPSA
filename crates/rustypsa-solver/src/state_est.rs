use rustypsa_core::{BusType, ElementId, Project};
use serde::{Deserialize, Serialize};

use crate::{
    matrix::solve_real,
    ybus::{build_ybus, NetworkIndex},
    SolverError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeasurementKind {
    VoltageMagPu,
    ActiveInjPu,
    ReactiveInjPu,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateMeasurement {
    pub bus_id: ElementId,
    pub kind: MeasurementKind,
    pub value: f64,
    pub sigma: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WlsBusEstimate {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub v_pu: f64,
    pub angle_deg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WlsEstimateResult {
    pub converged: bool,
    pub iterations: usize,
    /// Weighted sum of squared residuals `J(x) = sum(((z_i - h_i(x)) / sigma_i)^2)`.
    pub j_objective: f64,
    pub max_abs_residual: f64,
    pub residuals: Vec<f64>,
    pub buses: Vec<WlsBusEstimate>,
}

/// Real Weighted Least Squares (WLS) AC state estimation solved via Gauss-Newton
/// normal equations: `(H^T W H) dx = H^T W (z - h(x))`.
/// State vector `x` contains angles `theta_i` for non-reference buses and voltage
/// magnitudes `V_i` for all buses.
pub fn run_wls_state_estimation(
    project: &Project,
    measurements: &[StateMeasurement],
) -> Result<WlsEstimateResult, SolverError> {
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let ybus = build_ybus(project, &index)?;

    let ref_idx = project
        .buses
        .iter()
        .position(|b| b.bus_type == BusType::Slack)
        .unwrap_or(0);
    let ang_buses: Vec<usize> = (0..n).filter(|&i| i != ref_idx).collect();
    let n_ang = ang_buses.len();
    let nx = n_ang + n;

    if measurements.len() < nx {
        return Err(SolverError::NoData(format!(
            "WLS needs at least {nx} measurements, got {}",
            measurements.len()
        )));
    }

    let mut v = vec![1.0_f64; n];
    let mut th = vec![0.0_f64; n];
    let eval_h = |vv: &[f64], tt: &[f64]| -> Result<Vec<f64>, SolverError> {
        let mut h = Vec::with_capacity(measurements.len());
        for m in measurements {
            let i = index.idx(m.bus_id)?;
            let val = match m.kind {
                MeasurementKind::VoltageMagPu => vv[i],
                MeasurementKind::ActiveInjPu => {
                    let mut p = 0.0;
                    for j in 0..n {
                        let y = ybus[i * n + j];
                        let dth = tt[i] - tt[j];
                        p += vv[j] * (y.re * dth.cos() + y.im * dth.sin());
                    }
                    vv[i] * p
                }
                MeasurementKind::ReactiveInjPu => {
                    let mut q = 0.0;
                    for j in 0..n {
                        let y = ybus[i * n + j];
                        let dth = tt[i] - tt[j];
                        q += vv[j] * (y.re * dth.sin() - y.im * dth.cos());
                    }
                    vv[i] * q
                }
            };
            h.push(val);
        }
        Ok(h)
    };

    let eps = 1e-6_f64;
    let m_len = measurements.len();
    let mut converged = false;
    let mut iterations = 0_usize;

    for it in 1..=25 {
        iterations = it;
        let h0 = eval_h(&v, &th)?;
        let mut r = vec![0.0; m_len];
        for k in 0..m_len {
            r[k] = measurements[k].value - h0[k];
        }

        // Numerical Jacobian H (m_len x nx)
        let mut h_jac = vec![0.0; m_len * nx];
        for (col, &bi) in ang_buses.iter().enumerate() {
            th[bi] += eps;
            let hp = eval_h(&v, &th)?;
            th[bi] -= eps;
            for k in 0..m_len {
                h_jac[k * nx + col] = (hp[k] - h0[k]) / eps;
            }
        }
        for bi in 0..n {
            let col = n_ang + bi;
            v[bi] += eps;
            let hp = eval_h(&v, &th)?;
            v[bi] -= eps;
            for k in 0..m_len {
                h_jac[k * nx + col] = (hp[k] - h0[k]) / eps;
            }
        }

        // Gain matrix G = H^T W H and RHS = H^T W r
        let mut g_mat = vec![0.0; nx * nx];
        let mut rhs = vec![0.0; nx];
        for k in 0..m_len {
            let sig = measurements[k].sigma.max(1e-5);
            let w = 1.0 / (sig * sig);
            for a in 0..nx {
                let ha = h_jac[k * nx + a];
                rhs[a] += ha * w * r[k];
                for b in 0..nx {
                    g_mat[a * nx + b] += ha * w * h_jac[k * nx + b];
                }
            }
        }
        for a in 0..nx {
            if g_mat[a * nx + a].abs() < 1e-12 {
                g_mat[a * nx + a] = 1e-9;
            }
        }

        let dx = solve_real(&g_mat, &rhs, nx)?;
        let mut max_dx = 0.0_f64;
        for (col, &bi) in ang_buses.iter().enumerate() {
            let step = dx[col].clamp(-0.5, 0.5);
            th[bi] += step;
            max_dx = max_dx.max(step.abs());
        }
        for bi in 0..n {
            let step = dx[n_ang + bi].clamp(-0.25, 0.25);
            v[bi] = (v[bi] + step).clamp(0.4, 1.5);
            max_dx = max_dx.max(step.abs());
        }
        if max_dx < 1e-6 {
            converged = true;
            break;
        }
    }

    let h_final = eval_h(&v, &th)?;
    let mut residuals = Vec::with_capacity(m_len);
    let mut j_obj = 0.0;
    let mut max_abs_r = 0.0_f64;
    for k in 0..m_len {
        let rk = measurements[k].value - h_final[k];
        let sig = measurements[k].sigma.max(1e-5);
        j_obj += (rk / sig) * (rk / sig);
        max_abs_r = max_abs_r.max(rk.abs());
        residuals.push(rk);
    }

    let buses = project
        .buses
        .iter()
        .enumerate()
        .map(|(i, b)| WlsBusEstimate {
            bus_id: b.id,
            bus_name: b.name.clone(),
            v_pu: v[i],
            angle_deg: th[i].to_degrees(),
        })
        .collect();

    Ok(WlsEstimateResult {
        converged,
        iterations,
        j_objective: j_obj,
        max_abs_residual: max_abs_r,
        residuals,
        buses,
    })
}
