use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::loadflow::run_load_flow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSeriesPoint {
    pub hour: usize,
    pub load_scale: f64,
    pub total_load_mw: f64,
    pub total_loss_mw: f64,
    pub min_voltage_pu: f64,
    pub pv_gen_mw: f64,
    pub bess_mw: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSeriesResult {
    pub points: Vec<TimeSeriesPoint>,
    pub peak_load_mw: f64,
    pub energy_mwh: f64,
    pub total_loss_mwh: f64,
}

/// 24-hour quasi-static time-series AC load flow with realistic industrial/commercial profile + solar PV & BESS.
pub fn run_time_series(project: &Project) -> TimeSeriesResult {
    let profile: [f64; 24] = [
        0.58, 0.55, 0.53, 0.52, 0.55, 0.62, 0.74, 0.86, 0.94, 0.98, 1.00, 0.97,
        0.92, 0.95, 0.99, 1.03, 1.08, 1.12, 1.06, 0.96, 0.88, 0.79, 0.70, 0.63,
    ];
    let mut points = Vec::with_capacity(24);
    let mut peak = 0.0_f64;
    let mut energy = 0.0_f64;
    let mut loss_e = 0.0_f64;

    // Detect actual PV and BESS assets in the user's project (never invent solar/storage!)
    let pv_ids: Vec<(u64, f64)> = project
        .generators
        .iter()
        .filter(|g| g.in_service && (g.name.to_uppercase().contains("PV") || g.name.to_uppercase().contains("SOLAR")))
        .map(|g| (g.id, g.p_mw.max(0.0)))
        .collect();
    let bess_ids: Vec<(u64, f64)> = project
        .generators
        .iter()
        .filter(|g| g.in_service && (g.name.to_uppercase().contains("BESS") || g.name.to_uppercase().contains("BATTERY")))
        .map(|g| (g.id, g.s_rated_mva.max(0.0)))
        .collect();

    for (h, &scale) in profile.iter().enumerate() {
        let mut p = project.clone();
        for l in &mut p.loads {
            l.p_mw *= scale;
            l.q_mvar *= scale;
        }
        for m in &mut p.motors {
            m.rated_kw *= scale;
        }
        let pv_factor = if (6..=18).contains(&h) {
            (((h as f64 - 6.0) / 12.0) * std::f64::consts::PI).sin()
        } else {
            0.0
        };
        let mut pv_gen_mw = 0.0_f64;
        for (gid, cap_mw) in &pv_ids {
            let out = cap_mw * pv_factor;
            pv_gen_mw += out;
            if let Some(g) = p.generators.iter_mut().find(|x| x.id == *gid) {
                g.p_mw = out;
            }
        }
        // Also include dedicated SolarPv assets
        for pv in &project.solar_pvs {
            if pv.in_service {
                pv_gen_mw += pv.p_rated_mw.max(0.0) * pv_factor;
            }
        }
        let mut bess_mw = 0.0_f64;
        for (gid, cap_mva) in &bess_ids {
            let out = if (16..=20).contains(&h) {
                cap_mva * 0.6 // discharge during evening peak
            } else if (11..=14).contains(&h) {
                -cap_mva * 0.4 // charge from midday solar
            } else {
                0.0
            };
            bess_mw += out;
            if let Some(g) = p.generators.iter_mut().find(|x| x.id == *gid) {
                g.p_mw = out;
            }
        }
        // Also include dedicated BatteryEss assets
        for bat in &project.batteries {
            if bat.in_service {
                bess_mw += if (16..=20).contains(&h) {
                    bat.p_rated_mw.max(0.0) * 0.6
                } else if (11..=14).contains(&h) {
                    -bat.p_rated_mw.max(0.0) * 0.4
                } else {
                    0.0
                };
            }
        }
        let (load_mw, loss_mw, min_v) = match run_load_flow(&p) {
            Ok(lf) => (
                lf.total_load_mw,
                lf.total_loss_mw,
                lf.buses.iter().map(|b| b.v_pu).fold(1.0_f64, f64::min),
            ),
            Err(_) => (0.0, 0.0, 0.0),
        };
        peak = peak.max(load_mw);
        energy += load_mw;
        loss_e += loss_mw;
        points.push(TimeSeriesPoint {
            hour: h,
            load_scale: scale,
            total_load_mw: load_mw,
            total_loss_mw: loss_mw,
            min_voltage_pu: min_v,
            pv_gen_mw,
            bess_mw,
        });
    }

    TimeSeriesResult {
        points,
        peak_load_mw: peak,
        energy_mwh: energy,
        total_loss_mwh: loss_e,
    }
}
