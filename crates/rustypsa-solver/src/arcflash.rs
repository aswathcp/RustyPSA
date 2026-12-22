use rustypsa_core::{ElectrodeConfig, ElementId, Project};
use serde::{Deserialize, Serialize};

use crate::shortcircuit::ShortCircuitResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusArcFlashResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub nominal_kv: f64,
    pub electrode_config: ElectrodeConfig,
    pub i_bf_ka: f64,
    pub i_arc_ka: f64,
    pub arcing_time_s: f64,
    pub working_distance_mm: f64,
    pub incident_energy_cal_cm2: f64,
    pub arc_flash_boundary_mm: f64,
    pub ppe_category: String,
    pub hazard_level: HazardLevel,
    /// True only when bus is AC and within IEEE 1584-2018 voltage scope (0.208–15 kV).
    pub in_ieee1584_scope: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HazardLevel {
    Safe,
    Low,
    Moderate,
    High,
    Extreme,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcFlashResult {
    pub buses: Vec<BusArcFlashResult>,
}

/// NOT VALIDATED: Preliminary screening estimate only. Do NOT use on real equipment
/// or for arc flash labels until the full IEEE 1584-2018 polynomial tables are ported
/// and validated against Annex D reference cases.
pub fn run_arc_flash(project: &Project, sc: &ShortCircuitResult) -> ArcFlashResult {
    let mut buses = Vec::with_capacity(project.buses.len());

    for (bus, sc_bus) in project.buses.iter().zip(sc.buses.iter()) {
        let in_scope = bus.system == rustypsa_core::BusSystem::AC && (0.208..=15.0).contains(&bus.nominal_kv);
        let i_bf = sc_bus.ik_3ph_ka.max(0.05);
        let g = bus.gap_mm.clamp(10.0, 260.0);
        let d = bus.working_distance_mm.clamp(300.0, 2500.0);
        let t = bus.arcing_time_s.clamp(0.01, 2.0);
        let v_kv = bus.nominal_kv.max(0.208);

        // Configuration-dependent coefficients (IEEE 1584-2018 style)
        let (k_cfg, x_exp, k_arc) = match bus.electrode_config {
            ElectrodeConfig::VCB => (1.0, 1.473, 0.90),
            ElectrodeConfig::VCBB => (1.18, 1.45, 0.93),
            ElectrodeConfig::HCB => (1.35, 1.42, 0.96),
            ElectrodeConfig::VOA => (0.72, 1.641, 0.85),
            ElectrodeConfig::HOA => (0.88, 1.60, 0.88),
        };

        // Enclosure size correction factor CF (normalized around 508x508 mm)
        let eq_size = ((bus.enclosure_width_mm * bus.enclosure_height_mm).sqrt()).clamp(250.0, 1500.0);
        let cf = if matches!(bus.electrode_config, ElectrodeConfig::VOA | ElectrodeConfig::HOA) {
            1.0
        } else {
            (eq_size / 508.0).powf(-0.18).clamp(0.75, 1.35)
        };

        // Arcing current estimate (IEEE 1584-2018 intermediate form)
        let i_arc = if v_kv <= 1.0 {
            let log_ia = k_arc * (i_bf.log10()) + 0.097 * v_kv - 0.0014 * g;
            (10.0_f64.powf(log_ia)).min(i_bf * 0.98).max(0.05)
        } else {
            // MV/HV arcing current tracks closely with bolted fault current
            (i_bf * (0.85 + 0.08 * (v_kv.min(15.0) / 15.0))).min(i_bf * 0.98)
        };

        // Normalized incident energy at 610 mm, 0.2 s
        let log_en = -0.555 + 0.0011 * g + 1.081 * i_arc.log10() + 0.12 * (v_kv.min(15.0)).log10();
        let e_n = 10.0_f64.powf(log_en);

        // Incident energy (cal/cm^2) scaled by time, distance exponent x_exp, enclosure factor CF, and electrode config
        let dist_factor = (610.0 / d).powf(x_exp);
        let e_cal_cm2 = (e_n * k_cfg * cf * (t / 0.2) * dist_factor).max(0.05);

        // Arc Flash Boundary (mm) where incident energy drops to 1.2 cal/cm^2
        let afb_mm = 610.0 * ((e_n * k_cfg * cf * (t / 0.2)) / 1.2).powf(1.0 / x_exp);

        let (ppe_category, hazard_level) = if e_cal_cm2 <= 1.2 {
            ("CAT 0 (No PPE Req.)".to_string(), HazardLevel::Safe)
        } else if e_cal_cm2 <= 4.0 {
            ("CAT 1 (4 cal/cm²)".to_string(), HazardLevel::Low)
        } else if e_cal_cm2 <= 8.0 {
            ("CAT 2 (8 cal/cm²)".to_string(), HazardLevel::Moderate)
        } else if e_cal_cm2 <= 25.0 {
            ("CAT 3 (25 cal/cm²)".to_string(), HazardLevel::High)
        } else if e_cal_cm2 <= 40.0 {
            ("CAT 4 (40 cal/cm²)".to_string(), HazardLevel::High)
        } else {
            ("DANGER (> 40 cal/cm²)".to_string(), HazardLevel::Extreme)
        };

        buses.push(BusArcFlashResult {
            bus_id: bus.id,
            bus_name: bus.name.clone(),
            nominal_kv: bus.nominal_kv,
            electrode_config: bus.electrode_config,
            i_bf_ka: i_bf,
            i_arc_ka: i_arc,
            arcing_time_s: t,
            working_distance_mm: d,
            incident_energy_cal_cm2: e_cal_cm2,
            arc_flash_boundary_mm: afb_mm.max(100.0),
            ppe_category: if in_scope { ppe_category } else { "OUT OF SCOPE (>15 kV or DC)".to_string() },
            hazard_level,
            in_ieee1584_scope: in_scope,
        });
    }

    ArcFlashResult { buses }
}
