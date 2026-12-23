use std::collections::HashMap;

use rustypsa_core::{BusSystem, BusType, ElementId, LoadModel, Project};
use serde::{Deserialize, Serialize};

use crate::{matrix::solve_real, SolverError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcBusResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub nominal_kv: f64,
    pub v_pu: f64,
    pub v_volts: f64,
    pub p_load_mw: f64,
    pub i_load_a: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcBranchResult {
    pub branch_id: ElementId,
    pub branch_name: String,
    pub from_name: String,
    pub to_name: String,
    pub p_from_mw: f64,
    pub i_a: f64,
    pub p_loss_mw: f64,
    pub loading_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DcLoadFlowResult {
    pub converged: bool,
    pub iterations: usize,
    pub total_load_mw: f64,
    pub total_loss_mw: f64,
    pub buses: Vec<DcBusResult>,
    pub branches: Vec<DcBranchResult>,
}

/// Pure resistive DC network load flow (`G * V = I`) for `BusSystem::DC` buses.
/// Supports constant-power (`I = P / V`), constant-current (`I = P`), and constant-impedance
/// (`G_L = P`) DC loads. DC buses with `BusType::Slack` or an attached in-service generator
/// are held at `v_set_pu`.
pub fn run_dc_load_flow(project: &Project) -> Result<DcLoadFlowResult, SolverError> {
    let dc_buses: Vec<&rustypsa_core::Bus> = project
        .buses
        .iter()
        .filter(|b| b.system == BusSystem::DC)
        .collect();
    let n = dc_buses.len();
    if n == 0 {
        return Ok(DcLoadFlowResult {
            converged: true,
            iterations: 0,
            total_load_mw: 0.0,
            total_loss_mw: 0.0,
            buses: Vec::new(),
            branches: Vec::new(),
        });
    }

    let base_mva = project.settings.base_mva.max(1e-6);
    let mut id_to_idx = HashMap::with_capacity(n);
    for (i, b) in dc_buses.iter().enumerate() {
        id_to_idx.insert(b.id, i);
    }

    // Build DC conductance matrix G (pu) using only in-service DC-to-DC branches
    let mut g_mat = vec![0.0; n * n];
    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let (Some(&i), Some(&j)) = (id_to_idx.get(&br.from_bus), id_to_idx.get(&br.to_bus)) else {
            continue;
        };
        let r = br.r_pu.max(1e-6);
        let g = 1.0 / r;
        g_mat[i * n + i] += g;
        g_mat[j * n + j] += g;
        g_mat[i * n + j] -= g;
        g_mat[j * n + i] -= g;
    }

    // Identify DC source/slack buses (Slack type or generator/rectifier attached)
    let mut is_slack: Vec<bool> = dc_buses.iter().map(|b| b.bus_type == BusType::Slack).collect();
    let mut v_pu: Vec<f64> = dc_buses.iter().map(|b| b.v_set_pu.max(0.5)).collect();
    for gen in &project.generators {
        if !gen.in_service {
            continue;
        }
        if let Some(&i) = id_to_idx.get(&gen.bus_id) {
            is_slack[i] = true;
            v_pu[i] = gen.v_set_pu.max(0.5);
        }
    }
    // If no explicit DC slack exists, hold the highest-voltage (or first) DC bus as reference
    if !is_slack.iter().any(|&s| s) {
        is_slack[0] = true;
    }

    // Gather ZIP DC loads
    let mut p_p = vec![0.0; n];
    let mut p_i = vec![0.0; n];
    let mut p_z = vec![0.0; n];
    for l in &project.loads {
        if !l.in_service {
            continue;
        }
        let Some(&i) = id_to_idx.get(&l.bus_id) else {
            continue;
        };
        match l.load_model {
            LoadModel::ConstantPower => p_p[i] += l.p_mw / base_mva,
            LoadModel::ConstantCurrent => p_i[i] += l.p_mw / base_mva,
            LoadModel::ConstantImpedance => {
                let g_l = l.p_mw / base_mva;
                p_z[i] += g_l;
                g_mat[i * n + i] += g_l;
            }
        }
    }

    let pq_indices: Vec<usize> = (0..n).filter(|&i| !is_slack[i]).collect();
    let m = pq_indices.len();
    let mut converged = true;
    let mut iterations = 0_usize;

    if m > 0 {
        let mut g_red = vec![0.0; m * m];
        for (r, &i) in pq_indices.iter().enumerate() {
            for (c, &j) in pq_indices.iter().enumerate() {
                g_red[r * m + c] = g_mat[i * n + j];
            }
            if g_red[r * m + r].abs() < 1e-12 {
                g_red[r * m + r] = 1e-6;
            }
        }

        converged = false;
        for it in 1..=50 {
            iterations = it;
            let mut rhs = vec![0.0; m];
            for (r, &i) in pq_indices.iter().enumerate() {
                let mut i_inj = -(p_p[i] / v_pu[i].max(0.1) + p_i[i]);
                for j in 0..n {
                    if is_slack[j] {
                        i_inj -= g_mat[i * n + j] * v_pu[j];
                    }
                }
                rhs[r] = i_inj;
            }
            let v_sol = solve_real(&g_red, &rhs, m)?;
            let mut max_dv = 0.0_f64;
            for (r, &i) in pq_indices.iter().enumerate() {
                let vn = v_sol[r].clamp(0.1, 2.0);
                max_dv = max_dv.max((vn - v_pu[i]).abs());
                v_pu[i] = vn;
            }
            if max_dv < 1e-9 {
                converged = true;
                break;
            }
        }
    }

    let mut total_load_mw = 0.0;
    let mut buses = Vec::with_capacity(n);
    for (i, b) in dc_buses.iter().enumerate() {
        let p_mw = (p_p[i] + p_i[i] * v_pu[i] + p_z[i] * v_pu[i] * v_pu[i]) * base_mva;
        let v_volts = v_pu[i] * b.nominal_kv * 1000.0;
        let i_load_a = if v_volts > 1.0 { (p_mw * 1e6) / v_volts } else { 0.0 };
        total_load_mw += p_mw;
        buses.push(DcBusResult {
            bus_id: b.id,
            bus_name: b.name.clone(),
            nominal_kv: b.nominal_kv,
            v_pu: v_pu[i],
            v_volts,
            p_load_mw: p_mw,
            i_load_a,
        });
    }

    let mut total_loss_mw = 0.0;
    let mut branches = Vec::new();
    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let (Some(&i), Some(&j)) = (id_to_idx.get(&br.from_bus), id_to_idx.get(&br.to_bus)) else {
            continue;
        };
        let r = br.r_pu.max(1e-6);
        let i_pu = (v_pu[i] - v_pu[j]) / r;
        let p_from_mw = v_pu[i] * i_pu * base_mva;
        let p_loss_mw = i_pu * i_pu * r * base_mva;
        let i_a = i_pu * (base_mva * 1000.0) / dc_buses[i].nominal_kv.max(0.001);
        let loading_pct = if br.rating_mva > 1e-6 {
            (p_from_mw.abs() / br.rating_mva) * 100.0
        } else {
            0.0
        };
        total_loss_mw += p_loss_mw;
        branches.push(DcBranchResult {
            branch_id: br.id,
            branch_name: br.name.clone(),
            from_name: dc_buses[i].name.clone(),
            to_name: dc_buses[j].name.clone(),
            p_from_mw,
            i_a,
            p_loss_mw,
            loading_pct,
        });
    }

    Ok(DcLoadFlowResult {
        converged,
        iterations,
        total_load_mw,
        total_loss_mw,
        buses,
        branches,
    })
}
