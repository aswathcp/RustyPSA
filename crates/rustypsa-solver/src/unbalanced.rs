use num_complex::Complex64;
use rustypsa_core::{BusSystem, BusType, ElementId, Project};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnbalancedBusResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub va_pu: f64,
    pub vb_pu: f64,
    pub vc_pu: f64,
    pub ang_a_deg: f64,
    pub ang_b_deg: f64,
    pub ang_c_deg: f64,
    /// Negative-sequence Voltage Unbalance Factor VUF = |V2| / |V1| (%).
    pub vuf_pct: f64,
    pub compliant_iec: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnbalancedLoadFlowResult {
    pub converged: bool,
    pub iterations: usize,
    pub max_vuf_pct: f64,
    pub buses: Vec<UnbalancedBusResult>,
}

/// True 3-phase phase-frame (a-b-c) load flow using symmetrical-component-consistent
/// 3x3 self/mutual branch impedance matrices:
///   Z_m = (Z_0 - Z_1) / 3,  Z_s = Z_1 + Z_m
/// so that for any balanced input the effective positive-sequence impedance is exactly `Z_1`.
pub fn run_unbalanced_load_flow(project: &Project) -> UnbalancedLoadFlowResult {
    run_unbalanced_load_flow_with_asym(project, [1.0, 1.0, 1.0])
}

