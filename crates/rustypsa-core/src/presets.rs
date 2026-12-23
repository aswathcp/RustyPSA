use crate::model::{
    Branch, BusType, CableSpec, ConductorMaterial, Generator, InstallMethod, InsulationType, Load,
    LoadFlowMethod, Motor, Project, ProtectiveDevice, RelayCurve, Standard,
};

/// Classic IEEE 5-Bus meshed transmission benchmark.
pub fn preset_ieee_5_bus() -> Project {
    let mut p = Project::new(
        "IEEE 5-Bus Benchmark",
        "Compact 5-bus meshed transmission test network (138 kV, 100 MVA base).",
    );
    p.settings.frequency_hz = 60.0;
    p.settings.base_mva = 100.0;
    p.settings.standard = Standard::IEEE;
    p.settings.load_flow_method = LoadFlowMethod::NewtonRaphson;

    let b1 = p.add_bus("Bus 1 (Swing)", 138.0, BusType::Slack, -320.0, -140.0);
    let b2 = p.add_bus("Bus 2 (Gen)", 138.0, BusType::PV, 0.0, -170.0);
    let b3 = p.add_bus("Bus 3 (Load)", 138.0, BusType::PQ, 300.0, -110.0);
    let b4 = p.add_bus("Bus 4 (Load)", 138.0, BusType::PQ, -120.0, 140.0);
    let b5 = p.add_bus("Bus 5 (Load)", 138.0, BusType::PQ, 210.0, 140.0);

    if let Some(bus) = p.find_bus_mut(b1) {
        bus.v_set_pu = 1.04;
    }
    if let Some(bus) = p.find_bus_mut(b2) {
        bus.v_set_pu = 1.02;
    }

    let g1 = p.alloc_id();
    p.generators.push(Generator::new(g1, "G1 Swing", b1, 105.0, 180.0, 1.04));
    let g2 = p.alloc_id();
    p.generators.push(Generator::new(g2, "G2 Unit", b2, 60.0, 120.0, 1.02));

    let lines = [
        ("L1-2", b1, b2, 0.02, 0.06, 0.06, 150.0, 28.0),
        ("L1-4", b1, b4, 0.08, 0.24, 0.05, 110.0, 72.0),
        ("L2-3", b2, b3, 0.06, 0.18, 0.04, 120.0, 56.0),
        ("L2-4", b2, b4, 0.06, 0.18, 0.04, 120.0, 54.0),
        ("L2-5", b2, b5, 0.04, 0.12, 0.03, 130.0, 39.0),
        ("L3-5", b3, b5, 0.01, 0.03, 0.02, 160.0, 18.0),
        ("L4-5", b4, b5, 0.08, 0.24, 0.05, 110.0, 68.0),
    ];
    for (name, f, t, r, x, b, rate, len) in lines {
        let id = p.alloc_id();
        p.branches.push(Branch::line(id, name, f, t, r, x, b, rate, len));
    }

    let loads = [
        ("Load 2", b2, 20.0, 10.0),
        ("Load 3", b3, 45.0, 15.0),
        ("Load 4", b4, 40.0, 5.0),
        ("Load 5", b5, 60.0, 10.0),
    ];
    for (name, bus, pmw, qmvar) in loads {
        let id = p.alloc_id();
        p.loads.push(Load::new(id, name, bus, pmw, qmvar));
    }

    p
}

