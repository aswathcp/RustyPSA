use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::{
    arcflash::ArcFlashResult,
    contingency::ContingencyResult,
    grounding::GroundingResult,
    harmonics::HarmonicsResult,
    loadflow::LoadFlowResult,
    pv_curve::PvCurveResult,
    shortcircuit::ShortCircuitResult,
    stability::StabilityResult,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkIssue {
    pub severity: String, // "DANGER" | "WARNING"
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkHealth {
    pub score: u32, // Overall 0..=100
    pub status_label: String,
    // Individual per-study scores (0..=100)
    pub lf_score: u32,
    pub lf_status_label: String,
    pub sc_score: u32,
    pub sc_status_label: String,
    pub af_score: u32,
    pub af_status_label: String,
    pub cont_score: u32,
    pub harm_score: u32,
    pub pv_score: u32,
    pub stab_score: u32,
    pub gnd_score: u32,
    // Metrics
    pub min_v_pu: f64,
    pub max_v_pu: f64,
    pub buses_in_band: usize,
    pub total_buses: usize,
    pub max_loading_pct: f64,
    pub max_loading_name: String,
    pub loss_pct_of_gen: f64,
    pub max_ik_ka: f64,
    pub max_ik_bus: String,
    pub min_ik_ka: f64,
    pub max_ip_ka: f64,
    pub max_ib_asym_ka: f64,
    pub max_xr: f64,
    pub max_arc_energy_cal: f64,
    pub max_arc_bus: String,
    pub violation_count: usize,
    pub critical_count: usize,
    pub warning_count: usize,
    pub top_faults: Vec<(u64, String, f64)>,
    pub top_loaded: Vec<(u64, String, f64)>,
    pub top_arc_flash: Vec<(u64, String, f64)>,
    pub issues: Vec<NetworkIssue>,
}

fn score_label(s: u32) -> String {
    if s >= 90 { "Excellent" } else if s >= 75 { "Healthy" } else if s >= 55 { "Needs Review" } else { "Critical" }.to_string()
}

/// Computes BOTH an Overall Network Health Score (0-100) AND separate individual scores
/// for Load Flow, Short Circuit, Arc Flash, N-1 Contingency, Harmonics, P-V Stability,
/// Transient Stability, and Grounding.
pub fn compute_network_health(
    project: &Project,
    lf: Option<&LoadFlowResult>,
    sc: Option<&ShortCircuitResult>,
    af: Option<&ArcFlashResult>,
) -> NetworkHealth {
    compute_network_health_full(project, lf, sc, af, None, None, None, None, None)
}

#[allow(clippy::too_many_arguments)]
pub fn compute_network_health_full(
    project: &Project,
    lf: Option<&LoadFlowResult>,
    sc: Option<&ShortCircuitResult>,
    af: Option<&ArcFlashResult>,
    cont: Option<&ContingencyResult>,
    harm: Option<&HarmonicsResult>,
    pv: Option<&PvCurveResult>,
    stab: Option<&StabilityResult>,
    gnd: Option<&GroundingResult>,
) -> NetworkHealth {
    let mut lf_score: i32 = 100;
    let mut sc_score: i32 = 100;
    let mut af_score: i32 = 100;
    let mut issues = Vec::new();
    let mut critical = 0_usize;
    let mut warnings = 0_usize;

    let mut min_v = 1.0_f64;
    let mut max_v = 1.0_f64;
    let mut in_band = 0_usize;
    let total_buses = project.buses.len();
    let mut max_loading = 0.0_f64;
    let mut max_loading_name = "-".to_string();
    let mut loss_pct = 0.0_f64;
    let mut top_loaded = Vec::new();

    if let Some(lf) = lf {
        if !lf.converged {
            lf_score -= 40;
            critical += 1;
            issues.push(NetworkIssue {
                severity: "DANGER".to_string(),
                title: "Load Flow did not converge".to_string(),
                detail: format!("Max mismatch {:.2e} pu after {} iterations.", lf.max_mismatch_pu, lf.iterations),
            });
        }
        min_v = lf.buses.iter().map(|b| b.v_pu).fold(f64::MAX, f64::min);
        max_v = lf.buses.iter().map(|b| b.v_pu).fold(0.0_f64, f64::max);
        for b in &lf.buses {
            if b.v_pu >= project.settings.min_voltage_pu && b.v_pu <= project.settings.max_voltage_pu {
                in_band += 1;
            } else if b.v_pu < 0.90 || b.v_pu > 1.10 {
                lf_score -= 12;
                critical += 1;
                issues.push(NetworkIssue {
                    severity: "DANGER".to_string(),
                    title: format!("Severe voltage violation - {}", b.bus_name),
                    detail: format!("Bus voltage {:.3} pu is outside 0.90-1.10 pu emergency band.", b.v_pu),
                });
            } else {
                lf_score -= 6;
                warnings += 1;
                issues.push(NetworkIssue {
                    severity: "WARNING".to_string(),
                    title: format!("Voltage outside band - {}", b.bus_name),
                    detail: format!("Bus voltage {:.3} pu (limit {:.2}-{:.2} pu).", b.v_pu, project.settings.min_voltage_pu, project.settings.max_voltage_pu),
                });
            }
        }
        if lf.total_gen_mw > 1e-6 {
            loss_pct = (lf.total_loss_mw / lf.total_gen_mw) * 100.0;
        }
        if loss_pct > 5.0 { lf_score -= 8; warnings += 1; }

        let mut brs: Vec<_> = lf.branches.iter().collect();
        brs.sort_by(|a, b| b.loading_pct.partial_cmp(&a.loading_pct).unwrap());
        if let Some(first) = brs.first() {
            max_loading = first.loading_pct;
            max_loading_name = first.branch_name.clone();
        }
        for br in brs.iter().take(5) {
            top_loaded.push((br.branch_id, br.branch_name.clone(), br.loading_pct));
        }
        for br in &lf.branches {
            if br.overloaded {
                lf_score -= 10;
                critical += 1;
                issues.push(NetworkIssue {
                    severity: "DANGER".to_string(),
                    title: format!("Overloaded branch - {}", br.branch_name),
                    detail: format!("Loading {:.1}% exceeds 100% thermal rating.", br.loading_pct),
                });
            } else if br.loading_pct > 85.0 {
                lf_score -= 4;
                warnings += 1;
            }
        }
    }

    let mut max_ik = 0.0_f64;
    let mut min_ik = 0.0_f64;
    let mut max_ik_bus = "-".to_string();
    let mut max_ip = 0.0_f64;
    let mut max_ib_asym = 0.0_f64;
    let mut max_xr = 0.0_f64;
    let mut top_faults = Vec::new();

    if let Some(sc) = sc {
        let mut sbs: Vec<_> = sc.buses.iter().collect();
        sbs.sort_by(|a, b| b.ik_3ph_ka.partial_cmp(&a.ik_3ph_ka).unwrap());
        if let Some(first) = sbs.first() {
            max_ik = first.ik_3ph_ka;
            max_ik_bus = first.bus_name.clone();
        }
        min_ik = sbs.last().map(|b| b.ik_3ph_ka).unwrap_or(0.0);
        max_ip = sbs.iter().map(|b| b.ip_3ph_ka).fold(0.0_f64, f64::max);
        max_ib_asym = sbs.iter().map(|b| b.ib_asym_ka).fold(0.0_f64, f64::max);
        max_xr = sbs.iter().map(|b| b.x_over_r).fold(0.0_f64, f64::max);
        for b in sbs.iter().take(5) {
            top_faults.push((b.bus_id, b.bus_name.clone(), b.ik_3ph_ka));
        }
        if max_xr > 20.0 { sc_score -= 6; }
        if max_ik > 50.0 {
            sc_score -= 10;
            issues.push(NetworkIssue {
                severity: "DANGER".to_string(),
                title: format!("High fault level - {}", max_ik_bus),
                detail: format!("Ik\" {:.2} kA is very high; verify switchgear interrupting rating.", max_ik),
            });
        } else if max_ik > 35.0 {
            sc_score -= 4;
        }
        for b in &sc.buses {
            if !b.duty_pass {
                sc_score -= 12;
                critical += 1;
                issues.push(NetworkIssue {
                    severity: "DANGER".to_string(),
                    title: format!("Breaker duty EXCEEDED - {}", b.bus_name),
                    detail: format!("Ik\" {:.2} kA > {:.1} kA breaker rating ({:.0}%).", b.ik_3ph_ka, b.breaker_rating_ka, b.duty_pct),
                });
            }
        }
    }

    let mut max_arc_e = 0.0_f64;
    let mut max_arc_bus = "-".to_string();
    let mut top_arc = Vec::new();
    if let Some(af) = af {
        let mut abs: Vec<_> = af.buses.iter().collect();
        abs.sort_by(|a, b| b.incident_energy_cal_cm2.partial_cmp(&a.incident_energy_cal_cm2).unwrap());
        if let Some(first) = abs.first() {
            max_arc_e = first.incident_energy_cal_cm2;
            max_arc_bus = first.bus_name.clone();
        }
        for b in abs.iter().take(5) {
            top_arc.push((b.bus_id, b.bus_name.clone(), b.incident_energy_cal_cm2));
        }
        for b in &af.buses {
            if b.incident_energy_cal_cm2 > 40.0 {
                af_score -= 18;
                warnings += 1;
                issues.push(NetworkIssue {
                    severity: "WARNING".to_string(),
                    title: format!("Extreme Arc Flash - {}", b.bus_name),
                    detail: format!("Incident energy {:.1} cal/cm2 exceeds 40 cal/cm2 (DANGER).", b.incident_energy_cal_cm2),
                });
            } else if b.incident_energy_cal_cm2 > 25.0 {
                af_score -= 8;
            }
        }
    }

    let cont_score = cont.map(|c| {
        if c.items.is_empty() { return 0; }
        let secure = c.items.iter().filter(|i| i.severity == "SECURE").count() as f64;
        ((secure / c.items.len() as f64) * 100.0).clamp(15.0, 100.0) as u32
    }).unwrap_or(0);

    let harm_score = harm.map(|h| {
        if h.buses.is_empty() { return 0; }
        let pass = h.buses.iter().filter(|b| b.compliant).count() as f64;
        ((pass / h.buses.len() as f64) * 100.0).clamp(20.0, 100.0) as u32
    }).unwrap_or(0);

    let pv_score = pv.map(|p| {
        if p.max_loading_factor >= 1.5 { 96 } else if p.max_loading_factor >= 1.25 { 84 } else { 62 }
    }).unwrap_or(0);

    let stab_score = stab.map(|s| if s.stable { 94 } else { 35 }).unwrap_or(0);
    let gnd_score = gnd.map(|g| if g.overall_safe { 96 } else { 48 }).unwrap_or(0);

    let lf_not_converged = lf.map(|r| !r.converged).unwrap_or(false);
    let breaker_failed = sc.map(|s| s.buses.iter().any(|b| !b.duty_pass)).unwrap_or(false);
    let grounding_failed = gnd.map(|g| !g.overall_safe).unwrap_or(false);
    let safety_critical = lf_not_converged || breaker_failed || grounding_failed;

    let lf_s = if lf.is_none() { 0 } else { lf_score.clamp(10, 100) as u32 };
    let sc_s = if sc.is_none() {
        0
    } else if breaker_failed {
        sc_score.clamp(10, 50) as u32
    } else {
        sc_score.clamp(10, 100) as u32
    };
    let af_s = if af.is_none() { 0 } else { af_score.clamp(10, 100) as u32 };

    let mut weighted_sum = 0.0_f64;
    let mut weight_total = 0.0_f64;
    for (present, val, w) in [
        (lf.is_some(), lf_s, 0.30),
        (sc.is_some(), sc_s, 0.25),
        (af.is_some(), af_s, 0.10),
        (cont.is_some(), cont_score, 0.15),
        (harm.is_some(), harm_score, 0.10),
        (gnd.is_some(), gnd_score, 0.10),
    ] {
        if present {
            weighted_sum += val as f64 * w;
            weight_total += w;
        }
    }
    let mut overall = if weight_total > 0.0 {
        (weighted_sum / weight_total).round() as u32
    } else {
        0
    };
    // Any safety failure (breaker over duty, grounding unsafe, or LF non-convergence) forces Critical
    if safety_critical {
        overall = overall.min(54);
    }

    let status_lbl = if weight_total == 0.0 {
        "Not run".to_string()
    } else if safety_critical {
        "Critical".to_string()
    } else {
        score_label(overall)
    };

    NetworkHealth {
        score: overall,
        status_label: status_lbl,
        lf_score: lf_s,
        lf_status_label: if lf.is_none() { "Not run".to_string() } else { score_label(lf_s) },
        sc_score: sc_s,
        sc_status_label: if sc.is_none() { "Not run".to_string() } else if breaker_failed { "Critical".to_string() } else { score_label(sc_s) },
        af_score: af_s,
        af_status_label: if af.is_none() { "Not run".to_string() } else { "PE review req.".to_string() },
        cont_score,
        harm_score,
        pv_score,
        stab_score,
        gnd_score,
        min_v_pu: if min_v.is_finite() { min_v } else { 0.0 },
        max_v_pu: max_v,
        buses_in_band: in_band,
        total_buses,
        max_loading_pct: max_loading,
        max_loading_name,
        loss_pct_of_gen: loss_pct,
        max_ik_ka: max_ik,
        max_ik_bus,
        min_ik_ka: min_ik,
        max_ip_ka: max_ip,
        max_ib_asym_ka: max_ib_asym,
        max_xr,
        max_arc_energy_cal: max_arc_e,
        max_arc_bus,
        violation_count: critical + warnings,
        critical_count: critical,
        warning_count: warnings,
        top_faults,
        top_loaded,
        top_arc_flash: top_arc,
        issues,
    }
}
