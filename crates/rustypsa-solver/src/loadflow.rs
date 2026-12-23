use std::time::Instant;

use num_complex::Complex64;
use rustypsa_core::{BusType, ElementId, LoadFlowMethod, LoadModel, Project};
use serde::{Deserialize, Serialize};

use crate::{matrix::solve_real, ybus::{build_ybus, NetworkIndex}, SolverError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusFlowResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub bus_type: BusType,
    pub nominal_kv: f64,
    pub v_pu: f64,
    pub v_kv: f64,
    pub angle_deg: f64,
    pub p_gen_mw: f64,
    pub q_gen_mvar: f64,
    pub p_load_mw: f64,
    pub q_load_mvar: f64,
    pub violation: VoltageViolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoltageViolation {
    Normal,
    UnderVoltage,
    OverVoltage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchFlowResult {
    pub branch_id: ElementId,
    pub branch_name: String,
    pub from_bus_id: ElementId,
    pub to_bus_id: ElementId,
    pub from_name: String,
    pub to_name: String,
    pub p_from_mw: f64,
    pub q_from_mvar: f64,
    pub s_from_mva: f64,
    pub i_from_a: f64,
    pub p_loss_mw: f64,
    pub q_loss_mvar: f64,
    pub loading_pct: f64,
    pub overloaded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadFlowResult {
    pub method: LoadFlowMethod,
    pub converged: bool,
    pub iterations: usize,
    pub max_mismatch_pu: f64,
    pub solve_time_us: u128,
    pub total_gen_mw: f64,
    pub total_gen_mvar: f64,
    pub total_load_mw: f64,
    pub total_load_mvar: f64,
    pub total_loss_mw: f64,
    pub total_loss_mvar: f64,
    pub buses: Vec<BusFlowResult>,
    pub branches: Vec<BranchFlowResult>,
}

pub fn run_load_flow(project: &Project) -> Result<LoadFlowResult, SolverError> {
    let start = Instant::now();
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let base_mva = project.settings.base_mva.max(1e-6);
    let mut ybus = build_ybus(project, &index)?;

    // Determine slack bus
    let slack_idx = project
        .buses
        .iter()
        .position(|b| b.bus_type == BusType::Slack)
        .ok_or(SolverError::MissingSlackBus)?;

    // Effective bus types and scheduled P, Q, V
    // Decouple BusSystem::DC buses from AC NR/GS equations (held at v_set, angle 0).
    let mut bus_types: Vec<BusType> = project.buses.iter().map(|b| b.bus_type).collect();
    for (i, bt) in bus_types.iter_mut().enumerate() {
        if project.buses[i].system == rustypsa_core::BusSystem::DC {
            *bt = BusType::Slack;
        } else if i != slack_idx && *bt == BusType::Slack {
            *bt = BusType::PV;
        }
    }

    let mut p_gen_sched = vec![0.0; n];
    let mut q_gen_sched = vec![0.0; n];
    let mut q_min_bus = vec![0.0; n];
    let mut q_max_bus = vec![0.0; n];
    let mut has_q_lim = vec![false; n];
    let mut p_load_p = vec![0.0; n];
    let mut q_load_p = vec![0.0; n];
    let mut p_load_i = vec![0.0; n];
    let mut q_load_i = vec![0.0; n];
    let mut p_load_z = vec![0.0; n];
    let mut q_load_z = vec![0.0; n];
    let mut has_const_i = false;
    let mut v_mag: Vec<f64> = project.buses.iter().map(|b| b.v_set_pu.max(0.5)).collect();
    let mut theta: Vec<f64> = project.buses.iter().map(|b| b.angle_deg.to_radians()).collect();

    for g in &project.generators {
        if !g.in_service {
            continue;
        }
        let i = index.idx(g.bus_id)?;
        p_gen_sched[i] += g.p_mw;
        q_gen_sched[i] += g.q_mvar;
        if !g.is_utility_grid {
            q_min_bus[i] += g.q_min_mvar;
            q_max_bus[i] += g.q_max_mvar;
            has_q_lim[i] = true;
        }
        if bus_types[i] == BusType::Slack || bus_types[i] == BusType::PV {
            v_mag[i] = g.v_set_pu.max(0.5);
        }
    }
    for l in &project.loads {
        if !l.in_service {
            continue;
        }
        let i = index.idx(l.bus_id)?;
        match l.load_model {
            LoadModel::ConstantPower => {
                p_load_p[i] += l.p_mw;
                q_load_p[i] += l.q_mvar;
            }
            LoadModel::ConstantCurrent => {
                p_load_i[i] += l.p_mw;
                q_load_i[i] += l.q_mvar;
                has_const_i = true;
            }
            LoadModel::ConstantImpedance => {
                p_load_z[i] += l.p_mw;
                q_load_z[i] += l.q_mvar;
                // Exact shunt admittance at nominal voltage V = 1.0 pu:
                // S_Z = V^2 * conj(Y_Z) => Y_Z = (P_Z - j Q_Z) / S_base
                ybus[i * n + i] += Complex64::new(l.p_mw / base_mva, -l.q_mvar / base_mva);
            }
        }
    }
    for m in &project.motors {
        if !m.in_service {
            continue;
        }
        let i = index.idx(m.bus_id)?;
        p_load_p[i] += m.input_mw();
        q_load_p[i] += m.input_mvar();
    }

    let mut q_spec_gen_override: Vec<Option<f64>> = vec![None; n];
    let mut p_spec: Vec<f64> = (0..n)
        .map(|i| (p_gen_sched[i] - (p_load_p[i] + p_load_i[i] * v_mag[i])) / base_mva)
        .collect();
    let mut q_spec: Vec<f64> = (0..n)
        .map(|i| (q_gen_sched[i] - (q_load_p[i] + q_load_i[i] * v_mag[i])) / base_mva)
        .collect();

    let tol = project.settings.lf_tolerance.max(1e-10);
    let max_iter = project.settings.lf_max_iter.max(1);

    // Outer loop enforcing generator reactive power limits (PV -> PQ switching)
    // and updating constant-current ZIP load injections until self-consistent.
    let mut converged = false;
    let mut iterations = 0_usize;
    let mut max_mismatch_pu = 0.0_f64;
    let outer_limit = if has_const_i { 25 } else { 8 };
    for _q_pass in 0..outer_limit {
        let v_prev = if has_const_i { v_mag.clone() } else { Vec::new() };
        let (conv, it, mm) = match project.settings.load_flow_method {
            LoadFlowMethod::NewtonRaphson => solve_nr(&ybus, &bus_types, &p_spec, &q_spec, &mut v_mag, &mut theta, tol, max_iter)?,
            LoadFlowMethod::GaussSeidel => solve_gs(&ybus, &bus_types, &p_spec, &q_spec, &mut v_mag, &mut theta, tol, max_iter)?,
        };
        converged = conv;
        iterations += it;
        max_mismatch_pu = mm;
        if !converged {
            break;
        }
        // Check Q limits on PV buses
        let v_tmp: Vec<Complex64> = (0..n).map(|i| Complex64::from_polar(v_mag[i], theta[i])).collect();
        let mut switched = false;
        for i in 0..n {
            if bus_types[i] != BusType::PV || !has_q_lim[i] {
                continue;
            }
            if q_max_bus[i] <= q_min_bus[i] {
                continue;
            }
            let mut i_inj = Complex64::new(0.0, 0.0);
            for j in 0..n {
                i_inj += ybus[i * n + j] * v_tmp[j];
            }
            let q_load_actual = q_load_p[i] + q_load_i[i] * v_mag[i] + q_load_z[i] * v_mag[i] * v_mag[i];
            let q_gen = (v_tmp[i] * i_inj.conj() * base_mva).im + q_load_actual;
            if q_gen > q_max_bus[i] + 1e-4 {
                bus_types[i] = BusType::PQ;
                q_spec_gen_override[i] = Some(q_max_bus[i]);
                switched = true;
            } else if q_gen < q_min_bus[i] - 1e-4 {
                bus_types[i] = BusType::PQ;
                q_spec_gen_override[i] = Some(q_min_bus[i]);
                switched = true;
            }
        }
        let mut zip_delta = 0.0_f64;
        if has_const_i {
            for i in 0..n {
                if p_load_i[i].abs() > 0.0 || q_load_i[i].abs() > 0.0 {
                    zip_delta = zip_delta.max((v_mag[i] - v_prev[i]).abs());
                }
            }
        }
        if switched || (has_const_i && zip_delta > tol.min(1e-7)) {
            for i in 0..n {
                let qg = q_spec_gen_override[i].unwrap_or(q_gen_sched[i]);
                p_spec[i] = (p_gen_sched[i] - (p_load_p[i] + p_load_i[i] * v_mag[i])) / base_mva;
                q_spec[i] = (qg - (q_load_p[i] + q_load_i[i] * v_mag[i])) / base_mva;
            }
        } else {
            break;
        }
    }

    // Recompute exact complex bus voltages and injections
    let v_c: Vec<Complex64> = (0..n)
        .map(|i| Complex64::from_polar(v_mag[i], theta[i]))
        .collect();

    let mut bus_results = Vec::with_capacity(n);
    let mut total_gen_mw = 0.0;
    let mut total_gen_mvar = 0.0;
    let mut total_load_mw = 0.0;
    let mut total_load_mvar = 0.0;

    for i in 0..n {
        let mut i_inj = Complex64::new(0.0, 0.0);
        for j in 0..n {
            i_inj += ybus[i * n + j] * v_c[j];
        }
        let p_load_actual = p_load_p[i] + p_load_i[i] * v_mag[i] + p_load_z[i] * v_mag[i] * v_mag[i];
        let q_load_actual = q_load_p[i] + q_load_i[i] * v_mag[i] + q_load_z[i] * v_mag[i] * v_mag[i];
        let s_inj = v_c[i] * i_inj.conj() * base_mva;
        let p_gen = s_inj.re + p_load_actual;
        let q_gen = s_inj.im + q_load_actual;

        total_gen_mw += p_gen;
        total_gen_mvar += q_gen;
        total_load_mw += p_load_actual;
        total_load_mvar += q_load_actual;

        let violation = if v_mag[i] < project.settings.min_voltage_pu {
            VoltageViolation::UnderVoltage
        } else if v_mag[i] > project.settings.max_voltage_pu {
            VoltageViolation::OverVoltage
        } else {
            VoltageViolation::Normal
        };

        let bus = &project.buses[i];
        bus_results.push(BusFlowResult {
            bus_id: bus.id,
            bus_name: bus.name.clone(),
            bus_type: bus.bus_type,
            nominal_kv: bus.nominal_kv,
            v_pu: v_mag[i],
            v_kv: v_mag[i] * bus.nominal_kv,
            angle_deg: theta[i].to_degrees(),
            p_gen_mw: p_gen,
            q_gen_mvar: q_gen,
            p_load_mw: p_load_actual,
            q_load_mvar: q_load_actual,
            violation,
        });
    }

    // Branch flows and losses
    let mut branch_results = Vec::with_capacity(project.branches.len());
    let mut total_loss_mw = 0.0;
    let mut total_loss_mvar = 0.0;

    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let i = index.idx(br.from_bus)?;
        let j = index.idx(br.to_bus)?;
        // Separate AC and DC networks: do not calculate AC flows/losses on DC branches
        if project.buses[i].system == rustypsa_core::BusSystem::DC
            || project.buses[j].system == rustypsa_core::BusSystem::DC
        {
            continue;
        }
        let z = Complex64::new(br.r_pu, br.x_pu);
        if z.norm() < 1e-12 {
            continue;
        }
        let y_s = Complex64::new(1.0, 0.0) / z;
        let y_sh = Complex64::new(0.0, br.b_pu * 0.5);
        let tap = if br.tap_ratio.abs() > 1e-6 { br.tap_ratio } else { 1.0 };
        let a = Complex64::from_polar(tap, br.phase_shift_deg.to_radians());

        let i_ij = (v_c[i] / a - v_c[j]) * y_s / a.conj() + (v_c[i] / (a * a.conj())) * y_sh;
        let i_ji = (v_c[j] - v_c[i] / a) * y_s + v_c[j] * y_sh;

        let s_ij = v_c[i] * i_ij.conj() * base_mva;
        let s_ji = v_c[j] * i_ji.conj() * base_mva;
        let loss = s_ij + s_ji;
        total_loss_mw += loss.re;
        total_loss_mvar += loss.im;

        let s_from = s_ij.norm();
        let s_to = s_ji.norm();
        let v_from_kv = project.buses[i].nominal_kv.max(0.001);
        let v_to_kv = project.buses[j].nominal_kv.max(0.001);
        let sqrt3 = 3.0_f64.sqrt();
        let i_from_a = (s_from * 1000.0) / (sqrt3 * v_from_kv * v_mag[i].max(0.01));
        let i_to_a = (s_to * 1000.0) / (sqrt3 * v_to_kv * v_mag[j].max(0.01));
        // Current-based loading % = max(I_from / I_rated_from, I_to / I_rated_to) * 100
        // Matches IEC/IEEE thermal ampacity physics and pandapower/Electrisim.
        let loading_pct = if br.rating_mva > 1e-6 {
            let i_rated_from = (br.rating_mva * 1000.0) / (sqrt3 * v_from_kv);
            let i_rated_to = (br.rating_mva * 1000.0) / (sqrt3 * v_to_kv);
            (i_from_a / i_rated_from).max(i_to_a / i_rated_to) * 100.0
        } else {
            0.0
        };

        branch_results.push(BranchFlowResult {
            branch_id: br.id,
            branch_name: br.name.clone(),
            from_bus_id: br.from_bus,
            to_bus_id: br.to_bus,
            from_name: project.buses[i].name.clone(),
            to_name: project.buses[j].name.clone(),
            p_from_mw: s_ij.re,
            q_from_mvar: s_ij.im,
            s_from_mva: s_from,
            i_from_a,
            p_loss_mw: loss.re,
            q_loss_mvar: loss.im,
            loading_pct,
            overloaded: loading_pct > 100.0,
        });
    }

    Ok(LoadFlowResult {
        method: project.settings.load_flow_method,
        converged,
        iterations,
        max_mismatch_pu,
        solve_time_us: start.elapsed().as_micros(),
        total_gen_mw,
        total_gen_mvar,
        total_load_mw,
        total_load_mvar,
        total_loss_mw,
        total_loss_mvar,
        buses: bus_results,
        branches: branch_results,
    })
}

fn solve_nr(
    ybus: &[Complex64],
    bus_types: &[BusType],
    p_spec: &[f64],
    q_spec: &[f64],
    v: &mut [f64],
    th: &mut [f64],
    tol: f64,
    max_iter: usize,
) -> Result<(bool, usize, f64), SolverError> {
    let n = bus_types.len();
    let p_indices: Vec<usize> = (0..n).filter(|&i| bus_types[i] != BusType::Slack).collect();
    let q_indices: Vec<usize> = (0..n).filter(|&i| bus_types[i] == BusType::PQ).collect();
    let np = p_indices.len();
    let nq = q_indices.len();
    let dim = np + nq;
    if dim == 0 {
        return Ok((true, 0, 0.0));
    }

    // Build sparse nonzero adjacency lists once so mismatch evaluations skip zero Y-bus entries
    let adj: Vec<Vec<(usize, Complex64)>> = (0..n)
        .map(|i| {
            (0..n)
                .filter_map(|j| {
                    let y = ybus[i * n + j];
                    if y.norm() > 1e-14 { Some((j, y)) } else { None }
                })
                .collect()
        })
        .collect();

    let mut last_mis = f64::MAX;
    for iter in 1..=max_iter {
        let mut p_calc = vec![0.0; n];
        let mut q_calc = vec![0.0; n];
        for i in 0..n {
            let mut ps = 0.0;
            let mut qs = 0.0;
            for &(j, y) in &adj[i] {
                let dth = th[i] - th[j];
                ps += v[j] * (y.re * dth.cos() + y.im * dth.sin());
                qs += v[j] * (y.re * dth.sin() - y.im * dth.cos());
            }
            p_calc[i] = v[i] * ps;
            q_calc[i] = v[i] * qs;
        }

        let mut mismatch = vec![0.0; dim];
        let mut max_mis = 0.0_f64;
        for (row, &i) in p_indices.iter().enumerate() {
            let dp = p_spec[i] - p_calc[i];
            mismatch[row] = dp;
            max_mis = max_mis.max(dp.abs());
        }
        for (row, &i) in q_indices.iter().enumerate() {
            let dq = q_spec[i] - q_calc[i];
            mismatch[np + row] = dq;
            max_mis = max_mis.max(dq.abs());
        }
        last_mis = max_mis;
        if max_mis < tol {
            return Ok((true, iter, max_mis));
        }

        // Use faer sparse LU with partial pivoting for larger grids (dim >= 40),
        // assembling ONLY nonzero Jacobian entries directly from `adj[i]`!
        let delta = if dim >= 40 {
            let mut p_pos = vec![usize::MAX; n];
            let mut q_pos = vec![usize::MAX; n];
            for (r, &i) in p_indices.iter().enumerate() { p_pos[i] = r; }
            for (r, &i) in q_indices.iter().enumerate() { q_pos[i] = r; }

            let mut triplets = Vec::with_capacity(dim * 8);
            for (r, &i) in p_indices.iter().enumerate() {
                let b_ii = ybus[i * n + i].im;
                let g_ii = ybus[i * n + i].re;
                triplets.push((r, r, -q_calc[i] - b_ii * v[i] * v[i]));
                if q_pos[i] != usize::MAX {
                    triplets.push((r, np + q_pos[i], (p_calc[i] / v[i].max(1e-6)) + g_ii * v[i]));
                }
                for &(j, y) in &adj[i] {
                    if j == i { continue; }
                    let dth = th[i] - th[j];
                    let (sd, cd) = dth.sin_cos();
                    let cp = p_pos[j];
                    if cp != usize::MAX {
                        triplets.push((r, cp, v[i] * v[j] * (y.re * sd - y.im * cd)));
                    }
                    let cq = q_pos[j];
                    if cq != usize::MAX {
                        triplets.push((r, np + cq, v[i] * (y.re * cd + y.im * sd)));
                    }
                }
            }
            for (r, &i) in q_indices.iter().enumerate() {
                let b_ii = ybus[i * n + i].im;
                let g_ii = ybus[i * n + i].re;
                if p_pos[i] != usize::MAX {
                    triplets.push((np + r, p_pos[i], p_calc[i] - g_ii * v[i] * v[i]));
                }
                triplets.push((np + r, np + r, (q_calc[i] / v[i].max(1e-6)) - b_ii * v[i]));
                for &(j, y) in &adj[i] {
                    if j == i { continue; }
                    let dth = th[i] - th[j];
                    let (sd, cd) = dth.sin_cos();
                    let cp = p_pos[j];
                    if cp != usize::MAX {
                        triplets.push((np + r, cp, -v[i] * v[j] * (y.re * cd + y.im * sd)));
                    }
                    let cq = q_pos[j];
                    if cq != usize::MAX {
                        triplets.push((np + r, np + cq, v[i] * (y.re * sd - y.im * cd)));
                    }
                }
            }
            crate::matrix::solve_real_sparse(&triplets, &mismatch, dim)?
        } else {
            // Fast dense path for small grids (< 22 buses)
            let mut jac = vec![0.0; dim * dim];
            for (r, &i) in p_indices.iter().enumerate() {
                for (c, &j) in p_indices.iter().enumerate() {
                    if i == j {
                        let b_ii = ybus[i * n + i].im;
                        jac[r * dim + c] = -q_calc[i] - b_ii * v[i] * v[i];
                    } else {
                        let y = ybus[i * n + j];
                        let dth = th[i] - th[j];
                        jac[r * dim + c] = v[i] * v[j] * (y.re * dth.sin() - y.im * dth.cos());
                    }
                }
                for (c, &j) in q_indices.iter().enumerate() {
                    if i == j {
                        let g_ii = ybus[i * n + i].re;
                        jac[r * dim + np + c] = (p_calc[i] / v[i].max(1e-6)) + g_ii * v[i];
                    } else {
                        let y = ybus[i * n + j];
                        let dth = th[i] - th[j];
                        jac[r * dim + np + c] = v[i] * (y.re * dth.cos() + y.im * dth.sin());
                    }
                }
            }
            for (r, &i) in q_indices.iter().enumerate() {
                for (c, &j) in p_indices.iter().enumerate() {
                    if i == j {
                        let g_ii = ybus[i * n + i].re;
                        jac[(np + r) * dim + c] = p_calc[i] - g_ii * v[i] * v[i];
                    } else {
                        let y = ybus[i * n + j];
                        let dth = th[i] - th[j];
                        jac[(np + r) * dim + c] = -v[i] * v[j] * (y.re * dth.cos() + y.im * dth.sin());
                    }
                }
                for (c, &j) in q_indices.iter().enumerate() {
                    if i == j {
                        let b_ii = ybus[i * n + i].im;
                        jac[(np + r) * dim + np + c] = (q_calc[i] / v[i].max(1e-6)) - b_ii * v[i];
                    } else {
                        let y = ybus[i * n + j];
                        let dth = th[i] - th[j];
                        jac[(np + r) * dim + np + c] = v[i] * (y.re * dth.sin() - y.im * dth.cos());
                    }
                }
            }
            solve_real(&jac, &mismatch, dim)?
        };
        for (r, &i) in p_indices.iter().enumerate() {
            th[i] += delta[r].clamp(-0.5, 0.5);
        }
        for (r, &i) in q_indices.iter().enumerate() {
            v[i] = (v[i] + delta[np + r].clamp(-0.25, 0.25)).clamp(0.4, 1.6);
        }
    }

    Ok((false, max_iter, last_mis))
}

fn solve_gs(
    ybus: &[Complex64],
    bus_types: &[BusType],
    p_spec: &[f64],
    q_spec: &[f64],
    v: &mut [f64],
    th: &mut [f64],
    tol: f64,
    max_iter: usize,
) -> Result<(bool, usize, f64), SolverError> {
    let n = bus_types.len();
    let alpha = 1.6;
    let mut vc: Vec<Complex64> = (0..n).map(|i| Complex64::from_polar(v[i], th[i])).collect();
    let max_gs_iter = max_iter.max(200);
    let mut last_mis = f64::MAX;

    for iter in 1..=max_gs_iter {
        let mut max_dv = 0.0_f64;
        for i in 0..n {
            if bus_types[i] == BusType::Slack {
                continue;
            }
            let y_ii = ybus[i * n + i];
            if y_ii.norm() < 1e-12 {
                continue;
            }
            let mut sum = Complex64::new(0.0, 0.0);
            for j in 0..n {
                if j != i {
                    sum += ybus[i * n + j] * vc[j];
                }
            }

            let q_use = if bus_types[i] == BusType::PV {
                let mut i_calc = Complex64::new(0.0, 0.0);
                for j in 0..n {
                    i_calc += ybus[i * n + j] * vc[j];
                }
                (vc[i] * i_calc.conj()).im
            } else {
                q_spec[i]
            };

            let s_spec = Complex64::new(p_spec[i], -q_use);
            let v_new = (s_spec / vc[i].conj() - sum) / y_ii;
            let mut v_acc = vc[i] + (v_new - vc[i]) * alpha;
            if bus_types[i] == BusType::PV {
                let target_mag = v[i];
                let ang = v_acc.arg();
                v_acc = Complex64::from_polar(target_mag, ang);
            }
            max_dv = max_dv.max((v_acc - vc[i]).norm());
            vc[i] = v_acc;
        }
        last_mis = max_dv;
        if max_dv < tol {
            for i in 0..n {
                v[i] = vc[i].norm();
                th[i] = vc[i].arg();
            }
            return Ok((true, iter, max_dv));
        }
    }

    for i in 0..n {
        v[i] = vc[i].norm();
        th[i] = vc[i].arg();
    }
    Ok((false, max_gs_iter, last_mis))
}

/// Adjust a transformer's tap ratio (`tap_ratio` clamped to `[0.85, 1.15]` in `0.00625` steps)
/// to regulate `target_bus_id` voltage toward `target_v_pu`. Returns the chosen tap ratio.
pub fn adjust_oltc_tap(
    project: &mut Project,
    branch_id: ElementId,
    target_bus_id: ElementId,
    target_v_pu: f64,
) -> Result<f64, SolverError> {
    let mut best_tap = 1.0_f64;
    if let Some(br) = project.branches.iter().find(|b| b.id == branch_id) {
        best_tap = br.tap_ratio;
    }
    for _step in 0..8 {
        let lf = run_load_flow(project)?;
        let Some(bus) = lf.buses.iter().find(|b| b.bus_id == target_bus_id) else {
            break;
        };
        let err = target_v_pu - bus.v_pu;
        if err.abs() < 0.005 {
            break;
        }
        // Standard IEEE/IEC model: lowering HV/LV tap ratio raises LV bus voltage
        let raw_step = (-err).clamp(-0.05, 0.05);
        let quantized = (raw_step / 0.00625).round() * 0.00625;
        let next_tap = (best_tap + quantized).clamp(0.85, 1.15);
        if (next_tap - best_tap).abs() < 1e-6 {
            break;
        }
        best_tap = next_tap;
        if let Some(br) = project.branches.iter_mut().find(|b| b.id == branch_id) {
            br.tap_ratio = best_tap;
        }
    }
    Ok(best_tap)
}