/// Classic WSCC / IEEE 9-Bus 3-Machine System.
pub fn preset_ieee_9_bus() -> Project {
    let mut p = Project::new(
        "IEEE 9-Bus (WSCC)",
        "Standard 3-machine, 9-bus transmission system (230 kV backbone, 100 MVA base).",
    );
    p.settings.frequency_hz = 60.0;
    p.settings.base_mva = 100.0;
    p.settings.standard = Standard::IEEE;

    let b1 = p.add_bus("Bus 1 (Gen 1)", 16.5, BusType::Slack, -370.0, 130.0);
    let b2 = p.add_bus("Bus 2 (Gen 2)", 18.0, BusType::PV, 370.0, 130.0);
    let b3 = p.add_bus("Bus 3 (Gen 3)", 13.8, BusType::PV, 0.0, -230.0);
    let b4 = p.add_bus("Bus 4 (230kV)", 230.0, BusType::PQ, -230.0, 60.0);
    let b5 = p.add_bus("Bus 5 (Load A)", 230.0, BusType::PQ, -120.0, 165.0);
    let b6 = p.add_bus("Bus 6 (Load B)", 230.0, BusType::PQ, 120.0, 165.0);
    let b7 = p.add_bus("Bus 7 (230kV)", 230.0, BusType::PQ, 230.0, 60.0);
    let b8 = p.add_bus("Bus 8 (Load C)", 230.0, BusType::PQ, 110.0, -90.0);
    let b9 = p.add_bus("Bus 9 (230kV)", 230.0, BusType::PQ, -110.0, -90.0);

    if let Some(bus) = p.find_bus_mut(b1) {
        bus.v_set_pu = 1.04;
    }
    if let Some(bus) = p.find_bus_mut(b2) {
        bus.v_set_pu = 1.025;
    }
    if let Some(bus) = p.find_bus_mut(b3) {
        bus.v_set_pu = 1.025;
    }

    let g1 = p.alloc_id();
    p.generators.push(Generator::new(g1, "G1 Hydro", b1, 71.6, 247.5, 1.04));
    let g2 = p.alloc_id();
    p.generators.push(Generator::new(g2, "G2 Steam", b2, 163.0, 192.0, 1.025));
    let g3 = p.alloc_id();
    p.generators.push(Generator::new(g3, "G3 Gas", b3, 85.0, 128.0, 1.025));

    let t1 = p.alloc_id();
    p.branches.push(Branch::transformer(t1, "T1 (16.5/230)", b1, b4, 0.0, 0.0576, 250.0, 1.0));
    let t2 = p.alloc_id();
    p.branches.push(Branch::transformer(t2, "T2 (18/230)", b2, b7, 0.0, 0.0625, 200.0, 1.0));
    let t3 = p.alloc_id();
    p.branches.push(Branch::transformer(t3, "T3 (13.8/230)", b3, b9, 0.0, 0.0586, 150.0, 1.0));

    let lines = [
        ("L4-5", b4, b5, 0.010, 0.085, 0.176, 250.0, 48.0),
        ("L4-9", b4, b9, 0.017, 0.092, 0.158, 250.0, 56.0),
        ("L5-6", b5, b6, 0.039, 0.170, 0.358, 220.0, 95.0),
        ("L6-7", b6, b7, 0.0119, 0.1008, 0.209, 250.0, 58.0),
        ("L7-8", b7, b8, 0.0085, 0.072, 0.149, 250.0, 42.0),
        ("L8-9", b8, b9, 0.032, 0.161, 0.306, 220.0, 88.0),
    ];
    for (name, f, t, r, x, b, rate, len) in lines {
        let id = p.alloc_id();
        p.branches.push(Branch::line(id, name, f, t, r, x, b, rate, len));
    }

    let loads = [
        ("Load A", b5, 125.0, 50.0),
        ("Load B", b6, 90.0, 30.0),
        ("Load C", b8, 100.0, 35.0),
    ];
    for (name, bus, pmw, qmvar) in loads {
        let id = p.alloc_id();
        p.loads.push(Load::new(id, name, bus, pmw, qmvar));
    }

    p
}

