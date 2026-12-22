use rustypsa_core::{ElementId, Project, RelayCurve};
use serde::{Deserialize, Serialize};

use crate::shortcircuit::ShortCircuitResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TccCurvePoint {
    pub current_a: f64,
    pub time_s: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayEvalResult {
    pub relay_id: ElementId,
    pub name: String,
    pub bus_name: String,
    pub curve: RelayCurve,
    pub pickup_a: f64,
    pub tds: f64,
    pub fault_current_a: f64,
    pub trip_time_s: f64,
    pub curve_points: Vec<TccCurvePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TccCtiCheck {
    pub downstream: String,
    pub upstream: String,
    pub ref_fault_a: f64,
    pub t_down_s: f64,
    pub t_up_s: f64,
    pub cti_ms: f64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TccResult {
    pub relays: Vec<RelayEvalResult>,
    pub cti_checks: Vec<TccCtiCheck>,
}

/// Evaluate IEC 60255 / IEEE C37.112 inverse-time overcurrent relay operating time.
pub fn relay_trip_time(curve: RelayCurve, current_a: f64, pickup_a: f64, tds: f64, inst_a: f64) -> f64 {
    if inst_a > 0.0 && current_a >= inst_a {
        return 0.02; // instantaneous element
    }
    let m = current_a / pickup_a.max(1.0);
    if m <= 1.02 {
        return 100.0; // does not trip
    }
    let t = match curve {
        RelayCurve::IecStandardInverse => tds * (0.14 / (m.powf(0.02) - 1.0)),
        RelayCurve::IecVeryInverse => tds * (13.5 / (m - 1.0)),
        RelayCurve::IecExtremelyInverse => tds * (80.0 / (m.powf(2.0) - 1.0)),
        RelayCurve::IeeeModeratelyInverse => tds * (0.0515 / (m.powf(0.02) - 1.0) + 0.114),
        RelayCurve::IeeeVeryInverse => tds * (19.61 / (m.powf(2.0) - 1.0) + 0.491),
    };
    t.clamp(0.02, 100.0)
}

pub fn run_tcc(project: &Project, sc: Option<&ShortCircuitResult>) -> TccResult {
    let mut relays = Vec::new();
    for r in &project.relays {
        if !r.in_service {
            continue;
        }
        let fault_a = sc
            .and_then(|s| s.buses.iter().find(|b| b.bus_id == r.bus_id))
            .map(|b| b.ik_3ph_ka * 1000.0)
            .unwrap_or(r.pickup_a * 6.0);
        let trip_s = relay_trip_time(r.curve, fault_a, r.pickup_a, r.tds, r.inst_pickup_a);

        let mut pts = Vec::with_capacity(32);
        for k in 0..32 {
            let m = 1.15 * (18.0 / 1.15_f64).powf(k as f64 / 31.0);
            let i_a = r.pickup_a * m;
            let t_s = relay_trip_time(r.curve, i_a, r.pickup_a, r.tds, r.inst_pickup_a);
            pts.push(TccCurvePoint {
                current_a: i_a,
                time_s: t_s,
            });
        }

        relays.push(RelayEvalResult {
            relay_id: r.id,
            name: r.name.clone(),
            bus_name: project.bus_name(r.bus_id).to_string(),
            curve: r.curve,
            pickup_a: r.pickup_a,
            tds: r.tds,
            fault_current_a: fault_a,
            trip_time_s: trip_s,
            curve_points: pts,
        });
    }

    // Compute Coordination Time Interval (CTI) margins between adjacent relays sorted by trip speed
    let mut cti_checks = Vec::new();
    let mut sorted = relays.clone();
    sorted.sort_by(|a, b| a.trip_time_s.partial_cmp(&b.trip_time_s).unwrap_or(std::cmp::Ordering::Equal));
    for pair in sorted.windows(2) {
        let down = &pair[0];
        let up = &pair[1];
        let ref_i = down.fault_current_a.min(up.fault_current_a).max(down.pickup_a.max(up.pickup_a) * 2.0);
        let t_down = relay_trip_time(down.curve, ref_i, down.pickup_a, down.tds, 0.0);
        let t_up = relay_trip_time(up.curve, ref_i, up.pickup_a, up.tds, 0.0);
        let cti_ms = (t_up - t_down) * 1000.0;
        let status = if cti_ms >= 250.0 {
            "OK (>= 250 ms)".to_string()
        } else if cti_ms >= 150.0 {
            "MARGINAL".to_string()
        } else {
            "MISCOORD".to_string()
        };
        cti_checks.push(TccCtiCheck {
            downstream: down.name.clone(),
            upstream: up.name.clone(),
            ref_fault_a: ref_i,
            t_down_s: t_down,
            t_up_s: t_up,
            cti_ms,
            status,
        });
    }

    TccResult { relays, cti_checks }
}
