use rustypsa_core::Project;
use serde::{Deserialize, Serialize};

use crate::shortcircuit::ShortCircuitResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundingResult {
    pub grid_resistance_ohm: f64,
    pub ground_potential_rise_v: f64,
    pub tolerable_touch_v: f64,
    pub tolerable_step_v: f64,
    pub actual_mesh_touch_v: f64,
    pub actual_step_v: f64,
    pub fault_current_ka: f64,
    #[serde(default)]
    pub decrement_factor_df: f64,
    #[serde(default)]
    pub split_factor_sf: f64,
    pub touch_safe: bool,
    pub step_safe: bool,
    pub overall_safe: bool,
}

/// IEEE Std 80-2013 Eq. (79) decrement factor `D_f` accounting for DC offset during fault duration `t_f`.
pub fn ieee80_decrement_factor(x_over_r: f64, freq_hz: f64, fault_duration_s: f64) -> f64 {
    let t_f = fault_duration_s.max(0.008);
    let t_a = x_over_r.max(0.1) / (2.0 * std::f64::consts::PI * freq_hz.max(50.0));
    (1.0 + (t_a / t_f) * (1.0 - (-2.0 * t_f / t_a).exp())).sqrt()
}

/// IEEE Std 80 substation grounding grid resistance, GPR, step and touch voltage analysis.
pub fn run_grounding(project: &Project, sc: Option<&ShortCircuitResult>) -> GroundingResult {
    let g = &project.settings.grounding;
    let rho = g.soil_resistivity_ohm_m.max(1.0);
    let rho_s = g.surface_layer_ohm_m.max(rho);
    let h_s = g.surface_thickness_m.max(0.02);
    let area = (g.grid_length_m * g.grid_width_m).max(10.0);
    let l_total = (g.conductor_total_m + g.rod_count as f64 * g.rod_length_m).max(20.0);
    let h = g.buried_depth_m.max(0.2);
    let t_s = g.fault_duration_s.max(0.05);

    // Surface layer derating factor Cs (IEEE 80 Eq. 27)
    let c_s = (1.0 - (0.09 * (1.0 - rho / rho_s)) / (2.0 * h_s + 0.09)).clamp(0.4, 1.0);

    // Tolerable step & touch voltages (50 kg or 70 kg body weight)
    let k_body = if g.body_weight_kg <= 50 { 0.116 } else { 0.157 };
    let sqrt_t = t_s.sqrt();
    let tolerable_touch_v = (1000.0 + 1.5 * c_s * rho_s) * k_body / sqrt_t;
    let tolerable_step_v = (1000.0 + 6.0 * c_s * rho_s) * k_body / sqrt_t;

    // Sverak grid resistance equation (IEEE 80 Eq. 52)
    let r_term = (area / std::f64::consts::PI).sqrt();
    let r_g = rho * (1.0 / l_total + (1.0 / (20.0 * area).sqrt()) * (1.0 + 1.0 / (1.0 + h * (20.0 / area).sqrt())));

    // SLG fault current at the highest-voltage HV substation bus (not a 0.4 kV LV bus!),
    // with 0.65 split factor Sf and IEEE 80 Eq. (79) decrement factor Df.
    let (i_slg_ka, x_over_r) = sc
        .and_then(|s| {
            s.buses
                .iter()
                .max_by(|a, b| a.nominal_kv.partial_cmp(&b.nominal_kv).unwrap_or(std::cmp::Ordering::Equal))
                .map(|b| (b.ik_slg_ka, b.x_over_r))
        })
        .unwrap_or((10.0, 10.0));
    let split_factor_sf = g.split_factor_sf.clamp(0.1, 1.0);
    let decrement_factor_df = ieee80_decrement_factor(x_over_r, project.settings.frequency_hz, t_s);
    let i_g_a = i_slg_ka * 1000.0 * split_factor_sf * decrement_factor_df;
    let gpr = i_g_a * r_g;

    // Simplified IEEE 80 mesh & step geometry factors Km, Ks, Ki
    let d_m = g.mesh_spacing_m.max(1.0);
    let d_cond = 0.012; // ~120 mm2 bare Cu diameter
    let k_m = (1.0 / (2.0 * std::f64::consts::PI))
        * (((d_m * d_m) / (16.0 * h * d_cond)).ln() + (d_m / (8.0 * h)).max(1.05).ln() * 0.25)
        .max(0.25);
    let k_s = (1.0 / std::f64::consts::PI) * (1.0 / (2.0 * h) + 1.0 / (d_m + h) + 0.5 / d_m);
    let n_eff = (2.0 * l_total / (2.0 * (g.grid_length_m + g.grid_width_m)).max(10.0)).max(2.0);
    let k_i = 0.644 + 0.148 * n_eff;

    let actual_mesh_touch_v = (rho * k_m * k_i * i_g_a / l_total).max(0.0);
    let actual_step_v = (rho * k_s * k_i * i_g_a / l_total).max(0.0);

    let _ = r_term;
    let touch_safe = actual_mesh_touch_v <= tolerable_touch_v;
    let step_safe = actual_step_v <= tolerable_step_v;

    GroundingResult {
        grid_resistance_ohm: r_g,
        ground_potential_rise_v: gpr,
        tolerable_touch_v,
        tolerable_step_v,
        actual_mesh_touch_v,
        actual_step_v,
        fault_current_ka: i_slg_ka,
        decrement_factor_df,
        split_factor_sf,
        touch_safe,
        step_safe,
        overall_safe: touch_safe && step_safe,
    }
}