/// Complete Industrial Plant (132 kV / 11 kV / 0.4 kV) showcasing every v0.1 solver.
pub fn preset_industrial_plant() -> Project {
    let mut p = Project::new(
        "Industrial Plant (132/11/0.4 kV)",
        "IEC-oriented refinery/manufacturing plant with Utility Grid, Transformers, MV/LV Switchgear, Cables, Motors, and a 480 V DC UPS bus. Note: LV MCC-1/MCC-2 intentionally trigger breaker-duty warnings on 35 kA breakers to demonstrate violation detection.",
    );
    p.settings.frequency_hz = 50.0;
    p.settings.base_mva = 100.0;
    p.settings.standard = Standard::IEC;
    p.settings.load_flow_method = LoadFlowMethod::NewtonRaphson;

    let b_grid = p.add_bus("Grid 132 kV", 132.0, BusType::Slack, -120.0, -300.0);
    let b_mv1 = p.add_bus("MV Main 11 kV", 11.0, BusType::PQ, -320.0, 0.0);
    let b_mv2 = p.add_bus("MV Process 11 kV", 11.0, BusType::PQ, 320.0, 0.0);
    let b_lv1 = p.add_bus("LV MCC-1 0.4 kV", 0.4, BusType::PQ, -320.0, 300.0);
    let b_lv2 = p.add_bus("LV MCC-2 0.4 kV", 0.4, BusType::PQ, 320.0, 300.0);

    if let Some(bus) = p.find_bus_mut(b_grid) {
        bus.v_set_pu = 1.02;
    }

    // Utility grid with 2500 MVA short circuit capacity
    let g_util = p.alloc_id();
    p.generators.push(Generator::utility_grid(g_util, "Utility 132kV", b_grid, 2500.0, 0.08, 1.02));

    // Backup/Captive generator on MV Main
    let g_cap = p.alloc_id();
    p.generators.push(Generator::new(g_cap, "GTG-1 (6 MVA)", b_mv1, 3.8, 6.0, 1.0));

    // Main step-down transformer 132/11 kV, 25 MVA, Z=10% -> on 100 MVA base: X=0.40 pu
    let t_main = p.alloc_id();
    p.branches.push(Branch::transformer(t_main, "TR-1 (25 MVA)", b_grid, b_mv1, 0.025, 0.40, 25.0, 1.0));

    // MV Feeder cable between MV Main and MV Process (11 kV, 3x240 mm2 Cu XLPE, 0.45 km)
    let mv_cable = CableSpec {
        material: ConductorMaterial::Copper,
        insulation: InsulationType::XLPE,
        install_method: InstallMethod::DirectBuried,
        cross_section_mm2: 240.0,
        parallel_runs: 2,
        ambient_temp_c: 35.0,
        grouping_factor: 0.90,
        soil_factor: 1.0,
        fault_clearing_time_s: 0.15,
        power_factor: 0.88,
    };
    let c_mv = p.alloc_id();
    p.branches.push(Branch::cable(c_mv, "CBL-MV1 (2x240)", b_mv1, b_mv2, 0.015, 0.032, 0.004, 14.0, 0.45, mv_cable));

    // Distribution transformers 11/0.4 kV, 2.0 MVA, Z=6% -> on 100 MVA base: X=3.0 pu
    let t_lv1 = p.alloc_id();
    p.branches.push(Branch::transformer(t_lv1, "TR-2 (2 MVA)", b_mv1, b_lv1, 0.48, 3.0, 2.0, 1.0));

    let t_lv2 = p.alloc_id();
    p.branches.push(Branch::transformer(t_lv2, "TR-3 (2 MVA)", b_mv2, b_lv2, 0.48, 3.0, 2.0, 1.0));

    // Loads
    let l1 = p.alloc_id();
    p.loads.push(Load::new(l1, "Plant Base MV", b_mv1, 4.2, 2.1));
    let l2 = p.alloc_id();
    p.loads.push(Load::new(l2, "Refinery Unit", b_mv2, 3.6, 1.8));
    let l3 = p.alloc_id();
    p.loads.push(Load::new(l3, "HVAC & Lighting", b_lv1, 0.85, 0.42));
    let l4 = p.alloc_id();
    p.loads.push(Load::new(l4, "Packaging Line", b_lv2, 0.72, 0.36));

    // Large Motors (used in Load Flow, Short Circuit contribution, & Motor Starting!)
    let m1 = p.alloc_id();
    p.motors.push(Motor::new(m1, "M-1 Compressor (2.5MW)", b_mv2, 2500.0, 0.955, 0.88, 6.0));
    let m2 = p.alloc_id();
    p.motors.push(Motor::new(m2, "M-2 Feed Pump (315kW)", b_lv1, 315.0, 0.94, 0.86, 6.5));
    let m3 = p.alloc_id();
    p.motors.push(Motor::new(m3, "M-3 Blower (250kW)", b_lv2, 250.0, 0.935, 0.85, 6.2));

    // Protective Relays (for TCC coordination)
    let r1 = p.alloc_id();
    p.relays.push(ProtectiveDevice::new(r1, "R-51 Incomer 11kV", b_mv1, 800.0, 0.25, RelayCurve::IecStandardInverse));
    let r2 = p.alloc_id();
    p.relays.push(ProtectiveDevice::new(r2, "R-51 Feeder MV2", b_mv2, 400.0, 0.14, RelayCurve::IecVeryInverse));
    let r3 = p.alloc_id();
    p.relays.push(ProtectiveDevice::new(r3, "R-51 LV MCC-1", b_lv1, 1600.0, 0.10, RelayCurve::IecExtremelyInverse));

    // Proper AC/DC bus identification: add a 480V DC Battery/UPS bus linked to LV MCC-2
    let b_dc = p.add_bus("UPS DC Bus 0.48 kV", 0.48, BusType::PQ, 700.0, 300.0);
    if let Some(bus) = p.find_bus_mut(b_dc) {
        bus.system = crate::BusSystem::DC;
        bus.breaker_rating_ka = 35.0;
    }
    let c_rect = p.alloc_id();
    p.branches.push(Branch::cable(c_rect, "RECT-DC1", b_lv2, b_dc, 0.25, 0.08, 0.0, 1.0, 0.05, CableSpec::default()));

    // Assign proper transformer vector groups
    if let Some(tx1) = p.branches.iter_mut().find(|b| b.name.starts_with("TR-1")) {
        tx1.vector_group = "YNd11".to_string();
    }

    p
}