/// Run 3-phase phase-frame load flow with explicit per-phase load scaling `[a, b, c]`.
pub fn run_unbalanced_load_flow_with_asym(
    project: &Project,
    asym: [f64; 3],
) -> UnbalancedLoadFlowResult {
    let n = project.buses.len();
    if n == 0 {
        return UnbalancedLoadFlowResult {
            converged: false,
            iterations: 0,
            max_vuf_pct: 0.0,
            buses: Vec::new(),
        };
    }

    let a_op = Complex64::from_polar(1.0, 120.0_f64.to_radians());
    let a2_op = a_op * a_op;
    let slack_idx = project
        .buses
        .iter()
        .position(|b| b.system == BusSystem::AC && b.bus_type == BusType::Slack)
        .unwrap_or(0);

    // Initialize balanced 3-phase voltages [Va, Vb, Vc] per bus
    let mut v: Vec<[Complex64; 3]> = project
        .buses
        .iter()
        .map(|b| {
            let vm = if b.bus_type == BusType::Slack || b.bus_type == BusType::PV {
                b.v_set_pu.clamp(0.85, 1.15)
            } else {
                1.0
            };
            [
                Complex64::new(vm, 0.0),
                Complex64::from_polar(vm, -120.0_f64.to_radians()),
                Complex64::from_polar(vm, 120.0_f64.to_radians()),
            ]
        })
        .collect();

    let mut bus_idx = std::collections::HashMap::new();
    for (i, b) in project.buses.iter().enumerate() {
        bus_idx.insert(b.id, i);
    }

    let base_mva = project.settings.base_mva.max(1e-6);

    // Store 3x3 diagonal and off-diagonal admittance blocks (including shunts & taps)
    let mut y_diag = vec![[[Complex64::new(0.0, 0.0); 3]; 3]; n];
    let mut y_off: Vec<Vec<(usize, [[Complex64; 3]; 3])>> = vec![Vec::new(); n];

    // Bus shunt capacitors/reactors
    for (i, b) in project.buses.iter().enumerate() {
        if b.system == BusSystem::DC {
            continue;
        }
        if b.shunt_b_mvar.abs() > 1e-12 {
            let y_sh = Complex64::new(0.0, b.shunt_b_mvar / base_mva);
            for ph in 0..3 {
                y_diag[i][ph][ph] += y_sh;
            }
        }
    }

    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let (Some(&f), Some(&t)) = (bus_idx.get(&br.from_bus), bus_idx.get(&br.to_bus)) else {
            continue;
        };
        if f == t
            || project.buses[f].system == BusSystem::DC
            || project.buses[t].system == BusSystem::DC
        {
            continue;
        }
        let z1 = Complex64::new(br.r_pu, br.x_pu);
        if z1.norm() < 1e-12 {
            continue;
        }
        // Symmetrical-component-exact self/mutual phase impedance matrix:
        // z_m = (z_0 - z_1) / 3, z_s = z_1 + z_m => positive-sequence eigenvalue is exactly z_1.
        let z0 = if br.r0_pu > 0.0 || br.x0_pu > 0.0 {
            Complex64::new(br.r0_pu, br.x0_pu)
        } else {
            z1 * 2.5
        };
        let zm = (z0 - z1) / 3.0;
        let zs = z1 + zm;

        // Invert symmetric 3x3 matrix [zs zm zm; zm zs zm; zm zm zs] analytically
        let denom = (zs - zm) * (zs + zm * 2.0);
        if denom.norm() < 1e-12 {
            continue;
        }
        let y_s = (zs + zm) / denom;
        let y_m = -zm / denom;
        let y_series = [
            [y_s, y_m, y_m],
            [y_m, y_s, y_m],
            [y_m, y_m, y_s],
        ];
        let y_shunt = Complex64::new(0.0, br.b_pu * 0.5);
        let tap = if br.tap_ratio.abs() > 1e-6 {
            br.tap_ratio
        } else {
            1.0
        };
        let a_tap = Complex64::from_polar(tap, br.phase_shift_deg.to_radians());
        let a_conj = a_tap.conj();
        let a_sq = a_tap * a_conj;

        let mut blk_ft = [[Complex64::new(0.0, 0.0); 3]; 3];
        let mut blk_tf = [[Complex64::new(0.0, 0.0); 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                y_diag[f][r][c] += y_series[r][c] / a_sq;
                y_diag[t][r][c] += y_series[r][c];
                blk_ft[r][c] = y_series[r][c] / a_conj;
                blk_tf[r][c] = y_series[r][c] / a_tap;
            }
            y_diag[f][r][r] += y_shunt / a_sq;
            y_diag[t][r][r] += y_shunt;
        }
        y_off[f].push((t, blk_ft));
        y_off[t].push((f, blk_tf));
    }

    // Per-phase complex power injections S_pu[bus][phase]
    let mut s_inj = vec![[Complex64::new(0.0, 0.0); 3]; n];
    for l in &project.loads {
        if !l.in_service {
            continue;
        }
        if let Some(&i) = bus_idx.get(&l.bus_id) {
            if project.buses[i].system == BusSystem::DC {
                continue;
            }
            // On a 3-phase S_base, per-phase S_base is S_base/3, so (S/3)/(S_base/3) = S/S_base
            for ph in 0..3 {
                let p = l.p_mw * asym[ph] / base_mva;
                let q = l.q_mvar * asym[ph] / base_mva;
                s_inj[i][ph] -= Complex64::new(p, q);
            }
        }
    }
    for m in &project.motors {
        if !m.in_service {
            continue;
        }
        if let Some(&i) = bus_idx.get(&m.bus_id) {
            if project.buses[i].system == BusSystem::DC {
                continue;
            }
            let pm = m.input_mw() / base_mva;
            let qm = m.input_mvar() / base_mva;
            for ph in 0..3 {
                s_inj[i][ph] -= Complex64::new(pm, qm);
            }
        }
    }
    for g in &project.generators {
        if !g.in_service {
            continue;
        }
        if let Some(&i) = bus_idx.get(&g.bus_id) {
            if project.buses[i].system == BusSystem::DC || i == slack_idx {
                continue;
            }
            for ph in 0..3 {
                s_inj[i][ph] += Complex64::new(g.p_mw / base_mva, 0.0);
            }
        }
    }

    // Solve in phase frame via Gauss-Seidel (up to 400 iterations, tight tolerance)
    let mut converged = false;
    let mut iterations = 0;
    for iter in 1..=400 {
        iterations = iter;
        let mut max_dv = 0.0_f64;
        for i in 0..n {
            if i == slack_idx || project.buses[i].system == BusSystem::DC {
                continue;
            }
            if y_diag[i][0][0].norm() < 1e-10 {
                continue;
            }
            let is_pv = project.buses[i].bus_type == BusType::PV;
            let v_set = project.buses[i].v_set_pu.clamp(0.85, 1.15);
            let v_old = v[i];
            for ph in 0..3 {
                if v[i][ph].norm() < 0.05 {
                    continue;
                }
                let s_eff = if is_pv {
                    // Estimate Q injection needed to hold voltage magnitude at PV bus
                    let mut i_net = Complex64::new(0.0, 0.0);
                    for c in 0..3 {
                        i_net += y_diag[i][ph][c] * v[i][c];
                    }
                    for (j, blk) in &y_off[i] {
                        for c in 0..3 {
                            i_net -= blk[ph][c] * v[*j][c];
                        }
                    }
                    let q_calc = (v[i][ph] * i_net.conj()).im;
                    Complex64::new(s_inj[i][ph].re, q_calc)
                } else {
                    s_inj[i][ph]
                };

                let i_inj = (s_eff / v[i][ph]).conj();
                let mut sum_off = Complex64::new(0.0, 0.0);
                for (j, blk) in &y_off[i] {
                    for c in 0..3 {
                        sum_off += blk[ph][c] * v[*j][c];
                    }
                }
                for c in 0..3 {
                    if c != ph {
                        sum_off -= y_diag[i][ph][c] * v[i][c];
                    }
                }
                let mut v_new = (i_inj + sum_off) / y_diag[i][ph][ph];
                if is_pv && v_new.norm() > 1e-6 {
                    v_new = Complex64::from_polar(v_set, v_new.arg());
                }
                if v_new.is_finite() {
                    let v_damped = v[i][ph] * 0.25 + v_new * 0.75;
                    v[i][ph] = if is_pv && v_damped.norm() > 1e-6 {
                        Complex64::from_polar(v_set, v_damped.arg())
                    } else {
                        v_damped
                    };
                }
            }
            for ph in 0..3 {
                max_dv = max_dv.max((v[i][ph] - v_old[ph]).norm());
            }
        }
        if max_dv < 1e-6 {
            converged = true;
            break;
        }
    }

    let mut max_vuf = 0.0_f64;
    let buses = project
        .buses
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if b.system == BusSystem::DC {
                return UnbalancedBusResult {
                    bus_id: b.id,
                    bus_name: b.name.clone(),
                    va_pu: 0.0,
                    vb_pu: 0.0,
                    vc_pu: 0.0,
                    ang_a_deg: 0.0,
                    ang_b_deg: 0.0,
                    ang_c_deg: 0.0,
                    vuf_pct: 0.0,
                    compliant_iec: true,
                };
            }
            let va = v[i][0];
            let vb = v[i][1];
            let vc = v[i][2];
            // Fortescue symmetrical components: V1 = (Va + a*Vb + a^2*Vc)/3, V2 = (Va + a^2*Vb + a*Vc)/3
            let v1 = (va + a_op * vb + a2_op * vc) / 3.0;
            let v2 = (va + a2_op * vb + a_op * vc) / 3.0;
            let vuf_pct = if v1.norm() > 1e-6 {
                (v2.norm() / v1.norm()) * 100.0
            } else {
                0.0
            };
            max_vuf = max_vuf.max(vuf_pct);
            UnbalancedBusResult {
                bus_id: b.id,
                bus_name: b.name.clone(),
                va_pu: va.norm(),
                vb_pu: vb.norm(),
                vc_pu: vc.norm(),
                ang_a_deg: va.arg().to_degrees(),
                ang_b_deg: vb.arg().to_degrees(),
                ang_c_deg: vc.arg().to_degrees(),
                vuf_pct,
                compliant_iec: vuf_pct <= 2.0,
            }
        })
        .collect();

    UnbalancedLoadFlowResult {
        converged,
        iterations,
        max_vuf_pct: max_vuf,
        buses,
    }
}
