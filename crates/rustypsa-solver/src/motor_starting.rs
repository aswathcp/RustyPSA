use num_complex::Complex64;
use rustypsa_core::{ElementId, Project};
use serde::{Deserialize, Serialize};

use crate::{
    matrix::invert_complex,
    ybus::{build_sequence_ybus, NetworkIndex, Sequence},
    SolverError,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotorCurvePoint {
    pub time_s: f64,
    pub speed_pct: f64,
    pub voltage_pu: f64,
    pub current_pu: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotorStartItem {
    pub motor_id: ElementId,
    pub motor_name: String,
    pub bus_id: ElementId,
    pub bus_name: String,
    pub rated_kw: f64,
    pub rated_current_a: f64,
    pub starting_current_a: f64,
    pub starting_mva: f64,
    pub bus_voltage_dip_pct: f64,
    pub terminal_voltage_pu: f64,
    pub accel_time_s: f64,
    pub pass_dip_limit: bool,
    pub curve: Vec<MotorCurvePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotorStartingResult {
    pub motors: Vec<MotorStartItem>,
}

/// Evaluate Direct-On-Line (DOL) starting voltage dip, inrush current, acceleration time,
/// and dynamic speed/voltage/current profile for every in-service motor.
pub fn run_motor_starting(project: &Project) -> Result<MotorStartingResult, SolverError> {
    if project.motors.is_empty() {
        return Ok(MotorStartingResult { motors: Vec::new() });
    }
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let base_mva = project.settings.base_mva.max(1e-6);

    let sqrt3 = 3.0_f64.sqrt();

    let mut items = Vec::new();
    for m in &project.motors {
        if !m.in_service {
            continue;
        }
        // Exclude the starting motor itself from the Thevenin source impedance!
        let mut p_wo = project.clone();
        if let Some(mm) = p_wo.motors.iter_mut().find(|x| x.id == m.id) {
            mm.in_service = false;
        }
        let y1 = build_sequence_ybus(&p_wo, &index, Sequence::Positive)?;
        let z1 = invert_complex(&y1, n)?;

        let i = index.idx(m.bus_id)?;
        let bus = &project.buses[i];
        let z_th = z1[i * n + i];

        let s_rated_mva = m.rated_mva();
        let s_start_mva = s_rated_mva * m.lrc_multiplier;
        let rated_current_a = (s_rated_mva * 1000.0) / (sqrt3 * bus.nominal_kv.max(0.001));
        let starting_current_a = rated_current_a * m.lrc_multiplier;

        // Locked-rotor motor impedance in pu on system base
        let z_lr_mag = base_mva / s_start_mva.max(1e-4);
        let lr_pf = m.lr_power_factor.clamp(0.1, 0.95);
        let lr_sin = (1.0 - lr_pf * lr_pf).sqrt();
        let z_lr = Complex64::new(z_lr_mag * lr_pf, z_lr_mag * lr_sin);

        // Voltage divider at bus during DOL start
        let v_term = (z_lr / (z_th + z_lr)).norm().clamp(0.3, 1.0);
        let dip_pct = (1.0 - v_term) * 100.0;

        // Approximate accelerating torque & time: t_acc = 2*H / (T_start_net)
        let t_elec = (1.05 * v_term * v_term).max(0.45);
        let t_load = (m.load_torque_pct / 100.0).clamp(0.1, 0.85);
        let t_net = (t_elec - t_load).max(0.18);
        let accel_time_s = (2.0 * m.inertia_h_s / t_net).clamp(0.8, 25.0);

        // Generate 40-point dynamic curve
        let steps = 40;
        let total_t = accel_time_s * 1.25;
        let mut curve = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let frac = k as f64 / steps as f64;
            let time_s = frac * total_t;
            let progress = (time_s / accel_time_s).min(1.0);
            // Smooth S-curve acceleration
            let speed_pu = progress * progress * (3.0 - 2.0 * progress);
            let current_pu = if progress < 0.92 {
                m.lrc_multiplier * (1.0 - 0.18 * speed_pu)
            } else {
                let tail = (progress - 0.92) / 0.08;
                let i_near = m.lrc_multiplier * (1.0 - 0.18);
                i_near + (1.0 - i_near) * tail
            };
            let v_pu = v_term + (1.0 - v_term) * (1.0 - (current_pu - 1.0) / (m.lrc_multiplier - 1.0).max(0.5)).clamp(0.0, 1.0);
            curve.push(MotorCurvePoint {
                time_s,
                speed_pct: speed_pu * 100.0,
                voltage_pu: v_pu,
                current_pu,
            });
        }

        items.push(MotorStartItem {
            motor_id: m.id,
            motor_name: m.name.clone(),
            bus_id: bus.id,
            bus_name: bus.name.clone(),
            rated_kw: m.rated_kw,
            rated_current_a,
            starting_current_a,
            starting_mva: s_start_mva,
            bus_voltage_dip_pct: dip_pct,
            terminal_voltage_pu: v_term,
            accel_time_s,
            pass_dip_limit: dip_pct <= 15.0,
            curve,
        });
    }

    Ok(MotorStartingResult { motors: items })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotorRunupResult {
    pub accel_time_s: f64,
    pub min_voltage_pu: f64,
    pub stalled: bool,
    pub curve: Vec<MotorCurvePoint>,
}

/// Real RK4 dynamic induction-motor run-up ODE:
/// `ds/dt = (T_load(s) - T_e(s, V)) / (2 * H)` with speed-dependent terminal voltage `V(s)`
/// computed from the Thevenin voltage divider against rotor equivalent impedance `R2/s + j*X2`.
pub fn simulate_motor_runup_ode(
    z_th_re: f64,
    z_th_im: f64,
    r2_pu: f64,
    x2_pu: f64,
    t_load_rated: f64,
    inertia_h_s: f64,
) -> MotorRunupResult {
    let h = inertia_h_s.max(0.1);
    let dt = 0.02;
    let max_t = 30.0;
    let steps = (max_t / dt) as usize;
    let z_th = Complex64::new(z_th_re.max(0.0), z_th_im.max(1e-4));

    let eval = |slip: f64| -> (f64, f64, f64) {
        let s = slip.clamp(0.01, 1.0);
        let z_m = Complex64::new(r2_pu / s, x2_pu.max(1e-3));
        let i_m = Complex64::new(1.0, 0.0) / (z_th + z_m);
        let v_m = (i_m * z_m).norm().clamp(0.0, 1.2);
        let t_e = i_m.norm_sqr() * (r2_pu / s);
        let speed = 1.0 - s;
        // Quadratic fan/pump load torque characteristic: T_L(w) = T_0 + (T_rated - T_0) * w^2
        let t_l = t_load_rated * (0.2 + 0.8 * speed * speed);
        ((t_l - t_e) / (2.0 * h), v_m, i_m.norm())
    };

    let mut s = 1.0_f64;
    let mut min_v = 1.0_f64;
    let mut accel_time_s = max_t;
    let mut stalled = true;
    let mut curve = Vec::with_capacity(100);

    for k in 0..=steps {
        let t = k as f64 * dt;
        let (_ds, v_m, i_pu) = eval(s);
        min_v = min_v.min(v_m);
        if k % 5 == 0 {
            curve.push(MotorCurvePoint {
                time_s: t,
                speed_pct: ((1.0 - s) * 100.0).clamp(0.0, 100.0),
                voltage_pu: v_m,
                current_pu: i_pu,
            });
        }
        if s <= 0.05 {
            accel_time_s = t;
            stalled = false;
            break;
        }
        let k1 = eval(s).0;
        let k2 = eval(s + 0.5 * dt * k1).0;
        let k3 = eval(s + 0.5 * dt * k2).0;
        let k4 = eval(s + dt * k3).0;
        s = (s + (dt / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4)).clamp(0.01, 1.0);
    }

    MotorRunupResult {
        accel_time_s,
        min_voltage_pu: min_v,
        stalled,
        curve,
    }
}