/// Classic IEEE 14-Bus Transmission Benchmark (138 / 69 / 13.8 kV, 100 MVA base).
pub fn preset_ieee_14_bus() -> Project {
    let mut p = Project::new(
        "IEEE 14-Bus Benchmark",
        "Standard IEEE 14-bus American Electric Power test system (100 MVA base).",
    );
    p.settings.frequency_hz = 60.0;
    p.settings.base_mva = 100.0;
    p.settings.standard = Standard::IEEE;

    let coords: &[(&str, f64, BusType, f32, f32, f64)] = &[
        ("Bus 1 (Slack)", 138.0, BusType::Slack, -440.0, 180.0, 1.06),
        ("Bus 2 (Gen)", 138.0, BusType::PV, -140.0, 180.0, 1.045),
        ("Bus 3 (Cond)", 138.0, BusType::PV, 200.0, 180.0, 1.01),
        ("Bus 4 (HV)", 138.0, BusType::PQ, 120.0, 20.0, 1.0),
        ("Bus 5 (HV)", 138.0, BusType::PQ, -200.0, 20.0, 1.0),
        ("Bus 6 (Cond)", 69.0, BusType::PV, -220.0, -140.0, 1.07),
        ("Bus 7 (Tie)", 69.0, BusType::PQ, 120.0, -110.0, 1.0),
        ("Bus 8 (Cond)", 18.0, BusType::PV, 340.0, -110.0, 1.09),
        ("Bus 9 (MV)", 69.0, BusType::PQ, 120.0, -210.0, 1.0),
        ("Bus 10 (MV)", 69.0, BusType::PQ, 0.0, -280.0, 1.0),
        ("Bus 11 (MV)", 69.0, BusType::PQ, -160.0, -260.0, 1.0),
        ("Bus 12 (MV)", 69.0, BusType::PQ, -380.0, -200.0, 1.0),
        ("Bus 13 (MV)", 69.0, BusType::PQ, -360.0, -300.0, 1.0),
        ("Bus 14 (MV)", 69.0, BusType::PQ, -40.0, -340.0, 1.0),
    ];
    let mut ids = Vec::with_capacity(14);
    for &(name, kv, bt, x, y, vset) in coords {
        let id = p.add_bus(name, kv, bt, x, y);
        if let Some(b) = p.find_bus_mut(id) { b.v_set_pu = vset; }
        ids.push(id);
    }

    let gens = [
        ("G1 Slack", 0, 232.4, 300.0, 1.06),
        ("G2 Unit", 1, 40.0, 120.0, 1.045),
        ("SC-3", 2, 0.0, 60.0, 1.01),
        ("SC-6", 5, 0.0, 50.0, 1.07),
        ("SC-8", 7, 0.0, 50.0, 1.09),
    ];
    for (nm, idx, pmw, mva, vset) in gens {
        let id = p.alloc_id();
        p.generators.push(Generator::new(id, nm, ids[idx], pmw, mva, vset));
    }

    let branches = [
        (0, 1, 0.01938, 0.05917, 0.0528, false),
        (0, 4, 0.05403, 0.22304, 0.0492, false),
        (1, 2, 0.04699, 0.19797, 0.0438, false),
        (1, 3, 0.05811, 0.17632, 0.0340, false),
        (1, 4, 0.05695, 0.17388, 0.0346, false),
        (2, 3, 0.06701, 0.17103, 0.0128, false),
        (3, 4, 0.01335, 0.04211, 0.0, false),
        (3, 6, 0.0, 0.20912, 0.0, true),
        (3, 8, 0.0, 0.55618, 0.0, true),
        (4, 5, 0.0, 0.25202, 0.0, true),
        (5, 10, 0.09498, 0.19890, 0.0, false),
        (5, 11, 0.12291, 0.25581, 0.0, false),
        (5, 12, 0.06615, 0.13027, 0.0, false),
        (6, 7, 0.0, 0.17615, 0.0, true),
        (6, 8, 0.0, 0.11001, 0.0, false),
        (8, 9, 0.03181, 0.08450, 0.0, false),
        (8, 13, 0.12711, 0.27038, 0.0, false),
        (9, 10, 0.08205, 0.19207, 0.0, false),
        (11, 12, 0.22092, 0.19988, 0.0, false),
        (12, 13, 0.17093, 0.34802, 0.0, false),
    ];
    for (k, (f, t, r, x, b, is_tx)) in branches.into_iter().enumerate() {
        let id = p.alloc_id();
        if is_tx {
            let tap = match (f + 1, t + 1) {
                (4, 7) => 0.978,
                (4, 9) => 0.969,
                (5, 6) => 0.932,
                _ => 1.0,
            };
            p.branches.push(Branch::transformer(id, format!("T{}-{}", f + 1, t + 1), ids[f], ids[t], r, x, 100.0, tap));
        } else {
            p.branches.push(Branch::line(id, format!("L{}-{} ({})", f + 1, t + 1, k + 1), ids[f], ids[t], r, x, b, 150.0, 25.0));
        }
    }

    let loads = [
        (1, 21.7, 12.7), (2, 94.2, 19.0), (3, 47.8, -3.9), (4, 7.6, 1.6),
        (5, 11.2, 7.5), (8, 29.5, 16.6), (9, 9.0, 5.8), (10, 3.5, 1.8),
        (11, 6.1, 1.6), (12, 13.5, 5.8), (13, 14.9, 5.0),
    ];
    for (idx, pmw, qmvar) in loads {
        let id = p.alloc_id();
        p.loads.push(Load::new(id, format!("Load {}", idx + 1), ids[idx], pmw, qmvar));
    }
    // Reference IEEE 14-bus shunt capacitor bank at Bus 9 (+19 Mvar reactive support)
    let cap_id = p.alloc_id();
    p.loads.push(Load::new(cap_id, "Cap 9 (19 Mvar)", ids[8], 0.0, -19.0));
    p
}

