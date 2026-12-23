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

    // Compute Coordination Time Interval (CTI) margins between topologically adjacent relays
    // connected by an in-service branch (upstream = higher kV or faster-source side).
    let mut cti_checks = Vec::new();
    let active_relays: Vec<_> = project.relays.iter().filter(|r| r.in_service).collect();
    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let kv_from = project.find_bus(br.from_bus).map(|b| b.nominal_kv).unwrap_or(0.0);
        let kv_to = project.find_bus(br.to_bus).map(|b| b.nominal_kv).unwrap_or(0.0);
        let (up_bus, dn_bus, kv_up, kv_dn) = if kv_from >= kv_to {
            (br.from_bus, br.to_bus, kv_from, kv_to)
        } else {
            (br.to_bus, br.from_bus, kv_to, kv_from)
        };
        let ratio_dn_to_up = if kv_up > 1e-6 && kv_dn > 1e-6 {
            kv_dn / kv_up
        } else {
            1.0
        };
        for ru in active_relays.iter().filter(|r| r.bus_id == up_bus) {
            for rd in active_relays.iter().filter(|r| r.bus_id == dn_bus) {
                let (Some(up_res), Some(dn_res)) = (
                    relays.iter().find(|x| x.relay_id == ru.id),
                    relays.iter().find(|x| x.relay_id == rd.id),
                ) else {
                    continue;
                };
                // Through-fault current on the downstream bus, referred across transformer to upstream side
                let ref_i_dn = dn_res.fault_current_a.max(dn_res.pickup_a * 2.0);
                let ref_i_up = ref_i_dn * ratio_dn_to_up;
                // Include instantaneous overcurrent elements (50) — do not hardcode inst_a = 0
                let t_down = relay_trip_time(dn_res.curve, ref_i_dn, dn_res.pickup_a, dn_res.tds, rd.inst_pickup_a);
                let t_up = relay_trip_time(up_res.curve, ref_i_up, up_res.pickup_a, up_res.tds, ru.inst_pickup_a);
                let cti_ms = (t_up - t_down) * 1000.0;
                let status = if cti_ms >= 250.0 {
                    "OK (>= 250 ms)".to_string()
                } else if cti_ms >= 150.0 {
                    "MARGINAL".to_string()
                } else {
                    "MISCOORD".to_string()
                };
                cti_checks.push(TccCtiCheck {
                    downstream: dn_res.name.clone(),
                    upstream: up_res.name.clone(),
                    ref_fault_a: ref_i_dn,
                    t_down_s: t_down,
                    t_up_s: t_up,
                    cti_ms,
                    status,
                });
            }
        }
    }

    TccResult { relays, cti_checks }
}
