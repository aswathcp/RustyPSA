use crate::{ConductorMaterial, InsulationType};

pub struct CableCatalogEntry {
    pub name: &'static str,
    pub material: ConductorMaterial,
    pub insulation: InsulationType,
    pub size_mm2: f64,
    pub ampacity_a: f64,
    /// Physical AC resistance in Ohm/km (convert via Z_base = kV^2 / base_MVA).
    pub r_ohm_per_km: f64,
    /// Physical inductive reactance in Ohm/km.
    pub x_ohm_per_km: f64,
}

impl CableCatalogEntry {
    pub fn r_pu(&self, length_km: f64, nominal_kv: f64, base_mva: f64) -> f64 {
        let z_base = (nominal_kv.max(0.05) * nominal_kv.max(0.05)) / base_mva.max(0.1);
        (self.r_ohm_per_km * length_km.max(0.001)) / z_base
    }
    pub fn x_pu(&self, length_km: f64, nominal_kv: f64, base_mva: f64) -> f64 {
        let z_base = (nominal_kv.max(0.05) * nominal_kv.max(0.05)) / base_mva.max(0.1);
        (self.x_ohm_per_km * length_km.max(0.001)) / z_base
    }
}

pub const CABLE_LIBRARY: &[CableCatalogEntry] = &[
    CableCatalogEntry { name: "Cu XLPE 3x35 mm2", material: ConductorMaterial::Copper, insulation: InsulationType::XLPE, size_mm2: 35.0, ampacity_a: 158.0, r_ohm_per_km: 0.524, x_ohm_per_km: 0.088 },
    CableCatalogEntry { name: "Cu XLPE 3x70 mm2", material: ConductorMaterial::Copper, insulation: InsulationType::XLPE, size_mm2: 70.0, ampacity_a: 246.0, r_ohm_per_km: 0.268, x_ohm_per_km: 0.082 },
    CableCatalogEntry { name: "Cu XLPE 3x120 mm2", material: ConductorMaterial::Copper, insulation: InsulationType::XLPE, size_mm2: 120.0, ampacity_a: 346.0, r_ohm_per_km: 0.153, x_ohm_per_km: 0.078 },
    CableCatalogEntry { name: "Cu XLPE 3x185 mm2", material: ConductorMaterial::Copper, insulation: InsulationType::XLPE, size_mm2: 185.0, ampacity_a: 456.0, r_ohm_per_km: 0.099, x_ohm_per_km: 0.075 },
    CableCatalogEntry { name: "Cu XLPE 3x240 mm2", material: ConductorMaterial::Copper, insulation: InsulationType::XLPE, size_mm2: 240.0, ampacity_a: 538.0, r_ohm_per_km: 0.075, x_ohm_per_km: 0.072 },
    CableCatalogEntry { name: "Cu XLPE 3x300 mm2", material: ConductorMaterial::Copper, insulation: InsulationType::XLPE, size_mm2: 300.0, ampacity_a: 621.0, r_ohm_per_km: 0.060, x_ohm_per_km: 0.070 },
    CableCatalogEntry { name: "Al XLPE 3x185 mm2", material: ConductorMaterial::Aluminum, insulation: InsulationType::XLPE, size_mm2: 185.0, ampacity_a: 356.0, r_ohm_per_km: 0.164, x_ohm_per_km: 0.076 },
    CableCatalogEntry { name: "Al XLPE 3x240 mm2", material: ConductorMaterial::Aluminum, insulation: InsulationType::XLPE, size_mm2: 240.0, ampacity_a: 420.0, r_ohm_per_km: 0.125, x_ohm_per_km: 0.073 },
];

pub struct TransformerCatalogEntry {
    pub name: &'static str,
    pub mva: f64,
    pub z_pct: f64,
    pub x_over_r: f64,
}

impl TransformerCatalogEntry {
    pub fn r_pu_on_base(&self, base_mva: f64) -> f64 {
        let z = (self.z_pct / 100.0) * (base_mva.max(0.1) / self.mva.max(0.1));
        z / (1.0 + self.x_over_r * self.x_over_r).sqrt()
    }
    pub fn x_pu_on_base(&self, base_mva: f64) -> f64 {
        self.r_pu_on_base(base_mva) * self.x_over_r
    }
    pub fn r_pu_on_100mva(&self) -> f64 {
        self.r_pu_on_base(100.0)
    }
    pub fn x_pu_on_100mva(&self) -> f64 {
        self.x_pu_on_base(100.0)
    }
}

pub const TRANSFORMER_LIBRARY: &[TransformerCatalogEntry] = &[
    TransformerCatalogEntry { name: "1.0 MVA Dist. (Z=5.0%)", mva: 1.0, z_pct: 5.0, x_over_r: 5.5 },
    TransformerCatalogEntry { name: "2.0 MVA Dist. (Z=6.0%)", mva: 2.0, z_pct: 6.0, x_over_r: 7.0 },
    TransformerCatalogEntry { name: "5.0 MVA MV (Z=7.0%)", mva: 5.0, z_pct: 7.0, x_over_r: 10.0 },
    TransformerCatalogEntry { name: "10 MVA Power (Z=8.0%)", mva: 10.0, z_pct: 8.0, x_over_r: 14.0 },
    TransformerCatalogEntry { name: "25 MVA Power (Z=10.0%)", mva: 25.0, z_pct: 10.0, x_over_r: 18.0 },
    TransformerCatalogEntry { name: "40 MVA Grid (Z=12.0%)", mva: 40.0, z_pct: 12.0, x_over_r: 22.0 },
    TransformerCatalogEntry { name: "100 MVA Grid (Z=12.5%)", mva: 100.0, z_pct: 12.5, x_over_r: 30.0 },
];

pub const BREAKER_RATINGS_KA: &[f64] = &[10.0, 16.0, 20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0];

pub struct RelayCatalogEntry {
    pub name: &'static str,
    pub curve: crate::RelayCurve,
    pub pickup_a: f64,
    pub tds: f64,
    pub inst_pickup_a: f64,
}

/// Standard IEC/IEEE overcurrent (50/51) relay starting presets.
pub const RELAY_LIBRARY: &[RelayCatalogEntry] = &[
    RelayCatalogEntry {
        name: "LV Feeder MCCB (IEC EI, 400 A)",
        curve: crate::RelayCurve::IecExtremelyInverse,
        pickup_a: 400.0,
        tds: 0.10,
        inst_pickup_a: 3200.0,
    },
    RelayCatalogEntry {
        name: "MV Cable Feeder (IEC VI, 400 A)",
        curve: crate::RelayCurve::IecVeryInverse,
        pickup_a: 400.0,
        tds: 0.14,
        inst_pickup_a: 4000.0,
    },
    RelayCatalogEntry {
        name: "MV Incomer (IEC SI, 800 A)",
        curve: crate::RelayCurve::IecStandardInverse,
        pickup_a: 800.0,
        tds: 0.25,
        inst_pickup_a: 0.0,
    },
    RelayCatalogEntry {
        name: "TX HV Backup (IEC SI, 200 A)",
        curve: crate::RelayCurve::IecStandardInverse,
        pickup_a: 200.0,
        tds: 0.40,
        inst_pickup_a: 0.0,
    },
    RelayCatalogEntry {
        name: "Utility Intertie (IEEE VI, 600 A)",
        curve: crate::RelayCurve::IeeeVeryInverse,
        pickup_a: 600.0,
        tds: 0.30,
        inst_pickup_a: 0.0,
    },
];