/// Classic IEEE 30-Bus Transmission Benchmark (132 / 33 / 11 kV, 100 MVA base).
pub fn preset_ieee_30_bus() -> Project {
    let mut p = Project::new(
        "IEEE 30-Bus Benchmark",
        "Standard IEEE 30-bus transmission test system (132/33/11 kV, 100 MVA base).",
    );
    p.settings.frequency_hz = 60.0;
    p.settings.base_mva = 100.0;
    p.settings.standard = Standard::IEEE;

    let mut ids = Vec::with_capacity(30);
    for i in 1..=30 {
        let (kv, bt, vset) = match i {
            1 => (132.0, BusType::Slack, 1.06),
            2 => (132.0, BusType::PV, 1.043),
            5 => (132.0, BusType::PV, 1.01),
            8 => (132.0, BusType::PV, 1.01),
            11 => (11.0, BusType::PV, 1.082),
            13 => (11.0, BusType::PV, 1.071),
            1..=8 | 28 => (132.0, BusType::PQ, 1.0),
            9..=10 | 12 | 14..=30 => (33.0, BusType::PQ, 1.0),
            _ => (33.0, BusType::PQ, 1.0),
        };
        let row = ((i - 1) / 6) as f32;
        let col = ((i - 1) % 6) as f32;
        let x = (col - 2.5) * 340.0;
        let y = (row - 2.0) * 230.0;
        let id = p.add_bus(format!("Bus {i}"), kv, bt, x, y);
        if let Some(b) = p.find_bus_mut(id) {
            b.v_set_pu = vset;
            // IEEE 30-bus reference shunt capacitor banks (MATPOWER / pandapower case_ieee30)
            b.shunt_b_mvar = match i {
                10 => 19.0,
                24 => 4.3,
                _ => 0.0,
            };
        }
        ids.push(id);
    }

    let gens = [
        ("G1 Slack", 0, 260.2, 320.0, 1.06),
        ("G2 Unit", 1, 40.0, 100.0, 1.043),
        ("G5 Unit", 4, 0.0, 60.0, 1.01),
        ("G8 Unit", 7, 0.0, 60.0, 1.01),
        ("G11 Cond", 10, 0.0, 40.0, 1.082),
        ("G13 Cond", 12, 0.0, 40.0, 1.071),
    ];
    for (nm, idx, pmw, mva, vset) in gens {
        let id = p.alloc_id();
        p.generators.push(Generator::new(id, nm, ids[idx], pmw, mva, vset));
    }

    let branches: &[(usize, usize, f64, f64, f64, bool)] = &[
        (0, 1, 0.0192, 0.0575, 0.0528, false),
        (0, 2, 0.0452, 0.1652, 0.0408, false),
        (1, 3, 0.0570, 0.1737, 0.0368, false),
        (2, 3, 0.0132, 0.0379, 0.0084, false),
        (1, 4, 0.0472, 0.1983, 0.0418, false),
        (1, 5, 0.0581, 0.1763, 0.0374, false),
        (3, 5, 0.0119, 0.0414, 0.0090, false),
        (4, 6, 0.0460, 0.1160, 0.0204, false),
        (5, 6, 0.0267, 0.0820, 0.0170, false),
        (5, 7, 0.0120, 0.0420, 0.0090, false),
        (5, 8, 0.0, 0.2080, 0.0, true),
        (5, 9, 0.0, 0.5560, 0.0, true),
        (8, 10, 0.0, 0.2080, 0.0, true),
        (8, 9, 0.0, 0.1100, 0.0, false),
        (3, 11, 0.0, 0.2560, 0.0, true),
        (11, 12, 0.0, 0.1400, 0.0, true),
        (11, 13, 0.1231, 0.2559, 0.0, false),
        (11, 14, 0.0662, 0.1304, 0.0, false),
        (11, 15, 0.0945, 0.1987, 0.0, false),
        (13, 14, 0.2210, 0.1997, 0.0, false),
        (15, 16, 0.0524, 0.1923, 0.0, false),
        (14, 17, 0.1073, 0.2185, 0.0, false),
        (17, 18, 0.0639, 0.1292, 0.0, false),
        (18, 19, 0.0340, 0.0680, 0.0, false),
        (9, 19, 0.0936, 0.2090, 0.0, false),
        (9, 16, 0.0324, 0.0845, 0.0, false),
        (9, 20, 0.0348, 0.0749, 0.0, false),
        (9, 21, 0.0727, 0.1499, 0.0, false),
        (20, 21, 0.0116, 0.0236, 0.0, false),
        (14, 22, 0.1000, 0.2020, 0.0, false),
        (21, 23, 0.1150, 0.1790, 0.0, false),
        (22, 23, 0.1320, 0.2700, 0.0, false),
        (23, 24, 0.1885, 0.3292, 0.0, false),
        (24, 25, 0.2544, 0.3800, 0.0, false),
        (24, 26, 0.1093, 0.2087, 0.0, false),
        (27, 26, 0.0, 0.3960, 0.0, true),
        (26, 28, 0.2198, 0.4153, 0.0, false),
        (26, 29, 0.3202, 0.6027, 0.0, false),
        (28, 29, 0.2399, 0.4533, 0.0, false),
        (7, 27, 0.0636, 0.2000, 0.0428, false),
        (5, 27, 0.0169, 0.0599, 0.0130, false),
    ];
    for (k, &(f, t, r, x, b, is_tx)) in branches.iter().enumerate() {
        let id = p.alloc_id();
        if is_tx {
            let tap = match (f + 1, t + 1) {
                (6, 9) => 0.978,
                (6, 10) => 0.969,
                (4, 12) => 0.932,
                (28, 27) => 0.968,
                _ => 1.0,
            };
            p.branches.push(Branch::transformer(id, format!("T{}-{}", f + 1, t + 1), ids[f], ids[t], r, x, 100.0, tap));
        } else {
            p.branches.push(Branch::line(id, format!("L{}-{} ({})", f + 1, t + 1, k + 1), ids[f], ids[t], r, x, b, 130.0, 30.0));
        }
    }

    let loads: &[(usize, f64, f64)] = &[
        (1, 21.7, 12.7), (2, 2.4, 1.2), (3, 7.6, 1.6), (4, 94.2, 19.0),
        (6, 22.8, 10.9), (7, 30.0, 30.0), (9, 5.8, 2.0), (11, 11.2, 7.5),
        (13, 6.2, 1.6), (14, 8.2, 2.5), (15, 3.5, 1.8), (16, 9.0, 5.8),
        (17, 3.2, 0.9), (18, 9.5, 3.4), (19, 2.2, 0.7), (20, 17.5, 11.2),
        (22, 3.2, 1.6), (23, 8.7, 6.7), (25, 3.5, 2.3), (28, 2.4, 0.9),
        (29, 10.6, 1.9),
    ];
    for &(idx, pmw, qmvar) in loads {
        let id = p.alloc_id();
        p.loads.push(Load::new(id, format!("Load {}", idx + 1), ids[idx], pmw, qmvar));
    }

    p
}

