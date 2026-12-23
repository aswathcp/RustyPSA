use serde::{Deserialize, Serialize};

use crate::{
    arcflash::ArcFlashResult,
    cable_sizing::CableSizingResult,
    contingency::ContingencyResult,
    dc_network::DcLoadFlowResult,
    grounding::GroundingResult,
    harmonics::HarmonicsResult,
    loadflow::{LoadFlowResult, VoltageViolation},
    shortcircuit::ShortCircuitResult,
    tcc::TccResult,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudyVerdict {
    Pass,
    Warn,
    Fail,
    NotRun,
}

impl StudyVerdict {
    pub fn label(self) -> &'static str {
        match self {
            StudyVerdict::Pass => "PASS",
            StudyVerdict::Warn => "WARN",
            StudyVerdict::Fail => "FAIL",
            StudyVerdict::NotRun => "N/R",
        }
    }
}

/// Unified summary returned for every power-system study: verdict, one-line metric, and warnings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyOutcome {
    pub study: String,
    pub verdict: StudyVerdict,
    pub summary: String,
    pub warnings: Vec<String>,
}

impl StudyOutcome {
    pub fn from_load_flow(lf: &LoadFlowResult) -> Self {
        let mut warnings = Vec::new();
        let v_viols = lf
            .buses
            .iter()
            .filter(|b| b.violation != VoltageViolation::Normal)
            .count();
        let overloads = lf.branches.iter().filter(|b| b.overloaded).count();
        if !lf.converged {
            warnings.push(format!(
                "Load flow did not converge (max mismatch {:.2e} pu).",
                lf.max_mismatch_pu
            ));
        }
        if v_viols > 0 {
            warnings.push(format!("{v_viols} bus voltage violation(s)."));
        }
        if overloads > 0 {
            warnings.push(format!("{overloads} overloaded branch(es)."));
        }
        let verdict = if !lf.converged || v_viols > 0 || overloads > 0 {
            StudyVerdict::Fail
        } else {
            StudyVerdict::Pass
        };
        Self {
            study: "Load Flow".to_string(),
            verdict,
            summary: format!(
                "{} ({} iter, loss {:.3} MW)",
                if lf.converged { "Converged" } else { "Diverged" },
                lf.iterations,
                lf.total_loss_mw
            ),
            warnings,
        }
    }

    pub fn from_dc_load_flow(dc: &DcLoadFlowResult) -> Self {
        if dc.buses.is_empty() {
            return Self {
                study: "DC Load Flow".to_string(),
                verdict: StudyVerdict::NotRun,
                summary: "No DC buses".to_string(),
                warnings: Vec::new(),
            };
        }
        let mut warnings = Vec::new();
        if !dc.converged {
            warnings.push("DC load flow did not converge.".to_string());
        }
        let under_v = dc.buses.iter().filter(|b| b.v_pu < 0.9).count();
        if under_v > 0 {
            warnings.push(format!("{under_v} DC bus(es) below 0.90 pu."));
        }
        let verdict = if !dc.converged {
            StudyVerdict::Fail
        } else if under_v > 0 {
            StudyVerdict::Warn
        } else {
            StudyVerdict::Pass
        };
        Self {
            study: "DC Load Flow".to_string(),
            verdict,
            summary: format!(
                "{} DC buses, loss {:.4} MW",
                dc.buses.len(),
                dc.total_loss_mw
            ),
            warnings,
        }
    }

    pub fn from_short_circuit(sc: &ShortCircuitResult) -> Self {
        let fails = sc.buses.iter().filter(|b| !b.duty_pass).count();
        let mut warnings = Vec::new();
        if fails > 0 {
            warnings.push(format!("{fails} bus(es) exceed breaker interrupting rating."));
        }
        let max_ik = sc
            .buses
            .iter()
            .map(|b| b.ik_3ph_ka)
            .fold(0.0_f64, f64::max);
        Self {
            study: "Short Circuit".to_string(),
            verdict: if fails > 0 {
                StudyVerdict::Fail
            } else {
                StudyVerdict::Pass
            },
            summary: format!("Max Ik'' {:.2} kA ({fails} duty fail)", max_ik),
            warnings,
        }
    }

