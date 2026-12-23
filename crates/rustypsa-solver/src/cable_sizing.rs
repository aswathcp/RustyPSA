use rustypsa_core::{
    BranchKind, ConductorMaterial, ElementId, InstallMethod, InsulationType, Project,
};
use serde::{Deserialize, Serialize};

use crate::{loadflow::LoadFlowResult, shortcircuit::ShortCircuitResult};

/// Standard IEC metric cable cross-sections (mm²)
const STANDARD_SIZES: &[(f64, f64)] = &[
    // (size mm², ref base ampacity Cu/XLPE free air 30°C)
    (1.5, 23.0),
    (2.5, 31.0),
    (4.0, 42.0),
    (6.0, 54.0),
    (10.0, 75.0),
    (16.0, 100.0),
    (25.0, 127.0),
    (35.0, 158.0),
    (50.0, 192.0),
    (70.0, 246.0),
    (95.0, 298.0),
    (120.0, 346.0),
    (150.0, 399.0),
    (185.0, 456.0),
    (240.0, 538.0),
    (300.0, 621.0),
    (400.0, 741.0),
    (500.0, 855.0),
    (630.0, 995.0),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CableSizingItem {
    pub branch_id: ElementId,
    pub branch_name: String,
    pub nominal_kv: f64,
    pub length_km: f64,
    pub current_size_mm2: f64,
    pub parallel_runs: usize,
    pub load_current_a: f64,
    pub derating_factor: f64,
    pub derated_ampacity_a: f64,
    pub loading_pct: f64,
    pub voltage_drop_pct: f64,
    pub min_sc_size_mm2: f64,
    pub recommended_size_mm2: f64,
    pub ampacity_ok: bool,
    pub vdrop_ok: bool,
    pub sc_thermal_ok: bool,
    pub overall_pass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CableSizingResult {
    pub cables: Vec<CableSizingItem>,
}

/// IEC 60364-5-52 / Table B.52.12 base ampacity tables (Cu/XLPE, 3 loaded conductors, 30°C air / 20°C soil).
/// Separate lookup tables per installation method (ratios vary nonlinearly with cross-section!).
const AMPACITY_TRAY_AIR: &[(f64, f64)] = &[
    (1.5, 23.0), (2.5, 31.0), (4.0, 42.0), (6.0, 54.0), (10.0, 75.0), (16.0, 100.0),
    (25.0, 127.0), (35.0, 158.0), (50.0, 192.0), (70.0, 246.0), (95.0, 298.0), (120.0, 346.0),
    (150.0, 399.0), (185.0, 456.0), (240.0, 538.0), (300.0, 621.0), (400.0, 741.0), (500.0, 855.0), (630.0, 995.0),
];
const AMPACITY_CONDUIT_WALL: &[(f64, f64)] = &[
    (1.5, 17.5), (2.5, 24.0), (4.0, 32.0), (6.0, 41.0), (10.0, 57.0), (16.0, 76.0),
    (25.0, 96.0), (35.0, 119.0), (50.0, 144.0), (70.0, 184.0), (95.0, 223.0), (120.0, 259.0),
    (150.0, 299.0), (185.0, 341.0), (240.0, 403.0), (300.0, 464.0), (400.0, 550.0), (500.0, 628.0), (630.0, 720.0),
];
const AMPACITY_DIRECT_BURIED: &[(f64, f64)] = &[
    (1.5, 24.0), (2.5, 32.0), (4.0, 41.0), (6.0, 51.0), (10.0, 68.0), (16.0, 89.0),
    (25.0, 114.0), (35.0, 138.0), (50.0, 163.0), (70.0, 202.0), (95.0, 240.0), (120.0, 274.0),
    (150.0, 310.0), (185.0, 348.0), (240.0, 404.0), (300.0, 456.0), (400.0, 520.0), (500.0, 588.0), (630.0, 665.0),
];
const AMPACITY_UNDERGROUND_DUCT: &[(f64, f64)] = &[
    (1.5, 20.0), (2.5, 27.0), (4.0, 35.0), (6.0, 44.0), (10.0, 59.0), (16.0, 77.0),
    (25.0, 99.0), (35.0, 120.0), (50.0, 142.0), (70.0, 176.0), (95.0, 210.0), (120.0, 240.0),
    (150.0, 272.0), (185.0, 307.0), (240.0, 357.0), (300.0, 403.0), (400.0, 462.0), (500.0, 522.0), (630.0, 590.0),
];

fn base_ampacity_for(size_mm2: f64, material: ConductorMaterial, insulation: InsulationType, method: InstallMethod) -> f64 {
    let table = match method {
        InstallMethod::TrayFreeAir => AMPACITY_TRAY_AIR,
        InstallMethod::ConduitInWall => AMPACITY_CONDUIT_WALL,
        InstallMethod::DirectBuried => AMPACITY_DIRECT_BURIED,
        InstallMethod::UndergroundDuct => AMPACITY_UNDERGROUND_DUCT,
    };
    let base_cu_xlpe = table
        .iter()
        .min_by(|a, b| (a.0 - size_mm2).abs().partial_cmp(&(b.0 - size_mm2).abs()).unwrap())
        .map(|x| x.1)
        .unwrap_or(200.0);

    let mat_factor = match material {
        ConductorMaterial::Copper => 1.0,
        ConductorMaterial::Aluminum => 0.78,
    };
    let ins_factor = match insulation {
        InsulationType::XLPE => 1.0,
        InsulationType::PVC => 0.82,
    };

    base_cu_xlpe * mat_factor * ins_factor
}

fn temp_derating(ambient_c: f64, insulation: InsulationType) -> f64 {
    let max_t = match insulation {
        InsulationType::XLPE => 90.0,
        InsulationType::PVC => 70.0,
    };
    let ref_t = 30.0;
    (((max_t - ambient_c) / (max_t - ref_t)).max(0.1)).sqrt().clamp(0.4, 1.15)
}

fn thermal_k_factor(material: ConductorMaterial, insulation: InsulationType) -> f64 {
    match (material, insulation) {
        (ConductorMaterial::Copper, InsulationType::XLPE) => 143.0,
        (ConductorMaterial::Copper, InsulationType::PVC) => 115.0,
        (ConductorMaterial::Aluminum, InsulationType::XLPE) => 94.0,
        (ConductorMaterial::Aluminum, InsulationType::PVC) => 76.0,
    }
}

/// Perform IEC 60364 / NEC cable ampacity, voltage drop, and adiabatic short-circuit thermal sizing.
pub fn run_cable_sizing(
    project: &Project,
    lf: Option<&LoadFlowResult>,
    sc: Option<&ShortCircuitResult>,
) -> CableSizingResult {
    let mut cables = Vec::new();
    let sqrt3 = 3.0_f64.sqrt();

    for br in &project.branches {
        if !br.in_service || br.kind != BranchKind::Cable {
            continue;
        }
        let from_kv = project.find_bus(br.from_bus).map(|b| b.nominal_kv).unwrap_or(0.4).max(0.1);
        let c = &br.cable;
        let runs = c.parallel_runs.max(1);

        // Operating current from Load Flow or nominal rating fallback
        let load_current_a = lf
            .and_then(|r| r.branches.iter().find(|b| b.branch_id == br.id))
            .map(|b| b.i_from_a)
            .unwrap_or_else(|| (br.rating_mva * 1000.0) / (sqrt3 * from_kv));

        let k_temp = temp_derating(c.ambient_temp_c, c.insulation);
        let derating = k_temp * c.grouping_factor.clamp(0.3, 1.0) * c.soil_factor.clamp(0.5, 1.2);
        let single_amp = base_ampacity_for(c.cross_section_mm2, c.material, c.insulation, c.install_method);
        let derated_ampacity_a = single_amp * derating * runs as f64;
        let loading_pct = if derated_ampacity_a > 1e-3 {
            (load_current_a / derated_ampacity_a) * 100.0
        } else {
            999.0
        };

        // Voltage drop (%): sqrt(3) * I * L * (R cos φ + X sin φ) / (V * 1000) * 100
        let rho_ohm_mm2_km = match c.material {
            ConductorMaterial::Copper => 22.5,   // at operating temp
            ConductorMaterial::Aluminum => 36.0,
        };
        let r_ohm_km = rho_ohm_mm2_km / (c.cross_section_mm2.max(1.0) * runs as f64);
        let x_ohm_km = 0.085 / runs as f64;
        let pf = c.power_factor.clamp(0.5, 0.999);
        let sin_phi = (1.0 - pf * pf).sqrt();
        let dv_v = sqrt3 * load_current_a * br.length_km.max(0.01) * (r_ohm_km * pf + x_ohm_km * sin_phi);
        let voltage_drop_pct = (dv_v / (from_kv * 1000.0)) * 100.0;

        // Short-circuit adiabatic withstand: S_min = I_sc * sqrt(t) / k (per parallel conductor)
        let i_sc_a = sc
            .and_then(|r| r.buses.iter().find(|b| b.bus_id == br.from_bus))
            .map(|b| b.ik_3ph_ka * 1000.0)
            .unwrap_or(10_000.0);
        let k_th = thermal_k_factor(c.material, c.insulation);
        let min_sc_size_mm2 = (i_sc_a / runs as f64) * c.fault_clearing_time_s.max(0.01).sqrt() / k_th;

        // Recommend smallest standard size that satisfies both ampacity & SC thermal withstand
        let req_amp_per_run = load_current_a / (derating * runs as f64).max(0.01);
        let rec_size = STANDARD_SIZES
            .iter()
            .find(|&&(sz, _)| {
                let amp = base_ampacity_for(sz, c.material, c.insulation, c.install_method);
                amp >= req_amp_per_run && sz >= min_sc_size_mm2
            })
            .map(|&(sz, _)| sz)
            .unwrap_or(630.0);

        let ampacity_ok = loading_pct <= 100.0;
        let vdrop_ok = voltage_drop_pct <= 5.0;
        let sc_thermal_ok = c.cross_section_mm2 >= min_sc_size_mm2;

        cables.push(CableSizingItem {
            branch_id: br.id,
            branch_name: br.name.clone(),
            nominal_kv: from_kv,
            length_km: br.length_km,
            current_size_mm2: c.cross_section_mm2,
            parallel_runs: runs,
            load_current_a,
            derating_factor: derating,
            derated_ampacity_a,
            loading_pct,
            voltage_drop_pct,
            min_sc_size_mm2,
            recommended_size_mm2: rec_size,
            ampacity_ok,
            vdrop_ok,
            sc_thermal_ok,
            overall_pass: ampacity_ok && vdrop_ok && sc_thermal_ok,
        });
    }

    CableSizingResult { cables }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iec_60364_ampacity_tables_are_monotonic_and_complete() {
        for (name, tbl) in [
            ("TrayAir", AMPACITY_TRAY_AIR),
            ("ConduitWall", AMPACITY_CONDUIT_WALL),
            ("DirectBuried", AMPACITY_DIRECT_BURIED),
            ("UndergroundDuct", AMPACITY_UNDERGROUND_DUCT),
        ] {
            assert_eq!(tbl.len(), STANDARD_SIZES.len(), "{name} table length mismatch");
            for pair in tbl.windows(2) {
                assert!(pair[1].0 > pair[0].0, "{name} sizes not strictly increasing");
                assert!(pair[1].1 > pair[0].1, "{name} ampacity not strictly increasing at {} mm2", pair[1].0);
            }
        }
        // Check reference 240 mm2 Cu/XLPE values
        assert_eq!(AMPACITY_TRAY_AIR.iter().find(|&&(s, _)| s == 240.0).unwrap().1, 538.0);
        assert_eq!(AMPACITY_DIRECT_BURIED.iter().find(|&&(s, _)| s == 240.0).unwrap().1, 404.0);
    }
}