/// Electrisim `planttest.drawio` equivalent: Industrial plant 110/6/0.4 kV supply with MV motors.
/// All transformer `%Z` and cable `ohm/km` values are converted exactly onto the 100 MVA system base.
pub fn preset_industrial_plant_6kv_motors() -> Project {
    let mut p = Project::new(
        "Industrial Plant (110/6/0.4 kV Motors)",
        "Imported from planttest.drawio: Utility 110 kV (3000 MVAsc), 16 MVA YNd5 TR-1, 6 kV SWGR with 1.5 Mvar PFC bank, 6 motors, 2x1.6 MVA Dyn5 unit substations, and open LV tie.",
    );
    let base_mva = 100.0;
    p.settings.frequency_hz = 50.0;
    p.settings.base_mva = base_mva;
    p.settings.standard = Standard::IEC;
    p.settings.load_flow_method = LoadFlowMethod::NewtonRaphson;

    // Coordinates mapped neatly around the canvas center from planttest.drawio
    let b_grid = p.add_bus("Utility_110kV", 110.0, BusType::Slack, -180.0, -280.0);
    let b_mv = p.add_bus("MV_SWGR_6kV", 6.0, BusType::PQ, -120.0, -60.0);
    let b_comp = p.add_bus("Compressor_6kV", 6.0, BusType::PQ, -220.0, 140.0);
    let b_pump = p.add_bus("PumpHouse_6kV", 6.0, BusType::PQ, 0.0, 140.0);
    let b_lva = p.add_bus("LV_MCC_A_0.4kV", 0.4, BusType::PQ, 220.0, 140.0);
    let b_lvb = p.add_bus("LV_MCC_B_0.4kV", 0.4, BusType::PQ, 460.0, 140.0);
    let b_ws = p.add_bus("Workshop_0.4kV", 0.4, BusType::PQ, 640.0, 300.0);

    if let Some(bus) = p.find_bus_mut(b_grid) {
        bus.v_set_pu = 1.0;
    }
    // PFC bank 1.5 Mvar on MV_SWGR_6kV (capacitive reactive compensation)
    if let Some(bus) = p.find_bus_mut(b_mv) {
        bus.shunt_b_mvar = 1.5;
    }

    // Utility 110 kV: s_sc_max = 3000 MVA, rx_max = 0.1
    let g_util = p.alloc_id();
    p.generators.push(Generator::utility_grid(g_util, "Utility 110 kV", b_grid, 3000.0, 0.1, 1.0));

    // Helper: convert transformer (sn_mva, vk%, vkr%, vn_lv_kv on bus_lv_kv) to pu on system base_mva
    // Matches pandapower exactly: Z_k = (vk%/100) * (vn_lv_kv^2 / sn_mva), Z_base = bus_lv_kv^2 / base_mva
    let tx_rx = |sn_mva: f64, vk_pct: f64, vkr_pct: f64, vn_lv_kv: f64, bus_lv_kv: f64| -> (f64, f64) {
        let base_scale = (base_mva / sn_mva) * (vn_lv_kv / bus_lv_kv).powi(2);
        let z = (vk_pct / 100.0) * base_scale;
        let r = (vkr_pct / 100.0) * base_scale;
        let x = (z * z - r * r).max(1e-8).sqrt();
        (r, x)
    };

    // TR-1: 16 MVA, 110/6.3 kV, YNd5, vk=10%, vkr=0.5%
    // Note: vn_lv_kv=6.3 on a 6.0 kV bus gives off-nominal tap = 6.0/6.3 = 0.95238 (+5% LV boost)
    // and impedance scaled by (6.3/6.0)^2 = 1.1025 (matching pandapower exactly).
    let (r1, x1) = tx_rx(16.0, 10.0, 0.5, 6.3, 6.0);
    let t1_id = p.alloc_id();
    let mut t1 = Branch::transformer(t1_id, "TR-1 (16 MVA YNd5)", b_grid, b_mv, r1, x1, 16.0, 6.0 / 6.3);
    t1.vector_group = "YNd5".to_string();
    p.branches.push(t1);

    // TR-LV1 & TR-LV2: 1.6 MVA, 6/0.4 kV, Dyn5, vk=6%, vkr=0.875%
    let (rlv, xlv) = tx_rx(1.6, 6.0, 0.875, 0.4, 0.4);
    let tl1_id = p.alloc_id();
    let mut tl1 = Branch::transformer(tl1_id, "TR-LV1 (1.6 MVA Dyn5)", b_mv, b_lva, rlv, xlv, 1.6, 1.0);
    tl1.vector_group = "Dyn5".to_string();
    p.branches.push(tl1);

    let tl2_id = p.alloc_id();
    let mut tl2 = Branch::transformer(tl2_id, "TR-LV2 (1.6 MVA Dyn5)", b_mv, b_lvb, rlv, xlv, 1.6, 1.0);
    tl2.vector_group = "Dyn5".to_string();
    p.branches.push(tl2);

    // Helper: convert cable (r, x ohm/km, c nF/km, len_km, parallel, kv, max_i_ka) to pu on system base_mva
    let add_cable = |p: &mut Project,
                     name: &str,
                     from: u64,
                     to: u64,
                     kv: f64,
                     len_km: f64,
                     parallel: usize,
                     r_km: f64,
                     x_km: f64,
                     c_nf_km: f64,
                     max_i_ka: f64,
                     size_mm2: f64,
                     r0_km: f64,
                     x0_km: f64| {
        let z_base = (kv * kv) / base_mva;
        let par = parallel.max(1) as f64;
        let r_pu = (r_km * len_km / par) / z_base;
        let x_pu = (x_km * len_km / par) / z_base;
        let r0_pu = (r0_km * len_km / par) / z_base;
        let x0_pu = (x0_km * len_km / par) / z_base;
        let w = 2.0 * std::f64::consts::PI * 50.0;
        let b_pu = (w * c_nf_km * 1e-9 * len_km * par) * z_base;
        let rating_mva = 3.0_f64.sqrt() * kv * max_i_ka * par;
        let spec = CableSpec {
            material: ConductorMaterial::Aluminum,
            insulation: InsulationType::XLPE,
            install_method: InstallMethod::DirectBuried,
            cross_section_mm2: size_mm2,
            parallel_runs: parallel,
            ambient_temp_c: 30.0,
            grouping_factor: 1.0,
            soil_factor: 1.0,
            fault_clearing_time_s: 0.2,
            power_factor: 0.88,
        };
        let id = p.alloc_id();
        let mut br = Branch::cable(id, name, from, to, r_pu, x_pu, b_pu, rating_mva, len_km, spec);
        br.r0_pu = r0_pu;
        br.x0_pu = x0_pu;
        p.branches.push(br);
    };

    // NA2XS2Y 1x185, 350 m -> Compressor_6kV
    add_cable(&mut p, "CBL-Comp (1x185, 350m)", b_mv, b_comp, 6.0, 0.35, 1, 0.161, 0.11, 406.0, 0.358, 185.0, 0.861, 0.297);
    // NA2XS2Y 1x240, 600 m -> PumpHouse_6kV
    add_cable(&mut p, "CBL-Pump (1x240, 600m)", b_mv, b_pump, 6.0, 0.60, 1, 0.122, 0.105, 456.0, 0.416, 240.0, 0.822, 0.2835);
    // 2x NAYY 4x150, 120 m -> Workshop_0.4kV
    add_cable(&mut p, "CBL-WS (2x150, 120m)", b_lvb, b_ws, 0.4, 0.12, 2, 0.208, 0.08, 261.0, 0.270, 150.0, 0.832, 0.32);

    // Normally-open LV tie bus coupler between LV_MCC_A_0.4kV and LV_MCC_B_0.4kV
    let tie_id = p.alloc_id();
    let mut tie = Branch::line(tie_id, "LV Tie", b_lva, b_lvb, 0.001, 0.001, 0.0, 2.0, 0.01);
    tie.kind = crate::BranchKind::BusCoupler;
    tie.in_service = false;
    p.branches.push(tie);

    // 6 Induction Motors (matching planttest.drawio including exact IEC 60909 R/X ratios)
    let motors = [
        ("Fan M4 (0.8 MW)", b_mv, 800.0, 0.955, 0.86, 5.5, 0.15),
        ("Compressor M1 (2.5 MW)", b_comp, 2500.0, 0.965, 0.88, 6.0, 0.10),
        ("Pump M2 (1.2 MW)", b_pump, 1200.0, 0.96, 0.87, 5.8, 0.10),
        ("Pump M3 (1.2 MW)", b_pump, 1200.0, 0.96, 0.87, 5.8, 0.10),
        ("LV Motor Grp A (350 kW)", b_lva, 350.0, 0.93, 0.85, 6.5, 0.42),
        ("LV Motor Grp B (250 kW)", b_lvb, 250.0, 0.93, 0.85, 6.5, 0.42),
    ];
    for (nm, bid, kw, eff, pf, lrc, rx) in motors {
        let id = p.alloc_id();
        let mut m = Motor::new(id, nm, bid, kw, eff, pf, lrc);
        m.rx_ratio = rx;
        p.motors.push(m);
    }

    // 3 Static Loads
    let loads = [
        ("Process Load A", b_lva, 0.60, 0.2906),
        ("Building Services", b_lvb, 0.45, 0.1917),
        ("Workshop", b_ws, 0.15, 0.0726),
    ];
    for (nm, bid, pmw, qmvar) in loads {
        let id = p.alloc_id();
        p.loads.push(Load::new(id, nm, bid, pmw, qmvar));
    }

    p
}