    pub fn from_tcc(tcc: &TccResult) -> Self {
        if tcc.cti_checks.is_empty() {
            return Self {
                study: "TCC / Relay".to_string(),
                verdict: StudyVerdict::NotRun,
                summary: "No relay pairs".to_string(),
                warnings: Vec::new(),
            };
        }
        let fails = tcc
            .cti_checks
            .iter()
            .filter(|c| c.status != "OK" && c.status != "PASS")
            .count();
        let mut warnings = Vec::new();
        if fails > 0 {
            warnings.push(format!("{fails} miscoordinated relay pair(s)."));
        }
        Self {
            study: "TCC / Relay".to_string(),
            verdict: if fails > 0 {
                StudyVerdict::Fail
            } else {
                StudyVerdict::Pass
            },
            summary: format!(
                "{}/{} pairs coordinated",
                tcc.cti_checks.len() - fails,
                tcc.cti_checks.len()
            ),
            warnings,
        }
    }

    pub fn from_arc_flash(af: &ArcFlashResult) -> Self {
        let max_cal = af
            .buses
            .iter()
            .map(|b| b.incident_energy_cal_cm2)
            .fold(0.0_f64, f64::max);
        let danger = af
            .buses
            .iter()
            .filter(|b| b.incident_energy_cal_cm2 > 40.0)
            .count();
        let mut warnings = Vec::new();
        if danger > 0 {
            warnings.push(format!("{danger} bus(es) exceed 40 cal/cm² (Extreme hazard)."));
        }
        Self {
            study: "Arc Flash".to_string(),
            verdict: if danger > 0 {
                StudyVerdict::Fail
            } else if max_cal > 8.0 {
                StudyVerdict::Warn
            } else {
                StudyVerdict::Pass
            },
            summary: format!("Max {:.1} cal/cm²", max_cal),
            warnings,
        }
    }

    pub fn from_grounding(g: &GroundingResult) -> Self {
        let mut warnings = Vec::new();
        if !g.touch_safe {
            warnings.push("Touch voltage exceeds IEEE 80 tolerable limit.".to_string());
        }
        if !g.step_safe {
            warnings.push("Step voltage exceeds IEEE 80 tolerable limit.".to_string());
        }
        let verdict = if g.touch_safe && g.step_safe {
            StudyVerdict::Pass
        } else {
            StudyVerdict::Fail
        };
        Self {
            study: "Grounding (IEEE 80)".to_string(),
            verdict,
            summary: format!(
                "GPR {:.0} V, Rg {:.2} Ω",
                g.ground_potential_rise_v, g.grid_resistance_ohm
            ),
            warnings,
        }
    }

    pub fn from_harmonics(h: &HarmonicsResult) -> Self {
        let fails = h.buses.iter().filter(|b| !b.compliant).count();
        let mut warnings = Vec::new();
        if fails > 0 {
            warnings.push(format!("{fails} bus(es) exceed IEEE 519 THD limit."));
        }
        let max_thd = h.buses.iter().map(|b| b.thd_v_pct).fold(0.0_f64, f64::max);
        Self {
            study: "Harmonics (IEEE 519)".to_string(),
            verdict: if fails > 0 {
                StudyVerdict::Fail
            } else {
                StudyVerdict::Pass
            },
            summary: format!("Max THD {:.2}%", max_thd),
            warnings,
        }
    }

    pub fn from_contingency(c: &ContingencyResult) -> Self {
        let fails = c
            .items
            .iter()
            .filter(|x| !x.converged || x.violations > 0)
            .count();
        let mut warnings = Vec::new();
        if fails > 0 {
            warnings.push(format!("{fails} N-1 outage(s) insecure."));
        }
        Self {
            study: "N-1 Contingency".to_string(),
            verdict: if fails > 0 {
                StudyVerdict::Fail
            } else {
                StudyVerdict::Pass
            },
            summary: format!("{}/{} outages secure", c.items.len() - fails, c.items.len()),
            warnings,
        }
    }

    pub fn from_cable_sizing(cs: &CableSizingResult) -> Self {
        if cs.cables.is_empty() {
            return Self {
                study: "Cable Sizing".to_string(),
                verdict: StudyVerdict::NotRun,
                summary: "No cables".to_string(),
                warnings: Vec::new(),
            };
        }
        let fails = cs.cables.iter().filter(|c| !c.overall_pass).count();
        let mut warnings = Vec::new();
        if fails > 0 {
            warnings.push(format!("{fails} cable(s) fail IEC 60364 sizing check."));
        }
        Self {
            study: "Cable Sizing".to_string(),
            verdict: if fails > 0 {
                StudyVerdict::Fail
            } else {
                StudyVerdict::Pass
            },
            summary: format!("{}/{} cables pass", cs.cables.len() - fails, cs.cables.len()),
            warnings,
        }
    }
}
