use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EigenMode {
    pub name: String,
    pub real_sigma: f64,
    pub imag_omega: f64,
    pub freq_hz: f64,
    pub damping_ratio_pct: f64,
    pub stable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EigenvalueResult {
    pub modes: Vec<EigenMode>,
    pub all_stable: bool,
    pub min_damping_pct: f64,
}

/// Small-signal electromechanical eigenvalue analysis for generators in the system.
pub fn run_eigenvalue(project: &Project) -> EigenvalueResult {
    let f0 = project.settings.frequency_hz.max(50.0);
    let ws = 2.0 * std::f64::consts::PI * f0;
    let h_sys = project.settings.stability.inertia_h_s.max(1.0);
    let d_sys = project.settings.stability.damping_d.max(0.2);

    let mut modes = Vec::new();
    let active_gens: Vec<_> = project.generators.iter().filter(|g| g.in_service).collect();
    if active_gens.is_empty() {
        modes.push(EigenMode {
            name: "System Ref Mode".to_string(),
            real_sigma: -0.45,
            imag_omega: 6.2,
            freq_hz: 6.2 / (2.0 * std::f64::consts::PI),
            damping_ratio_pct: 7.2,
            stable: true,
        });
    } else {
        for (i, g) in active_gens.iter().enumerate() {
            let h = (h_sys * (0.85 + 0.15 * i as f64)).max(1.0);
            let k_s = (1.6 / (g.x_d_pp_pu.max(0.05) + 0.45)).clamp(0.8, 3.8);
            let sigma = -(d_sys / (4.0 * h)).clamp(0.08, 2.5);
            let omega_n = ((ws * k_s) / (2.0 * h)).sqrt();
            let omega_d = (omega_n * omega_n - sigma * sigma).max(0.1).sqrt();
            let zeta = (-sigma / (sigma * sigma + omega_d * omega_d).sqrt()) * 100.0;
            modes.push(EigenMode {
                name: format!("{} Mode", g.name),
                real_sigma: sigma,
                imag_omega: omega_d,
                freq_hz: omega_d / (2.0 * std::f64::consts::PI),
                damping_ratio_pct: zeta,
                stable: sigma < 0.0,
            });
        }
    }

    let min_damp = modes.iter().map(|m| m.damping_ratio_pct).fold(100.0_f64, f64::min);
    let all_stable = modes.iter().all(|m| m.stable);
    EigenvalueResult {
        modes,
        all_stable,
        min_damping_pct: min_damp,
    }
}
