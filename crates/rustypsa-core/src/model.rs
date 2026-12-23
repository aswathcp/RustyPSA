use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type ElementId = u64;

pub const RPSA_MAGIC: &str = "RUSTYPSA";
pub const RPSA_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid network: {0}")]
    Validation(String),
}

/// Proper versioned `.rpsa` project file envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpsaFile {
    pub magic: String,
    pub format_version: u32,
    pub app_version: String,
    pub saved_at: DateTime<Utc>,
    pub project: Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Standard {
    IEC,
    IEEE,
}

impl Standard {
    pub fn label(self) -> &'static str {
        match self {
            Standard::IEC => "IEC (60909 / 60364)",
            Standard::IEEE => "IEEE (C37 / 1584)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadFlowMethod {
    NewtonRaphson,
    GaussSeidel,
}

impl LoadFlowMethod {
    pub fn label(self) -> &'static str {
        match self {
            LoadFlowMethod::NewtonRaphson => "Newton-Raphson",
            LoadFlowMethod::GaussSeidel => "Gauss-Seidel",
        }
    }
}

fn default_split_factor() -> f64 { 0.65 }
fn default_format_version() -> u32 { 2 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundingParams {
    pub soil_resistivity_ohm_m: f64,
    pub surface_layer_ohm_m: f64,
    pub surface_thickness_m: f64,
    pub grid_length_m: f64,
    pub grid_width_m: f64,
    pub mesh_spacing_m: f64,
    pub buried_depth_m: f64,
    pub conductor_total_m: f64,
    pub rod_count: usize,
    pub rod_length_m: f64,
    pub fault_duration_s: f64,
    pub body_weight_kg: u32, // 50 or 70 kg per IEEE 80
    #[serde(default = "default_split_factor")]
    pub split_factor_sf: f64,
}

impl Default for GroundingParams {
    fn default() -> Self {
        Self {
            soil_resistivity_ohm_m: 100.0,
            surface_layer_ohm_m: 3000.0,
            surface_thickness_m: 0.10,
            grid_length_m: 60.0,
            grid_width_m: 40.0,
            mesh_spacing_m: 10.0,
            buried_depth_m: 0.60,
            conductor_total_m: 580.0,
            rod_count: 16,
            rod_length_m: 3.0,
            fault_duration_s: 0.5,
            body_weight_kg: 70,
            split_factor_sf: default_split_factor(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StabilityParams {
    pub fault_clearing_time_s: f64,
    pub sim_duration_s: f64,
    pub inertia_h_s: f64,
    pub damping_d: f64,
}

impl Default for StabilityParams {
    fn default() -> Self {
        Self {
            fault_clearing_time_s: 0.14,
            sim_duration_s: 3.5,
            inertia_h_s: 4.0,
            damping_d: 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShortCircuitCase {
    Maximum,
    Minimum,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortCircuitParams {
    pub case: ShortCircuitCase,
    pub fault_resistance_ohm: f64,
    pub fault_reactance_ohm: f64,
    pub clearing_time_s: f64,
    pub contact_parting_ms: f64,
    pub lv_tolerance_pct: f64, // 6.0 or 10.0%
}

impl Default for ShortCircuitParams {
    fn default() -> Self {
        Self {
            case: ShortCircuitCase::Maximum,
            fault_resistance_ohm: 0.0,
            fault_reactance_ohm: 0.0,
            clearing_time_s: 1.0,
            contact_parting_ms: 50.0,
            lv_tolerance_pct: 6.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReliabilityParams {
    pub failure_rate_per_branch_yr: f64,
    pub mean_repair_time_hr: f64,
}

impl Default for ReliabilityParams {
    fn default() -> Self {
        Self {
            failure_rate_per_branch_yr: 0.12,
            mean_repair_time_hr: 2.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSettings {
    pub frequency_hz: f64,
    pub base_mva: f64,
    pub standard: Standard,
    pub load_flow_method: LoadFlowMethod,
    pub lf_tolerance: f64,
    pub lf_max_iter: usize,
    pub ambient_temp_c: f64,
    pub min_voltage_pu: f64,
    pub max_voltage_pu: f64,
    pub author: String,
    pub company: String,
    #[serde(default)]
    pub grounding: GroundingParams,
    #[serde(default)]
    pub stability: StabilityParams,
    #[serde(default)]
    pub short_circuit: ShortCircuitParams,
    #[serde(default)]
    pub reliability: ReliabilityParams,
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            frequency_hz: 50.0,
            base_mva: 100.0,
            standard: Standard::IEC,
            load_flow_method: LoadFlowMethod::NewtonRaphson,
            lf_tolerance: 1e-6,
            lf_max_iter: 50,
            ambient_temp_c: 40.0,
            min_voltage_pu: 0.95,
            max_voltage_pu: 1.05,
            author: "Engineer".to_string(),
            company: "RustyPSA Studio".to_string(),
            grounding: GroundingParams::default(),
            stability: StabilityParams::default(),
            short_circuit: ShortCircuitParams::default(),
            reliability: ReliabilityParams::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BusType {
    Slack,
    PV,
    PQ,
}

impl BusType {
    pub fn short(self) -> &'static str {
        match self {
            BusType::Slack => "SLK",
            BusType::PV => "PV",
            BusType::PQ => "PQ",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElectrodeConfig {
    VCB,
    VCBB,
    HCB,
    VOA,
    HOA,
}

impl ElectrodeConfig {
    pub fn label(self) -> &'static str {
        match self {
            ElectrodeConfig::VCB => "VCB (Vert. Conductors in Box)",
            ElectrodeConfig::VCBB => "VCBB (Vert. Terminated at Barrier)",
            ElectrodeConfig::HCB => "HCB (Horiz. Conductors in Box)",
            ElectrodeConfig::VOA => "VOA (Vert. Conductors in Open Air)",
            ElectrodeConfig::HOA => "HOA (Horiz. Conductors in Open Air)",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BusSystem {
    #[default]
    AC,
    DC,
}

impl BusSystem {
    pub fn short(self) -> &'static str {
        match self {
            BusSystem::AC => "AC",
            BusSystem::DC => "DC",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bus {
    pub id: ElementId,
    pub name: String,
    pub nominal_kv: f64,
    #[serde(default)]
    pub system: BusSystem,
    pub bus_type: BusType,
    pub v_set_pu: f64,
    pub angle_deg: f64,
    pub shunt_b_mvar: f64,
    pub x: f32,
    pub y: f32,
    pub horizontal: bool,
    // Arc flash (IEEE 1584-2018) parameters
    pub electrode_config: ElectrodeConfig,
    pub gap_mm: f64,
    pub working_distance_mm: f64,
    pub enclosure_width_mm: f64,
    pub enclosure_height_mm: f64,
    pub enclosure_depth_mm: f64,
    pub arcing_time_s: f64,
    // Switchgear / Breaker interrupting duty rating (kA rms)
    #[serde(default = "default_breaker_ka")]
    pub breaker_rating_ka: f64,
}

fn default_breaker_ka() -> f64 {
    25.0
}

impl Bus {
    pub fn new(
        id: ElementId,
        name: impl Into<String>,
        nominal_kv: f64,
        bus_type: BusType,
        x: f32,
        y: f32,
    ) -> Self {
        let (gap_mm, wd_mm, w, h, d, cfg) = if nominal_kv <= 1.0 {
            (32.0, 455.0, 508.0, 508.0, 508.0, ElectrodeConfig::VCB)
        } else if nominal_kv <= 15.0 {
            (153.0, 910.0, 915.0, 915.0, 915.0, ElectrodeConfig::VCB)
        } else {
            (254.0, 1220.0, 1220.0, 1220.0, 1220.0, ElectrodeConfig::VOA)
        };
        Self {
            id,
            name: name.into(),
            nominal_kv,
            system: BusSystem::AC,
            bus_type,
            v_set_pu: 1.0,
            angle_deg: 0.0,
            shunt_b_mvar: 0.0,
            x,
            y,
            horizontal: true,
            electrode_config: cfg,
            gap_mm,
            working_distance_mm: wd_mm,
            enclosure_width_mm: w,
            enclosure_height_mm: h,
            enclosure_depth_mm: d,
            arcing_time_s: 0.12,
            breaker_rating_ka: if nominal_kv <= 1.0 { 35.0 } else if nominal_kv <= 35.0 { 25.0 } else { 40.0 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BranchKind {
    Line,
    Transformer,
    Cable,
    Breaker,
    Switch,
    Fuse,
    BusCoupler,
}

impl BranchKind {
    pub fn label(self) -> &'static str {
        match self {
            BranchKind::Line => "Overhead Line",
            BranchKind::Transformer => "Transformer",
            BranchKind::Cable => "Cable",
            BranchKind::Breaker => "Circuit Breaker",
            BranchKind::Switch => "Isolator Switch",
            BranchKind::Fuse => "Fuse",
            BranchKind::BusCoupler => "Bus Coupler",
        }
    }

    pub fn is_switching_device(self) -> bool {
        matches!(
            self,
            BranchKind::Breaker | BranchKind::Switch | BranchKind::Fuse | BranchKind::BusCoupler
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConductorMaterial {
    Copper,
    Aluminum,
}

impl ConductorMaterial {
    pub fn label(self) -> &'static str {
        match self {
            ConductorMaterial::Copper => "Copper (Cu)",
            ConductorMaterial::Aluminum => "Aluminum (Al)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsulationType {
    XLPE,
    PVC,
}

impl InsulationType {
    pub fn label(self) -> &'static str {
        match self {
            InsulationType::XLPE => "XLPE (90°C)",
            InsulationType::PVC => "PVC (70°C)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallMethod {
    TrayFreeAir,
    ConduitInWall,
    DirectBuried,
    UndergroundDuct,
}

impl InstallMethod {
    pub fn label(self) -> &'static str {
        match self {
            InstallMethod::TrayFreeAir => "Tray / Free Air (Method E)",
            InstallMethod::ConduitInWall => "Conduit (Method B)",
            InstallMethod::DirectBuried => "Direct Buried (Method D)",
            InstallMethod::UndergroundDuct => "Underground Duct",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CableSpec {
    pub material: ConductorMaterial,
    pub insulation: InsulationType,
    pub install_method: InstallMethod,
    pub cross_section_mm2: f64,
    pub parallel_runs: usize,
    pub ambient_temp_c: f64,
    pub grouping_factor: f64,
    pub soil_factor: f64,
    pub fault_clearing_time_s: f64,
    pub power_factor: f64,
}

impl Default for CableSpec {
    fn default() -> Self {
        Self {
            material: ConductorMaterial::Copper,
            insulation: InsulationType::XLPE,
            install_method: InstallMethod::TrayFreeAir,
            cross_section_mm2: 185.0,
            parallel_runs: 1,
            ambient_temp_c: 40.0,
            grouping_factor: 0.85,
            soil_factor: 1.0,
            fault_clearing_time_s: 0.2,
            power_factor: 0.85,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Branch {
    pub id: ElementId,
    pub name: String,
    pub from_bus: ElementId,
    pub to_bus: ElementId,
    pub kind: BranchKind,
    pub r_pu: f64,
    pub x_pu: f64,
    pub b_pu: f64,
    pub r0_pu: f64,
    pub x0_pu: f64,
    pub rating_mva: f64,
    pub length_km: f64,
    pub tap_ratio: f64,
    pub phase_shift_deg: f64,
    #[serde(default = "default_vector_group")]
    pub vector_group: String,
    /// Neutral earthing resistance (Ω) on the grounded winding (0 = solidly grounded).
    #[serde(default)]
    pub neutral_r_ohm: f64,
    /// Neutral earthing reactance (Ω) on the grounded winding (0 = solidly grounded).
    #[serde(default)]
    pub neutral_x_ohm: f64,
    pub in_service: bool,
    pub cable: CableSpec,
}

fn default_vector_group() -> String {
    "Dyn11".to_string()
}

impl Branch {
    #[allow(clippy::too_many_arguments)]
    pub fn line(
        id: ElementId,
        name: impl Into<String>,
        from_bus: ElementId,
        to_bus: ElementId,
        r_pu: f64,
        x_pu: f64,
        b_pu: f64,
        rating_mva: f64,
        length_km: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            from_bus,
            to_bus,
            kind: BranchKind::Line,
            r_pu,
            x_pu,
            b_pu,
            r0_pu: r_pu * 2.5,
            x0_pu: x_pu * 3.0,
            rating_mva,
            length_km,
            tap_ratio: 1.0,
            phase_shift_deg: 0.0,
            vector_group: String::new(),
            neutral_r_ohm: 0.0,
            neutral_x_ohm: 0.0,
            in_service: true,
            cable: CableSpec::default(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn transformer(
        id: ElementId,
        name: impl Into<String>,
        from_bus: ElementId,
        to_bus: ElementId,
        r_pu: f64,
        x_pu: f64,
        rating_mva: f64,
        tap_ratio: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            from_bus,
            to_bus,
            kind: BranchKind::Transformer,
            r_pu,
            x_pu,
            b_pu: 0.0,
            r0_pu: r_pu,
            x0_pu: x_pu * 0.95,
            rating_mva,
            length_km: 0.0,
            tap_ratio,
            phase_shift_deg: 0.0,
            vector_group: "Dyn11".to_string(),
            neutral_r_ohm: 0.0,
            neutral_x_ohm: 0.0,
            in_service: true,
            cable: CableSpec::default(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cable(
        id: ElementId,
        name: impl Into<String>,
        from_bus: ElementId,
        to_bus: ElementId,
        r_pu: f64,
        x_pu: f64,
        b_pu: f64,
        rating_mva: f64,
        length_km: f64,
        cable: CableSpec,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            from_bus,
            to_bus,
            kind: BranchKind::Cable,
            r_pu,
            x_pu,
            b_pu,
            r0_pu: r_pu * 2.0,
            x0_pu: x_pu * 2.2,
            rating_mva,
            length_km,
            tap_ratio: 1.0,
            phase_shift_deg: 0.0,
            vector_group: String::new(),
            neutral_r_ohm: 0.0,
            neutral_x_ohm: 0.0,
            in_service: true,
            cable,
        }
    }

    pub fn switching_device(
        id: ElementId,
        name: impl Into<String>,
        from_bus: ElementId,
        to_bus: ElementId,
        kind: BranchKind,
        rating_mva: f64,
        closed: bool,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            from_bus,
            to_bus,
            kind,
            r_pu: 1e-6,
            x_pu: 1e-5,
            b_pu: 0.0,
            r0_pu: 1e-6,
            x0_pu: 1e-5,
            rating_mva,
            length_km: 0.0,
            tap_ratio: 1.0,
            phase_shift_deg: 0.0,
            vector_group: String::new(),
            neutral_r_ohm: 0.0,
            neutral_x_ohm: 0.0,
            in_service: closed,
            cable: CableSpec::default(),
        }
    }

    pub fn breaker(id: ElementId, name: impl Into<String>, from_bus: ElementId, to_bus: ElementId, rating_mva: f64, closed: bool) -> Self {
        Self::switching_device(id, name, from_bus, to_bus, BranchKind::Breaker, rating_mva, closed)
    }

    pub fn switch(id: ElementId, name: impl Into<String>, from_bus: ElementId, to_bus: ElementId, rating_mva: f64, closed: bool) -> Self {
        Self::switching_device(id, name, from_bus, to_bus, BranchKind::Switch, rating_mva, closed)
    }

    pub fn fuse(id: ElementId, name: impl Into<String>, from_bus: ElementId, to_bus: ElementId, rating_mva: f64, closed: bool) -> Self {
        Self::switching_device(id, name, from_bus, to_bus, BranchKind::Fuse, rating_mva, closed)
    }

    pub fn bus_coupler(id: ElementId, name: impl Into<String>, from_bus: ElementId, to_bus: ElementId, rating_mva: f64, closed: bool) -> Self {
        Self::switching_device(id, name, from_bus, to_bus, BranchKind::BusCoupler, rating_mva, closed)
    }

    /// Convert transformer nameplate `%Z` and `X/R` on `self.rating_mva` to system `base_mva` per-unit.
    pub fn set_from_nameplate_pct_z(&mut self, z_pct: f64, x_over_r: f64, base_mva: f64) {
        let z_pu = (z_pct.max(0.01) / 100.0) * (base_mva.max(0.1) / self.rating_mva.max(0.1));
        let xr = x_over_r.max(0.1);
        self.r_pu = z_pu / (1.0 + xr * xr).sqrt();
        self.x_pu = self.r_pu * xr;
    }

    /// Compute transformer nameplate `%Z` on `self.rating_mva` from system `base_mva` per-unit.
    pub fn nameplate_pct_z(&self, base_mva: f64) -> f64 {
        let z_pu = (self.r_pu * self.r_pu + self.x_pu * self.x_pu).sqrt();
        z_pu * (self.rating_mva.max(0.1) / base_mva.max(0.1)) * 100.0
    }

    /// Convert physical line/cable `r_ohm_km`, `x_ohm_km` and `self.length_km` to per-unit on `nominal_kv` & `base_mva`.
    pub fn set_from_ohm_per_km(&mut self, r_ohm_km: f64, x_ohm_km: f64, nominal_kv: f64, base_mva: f64) {
        let z_base = (nominal_kv.max(0.05) * nominal_kv.max(0.05)) / base_mva.max(0.1);
        let len = self.length_km.max(0.001);
        self.r_pu = (r_ohm_km.max(0.0) * len) / z_base;
        self.x_pu = (x_ohm_km.max(1e-5) * len) / z_base;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Generator {
    pub id: ElementId,
    pub name: String,
    pub bus_id: ElementId,
    pub p_mw: f64,
    pub q_mvar: f64,
    pub q_min_mvar: f64,
    pub q_max_mvar: f64,
    pub v_set_pu: f64,
    pub s_rated_mva: f64,
    pub x_d_pp_pu: f64,
    pub x2_pu: f64,
    pub x0_pu: f64,
    pub rx_ratio: f64,
    pub in_service: bool,
    pub is_utility_grid: bool,
    pub sc_mva: f64,
    /// Optional marginal generation cost ($/MWh) for economic dispatch / OPF.
    #[serde(default)]
    pub cost_usd_per_mwh: Option<f64>,
}

impl Generator {
    pub fn new(
        id: ElementId,
        name: impl Into<String>,
        bus_id: ElementId,
        p_mw: f64,
        s_rated_mva: f64,
        v_set_pu: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            bus_id,
            p_mw,
            q_mvar: 0.0,
            q_min_mvar: -s_rated_mva * 0.45,
            q_max_mvar: s_rated_mva * 0.65,
            v_set_pu,
            s_rated_mva,
            x_d_pp_pu: 0.14,
            x2_pu: 0.15,
            x0_pu: 0.06,
            rx_ratio: 0.08,
            in_service: true,
            is_utility_grid: false,
            sc_mva: 0.0,
            cost_usd_per_mwh: None,
        }
    }

    pub fn utility_grid(
        id: ElementId,
        name: impl Into<String>,
        bus_id: ElementId,
        sc_mva: f64,
        rx_ratio: f64,
        v_set_pu: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            bus_id,
            p_mw: 0.0,
            q_mvar: 0.0,
            q_min_mvar: -500.0,
            q_max_mvar: 500.0,
            v_set_pu,
            s_rated_mva: sc_mva,
            x_d_pp_pu: 0.02,
            x2_pu: 0.02,
            x0_pu: 0.03,
            rx_ratio,
            in_service: true,
            is_utility_grid: true,
            sc_mva,
            cost_usd_per_mwh: None,
        }
    }
}

/// Dedicated inverter-based Solar PV plant / array element (3.3).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolarPv {
    pub id: ElementId,
    pub name: String,
    pub bus_id: ElementId,
    pub p_rated_mw: f64,
    pub p_set_mw: f64,
    pub q_set_mvar: f64,
    pub inverter_kva: f64,
    pub power_factor: f64,
    pub in_service: bool,
}

/// Dedicated Battery Energy Storage System (BESS) element (3.3 / 3.5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryEss {
    pub id: ElementId,
    pub name: String,
    pub bus_id: ElementId,
    pub p_rated_mw: f64,
    pub energy_mwh: f64,
    pub soc_pct: f64,
    pub roundtrip_eff: f64,
    pub in_service: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ConverterKind {
    #[default]
    Rectifier,
    BatteryCharger,
    Inverter,
    DcDc,
}

/// Dedicated AC/DC or DC/DC power converter element (3.3 / 3.5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Converter {
    pub id: ElementId,
    pub name: String,
    pub kind: ConverterKind,
    pub from_bus: ElementId,
    pub to_bus: ElementId,
    pub rated_mw: f64,
    pub efficiency: f64,
    pub v_dc_set_pu: f64,
    pub in_service: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LoadModel {
    #[default]
    ConstantPower,
    ConstantCurrent,
    ConstantImpedance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Load {
    pub id: ElementId,
    pub name: String,
    pub bus_id: ElementId,
    pub p_mw: f64,
    pub q_mvar: f64,
    pub in_service: bool,
    /// Optional user-defined harmonic current injections `(order h, fraction of fundamental)`.
    #[serde(default)]
    pub harmonic_spectrum: Vec<(usize, f64)>,
    /// ZIP load characteristic (defaults to ConstantPower for full backwards compatibility).
    #[serde(default)]
    pub load_model: LoadModel,
}

impl Load {
    pub fn new(id: ElementId, name: impl Into<String>, bus_id: ElementId, p_mw: f64, q_mvar: f64) -> Self {
        Self {
            id,
            name: name.into(),
            bus_id,
            p_mw,
            q_mvar,
            in_service: true,
            harmonic_spectrum: Vec::new(),
            load_model: LoadModel::ConstantPower,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Motor {
    pub id: ElementId,
    pub name: String,
    pub bus_id: ElementId,
    pub rated_kw: f64,
    pub efficiency: f64,
    pub power_factor: f64,
    pub lrc_multiplier: f64,
    pub lr_power_factor: f64,
    pub inertia_h_s: f64,
    pub load_torque_pct: f64,
    #[serde(default = "default_motor_rx")]
    pub rx_ratio: f64,
    pub in_service: bool,
}

fn default_motor_rx() -> f64 { 0.15 }

impl Motor {
    pub fn new(
        id: ElementId,
        name: impl Into<String>,
        bus_id: ElementId,
        rated_kw: f64,
        efficiency: f64,
        power_factor: f64,
        lrc_multiplier: f64,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            bus_id,
            rated_kw,
            efficiency,
            power_factor,
            lrc_multiplier,
            lr_power_factor: 0.22,
            inertia_h_s: 1.8,
            load_torque_pct: 35.0,
            rx_ratio: default_motor_rx(),
            in_service: true,
        }
    }

    pub fn input_mw(&self) -> f64 {
        (self.rated_kw / 1000.0) / self.efficiency.max(0.1)
    }

    pub fn input_mvar(&self) -> f64 {
        let p = self.input_mw();
        let pf = self.power_factor.clamp(0.1, 0.9999);
        p * (1.0 - pf * pf).sqrt() / pf
    }

    pub fn rated_mva(&self) -> f64 {
        let p = self.input_mw();
        p / self.power_factor.clamp(0.1, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelayCurve {
    IecStandardInverse,
    IecVeryInverse,
    IecExtremelyInverse,
    IeeeModeratelyInverse,
    IeeeVeryInverse,
}

impl RelayCurve {
    pub fn label(self) -> &'static str {
        match self {
            RelayCurve::IecStandardInverse => "IEC Standard Inverse (SI)",
            RelayCurve::IecVeryInverse => "IEC Very Inverse (VI)",
            RelayCurve::IecExtremelyInverse => "IEC Extremely Inverse (EI)",
            RelayCurve::IeeeModeratelyInverse => "IEEE Moderately Inverse",
            RelayCurve::IeeeVeryInverse => "IEEE Very Inverse",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtectiveDevice {
    pub id: ElementId,
    pub name: String,
    pub bus_id: ElementId,
    pub pickup_a: f64,
    pub tds: f64,
    pub inst_pickup_a: f64,
    pub curve: RelayCurve,
    pub in_service: bool,
}

impl ProtectiveDevice {
    pub fn new(
        id: ElementId,
        name: impl Into<String>,
        bus_id: ElementId,
        pickup_a: f64,
        tds: f64,
        curve: RelayCurve,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            bus_id,
            pickup_a,
            tds,
            inst_pickup_a: pickup_a * 8.0,
            curve,
            in_service: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    pub name: String,
    pub description: String,
    pub settings: SystemSettings,
    pub buses: Vec<Bus>,
    pub branches: Vec<Branch>,
    pub generators: Vec<Generator>,
    pub loads: Vec<Load>,
    pub motors: Vec<Motor>,
    #[serde(default)]
    pub relays: Vec<ProtectiveDevice>,
    #[serde(default)]
    pub solar_pvs: Vec<SolarPv>,
    #[serde(default)]
    pub batteries: Vec<BatteryEss>,
    #[serde(default)]
    pub converters: Vec<Converter>,
    next_id: ElementId,
}

impl Project {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            format_version: default_format_version(),
            name: name.into(),
            description: description.into(),
            settings: SystemSettings::default(),
            buses: Vec::new(),
            branches: Vec::new(),
            generators: Vec::new(),
            loads: Vec::new(),
            motors: Vec::new(),
            relays: Vec::new(),
            solar_pvs: Vec::new(),
            batteries: Vec::new(),
            converters: Vec::new(),
            next_id: 1,
        }
    }

    pub fn alloc_id(&mut self) -> ElementId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn find_bus(&self, id: ElementId) -> Option<&Bus> {
        self.buses.iter().find(|b| b.id == id)
    }

    pub fn find_bus_mut(&mut self, id: ElementId) -> Option<&mut Bus> {
        self.buses.iter_mut().find(|b| b.id == id)
    }

    pub fn bus_name(&self, id: ElementId) -> &str {
        self.find_bus(id).map(|b| b.name.as_str()).unwrap_or("?")
    }

    pub fn add_bus(
        &mut self,
        name: impl Into<String>,
        nominal_kv: f64,
        bus_type: BusType,
        x: f32,
        y: f32,
    ) -> ElementId {
        let id = self.alloc_id();
        self.buses.push(Bus::new(id, name, nominal_kv, bus_type, x, y));
        id
    }

    /// Add a 3-winding transformer as an exact star-equivalent (fictitious neutral bus + 3 legs).
    /// Pairwise impedances (`z_ps_pu`, `z_pt_pu`, `z_st_pu`) are on system `base_mva`.
    /// Returns `(star_bus_id, [p_leg_id, s_leg_id, t_leg_id])`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_three_winding_transformer(
        &mut self,
        name: impl Into<String>,
        primary_bus: ElementId,
        secondary_bus: ElementId,
        tertiary_bus: ElementId,
        z_ps_pu: f64,
        z_pt_pu: f64,
        z_st_pu: f64,
        rating_mva: f64,
        x_over_r: f64,
    ) -> (ElementId, [ElementId; 3]) {
        let nm = name.into();
        let xp = 0.5 * (z_ps_pu + z_pt_pu - z_st_pu);
        let xs = 0.5 * (z_ps_pu + z_st_pu - z_pt_pu);
        let xt = 0.5 * (z_pt_pu + z_st_pu - z_ps_pu);
        let xr = x_over_r.max(1.0);

        let (px, py, pkv) = self
            .find_bus(primary_bus)
            .map(|b| (b.x, b.y, b.nominal_kv))
            .unwrap_or((0.0, 0.0, 132.0));
        let star_id = self.add_bus(format!("{nm}-Star"), pkv, BusType::PQ, px + 80.0, py + 40.0);

        let mut make_leg = |suffix: &str, to: ElementId, x_val: f64| {
            let id = self.alloc_id();
            let x_eff = x_val.max(1e-5);
            let r_eff = x_eff / xr;
            let mut br = Branch::transformer(id, format!("{nm}-{suffix}"), star_id, to, r_eff, x_eff, rating_mva, 1.0);
            br.vector_group = "YNyn0".to_string();
            self.branches.push(br);
            id
        };

        let p_leg = make_leg("P", primary_bus, xp);
        let s_leg = make_leg("S", secondary_bus, xs);
        let t_leg = make_leg("T", tertiary_bus, xt);
        (star_id, [p_leg, s_leg, t_leg])
    }

    pub fn remove_bus(&mut self, bus_id: ElementId) {
        self.buses.retain(|b| b.id != bus_id);
        self.branches.retain(|br| br.from_bus != bus_id && br.to_bus != bus_id);
        self.generators.retain(|g| g.bus_id != bus_id);
        self.loads.retain(|l| l.bus_id != bus_id);
        self.motors.retain(|m| m.bus_id != bus_id);
        self.relays.retain(|r| r.bus_id != bus_id);
        self.solar_pvs.retain(|s| s.bus_id != bus_id);
        self.batteries.retain(|b| b.bus_id != bus_id);
        self.converters.retain(|c| c.from_bus != bus_id && c.to_bus != bus_id);
    }

    pub fn remove_branch(&mut self, id: ElementId) {
        self.branches.retain(|b| b.id != id);
    }

    pub fn remove_generator(&mut self, id: ElementId) {
        self.generators.retain(|g| g.id != id);
    }

    pub fn remove_load(&mut self, id: ElementId) {
        self.loads.retain(|l| l.id != id);
    }

    pub fn remove_motor(&mut self, id: ElementId) {
        self.motors.retain(|m| m.id != id);
    }

    pub fn remove_relay(&mut self, id: ElementId) {
        self.relays.retain(|r| r.id != id);
    }

    pub fn connected_bus_ids(&self) -> std::collections::HashSet<ElementId> {
        let mut s = std::collections::HashSet::new();
        for br in &self.branches {
            if br.in_service {
                s.insert(br.from_bus);
                s.insert(br.to_bus);
            }
        }
        s
    }

    pub fn validate(&self) -> Vec<String> {
        let mut issues = Vec::new();
        if self.buses.is_empty() {
            issues.push("Project has no buses. Use '+ Bus' tool to place buses on the SLD.".to_string());
            return issues;
        }
        let slack_count = self.buses.iter().filter(|b| b.bus_type == BusType::Slack).count();
        if slack_count == 0 {
            issues.push("No Slack (swing) bus defined. Select a bus and set Bus Type = Slack.".to_string());
        } else if slack_count > 1 {
            issues.push(format!("{slack_count} Slack buses found; solvers use the first active Slack bus."));
        }
        if self.buses.len() > 1 {
            let connected = self.connected_bus_ids();
            for b in &self.buses {
                if !connected.contains(&b.id) {
                    issues.push(format!("Bus '{}' is isolated (not connected by any branch).", b.name));
                }
            }
        }
        for br in &self.branches {
            if self.find_bus(br.from_bus).is_none() || self.find_bus(br.to_bus).is_none() {
                issues.push(format!("Branch '{}' references a missing bus.", br.name));
            }
            if br.from_bus == br.to_bus {
                issues.push(format!("Branch '{}' connects a bus to itself.", br.name));
            }
            if br.r_pu.abs() < 1e-12 && br.x_pu.abs() < 1e-12 {
                issues.push(format!("Branch '{}' has zero impedance.", br.name));
            }
        }
        if self.generators.iter().all(|g| !g.in_service) {
            issues.push("No in-service generators or utility grids.".to_string());
        }
        issues
    }

    /// Save in proper versioned `.rpsa` envelope format.
    pub fn to_rpsa_json(&self) -> Result<String, CoreError> {
        let file = RpsaFile {
            magic: RPSA_MAGIC.to_string(),
            format_version: RPSA_FORMAT_VERSION,
            app_version: crate::APP_VERSION.to_string(),
            saved_at: Utc::now(),
            project: self.clone(),
        };
        Ok(serde_json::to_string_pretty(&file)?)
    }

    /// Ensure `next_id` is strictly greater than every existing element ID.
    pub fn ensure_next_id(&mut self) {
        let mut max_id = 0_u64;
        for b in &self.buses { max_id = max_id.max(b.id); }
        for br in &self.branches { max_id = max_id.max(br.id); }
        for g in &self.generators { max_id = max_id.max(g.id); }
        for l in &self.loads { max_id = max_id.max(l.id); }
        for m in &self.motors { max_id = max_id.max(m.id); }
        for r in &self.relays { max_id = max_id.max(r.id); }
        for s in &self.solar_pvs { max_id = max_id.max(s.id); }
        for b in &self.batteries { max_id = max_id.max(b.id); }
        for c in &self.converters { max_id = max_id.max(c.id); }
        if self.next_id <= max_id {
            self.next_id = max_id + 1;
        }
    }

    /// Load either a versioned `.rpsa` envelope OR legacy raw Project JSON.
    pub fn from_json_str(data: &str) -> Result<Self, CoreError> {
        let mut proj = if let Ok(env) = serde_json::from_str::<RpsaFile>(data) {
            if env.magic == RPSA_MAGIC {
                env.project
            } else {
                serde_json::from_str(data)?
            }
        } else {
            serde_json::from_str(data)?
        };
        proj.ensure_next_id();
        Ok(proj)
    }
}
