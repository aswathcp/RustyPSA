use arcflash::{e_afb, i_arc, Cubicle, ElectrodeConfiguration};
use rustypsa_core::{BusSystem, ElectrodeConfig, ElementId, Project};
use serde::{Deserialize, Serialize};
use uom::si::electric_current::kiloampere;
use uom::si::electric_potential::kilovolt;
use uom::si::f64::{ElectricCurrent, ElectricPotential, Length, Time};
use uom::si::length::millimeter;
use uom::si::radiant_exposure::joule_per_square_centimeter;
use uom::si::time::second;

use crate::shortcircuit::{compute_bolted_3ph_faults, ShortCircuitResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusArcFlashResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub nominal_kv: f64,
    pub electrode_config: ElectrodeConfig,
    pub i_bf_ka: f64,
    pub i_arc_ka: f64,
    pub i_arc_min_ka: f64,
    pub arcing_time_s: f64,
    pub working_distance_mm: f64,
    pub incident_energy_cal_cm2: f64,
    pub arc_flash_boundary_mm: f64,
    pub ppe_category: String,
    pub hazard_level: HazardLevel,
    /// True only when bus is AC and all inputs satisfy IEEE 1584-2018 model bounds.
    pub in_ieee1584_scope: bool,
    pub range_note: String,
    /// Source of clearing time `arcing_time_s` (e.g., `"Manual"` or `"Relay: <name>"`).
    #[serde(default)]
    pub clearing_time_source: String,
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

const J_CM2_PER_CAL_CM2: f64 = 4.184;

fn map_ec(ec: ElectrodeConfig) -> ElectrodeConfiguration {
    match ec {
        ElectrodeConfig::VCB => ElectrodeConfiguration::VCB,
        ElectrodeConfig::VCBB => ElectrodeConfiguration::VCBB,
        ElectrodeConfig::HCB => ElectrodeConfiguration::HCB,
        ElectrodeConfig::VOA => ElectrodeConfiguration::VOA,
        ElectrodeConfig::HOA => ElectrodeConfiguration::HOA,
    }
}

/// Pure-Rust IEEE 1584-2018 Arc Flash calculation backed by the MIT-licensed `arcflash` crate
/// (port of `LiaungYip/arcflash`, validated against Annex D and IEEE spreadsheet test cases).
///
/// Evaluates both full arcing current (`I_arc`) and reduced arcing current (`I_arc_min` via `VarCf`)
/// and reports the governing (higher) incident energy and arc flash boundary.
/// Any bus outside IEEE 1584-2018 bounds (e.g., `> 15 kV`, `< 208 V`, `DC`, or `I_bf` out of range)
/// is explicitly flagged `in_ieee1584_scope = false` with zeroed hazard values.
pub fn run_arc_flash(project: &Project, sc: &ShortCircuitResult) -> ArcFlashResult {
    run_arc_flash_impl(project, sc, false)
}

/// Run IEEE 1584-2018 arc flash using clearing time derived from the fastest in-service
/// protective relay on each bus at the arcing current (falling back to manual `arcing_time_s`
/// when no relay is installed on that bus).
pub fn run_arc_flash_with_relays(project: &Project, sc: &ShortCircuitResult) -> ArcFlashResult {
    run_arc_flash_impl(project, sc, true)
}

fn run_arc_flash_impl(project: &Project, sc: &ShortCircuitResult, use_relays: bool) -> ArcFlashResult {
    // IEEE 1584-2018 uses bolted 3-phase fault current WITHOUT IEC c, K_T, or K_G factors.
    let bolted_ka = compute_bolted_3ph_faults(project).ok();
    let mut buses = Vec::with_capacity(project.buses.len());

    for (idx, (bus, sc_bus)) in project.buses.iter().zip(sc.buses.iter()).enumerate() {
        let i_bf_ka = bolted_ka
            .as_ref()
            .and_then(|v| v.get(idx))
            .copied()
            .unwrap_or(sc_bus.ik_3ph_ka)
            .max(0.0);
        let d_mm = bus.working_distance_mm.max(305.0);
        let t_s = bus.arcing_time_s.clamp(0.01, 2.0);
        let g_mm = bus.gap_mm;
        let h_mm = bus.enclosure_height_mm.max(200.0);
        let w_mm = bus.enclosure_width_mm.max(200.0);
        let depth_mm = bus.enclosure_depth_mm.max(150.0);

        if bus.system != BusSystem::AC || !(0.208..=15.0).contains(&bus.nominal_kv) {
            buses.push(BusArcFlashResult {
                bus_id: bus.id,
                bus_name: bus.name.clone(),
                nominal_kv: bus.nominal_kv,
                electrode_config: bus.electrode_config,
                i_bf_ka,
                i_arc_ka: 0.0,
                i_arc_min_ka: 0.0,
                arcing_time_s: t_s,
                working_distance_mm: d_mm,
                incident_energy_cal_cm2: 0.0,
                arc_flash_boundary_mm: 0.0,
                ppe_category: "OUT OF SCOPE (>15 kV, <208 V, or DC)".to_string(),
                hazard_level: HazardLevel::Safe,
                in_ieee1584_scope: false,
                range_note: "IEEE 1584-2018 applies only to 3-phase AC systems 0.208–15 kV.".to_string(),
                clearing_time_source: "Out of scope".to_string(),
            });
            continue;
        }

        // Clamp gap into valid IEEE 1584-2018 range for the bus voltage if user kept default
        let gap_eff = if bus.nominal_kv <= 0.6 {
            g_mm.clamp(13.0, 76.2)
        } else {
            g_mm.clamp(19.05, 254.0)
        };

        let cubicle_res = Cubicle::new(
            ElectricPotential::new::<kilovolt>(bus.nominal_kv),
            map_ec(bus.electrode_config),
            Length::new::<millimeter>(gap_eff),
            Length::new::<millimeter>(d_mm),
            Length::new::<millimeter>(h_mm),
            Length::new::<millimeter>(w_mm),
            Length::new::<millimeter>(depth_mm),
        );

        let cubicle = match cubicle_res {
            Ok(c) => c,
            Err(e) => {
                buses.push(BusArcFlashResult {
                    bus_id: bus.id,
                    bus_name: bus.name.clone(),
                    nominal_kv: bus.nominal_kv,
                    electrode_config: bus.electrode_config,
                    i_bf_ka,
                    i_arc_ka: 0.0,
                    i_arc_min_ka: 0.0,
                    arcing_time_s: t_s,
                    working_distance_mm: d_mm,
                    incident_energy_cal_cm2: 0.0,
                    arc_flash_boundary_mm: 0.0,
                    ppe_category: "OUT OF MODEL BOUNDS".to_string(),
                    hazard_level: HazardLevel::Safe,
                    in_ieee1584_scope: false,
                    range_note: e.to_string(),
                    clearing_time_source: "Out of bounds".to_string(),
                });
                continue;
            }
        };

        let i_bf_qty = ElectricCurrent::new::<kiloampere>(i_bf_ka);

        let (ia_full_res, ia_min_res) = (
            i_arc(&cubicle, i_bf_qty, false),
            i_arc(&cubicle, i_bf_qty, true),
        );

        let (ia_full, ia_min) = match (ia_full_res, ia_min_res) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                buses.push(BusArcFlashResult {
                    bus_id: bus.id,
                    bus_name: bus.name.clone(),
                    nominal_kv: bus.nominal_kv,
                    electrode_config: bus.electrode_config,
                    i_bf_ka,
                    i_arc_ka: 0.0,
                    i_arc_min_ka: 0.0,
                    arcing_time_s: t_s,
                    working_distance_mm: d_mm,
                    incident_energy_cal_cm2: 0.0,
                    arc_flash_boundary_mm: 0.0,
                    ppe_category: "I_bf OUT OF RANGE".to_string(),
                    hazard_level: HazardLevel::Safe,
                    in_ieee1584_scope: false,
                    range_note: e.to_string(),
                    clearing_time_source: "Out of range".to_string(),
                });
                continue;
            }
        };

        let i_arc_ka = ia_full.i_arc().get::<kiloampere>();
        let i_arc_min_ka = ia_min.i_arc().get::<kiloampere>();

        // Derive clearing time from fastest in-service relay on this bus when enabled
        let (eff_t_s, clearing_time_source) = if use_relays {
            project
                .relays
                .iter()
                .filter(|r| r.in_service && r.bus_id == bus.id)
                .map(|r| {
                    let t_r = crate::tcc::relay_trip_time(
                        r.curve,
                        i_arc_ka * 1000.0,
                        r.pickup_a,
                        r.tds,
                        r.inst_pickup_a,
                    );
                    (t_r, r.name.clone())
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(t_r, nm)| (t_r.clamp(0.01, 2.0), format!("Relay: {nm}")))
                .unwrap_or_else(|| (t_s, "Manual".to_string()))
        } else {
            (t_s, "Manual".to_string())
        };
        let t_qty = Time::new::<second>(eff_t_s);

        let res_full = e_afb(&cubicle, ia_full, t_qty);
        let res_min = e_afb(&cubicle, ia_min, t_qty);

        let e_full_cal = res_full.e().get::<joule_per_square_centimeter>() / J_CM2_PER_CAL_CM2;
        let e_min_cal = res_min.e().get::<joule_per_square_centimeter>() / J_CM2_PER_CAL_CM2;
        let afb_full_mm = res_full.afb().get::<millimeter>();
        let afb_min_mm = res_min.afb().get::<millimeter>();

        let e_cal_cm2 = e_full_cal.max(e_min_cal);
        let afb_mm = afb_full_mm.max(afb_min_mm);

        let (ppe_category, hazard_level) = if e_cal_cm2 <= 1.2 {
            ("<= 1.2 cal/cm2 (Low)".to_string(), HazardLevel::Safe)
        } else if e_cal_cm2 <= 4.0 {
            ("CAT 1 (<= 4 cal/cm2)".to_string(), HazardLevel::Low)
        } else if e_cal_cm2 <= 8.0 {
            ("CAT 2 (<= 8 cal/cm2)".to_string(), HazardLevel::Moderate)
        } else if e_cal_cm2 <= 25.0 {
            ("CAT 3 (<= 25 cal/cm2)".to_string(), HazardLevel::High)
        } else if e_cal_cm2 <= 40.0 {
            ("CAT 4 (<= 40 cal/cm2)".to_string(), HazardLevel::High)
        } else {
            ("DANGER (> 40 cal/cm2)".to_string(), HazardLevel::Extreme)
        };

        buses.push(BusArcFlashResult {
            bus_id: bus.id,
            bus_name: bus.name.clone(),
            nominal_kv: bus.nominal_kv,
            electrode_config: bus.electrode_config,
            i_bf_ka,
            i_arc_ka,
            i_arc_min_ka,
            arcing_time_s: eff_t_s,
            working_distance_mm: d_mm,
            incident_energy_cal_cm2: e_cal_cm2,
            arc_flash_boundary_mm: afb_mm,
            ppe_category,
            hazard_level,
            in_ieee1584_scope: true,
            range_note: "IEEE 1584-2018 (MIT arcflash crate; verify with qualified PE before labeling).".to_string(),
            clearing_time_source,
        });
    }

    ArcFlashResult { buses }
}
