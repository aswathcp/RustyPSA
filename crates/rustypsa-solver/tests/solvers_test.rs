use rustypsa_core::{
    export_cim_xml, export_opendss, import_opendss, preset_ieee_14_bus, preset_ieee_30_bus,
    preset_ieee_5_bus, preset_ieee_9_bus, preset_industrial_plant, LoadFlowMethod, Standard,
};
use rustypsa_solver::{
    compute_network_health_full, run_advanced, run_arc_flash, run_cable_sizing, run_contingency,
    run_dc_pq_rel, run_design_ext, run_eigenvalue, run_grid_code, run_grounding, run_harmonics,
    run_load_flow, run_motor_starting, run_opf, run_planning, run_pv_curve, run_short_circuit,
    run_solver_crosscheck, run_tcc, run_time_series, run_transient_stability, run_v1_extras,
};

#[test]
fn ieee_5_bus_converges_nr_and_gs() {
    let mut p = preset_ieee_5_bus();
    p.settings.load_flow_method = LoadFlowMethod::NewtonRaphson;
    let nr = run_load_flow(&p).expect("NR should succeed");
    assert!(nr.converged, "IEEE 5-bus NR failed to converge");
    assert!(nr.total_loss_mw > 0.0 && nr.total_loss_mw < 20.0);

    p.settings.load_flow_method = LoadFlowMethod::GaussSeidel;
    let gs = run_load_flow(&p).expect("GS should succeed");
    assert!(gs.converged, "IEEE 5-bus GS failed to converge");
    assert!((nr.total_gen_mw - gs.total_gen_mw).abs() < 0.1);
}

#[test]
fn ieee_9_bus_converges_cleanly() {
    let p = preset_ieee_9_bus();
    let lf = run_load_flow(&p).expect("IEEE 9-bus load flow");
    assert!(lf.converged, "IEEE 9-bus NR did not converge");
    assert_eq!(lf.buses.len(), 9);
    assert!(lf.buses.iter().all(|b| b.v_pu > 0.9 && b.v_pu < 1.15));
}

#[test]
fn ieee_14_bus_converges_cleanly() {
    let p = preset_ieee_14_bus();
    let lf = run_load_flow(&p).expect("IEEE 14-bus load flow");
    assert!(lf.converged, "IEEE 14-bus NR did not converge");
    assert_eq!(lf.buses.len(), 14);
    assert!(lf.buses.iter().all(|b| b.v_pu > 0.85 && b.v_pu < 1.2));
}

#[test]
fn ieee_30_bus_converges_cleanly() {
    let p = preset_ieee_30_bus();
    // Verify reference off-nominal transformer taps and shunt capacitors (case_ieee30)
    assert!(p.branches.iter().any(|b| b.name == "T6-9" && (b.tap_ratio - 0.978).abs() < 1e-4));
    assert!(p.branches.iter().any(|b| b.name == "T6-10" && (b.tap_ratio - 0.969).abs() < 1e-4));
    assert!(p.branches.iter().any(|b| b.name == "T4-12" && (b.tap_ratio - 0.932).abs() < 1e-4));
    assert!(p.branches.iter().any(|b| b.name == "T28-27" && (b.tap_ratio - 0.968).abs() < 1e-4));
    assert!(p.buses.iter().any(|b| b.name == "Bus 10" && (b.shunt_b_mvar - 19.0).abs() < 1e-4));
    assert!(p.buses.iter().any(|b| b.name == "Bus 24" && (b.shunt_b_mvar - 4.3).abs() < 1e-4));

    let lf = run_load_flow(&p).expect("IEEE 30-bus load flow");
    assert!(lf.converged, "IEEE 30-bus NR did not converge");
    assert_eq!(lf.buses.len(), 30);
    assert!(lf.buses.iter().all(|b| b.v_pu > 0.85 && b.v_pu < 1.2));
}

#[test]
fn opendss_import_parses_and_solves() {
    let dss = r#"
        Clear
        Set DefaultBaseFrequency=50
        New Circuit.TestGrid basekv=132 pu=1.02 mvasc3=2500 bus1=Grid132
        New Transformer.T1 buses=[Grid132, MV11] kvs=[132, 11] kvas=[25000, 25000] XHL=10 %R=0.5
        New Line.L1 bus1=MV11 bus2=Sub11 length=2.0 r1=0.12 x1=0.25 normamps=400
        New Load.Ld1 bus1=Sub11 kv=11 kW=4500 pf=0.9
    "#;
    let p = import_opendss(dss, "Test DSS").expect("OpenDSS import");
    assert_eq!(p.buses.len(), 3);
    assert_eq!(p.branches.len(), 2);
    assert_eq!(p.loads.len(), 1);
    let lf = run_load_flow(&p).expect("DSS load flow");
    assert!(lf.converged, "Imported OpenDSS circuit should converge");

    // Verify OpenDSS export round-trip and CIM16 XML export
    let exported_dss = export_opendss(&p);
    assert!(exported_dss.contains("New Circuit."));
    assert!(exported_dss.contains("New Transformer."));
    let roundtrip = import_opendss(&exported_dss, "Roundtrip").expect("Roundtrip import");
    assert_eq!(roundtrip.buses.len(), 3);

    let cim = export_cim_xml(&p);
    assert!(cim.contains("cim:TopologicalNode"));
    assert!(cim.contains("cim:PowerTransformer"));
    assert!(cim.contains("cim:EnergyConsumer"));
}

#[test]
fn unbalanced_3ph_and_multimachine_stability() {
    let p = preset_ieee_9_bus();
    let ub = rustypsa_solver::run_unbalanced_load_flow(&p);
    assert_eq!(ub.buses.len(), 9);
    assert!(ub.buses.iter().all(|b| b.va_pu > 0.7 && b.va_pu < 1.25));
    assert!(ub.max_vuf_pct >= 0.0 && ub.max_vuf_pct < 10.0);

    let lf = run_load_flow(&p).expect("LF");
    let stab = run_transient_stability(&p, Some(&lf));
    assert_eq!(stab.multi_machine.len(), 3);
    assert!(stab.multi_machine.iter().all(|m| !m.angles_deg.is_empty()));
}

#[test]
fn industrial_plant_full_suite() {
    let mut p = preset_industrial_plant();
    p.settings.standard = Standard::IEC;

    let lf = run_load_flow(&p).expect("Load flow");
    assert!(lf.converged, "Industrial plant LF did not converge");

    let sc = run_short_circuit(&p).expect("Short circuit");
    assert_eq!(sc.buses.len(), p.buses.len());
    assert!(sc.buses.iter().zip(p.buses.iter()).all(|(b, bus)| {
        if bus.system == rustypsa_core::BusSystem::DC {
            b.ik_3ph_ka == 0.0
        } else {
            b.ik_3ph_ka > 0.0 && b.ip_3ph_ka >= b.ik_3ph_ka
        }
    }));

    let af = run_arc_flash(&p, &sc);
    assert_eq!(af.buses.len(), p.buses.len());
    assert!(af.buses.iter().filter(|b| b.in_ieee1584_scope).all(|b| b.incident_energy_cal_cm2 > 0.0 && b.arc_flash_boundary_mm > 0.0));

    let ms = run_motor_starting(&p).expect("Motor starting");
    assert_eq!(ms.motors.len(), 3);
    assert!(ms.motors.iter().all(|m| m.bus_voltage_dip_pct > 0.0 && m.curve.len() > 10));

    let cs = run_cable_sizing(&p, Some(&lf), Some(&sc));
    assert_eq!(cs.cables.len(), 2);
    assert!(cs.cables.iter().all(|c| c.derated_ampacity_a > 0.0));

    let harm = run_harmonics(&p, Some(&lf)).expect("Harmonics");
    assert_eq!(harm.buses.len(), p.buses.len());
    assert!(harm.buses.iter().all(|b| b.thd_v_pct >= 0.0));

    let tcc = run_tcc(&p, Some(&sc));
    assert_eq!(tcc.relays.len(), 3);
    assert!(tcc.relays.iter().all(|r| r.trip_time_s > 0.0 && r.curve_points.len() == 32));

    let stab = run_transient_stability(&p, Some(&lf));
    assert!(stab.points.len() > 20);

    let gnd = run_grounding(&p, Some(&sc));
    assert!(gnd.grid_resistance_ohm > 0.0 && gnd.tolerable_touch_v > 0.0);

    let cont = run_contingency(&p);
    assert!(!cont.items.is_empty());

    let ts = run_time_series(&p);
    assert_eq!(ts.points.len(), 24);

    let pv = run_pv_curve(&p);
    assert!(!pv.points.is_empty());

    let opf = run_opf(&p);
    assert!(opf.total_cost_per_hr >= 0.0);

    let eig = run_eigenvalue(&p);
    assert!(!eig.modes.is_empty());

    let gc = run_grid_code(&p, Some(&sc));
    assert!(gc.short_circuit_ratio_scr > 0.0);

    let plan = run_planning(&p, Some(&lf), Some(&sc));
    assert!(plan.export_availability_pct > 80.0);

    let design = run_design_ext(&p, Some(&lf), Some(&sc));
    assert_eq!(design.ct_sizing.len(), p.buses.len());
    assert_eq!(design.harmonic_filters.len(), 3);

    // DC bus voltage must match the actual UPS DC Bus (480 V) in the Industrial Plant preset
    let dc_pq = run_dc_pq_rel(&p, Some(&lf));
    assert!((dc_pq.dc_bus_v - 480.0).abs() < 1.0);
    assert!(dc_pq.dc_ik_ka > 0.0 && dc_pq.asai_pct > 90.0);

    let adv = run_advanced(&p, Some(&lf));
    assert_eq!(adv.forecast.len(), 5);
    assert_eq!(adv.mc_trials, 24);

    let v1 = run_v1_extras(&p, Some(&lf));
    assert_eq!(v1.diff_87.len(), 3);
    assert!(v1.co2_tonnes_yr >= 0.0);

    let cc = run_solver_crosscheck(&p);
    assert_eq!(cc.buses_compared, p.buses.len());

    let health = compute_network_health_full(
        &p,
        Some(&lf),
        Some(&sc),
        Some(&af),
        Some(&cont),
        Some(&harm),
        Some(&pv),
        Some(&stab),
        Some(&gnd),
    );
    assert!((10..=100).contains(&health.score));
    // Industrial plant has failing grounding & breaker duty -> must report Critical, never Healthy!
    if sc.buses.iter().any(|b| !b.duty_pass) || !gnd.overall_safe {
        assert_eq!(health.status_label, "Critical");
        assert!(health.score <= 54);
    }

    // Empty health report must say "Not run" (0), never fake 100
    let empty_health = compute_network_health_full(&p, None, None, None, None, None, None, None, None);
    assert_eq!(empty_health.status_label, "Not run");
    assert_eq!(empty_health.score, 0);

    // Round-trip versioned .rpsa file format
    let rpsa = p.to_rpsa_json().expect("Serialize .rpsa");
    assert!(rpsa.contains("RUSTYPSA"));
    let loaded = rustypsa_core::Project::from_json_str(&rpsa).expect("Deserialize .rpsa");
    assert_eq!(loaded.buses.len(), p.buses.len());

    // Ensure next_id never collides after loading a file with stale next_id
    let stale_json = rpsa.replace(&format!("\"next_id\": {}", p.buses.len() + p.branches.len() + p.generators.len() + p.loads.len() + p.motors.len() + p.relays.len() + 1), "\"next_id\": 1");
    let mut fixed = rustypsa_core::Project::from_json_str(&stale_json).expect("Deserialize stale .rpsa");
    let new_bus_id = fixed.add_bus("Extra Bus", 11.0, rustypsa_core::BusType::PQ, 0.0, 0.0);
    assert_eq!(fixed.buses.iter().filter(|b| b.id == new_bus_id).count(), 1);
}

#[test]
fn phase2_regression_tests() {
    // 1. Generator Qmin/Qmax reactive limits must be enforced (PV -> PQ switching)
    let mut p = preset_ieee_5_bus();
    if let Some(g2) = p.generators.iter_mut().find(|g| g.name == "G2 Unit") {
        g2.q_min_mvar = -0.1;
        g2.q_max_mvar = 0.1;
    }
    let lf = run_load_flow(&p).expect("LF with tight Q limits");
    assert!(lf.converged);
    let g2_bus = lf.buses.iter().find(|b| b.bus_name.contains("Bus 2")).unwrap();
    assert!(
        g2_bus.q_gen_mvar.abs() <= 0.15,
        "Expected Bus 2 Q_gen clamped to ~0.1 Mvar, got {}",
        g2_bus.q_gen_mvar
    );

    // 2. OpenDSS continuation lines (~) and LineCode support
    let dss = r#"
        Clear
        Set DefaultBaseFrequency=50
        New LineCode.MyCab r1=0.45 x1=0.12 normamps=350
        New Circuit.Test basekv=11 pu=1.0 mvasc3=500 bus1=Src
        New Line.L1 bus1=Src bus2=Sub linecode=MyCab length=1.5
        New Load.LdBig bus1=Sub kv=11
        ~ kW=5000 pf=0.9
    "#;
    let dp = import_opendss(dss, "Phase2 DSS").expect("DSS with LineCode + continuation");
    assert_eq!(dp.loads.len(), 1);
    assert!((dp.loads[0].p_mw - 5.0).abs() < 1e-4, "5 MW continuation load misread as {} MW", dp.loads[0].p_mw);
    // Z_base = 11^2 / 100 = 1.21 ohm; R_pu = (0.45 * 1.5) / 1.21 = 0.55785
    assert!((dp.branches[0].r_pu - 0.55785).abs() < 0.01);

    // 3. Equipment library physical unit conversion (ohm/km -> pu on target kV)
    // At 11 kV vs 0.4 kV, Z_base ratio is (11 / 0.4)^2 = 756.25 exact.
    let cable = &rustypsa_core::CABLE_LIBRARY[4]; // Cu XLPE 3x240 mm2
    let r_11kv = cable.r_pu(1.0, 11.0, 100.0);
    let r_04kv = cable.r_pu(1.0, 0.4, 100.0);
    let x_11kv = cable.x_pu(1.0, 11.0, 100.0);
    let x_04kv = cable.x_pu(1.0, 0.4, 100.0);
    assert!(
        ((r_04kv / r_11kv) - 756.25).abs() < 1e-6,
        "0.4 kV pu resistance must scale by (11/0.4)^2 = 756.25x, got {}",
        r_04kv / r_11kv
    );
    assert!(
        ((x_04kv / x_11kv) - 756.25).abs() < 1e-6,
        "0.4 kV pu reactance must scale by (11/0.4)^2 = 756.25x, got {}",
        x_04kv / x_11kv
    );

    // 4. Time series must NOT invent PV/BESS output on IEEE 14-bus (no solar/battery in model)
    let p14 = preset_ieee_14_bus();
    let ts14 = run_time_series(&p14);
    assert!(ts14.points.iter().all(|pt| pt.pv_gen_mw == 0.0 && pt.bess_mw == 0.0));
    // Verify IEEE 14-bus reference off-nominal transformer taps
    assert!(p14.branches.iter().any(|b| b.name == "T4-7" && (b.tap_ratio - 0.978).abs() < 1e-4));
    assert!(p14.branches.iter().any(|b| b.name == "T4-9" && (b.tap_ratio - 0.969).abs() < 1e-4));
    assert!(p14.branches.iter().any(|b| b.name == "T5-6" && (b.tap_ratio - 0.932).abs() < 1e-4));

    // 5. Transformer vector group must affect zero-sequence SLG earth-fault current
    let mut p_vg1 = preset_industrial_plant();
    if let Some(tx) = p_vg1.branches.iter_mut().find(|b| b.name.starts_with("TR-1")) {
        tx.vector_group = "YNyn0".to_string();
    }
    let sc_ynyn = run_short_circuit(&p_vg1).expect("SC YNyn0");
    let slg_ynyn = sc_ynyn.buses.iter().find(|b| b.bus_name.contains("MV Main")).unwrap().ik_slg_ka;

    if let Some(tx) = p_vg1.branches.iter_mut().find(|b| b.name.starts_with("TR-1")) {
        tx.vector_group = "Dd0".to_string();
    }
    let sc_dd = run_short_circuit(&p_vg1).expect("SC Dd0");
    let slg_dd = sc_dd.buses.iter().find(|b| b.bus_name.contains("MV Main")).unwrap().ik_slg_ka;
    assert!((slg_ynyn - slg_dd).abs() > 0.05, "Vector group YNyn0 ({slg_ynyn}) vs Dd0 ({slg_dd}) must change SLG fault current");

    // 6. IEEE 1584-2018 scope check must reject >15 kV and DC buses at the solver layer
    let af_check = run_arc_flash(&p_vg1, &sc_dd);
    assert!(!af_check.buses.iter().find(|b| b.bus_name.contains("132 kV")).unwrap().in_ieee1584_scope);
    assert!(!af_check.buses.iter().find(|b| b.bus_name.contains("DC Bus")).unwrap().in_ieee1584_scope);
    assert!(af_check.buses.iter().find(|b| b.bus_name.contains("MV Main")).unwrap().in_ieee1584_scope);
    assert!(af_check.buses.iter().find(|b| b.bus_name.contains("LV MCC-1")).unwrap().in_ieee1584_scope);
}

#[test]
fn ieee1584_2018_annex_d_reference_cases() {
    use arcflash::{e_afb, i_arc, Cubicle, ElectrodeConfiguration};
    use uom::si::electric_current::kiloampere;
    use uom::si::electric_potential::kilovolt;
    use uom::si::f64::{ElectricCurrent, ElectricPotential, Length, Time};
    use uom::si::length::millimeter;
    use uom::si::radiant_exposure::joule_per_square_centimeter;
    use uom::si::time::millisecond;

    // IEEE 1584-2018 Annex D.1 (4.16 kV VCB, Ibf = 15 kA, gap = 104 mm, WD = 914.4 mm,
    // enclosure = 1143 x 762 x 508 mm, t_max = 197 ms, t_min = 223 ms)
    let c_mv = Cubicle::new(
        ElectricPotential::new::<kilovolt>(4.16),
        ElectrodeConfiguration::VCB,
        Length::new::<millimeter>(104.0),
        Length::new::<millimeter>(914.4),
        Length::new::<millimeter>(1143.0),
        Length::new::<millimeter>(762.0),
        Length::new::<millimeter>(508.0),
    ).expect("Annex D.1 cubicle");
    let ia_mv_max = i_arc(&c_mv, ElectricCurrent::new::<kiloampere>(15.0), false).expect("D.1 I_arc");
    let res_mv_max = e_afb(&c_mv, ia_mv_max.clone(), Time::new::<millisecond>(197.0));
    assert!((ia_mv_max.i_arc().get::<kiloampere>() - 12.979).abs() < 0.005);
    assert!((res_mv_max.e().get::<joule_per_square_centimeter>() - 12.152).abs() < 0.01);
    assert!((res_mv_max.afb().get::<millimeter>() - 1606.0).abs() < 2.0);

    let ia_mv_min = i_arc(&c_mv, ElectricCurrent::new::<kiloampere>(15.0), true).expect("D.1 I_arc_min");
    let res_mv_min = e_afb(&c_mv, ia_mv_min.clone(), Time::new::<millisecond>(223.0));
    assert!((ia_mv_min.i_arc().get::<kiloampere>() - 12.675).abs() < 0.005);
    assert!((res_mv_min.e().get::<joule_per_square_centimeter>() - 13.343).abs() < 0.01);
    assert!((res_mv_min.afb().get::<millimeter>() - 1704.0).abs() < 2.0);

    // IEEE 1584-2018 Annex D.2 (480 V VCB, Ibf = 45 kA, gap = 32 mm, WD = 609.6 mm,
    // enclosure = 610 x 610 x 254 mm, t_max = 61.3 ms, t_min = 319 ms)
    let c_lv = Cubicle::new(
        ElectricPotential::new::<kilovolt>(0.48),
        ElectrodeConfiguration::VCB,
        Length::new::<millimeter>(32.0),
        Length::new::<millimeter>(609.6),
        Length::new::<millimeter>(610.0),
        Length::new::<millimeter>(610.0),
        Length::new::<millimeter>(254.0),
    ).expect("Annex D.2 cubicle");
    let ia_lv_max = i_arc(&c_lv, ElectricCurrent::new::<kiloampere>(45.0), false).expect("D.2 I_arc");
    let res_lv_max = e_afb(&c_lv, ia_lv_max.clone(), Time::new::<millisecond>(61.3));
    assert!((ia_lv_max.i_arc().get::<kiloampere>() - 28.793).abs() < 0.005);
    assert!((res_lv_max.e().get::<joule_per_square_centimeter>() - 11.585).abs() < 0.01);
    assert!((res_lv_max.afb().get::<millimeter>() - 1029.0).abs() < 2.0);

    let ia_lv_min = i_arc(&c_lv, ElectricCurrent::new::<kiloampere>(45.0), true).expect("D.2 I_arc_min");
    let res_lv_min = e_afb(&c_lv, ia_lv_min.clone(), Time::new::<millisecond>(319.0));
    assert!((ia_lv_min.i_arc().get::<kiloampere>() - 25.244).abs() < 0.005);
    assert!((res_lv_min.e().get::<joule_per_square_centimeter>() - 53.156).abs() < 0.01);
    assert!((res_lv_min.afb().get::<millimeter>() - 2669.0).abs() < 2.0);
}

#[test]
fn phase5_network_coupled_stability_and_harmonics() {
    // 1. Disconnecting every line must change Transient Stability & lose synchronism
    let mut p = preset_ieee_9_bus();
    let lf = run_load_flow(&p).expect("LF");
    let stab_connected = run_transient_stability(&p, Some(&lf));
    for br in &mut p.branches {
        br.in_service = false;
    }
    let stab_islanded = run_transient_stability(&p, Some(&lf));
    assert!(
        (stab_connected.max_angle_deg - stab_islanded.max_angle_deg).abs() > 1.0,
        "Disconnecting all lines must change transient stability swing!"
    );
    assert!(!stab_islanded.stable, "Completely disconnected network must be unstable");

    // 2. Adding a shunt capacitor must change Y(h) harmonic scan THD-V%
    let p_h1 = preset_industrial_plant();
    let h_base = run_harmonics(&p_h1, None).expect("Base harmonics");
    let mut p_h2 = preset_industrial_plant();
    if let Some(bus) = p_h2.buses.iter_mut().find(|b| b.name.contains("MV Main")) {
        bus.shunt_b_mvar = 12.0;
    }
    let h_cap = run_harmonics(&p_h2, None).expect("Cap harmonics");
    let t1 = h_base.buses.iter().find(|b| b.bus_name.contains("MV Main")).unwrap().thd_v_pct;
    let t2 = h_cap.buses.iter().find(|b| b.bus_name.contains("MV Main")).unwrap().thd_v_pct;
    assert!((t1 - t2).abs() > 1e-4, "Shunt cap must change Y(h) harmonic scan ({t1} vs {t2})");

    // 3. Cable Sizing uses distinct IEC 60364-5-52 installation-method tables (non-constant ratio)
    let mut p_air = preset_industrial_plant();
    let mut p_duct = preset_industrial_plant();
    for br in &mut p_air.branches {
        br.cable.install_method = rustypsa_core::InstallMethod::TrayFreeAir;
    }
    for br in &mut p_duct.branches {
        br.cable.install_method = rustypsa_core::InstallMethod::UndergroundDuct;
    }
    let cs_air = run_cable_sizing(&p_air, None, None);
    let cs_duct = run_cable_sizing(&p_duct, None, None);
    assert!(cs_air.cables[0].derated_ampacity_a > cs_duct.cables[0].derated_ampacity_a);

    // 4. TCC pairs relays by actual network branch topology (MV Main <-> MV Process, MV Main <-> LV MCC-1)
    let sc_t = run_short_circuit(&p_air).expect("SC for TCC");
    let tcc_t = run_tcc(&p_air, Some(&sc_t));
    assert!(!tcc_t.cti_checks.is_empty(), "Adjacent relays connected by branches must generate CTI checks");
    assert!(tcc_t.cti_checks.iter().any(|c| c.upstream.contains("Incomer") && c.downstream.contains("Feeder")));
}

#[test]
fn reliability_user_params_and_100_bus_speed() {
    // 1. User reliability parameters directly drive SAIFI / SAIDI / ASAI
    let mut p = preset_ieee_5_bus();
    p.settings.reliability.failure_rate_per_branch_yr = 0.20;
    p.settings.reliability.mean_repair_time_hr = 3.0;
    let rel1 = run_dc_pq_rel(&p, None);
    let n_br = p.branches.len() as f64;
    assert!((rel1.saifi - n_br * 0.20).abs() < 1e-4);
    assert!((rel1.saidi_hr - n_br * 0.60).abs() < 1e-4);

    // 2. 100-bus meshed grid converges rapidly with sparse-aware NR Jacobian
    let mut big = rustypsa_core::Project::new("100-Bus Benchmark", "Speed test");
    let mut ids = Vec::with_capacity(100);
    for i in 0..100 {
        let bt = if i == 0 { rustypsa_core::BusType::Slack } else { rustypsa_core::BusType::PQ };
        ids.push(big.add_bus(format!("B{i}"), 132.0, bt, (i % 10) as f32 * 100.0, (i / 10) as f32 * 100.0));
    }
    let gid = big.alloc_id();
    big.generators.push(rustypsa_core::Generator::utility_grid(gid, "Grid", ids[0], 5000.0, 0.1, 1.02));
    for i in 0..99 {
        let bid = big.alloc_id();
        big.branches.push(rustypsa_core::Branch::line(bid, format!("L{i}"), ids[i], ids[i + 1], 0.002, 0.008, 0.002, 400.0, 5.0));
        let lid = big.alloc_id();
        big.loads.push(rustypsa_core::Load::new(lid, format!("Ld{i}"), ids[i + 1], 0.8, 0.25));
    }
    let lf = run_load_flow(&big).expect("100-bus LF");
    assert!(lf.converged, "100-bus grid should converge");
    assert!(lf.solve_time_us < 250_000, "100-bus NR took too long: {} us", lf.solve_time_us);

    // 3. 1,000-bus meshed grid converges in < 1 s using faer sparse LU!
    let mut huge = rustypsa_core::Project::new("1000-Bus Benchmark", "Sparse LU speed test");
    let mut h_ids = Vec::with_capacity(1000);
    for i in 0..1000 {
        let bt = if i == 0 { rustypsa_core::BusType::Slack } else { rustypsa_core::BusType::PQ };
        h_ids.push(huge.add_bus(format!("B{i}"), 230.0, bt, (i % 40) as f32 * 50.0, (i / 40) as f32 * 50.0));
    }
    let hgid = huge.alloc_id();
    huge.generators.push(rustypsa_core::Generator::utility_grid(hgid, "Grid1000", h_ids[0], 10_000.0, 0.1, 1.02));
    for i in 0..999 {
        let bid = huge.alloc_id();
        huge.branches.push(rustypsa_core::Branch::line(bid, format!("L{i}"), h_ids[i], h_ids[i + 1], 0.0002, 0.0008, 0.0002, 800.0, 2.0));
        let lid = huge.alloc_id();
        huge.loads.push(rustypsa_core::Load::new(lid, format!("Ld{i}"), h_ids[i + 1], 0.08, 0.025));
    }
    let lf_1k = run_load_flow(&huge).expect("1000-bus LF");
    assert!(lf_1k.converged, "1000-bus grid should converge");
    assert!(lf_1k.solve_time_us < 1_000_000, "1000-bus sparse NR exceeded 1 s: {} us", lf_1k.solve_time_us);
}

#[test]
fn release_1_6_correctness_fixes() {
    use rustypsa_core::{Branch, BusType, Generator, Project, ProtectiveDevice, RelayCurve};

    // 1.1 Utility fault current (IEC 60909 Eq. 10): 1,000 MVA at 132 kV => 4.374 kA (NOT 4.811 kA)
    let mut u = Project::new("Utility 132kV", "IEC 60909 Eq. 10 test");
    u.settings.standard = Standard::IEC;
    u.settings.base_mva = 100.0;
    let b_u = u.add_bus("Grid 132 kV", 132.0, BusType::Slack, 0.0, 0.0);
    let gid = u.alloc_id();
    u.generators.push(Generator::utility_grid(gid, "Util", b_u, 1000.0, 0.1, 1.0));
    let sc_u = run_short_circuit(&u).expect("Utility SC");
    let expected_ka = 1000.0 / (3.0_f64.sqrt() * 132.0); // 4.3739 kA
    assert!(
        (sc_u.buses[0].ik_3ph_ka - expected_ka).abs() < 0.005,
        "1000 MVA @ 132 kV must give {expected_ka:.3} kA, got {:.3} kA",
        sc_u.buses[0].ik_3ph_ka
    );

    // 1.2 DC buses excluded from AC load flow losses/loading and AC short circuit
    let p_demo = preset_industrial_plant();
    let lf_demo = run_load_flow(&p_demo).expect("Demo LF");
    assert!(
        !lf_demo.branches.iter().any(|b| b.branch_name.contains("RECT-DC1")),
        "DC rectifier branch must not appear in AC branch flows"
    );
    assert!(
        lf_demo.total_loss_mw < 0.2,
        "Demo plant AC losses should be ~0.055 MW (not 1.83 MW), got {:.4} MW",
        lf_demo.total_loss_mw
    );
    let sc_demo = run_short_circuit(&p_demo).expect("Demo SC");
    let dc_sc = sc_demo.buses.iter().find(|b| b.bus_name.contains("DC Bus")).unwrap();
    assert_eq!(dc_sc.ik_3ph_ka, 0.0, "DC bus must not receive AC fault current");
    assert_eq!(dc_sc.ik_slg_ka, 0.0, "DC bus must not receive AC SLG fault current");

    // 1.3 Arc flash bolted fault current uses nominal 1.0 pu without IEC c / K_T / K_G
    let mut afp = Project::new("AF 2-Bus", "Bolted I_bf test");
    afp.settings.standard = Standard::IEC;
    afp.settings.base_mva = 100.0;
    let b1 = afp.add_bus("Src 11 kV", 11.0, BusType::Slack, 0.0, 0.0);
    let b2 = afp.add_bus("Load 11 kV", 11.0, BusType::PQ, 100.0, 0.0);
    let ag = afp.alloc_id();
    afp.generators.push(Generator::utility_grid(ag, "Util11", b1, 1000.0, 0.1, 1.0));
    let abr = afp.alloc_id();
    afp.branches.push(Branch::line(abr, "Tie", b1, b2, 0.0, 0.1, 0.0, 100.0, 1.0));
    let sc_af = run_short_circuit(&afp).expect("AF SC");
    let af_res = run_arc_flash(&afp, &sc_af);
    // At b1: Z_src = 0.1 pu (no c), I_bf = 1000 / (sqrt(3)*11) = 52.486 kA
    let expected_ibf_b1 = 1000.0 / (3.0_f64.sqrt() * 11.0);
    assert!(
        (af_res.buses[0].i_bf_ka - expected_ibf_b1).abs() < 0.01,
        "Expected bolted I_bf at b1 = {expected_ibf_b1:.3} kA, got {:.3} kA",
        af_res.buses[0].i_bf_ka
    );
    // At b2: Z_src (0.00995+j0.0995) + j0.10 => |Z| = 0.19975 pu
    let i_base_11 = 100.0 / (3.0_f64.sqrt() * 11.0);
    let xr: f64 = 1.0 / 0.1;
    let x_src = 0.1 * xr / (1.0 + xr * xr).sqrt();
    let r_src = x_src * 0.1;
    let z_b2 = (r_src * r_src + (x_src + 0.1) * (x_src + 0.1)).sqrt();
    let expected_ibf_b2 = i_base_11 / z_b2;
    assert!(
        (af_res.buses[1].i_bf_ka - expected_ibf_b2).abs() < 0.01,
        "Expected bolted I_bf at b2 = {expected_ibf_b2:.3} kA, got {:.3} kA",
        af_res.buses[1].i_bf_ka
    );

    // 1.4 Unearthed sections: demo plant solves SC with GTG-1 off and with all transformers Dd0
    let mut p_no_gtg = preset_industrial_plant();
    if let Some(g) = p_no_gtg.generators.iter_mut().find(|g| g.name.contains("GTG-1")) {
        g.in_service = false;
    }
    assert!(run_short_circuit(&p_no_gtg).is_ok(), "SC must succeed with GTG-1 out of service");
    for br in &mut p_no_gtg.branches {
        if br.kind == rustypsa_core::BranchKind::Transformer {
            br.vector_group = "Dd0".to_string();
        }
    }
    assert!(run_short_circuit(&p_no_gtg).is_ok(), "SC must succeed with all transformers Dd0");

    // 1.5 Relay coordination: instantaneous elements & transformer ratio conversion
    let mut tp = Project::new("TCC Inst Test", "Both trip in 20 ms");
    let t_hv = tp.add_bus("HV 11 kV", 11.0, BusType::Slack, 0.0, 0.0);
    let t_lv = tp.add_bus("LV 0.4 kV", 0.4, BusType::PQ, 0.0, 100.0);
    let tg = tp.alloc_id();
    tp.generators.push(Generator::utility_grid(tg, "Util", t_hv, 500.0, 0.1, 1.0));
    let tbr = tp.alloc_id();
    tp.branches.push(Branch::transformer(tbr, "TX", t_hv, t_lv, 0.05, 0.5, 2.0, 1.0));
    let r_up_id = tp.alloc_id();
    let mut r_up = ProtectiveDevice::new(r_up_id, "R-HV", t_hv, 100.0, 0.5, RelayCurve::IecStandardInverse);
    r_up.inst_pickup_a = 200.0; // trips in 20 ms for through fault (10 kA LV => 363 A HV)
    tp.relays.push(r_up);
    let r_dn_id = tp.alloc_id();
    let mut r_dn = ProtectiveDevice::new(r_dn_id, "R-LV", t_lv, 1000.0, 0.1, RelayCurve::IecStandardInverse);
    r_dn.inst_pickup_a = 2000.0; // trips in 20 ms
    tp.relays.push(r_dn);
    let sc_t = run_short_circuit(&tp).expect("TCC SC");
    let tcc_res = run_tcc(&tp, Some(&sc_t));
    assert_eq!(tcc_res.cti_checks.len(), 1);
    assert_eq!(
        tcc_res.cti_checks[0].status, "MISCOORD",
        "Two relays both tripping in 20 ms must be MISCOORD, got {} (t_up={}, t_dn={}, cti={} ms)",
        tcc_res.cti_checks[0].status,
        tcc_res.cti_checks[0].t_up_s,
        tcc_res.cti_checks[0].t_down_s,
        tcc_res.cti_checks[0].cti_ms
    );
}

#[test]
fn release_1_6_batch2_unbalanced_and_opendss_roundtrip() {
    // 1.6 Unbalanced 3-phase LF with balanced inputs must converge and match balanced LF within 0.001 pu
    for (name, proj) in [
        ("IEEE 5-bus", preset_ieee_5_bus()),
        ("IEEE 9-bus", preset_ieee_9_bus()),
        ("IEEE 14-bus", preset_ieee_14_bus()),
    ] {
        let bal = run_load_flow(&proj).expect("balanced LF");
        assert!(bal.converged, "{name} balanced LF failed");
        let unbal = rustypsa_solver::run_unbalanced_load_flow(&proj);
        assert!(
            unbal.converged,
            "{name} unbalanced LF did not converge in {} iterations",
            unbal.iterations
        );
        for (bb, ub) in bal.buses.iter().zip(unbal.buses.iter()) {
            let diff = (bb.v_pu - ub.va_pu).abs();
            assert!(
                diff < 0.001,
                "{name} bus {} mismatch: balanced={:.5} pu vs unbalanced Va={:.5} pu (diff={:.5})",
                bb.bus_name,
                bb.v_pu,
                ub.va_pu,
                diff
            );
        }
    }

    // 1.7 OpenDSS round trip preserves IEEE 14-bus min voltage (taps + vpu + capacitors)
    let p14 = preset_ieee_14_bus();
    let lf_orig = run_load_flow(&p14).expect("orig 14-bus LF");
    let dss_14 = export_opendss(&p14);
    let rt_14 = import_opendss(&dss_14, "IEEE 14 RT").expect("round-trip 14-bus");
    let lf_rt = run_load_flow(&rt_14).expect("round-trip 14-bus LF");
    assert!(lf_rt.converged, "Round-tripped IEEE 14-bus must converge");
    let min_orig = lf_orig.buses.iter().map(|b| b.v_pu).fold(f64::MAX, f64::min);
    let min_rt = lf_rt.buses.iter().map(|b| b.v_pu).fold(f64::MAX, f64::min);
    assert!(
        (min_orig - min_rt).abs() < 0.02,
        "IEEE 14-bus min V changed after OpenDSS round trip: orig={min_orig:.4} pu vs rt={min_rt:.4} pu"
    );
}

#[test]
fn release_1_8_and_1_9_features() {
    use rustypsa_core::{Project, RelayCurve};
    use rustypsa_solver::{relay_trip_time, run_arc_flash_with_relays};

    // 3.6 Older project file round-trip: re-serializing and reloading preserves IDs and defaults
    let orig = preset_industrial_plant();
    let json = orig.to_rpsa_json().expect("serialize .rpsa");
    let reloaded = Project::from_json_str(&json).expect("deserialize .rpsa");
    assert_eq!(reloaded.buses.len(), orig.buses.len());
    assert_eq!(reloaded.branches.len(), orig.branches.len());
    assert_eq!(reloaded.relays.len(), orig.relays.len());
    assert_eq!(reloaded.settings.base_mva, orig.settings.base_mva);

    // 4.2 Hand-calculated IEC 60255-151 TCC curve points (TDS = 0.5, I/Ip = 5.0)
    // SI: 0.5 * 0.14 / (5^0.02 - 1) = 2.1394 s
    let t_si = relay_trip_time(RelayCurve::IecStandardInverse, 500.0, 100.0, 0.5, 0.0);
    let exp_si = 0.5 * 0.14 / (5.0_f64.powf(0.02) - 1.0);
    assert!((t_si - exp_si).abs() < 1e-4, "IEC SI expected {exp_si:.4}s, got {t_si:.4}s");
    // VI: 0.5 * 13.5 / (5 - 1) = 1.6875 s
    let t_vi = relay_trip_time(RelayCurve::IecVeryInverse, 500.0, 100.0, 0.5, 0.0);
    assert!((t_vi - 1.6875).abs() < 1e-4, "IEC VI expected 1.6875s, got {t_vi:.4}s");
    // EI: 0.5 * 80 / (25 - 1) = 1.6667 s
    let t_ei = relay_trip_time(RelayCurve::IecExtremelyInverse, 500.0, 100.0, 0.5, 0.0);
    assert!((t_ei - 80.0 * 0.5 / 24.0).abs() < 1e-4, "IEC EI expected 1.6667s, got {t_ei:.4}s");

    // 4.3 Arc flash clearing time derived from installed relay on bus
    let sc = run_short_circuit(&orig).expect("SC");
    let af_rel = run_arc_flash_with_relays(&orig, &sc);
    let mv_main = af_rel.buses.iter().find(|b| b.bus_name.contains("MV Main")).unwrap();
    assert!(
        mv_main.clearing_time_source.starts_with("Relay:"),
        "Expected relay-derived clearing time on MV Main, got {}",
        mv_main.clearing_time_source
    );

    // 4.7 N-1 contingency includes generator outages (non-sole-slack)
    let p5 = preset_ieee_5_bus();
    let cont = run_contingency(&p5);
    assert!(
        cont.items.iter().any(|c| c.outage_branch_name.starts_with("GEN:")),
        "N-1 contingency must include non-slack generator outages"
    );

    // 4.8 Sparse complex diagonal LU matches dense inversion exactly
    let idx = rustypsa_solver::ybus::NetworkIndex::build(&p5).unwrap();
    let y1 = rustypsa_solver::ybus::build_sequence_ybus(&p5, &idx, rustypsa_solver::ybus::Sequence::Positive).unwrap();
    let dense = rustypsa_solver::matrix::invert_complex(&y1, idx.n).unwrap();
    let sparse_diag = rustypsa_solver::matrix::invert_complex_diag_sparse(&y1, idx.n).unwrap();
    for i in 0..idx.n {
        assert!(
            (dense[i * idx.n + i] - sparse_diag[i]).norm() < 1e-10,
            "Sparse complex LU diagonal mismatch at bus {i}"
        );
    }

    // 4.6 User-defined harmonic source spectrum on a Load
    let mut hp = rustypsa_core::Project::new("Harmonics Custom Test", "Custom 11th harmonic");
    let hb = hp.add_bus("Bus 11 kV", 11.0, rustypsa_core::BusType::Slack, 0.0, 0.0);
    let hgid = hp.alloc_id();
    hp.generators.push(rustypsa_core::Generator::utility_grid(hgid, "Util", hb, 250.0, 0.05, 1.0));
    let hlid = hp.alloc_id();
    let mut hload = rustypsa_core::Load::new(hlid, "VFD", hb, 5.0, 1.0);
    hload.harmonic_spectrum = vec![(11, 0.20)];
    hp.loads.push(hload);
    let lf_h = run_load_flow(&hp).expect("LF for harmonics");
    let hres = run_harmonics(&hp, Some(&lf_h)).expect("harmonics");
    let v5 = hres.buses[0].spectrum.iter().find(|&&(h, _)| h == 5).map(|&(_, v)| v).unwrap_or(0.0);
    let v11 = hres.buses[0].spectrum.iter().find(|&&(h, _)| h == 11).map(|&(_, v)| v).unwrap_or(0.0);
    assert_eq!(v5, 0.0, "Custom 11th-only harmonic load must not emit 5th harmonic");
    assert!(v11 > 0.1, "Custom 11th harmonic voltage must be > 0.1%, got {v11}");

    // Hand-calculated capacitor resonance test: S_k = 250 MVA, Q_c = 10 Mvar => h_r = sqrt(250/10) = 5.0
    let hres_no_cap = run_harmonics(&hp, Some(&lf_h)).expect("harmonics no cap");
    let v11_no_cap = hres_no_cap.buses[0].spectrum.iter().find(|&&(h, _)| h == 11).map(|&(_, v)| v).unwrap();
    hp.buses[0].shunt_b_mvar = 10.0;
    hp.loads[0].harmonic_spectrum = vec![(5, 0.10)];
    let hres_cap = run_harmonics(&hp, Some(&lf_h)).expect("harmonics with cap");
    let v5_cap = hres_cap.buses[0].spectrum.iter().find(|&&(h, _)| h == 5).map(|&(_, v)| v).unwrap();
    hp.buses[0].shunt_b_mvar = 0.0;
    let hres_no_cap_5 = run_harmonics(&hp, Some(&lf_h)).expect("harmonics no cap 5");
    let v5_no_cap = hres_no_cap_5.buses[0].spectrum.iter().find(|&&(h, _)| h == 5).map(|&(_, v)| v).unwrap();
    assert!(
        v5_cap > v5_no_cap * 3.0,
        "Tuned 5th-harmonic capacitor resonance (S_k=250, Q_c=10 => h_r=5) must amplify V5 sharply: cap={v5_cap:.2}% vs no_cap={v5_no_cap:.2}% (v11_no_cap={v11_no_cap:.2}%)"
    );

    // 3.1 Hand-calculated nameplate %Z / X/R and ohm/km conversions on Branch
    let mut tx = rustypsa_core::Branch::transformer(1, "TX-2MVA", 1, 2, 0.0, 0.1, 2.0, 1.0);
    // 2 MVA, Z = 6%, X/R = 7.0 on 100 MVA base => Z_pu = 0.06 * (100/2) = 3.0 pu
    tx.set_from_nameplate_pct_z(6.0, 7.0, 100.0);
    assert!((tx.nameplate_pct_z(100.0) - 6.0).abs() < 1e-6);
    assert!(((tx.x_pu / tx.r_pu) - 7.0).abs() < 1e-6);
    let mut line = rustypsa_core::Branch::line(2, "L-2km", 1, 2, 0.0, 0.1, 0.0, 50.0, 2.0);
    // 0.4 kV, 100 MVA base => Z_base = 0.16 / 100 = 0.0016 ohm
    // r = 0.08 ohm/km * 2 km / 0.0016 = 100.0 pu
    line.set_from_ohm_per_km(0.08, 0.04, 0.4, 100.0);
    assert!((line.r_pu - 100.0).abs() < 1e-6, "Expected 100.0 pu, got {}", line.r_pu);
    assert!((line.x_pu - 50.0).abs() < 1e-6, "Expected 50.0 pu, got {}", line.x_pu);

    // 4.5 Hand-calculated IEEE 80 Eq. (79) decrement factor Df (X/R=20, f=50 Hz, t_f=0.5 s)
    let ta = 20.0_f64 / (2.0 * std::f64::consts::PI * 50.0);
    let exp_df = (1.0 + (ta / 0.5) * (1.0 - (-2.0 * 0.5 / ta).exp())).sqrt();
    let df = rustypsa_solver::ieee80_decrement_factor(20.0, 50.0, 0.5);
    assert!((df - exp_df).abs() < 1e-6 && df > 1.05, "Expected Df={exp_df:.4}, got {df:.4}");

    // 4.1 Hand-calculated IEC 60909 Eq. (55) peak factor kappa and ip
    let mut kp = rustypsa_core::Project::new("IEC Peak", "kappa check");
    kp.settings.standard = Standard::IEC;
    kp.settings.base_mva = 100.0;
    let kb = kp.add_bus("Grid", 132.0, rustypsa_core::BusType::Slack, 0.0, 0.0);
    let kgid = kp.alloc_id();
    kp.generators.push(rustypsa_core::Generator::utility_grid(kgid, "Util", kb, 1000.0, 0.1, 1.0));
    let ksc = run_short_circuit(&kp).unwrap();
    let exp_kappa = 1.02 + 0.98 * (-3.0_f64 * 0.1).exp();
    assert!((ksc.buses[0].kappa - exp_kappa).abs() < 1e-3);
    assert!((ksc.buses[0].ip_3ph_ka - exp_kappa * 2.0_f64.sqrt() * ksc.buses[0].ik_3ph_ka).abs() < 1e-3);

    // 4.2 Relay library presets are valid and yield positive trip times at 10x pickup
    assert!(rustypsa_core::RELAY_LIBRARY.len() >= 5);
    for rp in rustypsa_core::RELAY_LIBRARY {
        let t = relay_trip_time(rp.curve, rp.pickup_a * 10.0, rp.pickup_a, rp.tds, rp.inst_pickup_a);
        assert!(t >= 0.02 && t < 20.0, "Relay preset {} gave invalid trip time {t}s", rp.name);
    }

    // 4.4 Cable sizing respects installation method differences (TrayFreeAir > UndergroundDuct)
    let mut p_tray = preset_industrial_plant();
    let mut p_duct = preset_industrial_plant();
    for br in &mut p_tray.branches {
        if br.kind == rustypsa_core::BranchKind::Cable {
            br.cable.install_method = rustypsa_core::InstallMethod::TrayFreeAir;
        }
    }
    for br in &mut p_duct.branches {
        if br.kind == rustypsa_core::BranchKind::Cable {
            br.cable.install_method = rustypsa_core::InstallMethod::UndergroundDuct;
        }
    }
    let cs_tray = run_cable_sizing(&p_tray, None, None);
    let cs_duct = run_cable_sizing(&p_duct, None, None);
    let mv_tray = cs_tray.cables.iter().find(|c| c.branch_name.contains("CBL-MV1")).unwrap();
    let mv_duct = cs_duct.cables.iter().find(|c| c.branch_name.contains("CBL-MV1")).unwrap();
    assert!(
        mv_tray.derated_ampacity_a > mv_duct.derated_ampacity_a,
        "TrayFreeAir ({:.1} A) must exceed UndergroundDuct ({:.1} A)",
        mv_tray.derated_ampacity_a,
        mv_duct.derated_ampacity_a
    );

    // Stability: multiplying all branch reactances by 5x must genuinely reduce P_max and change max rotor angle
    let base_stab = run_transient_stability(&p5, None);
    let mut p5_5x = p5.clone();
    for br in &mut p5_5x.branches {
        br.x_pu *= 5.0;
    }
    let stiff_stab = run_transient_stability(&p5_5x, None);
    assert!(
        (stiff_stab.max_angle_deg - base_stab.max_angle_deg).abs() > 1.0,
        "Multiplying reactances by 5x must change stability result (base={:.2} deg vs 5x={:.2} deg)",
        base_stab.max_angle_deg,
        stiff_stab.max_angle_deg
    );

    // 3.6 Legacy .rpsa migration: older JSON omitting newer fields must still load cleanly
    let legacy_json = json
        .replace(",\"harmonic_spectrum\":[]", "")
        .replace("\"harmonic_spectrum\":[],", "");
    let migrated = Project::from_json_str(&legacy_json).expect("legacy .rpsa must deserialize");
    assert_eq!(migrated.buses.len(), orig.buses.len());
    assert!(migrated.loads.iter().all(|l| l.harmonic_spectrum.is_empty()));

    // 4.8 Sparse complex diagonal LU runs cleanly on a 1,000-bus grid
    let mut big = Project::new("1000-Bus SC/Harm", "Sparse c64 benchmark");
    let mut bids = Vec::with_capacity(1000);
    for i in 0..1000 {
        let bt = if i == 0 { rustypsa_core::BusType::Slack } else { rustypsa_core::BusType::PQ };
        bids.push(big.add_bus(format!("B{i}"), 132.0, bt, 0.0, 0.0));
    }
    let bgid = big.alloc_id();
    big.generators.push(rustypsa_core::Generator::utility_grid(bgid, "Grid", bids[0], 5000.0, 0.1, 1.0));
    for i in 0..999 {
        let br_id = big.alloc_id();
        big.branches.push(rustypsa_core::Branch::line(br_id, format!("L{i}"), bids[i], bids[i + 1], 0.001, 0.004, 0.0, 400.0, 2.0));
    }
    let t_sc = std::time::Instant::now();
    let sc_1k = run_short_circuit(&big).expect("1000-bus SC");
    let sc_ms = t_sc.elapsed().as_millis();
    assert_eq!(sc_1k.buses.len(), 1000);
    let t_hm = std::time::Instant::now();
    let hm_1k = run_harmonics(&big, None).expect("1000-bus harmonics");
    let hm_ms = t_hm.elapsed().as_millis();
    assert_eq!(hm_1k.buses.len(), 1000);
    eprintln!("1000-bus timings: SC={sc_ms} ms, Harmonics={hm_ms} ms");
    #[cfg(not(debug_assertions))]
    {
        assert!(sc_ms < 2000, "1000-bus release SC exceeded 2 s target: {sc_ms} ms");
        assert!(hm_ms < 2000, "1000-bus release Harmonics exceeded 2 s target: {hm_ms} ms");
    }
}

#[test]
fn zip_load_models_match_hand_calculations() {
    use rustypsa_core::{Branch, BusType, Generator, Load, LoadModel, Project};

    let solve_for = |model: LoadModel| {
        let mut p = Project::new("ZIP 2-bus", "Hand-calculated ZIP test");
        p.settings.base_mva = 100.0;
        let b1 = p.add_bus("Slack", 100.0, BusType::Slack, 0.0, 0.0);
        let b2 = p.add_bus("Load", 100.0, BusType::PQ, 100.0, 0.0);
        let gid = p.alloc_id();
        p.generators.push(Generator::utility_grid(gid, "Grid", b1, 10000.0, 0.1, 1.0));
        let bid = p.alloc_id();
        p.branches.push(Branch::line(bid, "R0.1", b1, b2, 0.1, 0.0, 0.0, 500.0, 1.0));
        let lid = p.alloc_id();
        let mut load = Load::new(lid, "L1", b2, 100.0, 0.0);
        load.load_model = model;
        p.loads.push(load);
        let lf = run_load_flow(&p).expect("LF converges");
        assert!(lf.converged);
        let bus2 = lf.buses.iter().find(|b| b.bus_id == b2).unwrap();
        (bus2.v_pu, bus2.p_load_mw)
    };

    // Constant P: V^2 - V + 0.1 = 0 -> V = (1 + sqrt(0.6))/2 = 0.88729833 pu, P = 100.0 MW
    let (v_p, p_p) = solve_for(LoadModel::ConstantPower);
    assert!((v_p - 0.887_298).abs() < 1e-4, "Constant P V={v_p:.6}");
    assert!((p_p - 100.0).abs() < 1e-3, "Constant P P={p_p:.4}");

    // Constant I: I = 1.0 pu -> V = 1.0 - 0.1 = 0.900000 pu, P = 90.0 MW
    let (v_i, p_i) = solve_for(LoadModel::ConstantCurrent);
    assert!((v_i - 0.900_000).abs() < 1e-4, "Constant I V={v_i:.6}");
    assert!((p_i - 90.0).abs() < 1e-2, "Constant I P={p_i:.4}");

    // Constant Z: voltage divider V = 1.0 / (1.0 + 0.1) = 0.909091 pu, P = 82.6446 MW
    let (v_z, p_z) = solve_for(LoadModel::ConstantImpedance);
    assert!((v_z - (1.0 / 1.1)).abs() < 1e-4, "Constant Z V={v_z:.6}");
    assert!((p_z - (100.0 / 1.21)).abs() < 1e-2, "Constant Z P={p_z:.4}");
}

#[test]
fn switching_devices_isolate_bus_sections_and_roundtrip() {
    use rustypsa_core::{Branch, BranchKind, BusType, Generator, Load, Project};

    assert!(BranchKind::Breaker.is_switching_device());
    assert!(BranchKind::Switch.is_switching_device());
    assert!(BranchKind::Fuse.is_switching_device());
    assert!(BranchKind::BusCoupler.is_switching_device());
    assert!(!BranchKind::Line.is_switching_device());
    assert!(!BranchKind::Transformer.is_switching_device());
    assert!(!BranchKind::Cable.is_switching_device());

    let mut p = Project::new("Coupler Test", "3.2 switching devices");
    let b1 = p.add_bus("Sec A", 11.0, BusType::Slack, 0.0, 0.0);
    let b2 = p.add_bus("Sec B", 11.0, BusType::PQ, 0.0, 0.0);
    let gid = p.alloc_id();
    p.generators.push(Generator::utility_grid(gid, "Grid", b1, 250.0, 0.1, 1.0));
    let lid = p.alloc_id();
    p.loads.push(Load::new(lid, "L-B", b2, 5.0, 2.0));
    let bc_id = p.alloc_id();
    p.branches.push(Branch::bus_coupler(bc_id, "BC-1", b1, b2, 40.0, true));

    // Closed: both sections carry equal voltage & fault current
    let lf_closed = run_load_flow(&p).expect("closed coupler LF");
    let v2_closed = lf_closed.buses.iter().find(|b| b.bus_id == b2).unwrap().v_pu;
    assert!((v2_closed - 1.0).abs() < 1e-3, "Closed coupler V2={v2_closed:.5}");
    let sc_closed = run_short_circuit(&p).expect("closed coupler SC");
    let ik1 = sc_closed.buses.iter().find(|b| b.bus_id == b1).unwrap().ik_3ph_ka;
    let ik2_closed = sc_closed.buses.iter().find(|b| b.bus_id == b2).unwrap().ik_3ph_ka;
    assert!((ik1 - ik2_closed).abs() / ik1 < 0.01, "Closed coupler Ik1={ik1:.3} vs Ik2={ik2_closed:.3}");

    // Open: Sec B is isolated from the grid fault source
    p.branches[0].in_service = false;
    let sc_open = run_short_circuit(&p).expect("open coupler SC");
    let ik2_open = sc_open.buses.iter().find(|b| b.bus_id == b2).unwrap().ik_3ph_ka;
    assert!(ik2_open < 0.01, "Open coupler must isolate Sec B fault current, got {ik2_open:.4} kA");

    // JSON round-trip preserves BusCoupler kind and OPEN state
    let json = p.to_rpsa_json().expect("serialize");
    let rt = Project::from_json_str(&json).expect("deserialize");
    assert_eq!(rt.branches[0].kind, BranchKind::BusCoupler);
    assert!(!rt.branches[0].in_service);
}

#[test]
fn transformer_ner_limits_slg_fault_current() {
    use rustypsa_core::{Branch, BusType, Generator, Project, Standard};

    let mut p = Project::new("NER Test", "3.4 neutral earthing resistor");
    p.settings.standard = Standard::IEC;
    p.settings.base_mva = 100.0;
    let b_hv = p.add_bus("HV 132kV", 132.0, BusType::Slack, 0.0, 0.0);
    let b_lv = p.add_bus("LV 11kV", 11.0, BusType::PQ, 0.0, 0.0);
    let gid = p.alloc_id();
    p.generators.push(Generator::utility_grid(gid, "Grid", b_hv, 10000.0, 0.1, 1.0));
    let tid = p.alloc_id();
    let mut tx = Branch::transformer(tid, "T1 Dyn11", b_hv, b_lv, 0.0, 0.05, 100.0, 1.0);
    tx.vector_group = "Dyn11".to_string();
    p.branches.push(tx);

    let sc_solid = run_short_circuit(&p).expect("solidly grounded SC");
    let lv_solid = sc_solid.buses.iter().find(|b| b.bus_id == b_lv).unwrap();
    assert!(lv_solid.ik_slg_ka > 20.0, "Solidly grounded SLG should be >20 kA, got {:.2} kA", lv_solid.ik_slg_ka);

    // Add 10 ohm Neutral Earthing Resistor on 11 kV LV winding -> Ik_slg ≈ c * Un / (sqrt(3) * Rn) = 1.1 * 11 / (sqrt(3) * 10) = 0.6986 kA
    p.branches[0].neutral_r_ohm = 10.0;
    let sc_ner = run_short_circuit(&p).expect("NER SC");
    let lv_ner = sc_ner.buses.iter().find(|b| b.bus_id == b_lv).unwrap();
    let expected_ka = (lv_ner.c_factor * 11.0) / (3.0_f64.sqrt() * 10.0);
    assert!(
        (lv_ner.ik_slg_ka - expected_ka).abs() < 0.02,
        "10 ohm NER SLG expected ~{expected_ka:.3} kA, got {:.3} kA",
        lv_ner.ik_slg_ka
    );
}

#[test]
fn iec_60909_minimum_case_and_llg_fault_impedance() {
    use rustypsa_core::{Branch, BusType, Generator, Motor, Project, ShortCircuitCase, Standard};

    let mut p = Project::new("IEC Min SC", "4.1 minimum case");
    p.settings.standard = Standard::IEC;
    p.settings.base_mva = 100.0;
    let b_hv = p.add_bus("HV 11kV", 11.0, BusType::Slack, 0.0, 0.0);
    let b_lv = p.add_bus("LV 0.4kV", 0.4, BusType::PQ, 0.0, 0.0);
    let gid = p.alloc_id();
    p.generators.push(Generator::utility_grid(gid, "Grid", b_hv, 250.0, 0.1, 1.0));
    let tid = p.alloc_id();
    p.branches.push(Branch::transformer(tid, "T1", b_hv, b_lv, 0.05, 0.5, 10.0, 1.0));
    let mid = p.alloc_id();
    p.motors.push(Motor::new(mid, "M1", b_lv, 500.0, 0.94, 0.88, 6.0));

    p.settings.short_circuit.case = ShortCircuitCase::Maximum;
    let sc_max = run_short_circuit(&p).expect("max SC");
    let lv_max = sc_max.buses.iter().find(|b| b.bus_id == b_lv).unwrap();

    p.settings.short_circuit.case = ShortCircuitCase::Minimum;
    let sc_min = run_short_circuit(&p).expect("min SC");
    let lv_min = sc_min.buses.iter().find(|b| b.bus_id == b_lv).unwrap();

    assert!((lv_max.c_factor - 1.05).abs() < 1e-6);
    assert!((lv_min.c_factor - 0.95).abs() < 1e-6);
    assert!(
        lv_min.ik_3ph_ka < lv_max.ik_3ph_ka * 0.95,
        "Minimum SC ({:.3} kA) must be strictly lower than Maximum SC ({:.3} kA) due to c_min and no motors",
        lv_min.ik_3ph_ka,
        lv_max.ik_3ph_ka
    );

    // LLG fault with large fault impedance Zf to ground approaches a line-to-line (LL) fault
    // because 3*Zf chokes Ia0 -> 0 (tests that ia0 uses z0_eff, not z0_ii).
    let llg_bolted = lv_min.ik_llg_ka;
    let ll_min = lv_min.ik_ll_ka;
    p.settings.short_circuit.fault_resistance_ohm = 1.0;
    let sc_zf = run_short_circuit(&p).expect("LLG Zf SC");
    let llg_zf = sc_zf.buses.iter().find(|b| b.bus_id == b_lv).unwrap().ik_llg_ka;
    assert!(
        llg_zf < llg_bolted && (llg_zf - ll_min).abs() / ll_min < 0.02,
        "LLG with large Zf=1.0 ohm ({llg_zf:.3} kA) must approach LL ({ll_min:.3} kA) and be below bolted ({llg_bolted:.3} kA)"
    );
}

#[test]
fn dc_network_load_flow_matches_hand_calculations() {
    use rustypsa_core::{Branch, BusSystem, BusType, Load, LoadModel, Project};

    let build = |model: LoadModel, p_mw: f64| {
        let mut p = Project::new("DC 2-bus", "3.5 DC load flow");
        p.settings.base_mva = 1.0;
        let b1 = p.add_bus("DC-Src", 1.0, BusType::Slack, 0.0, 0.0);
        let b2 = p.add_bus("DC-Load", 1.0, BusType::PQ, 0.0, 0.0);
        for b in &mut p.buses {
            b.system = BusSystem::DC;
        }
        let br_id = p.alloc_id();
        p.branches.push(Branch::line(br_id, "DC-CBL", b1, b2, 0.1, 0.0, 0.0, 1.0, 0.1));
        let lid = p.alloc_id();
        let mut l = Load::new(lid, "DC-L1", b2, p_mw, 0.0);
        l.load_model = model;
        p.loads.push(l);
        p
    };

    // Constant-P: V^2 - V + 0.009 = 0 -> V = (1 + sqrt(0.964))/2 = 0.990917 pu
    let res_p = rustypsa_solver::run_dc_load_flow(&build(LoadModel::ConstantPower, 0.09)).expect("DC P");
    assert!(res_p.converged);
    let exp_v_p = (1.0 + 0.964_f64.sqrt()) / 2.0;
    assert!((res_p.buses[1].v_pu - exp_v_p).abs() < 1e-6, "DC P V={}", res_p.buses[1].v_pu);
    let exp_i_a = ((1.0 - exp_v_p) / 0.1) * 1000.0;
    assert!((res_p.branches[0].i_a - exp_i_a).abs() < 1e-2);

    // Constant-Z: V = (1/0.1) / (1/0.1 + 0.1) = 10 / 10.1 = 0.990099 pu
    let res_z = rustypsa_solver::run_dc_load_flow(&build(LoadModel::ConstantImpedance, 0.1)).expect("DC Z");
    assert!(res_z.converged);
    let exp_v_z = 10.0 / 10.1;
    assert!((res_z.buses[1].v_pu - exp_v_z).abs() < 1e-6, "DC Z V={}", res_z.buses[1].v_pu);
}

#[test]
fn study_outcome_interface_reports_verdicts_and_warnings() {
    use rustypsa_solver::{StudyOutcome, StudyVerdict};

    let p5 = preset_ieee_5_bus();
    let lf = run_load_flow(&p5).expect("LF");
    let lf_out = StudyOutcome::from_load_flow(&lf);
    assert_eq!(lf_out.study, "Load Flow");
    assert_eq!(lf_out.verdict, StudyVerdict::Pass);
    assert!(lf_out.warnings.is_empty());

    let dc = rustypsa_solver::run_dc_load_flow(&p5).expect("DC");
    assert_eq!(StudyOutcome::from_dc_load_flow(&dc).verdict, StudyVerdict::NotRun);

    let plant = preset_industrial_plant();
    let sc = run_short_circuit(&plant).expect("SC");
    let sc_out = StudyOutcome::from_short_circuit(&sc);
    assert_eq!(sc_out.verdict, StudyVerdict::Fail, "Demo plant 35 kA breakers must FAIL SC outcome");
    assert!(!sc_out.warnings.is_empty());
}

#[test]
fn scenario_comparison_tracks_capacitor_upgrade_delta() {
    let base = preset_ieee_5_bus();
    let mut alt = base.clone();
    alt.name = "IEEE 5-Bus + 20 Mvar Cap".to_string();
    // Add 20 Mvar shunt capacitor on Bus 5 (weakest load bus)
    alt.buses[4].shunt_b_mvar += 20.0;

    let cmp = rustypsa_solver::compare_scenarios(&base, &alt).expect("compare scenarios");
    assert!(
        cmp.min_v_delta_pu > 0.005,
        "Adding 20 Mvar cap must raise min bus voltage (delta={:.4} pu)",
        cmp.min_v_delta_pu
    );
    assert!(
        cmp.loss_delta_mw < 0.0,
        "Adding 20 Mvar cap must reduce total active losses (delta={:.4} MW)",
        cmp.loss_delta_mw
    );
    assert_eq!(cmp.bus_deltas.len(), base.buses.len());
    assert_eq!(cmp.branch_deltas.len(), base.branches.len());
}

#[test]
fn three_winding_star_and_equal_area_criterion() {
    use rustypsa_core::{BusType, Project};

    // 3-winding transformer star equivalent: Z_ps=0.12, Z_pt=0.15, Z_st=0.09
    // => Z_p = 0.09, Z_s = 0.03, Z_t = 0.06
    let mut p = Project::new("3W Tx", "3.4 star equivalent");
    let b1 = p.add_bus("HV", 132.0, BusType::Slack, 0.0, 0.0);
    let b2 = p.add_bus("MV", 33.0, BusType::PQ, 0.0, 0.0);
    let b3 = p.add_bus("TV", 11.0, BusType::PQ, 0.0, 0.0);
    let (_star, [lp, ls, lt]) = p.add_three_winding_transformer("T3W", b1, b2, b3, 0.12, 0.15, 0.09, 50.0, 20.0);
    let xp = p.branches.iter().find(|b| b.id == lp).unwrap().x_pu;
    let xs = p.branches.iter().find(|b| b.id == ls).unwrap().x_pu;
    let xt = p.branches.iter().find(|b| b.id == lt).unwrap().x_pu;
    assert!((xp - 0.09).abs() < 1e-6);
    assert!((xs - 0.03).abs() < 1e-6);
    assert!((xt - 0.06).abs() < 1e-6);

    // Equal-Area Criterion textbook check: Pm=0.8, P_pre=1.8, P_fault=0.4, P_post=1.2
    let d_cr = rustypsa_solver::equal_area_critical_angle_deg(0.8, 1.8, 0.4, 1.2)
        .expect("valid critical clearing angle");
    let d0 = (0.8_f64 / 1.8).asin();
    let dm = std::f64::consts::PI - (0.8_f64 / 1.2).asin();
    let exp_cos = (0.8 * (dm - d0) + 1.2 * dm.cos() - 0.4 * d0.cos()) / (1.2 - 0.4);
    let exp_deg = exp_cos.acos().to_degrees();
    assert!((d_cr - exp_deg).abs() < 1e-4, "EAC d_cr={d_cr:.3} vs expected {exp_deg:.3}");
}

#[test]
fn solar_battery_converter_and_opf_cost_curves() {
    use rustypsa_core::{BatteryEss, BusSystem, BusType, Converter, ConverterKind, Generator, Load, Project, SolarPv};

    let mut p = Project::new("DER + OPF", "3.3/3.5 structs + OPF cost");
    let b_ac = p.add_bus("AC 11kV", 11.0, BusType::Slack, 0.0, 0.0);
    let b_dc = p.add_bus("DC 110V", 0.11, BusType::PQ, 0.0, 0.0);
    p.buses[1].system = BusSystem::DC;

    let g1 = p.alloc_id();
    let mut gen_exp = Generator::new(g1, "G-Expensive", b_ac, 5.0, 20.0, 1.0);
    gen_exp.cost_usd_per_mwh = Some(120.0);
    p.generators.push(gen_exp);

    let g2 = p.alloc_id();
    let mut gen_cheap = Generator::new(g2, "G-Cheap", b_ac, 5.0, 20.0, 1.0);
    gen_cheap.cost_usd_per_mwh = Some(30.0);
    p.generators.push(gen_cheap);

    let lid = p.alloc_id();
    p.loads.push(Load::new(lid, "L1", b_ac, 10.0, 2.0));

    let pvid = p.alloc_id();
    p.solar_pvs.push(SolarPv {
        id: pvid, name: "PV-1".into(), bus_id: b_ac,
        p_rated_mw: 2.0, p_set_mw: 1.5, q_set_mvar: 0.0,
        inverter_kva: 2200.0, power_factor: 1.0, in_service: true,
    });
    let batid = p.alloc_id();
    p.batteries.push(BatteryEss {
        id: batid, name: "BESS-1".into(), bus_id: b_dc,
        p_rated_mw: 1.0, energy_mwh: 4.0, soc_pct: 80.0,
        roundtrip_eff: 0.88, in_service: true,
    });
    let cvid = p.alloc_id();
    p.converters.push(Converter {
        id: cvid, name: "RECT-1".into(), kind: ConverterKind::Rectifier,
        from_bus: b_ac, to_bus: b_dc, rated_mw: 0.5,
        efficiency: 0.96, v_dc_set_pu: 1.0, in_service: true,
    });

    // OPF must dispatch G-Cheap ($30/MWh) first to cover all 10 MW load
    let opf = rustypsa_solver::run_opf(&p);
    assert_eq!(opf.dispatches[0].gen_name, "G-Cheap");
    assert!((opf.dispatches[0].optimal_p_mw - 10.0).abs() < 1e-2);
    assert!((opf.dispatches[0].cost_usd_per_mwh - 30.0).abs() < 1e-6);

    // Round-trip preserves all dedicated DER & converter collections
    let json = p.to_rpsa_json().expect("serialize");
    let rt = Project::from_json_str(&json).expect("deserialize");
    assert_eq!(rt.solar_pvs.len(), 1);
    assert_eq!(rt.batteries.len(), 1);
    assert_eq!(rt.converters.len(), 1);
    assert_eq!(rt.converters[0].kind, ConverterKind::Rectifier);
}

#[test]
fn matpower_import_parses_and_solves() {
    let mpc = r#"
function mpc = case3
mpc.version = '2';
mpc.baseMVA = 100;
mpc.bus = [
    1   3   0   0   0   0   1   1.02    0   138   1   1.05  0.95;
    2   2   20  10  0   0   1   1.01    0   138   1   1.05  0.95;
    3   1   80  30  0   5   1   1.00    0   138   1   1.05  0.95;
];
mpc.gen = [
    1   50  0   100 -50 1.02 100 1 200 0;
    2   40  0   100 -50 1.01 100 1 150 0;
];
mpc.branch = [
    1   2   0.01  0.05  0.02  250 250 250 0    0  1;
    2   3   0.02  0.08  0.02  250 250 250 0    0  1;
    1   3   0.02  0.06  0.02  250 250 250 1.02 0  1;
];
"#;
    let proj = rustypsa_core::import_matpower_str("case3", mpc).expect("parse MATPOWER");
    assert_eq!(proj.buses.len(), 3);
    assert_eq!(proj.generators.len(), 2);
    assert_eq!(proj.branches.len(), 3);
    let lf = run_load_flow(&proj).expect("LF converges");
    assert!(lf.converged);
    assert!((lf.total_load_mw - 100.0).abs() < 1e-3);
}

#[test]
fn hosting_capacity_respects_thermal_and_voltage_limits() {
    use rustypsa_core::{Branch, BusType, Generator, Project};

    let make = |rating_mva: f64, r_pu: f64| {
        let mut p = Project::new("HC Test", "Binary-search hosting capacity");
        let b1 = p.add_bus("Grid", 11.0, BusType::Slack, 0.0, 0.0);
        let b2 = p.add_bus("DER-Bus", 11.0, BusType::PQ, 0.0, 0.0);
        let gid = p.alloc_id();
        p.generators.push(Generator::utility_grid(gid, "Util", b1, 500.0, 0.1, 1.0));
        let lid = p.alloc_id();
        p.branches.push(Branch::line(lid, "F1", b1, b2, r_pu, 0.02, 0.0, rating_mva, 1.0));
        (p, b2)
    };

    let (p_small, b_small) = make(10.0, 0.01);
    let hc_small = rustypsa_solver::run_hosting_capacity(&p_small, b_small, 50.0).expect("HC small");
    assert!(
        hc_small.max_der_mw > 8.5 && hc_small.max_der_mw <= 10.5,
        "10 MVA line should host ~10 MW, got {:.2} MW ({})",
        hc_small.max_der_mw,
        hc_small.limiting_constraint
    );

    let (p_big, b_big) = make(30.0, 0.01);
    let hc_big = rustypsa_solver::run_hosting_capacity(&p_big, b_big, 50.0).expect("HC big");
    assert!(
        hc_big.max_der_mw > hc_small.max_der_mw + 15.0,
        "30 MVA line ({:.2} MW) must host far more than 10 MVA line ({:.2} MW)",
        hc_big.max_der_mw,
        hc_small.max_der_mw
    );
}

#[test]
fn pandapower_json_import_parses_and_solves() {
    let pp = r#"{
        "sn_mva": 100.0,
        "f_hz": 50.0,
        "bus": {
            "columns": ["index", "name", "vn_kv"],
            "data": [
                [0, "HV Grid", 132.0],
                [1, "MV Main", 11.0],
                [2, "MV Feeder", 11.0]
            ]
        },
        "ext_grid": [
            {"bus": 0, "vm_pu": 1.0, "s_sc_max_mva": 1000.0, "rx_max": 0.1, "in_service": true}
        ],
        "trafo": [
            {"name": "T1", "hv_bus": 0, "lv_bus": 1, "sn_mva": 25.0, "vk_percent": 10.0, "vkr_percent": 0.5, "in_service": true}
        ],
        "line": [
            {"name": "F1", "from_bus": 1, "to_bus": 2, "length_km": 2.0, "r_ohm_per_km": 0.12, "x_ohm_per_km": 0.08, "max_i_ka": 0.4, "in_service": true}
        ],
        "load": [
            {"name": "Plant Load", "bus": 2, "p_mw": 5.0, "q_mvar": 2.0, "in_service": true}
        ]
    }"#;
    let proj = rustypsa_core::import_pandapower_json("pp_test", pp).expect("parse pandapower JSON");
    assert_eq!(proj.buses.len(), 3);
    assert_eq!(proj.branches.len(), 2);
    let lf = run_load_flow(&proj).expect("LF converges");
    assert!(lf.converged);
    assert!((lf.total_load_mw - 5.0).abs() < 1e-3);
}

#[test]
fn wls_state_estimation_filters_noisy_measurements() {
    use rustypsa_solver::{run_wls_state_estimation, MeasurementKind, StateMeasurement};

    let p5 = preset_ieee_5_bus();
    let lf = run_load_flow(&p5).expect("LF");
    let base_mva = p5.settings.base_mva;

    // Build exact SCADA measurements from LF solution, plus one +0.05 pu bad voltage reading on Bus 3
    let mut meas = Vec::new();
    for b in &lf.buses {
        let v_val = if b.bus_name.starts_with("Bus 3") { b.v_pu + 0.05 } else { b.v_pu };
        let sig_v = if b.bus_name.starts_with("Bus 3") { 0.05 } else { 0.005 };
        meas.push(StateMeasurement {
            bus_id: b.bus_id,
            kind: MeasurementKind::VoltageMagPu,
            value: v_val,
            sigma: sig_v,
        });
        meas.push(StateMeasurement {
            bus_id: b.bus_id,
            kind: MeasurementKind::ActiveInjPu,
            value: (b.p_gen_mw - b.p_load_mw) / base_mva,
            sigma: 0.01,
        });
        meas.push(StateMeasurement {
            bus_id: b.bus_id,
            kind: MeasurementKind::ReactiveInjPu,
            value: (b.q_gen_mvar - b.q_load_mvar) / base_mva,
            sigma: 0.01,
        });
    }

    let est = run_wls_state_estimation(&p5, &meas).expect("WLS");
    assert!(est.converged, "WLS did not converge");
    // Estimated voltages must stay close to true LF solution (< 0.005 pu), rejecting noisy meter
    for (eb, lb) in est.buses.iter().zip(lf.buses.iter()) {
        assert!(
            (eb.v_pu - lb.v_pu).abs() < 0.005,
            "{}: est V={:.4} vs true V={:.4}",
            eb.bus_name,
            eb.v_pu,
            lb.v_pu
        );
    }
    assert!(est.max_abs_residual > 0.04, "Noisy Bus 3 meter residual must be detected (~0.05 pu)");
}

#[test]
fn iec_60909_multi_voltage_radial_benchmark() {
    use num_complex::Complex64;
    use rustypsa_core::{Branch, BusType, Generator, Project, ShortCircuitCase, Standard};

    let mut p = Project::new("IEC 60909 Radial", "132/11/0.4 kV hand-calc benchmark");
    p.settings.standard = Standard::IEC;
    p.settings.base_mva = 100.0;
    p.settings.short_circuit.case = ShortCircuitCase::Maximum;
    p.settings.short_circuit.lv_tolerance_pct = 6.0;

    let b1 = p.add_bus("HV 132kV", 132.0, BusType::Slack, 0.0, 0.0);
    let b2 = p.add_bus("MV 11kV", 11.0, BusType::PQ, 0.0, 0.0);
    let b3 = p.add_bus("LV 0.4kV", 0.4, BusType::PQ, 0.0, 0.0);

    let gid = p.alloc_id();
    p.generators.push(Generator::utility_grid(gid, "Grid 1GVA", b1, 1000.0, 0.1, 1.0));

    let t1_id = p.alloc_id();
    let mut t1 = Branch::transformer(t1_id, "T1 20MVA", b1, b2, 0.0, 0.5, 20.0, 1.0);
    t1.set_from_nameplate_pct_z(10.0, 15.0, 100.0);
    p.branches.push(t1);

    let t2_id = p.alloc_id();
    let mut t2 = Branch::transformer(t2_id, "T2 2MVA", b2, b3, 0.0, 3.0, 2.0, 1.0);
    t2.set_from_nameplate_pct_z(6.0, 7.0, 100.0);
    p.branches.push(t2);

    let sc = run_short_circuit(&p).expect("IEC 60909 radial SC");
    let sqrt3 = 3.0_f64.sqrt();

    // Hand-calc Z_Q (132 kV)
    let xr_q = 10.0_f64;
    let zq_mag = 1.10 * 100.0 / 1000.0;
    let xq = zq_mag * xr_q / (1.0 + xr_q * xr_q).sqrt();
    let zq = Complex64::new(xq * 0.1, xq);
    let exp_ik1 = (1.10 * 100.0) / (sqrt3 * 132.0 * zq.norm());
    assert!((sc.buses[0].ik_3ph_ka - exp_ik1).abs() < 0.005, "132kV Ik''={:.3} vs {exp_ik1:.3}", sc.buses[0].ik_3ph_ka);

    // Hand-calc T1 (11 kV) with K_T1 = 0.95*1.10 / (1 + 0.6*0.10)
    let kt1 = (0.95 * 1.10) / (1.0 + 0.6 * 0.10);
    let zt1 = Complex64::new(p.branches[0].r_pu, p.branches[0].x_pu) * kt1;
    let z2_tot = zq + zt1;
    let exp_ik2 = (1.10 * 100.0) / (sqrt3 * 11.0 * z2_tot.norm());
    assert!((sc.buses[1].ik_3ph_ka - exp_ik2).abs() < 0.01, "11kV Ik''={:.3} vs {exp_ik2:.3}", sc.buses[1].ik_3ph_ka);

    // Hand-calc T2 (0.4 kV) with c_max=1.05 and K_T2 = 0.95*1.05 / (1 + 0.6*0.06)
    let kt2 = (0.95 * 1.05) / (1.0 + 0.6 * 0.06);
    let zt2 = Complex64::new(p.branches[1].r_pu, p.branches[1].x_pu) * kt2;
    let z3_tot = z2_tot + zt2;
    let exp_ik3 = (1.05 * 100.0) / (sqrt3 * 0.4 * z3_tot.norm());
    assert!((sc.buses[2].ik_3ph_ka - exp_ik3).abs() < 0.05, "0.4kV Ik''={:.3} vs {exp_ik3:.3}", sc.buses[2].ik_3ph_ka);
}

#[test]
fn csv_import_and_motor_runup_ode() {
    let csv = "\
kind,name,from,to,kv_or_mva,p_or_r,q_or_x
bus,Grid,slack,,11,0,0
bus,Load,pq,,11,0,0
grid,Util,Grid,,500,0,0
line,F1,Grid,Load,20,0.01,0.04
load,L1,Load,,0,4.0,1.5
";
    let proj = rustypsa_core::import_spreadsheet_csv("CSV Plant", csv).expect("parse CSV");
    assert_eq!(proj.buses.len(), 2);
    assert_eq!(proj.branches.len(), 1);
    let lf = run_load_flow(&proj).expect("LF converges");
    assert!(lf.converged);
    assert!((lf.total_load_mw - 4.0).abs() < 1e-3);

    // RK4 motor run-up ODE: realistic induction motor (r2=0.04, x2=0.18);
    // doubling inertia H must double acceleration time.
    let t1 = rustypsa_solver::simulate_motor_runup_ode(0.02, 0.08, 0.04, 0.18, 0.4, 2.0);
    let t2 = rustypsa_solver::simulate_motor_runup_ode(0.02, 0.08, 0.04, 0.18, 0.4, 4.0);
    assert!(!t1.stalled && !t2.stalled, "Realistic motor must accelerate to rated speed");
    let ratio = t2.accel_time_s / t1.accel_time_s;
    assert!(
        (ratio - 2.0).abs() < 0.1,
        "Doubling inertia H must ~double run-up time (ratio={ratio:.2}, t1={:.2}s, t2={:.2}s)",
        t1.accel_time_s,
        t2.accel_time_s
    );
}

#[test]
fn oltc_tap_adjuster_and_kron_reduction() {
    use num_complex::Complex64;
    use rustypsa_core::{Branch, BusType, Generator, Load, Project};

    let mut p = Project::new("OLTC Test", "Auto tap regulation");
    let b1 = p.add_bus("HV", 132.0, BusType::Slack, 0.0, 0.0);
    let b2 = p.add_bus("LV", 11.0, BusType::PQ, 0.0, 0.0);
    let gid = p.alloc_id();
    p.generators.push(Generator::utility_grid(gid, "Grid", b1, 1000.0, 0.1, 1.0));
    let tid = p.alloc_id();
    p.branches.push(Branch::transformer(tid, "T1-OLTC", b1, b2, 0.02, 0.12, 25.0, 1.0));
    let lid = p.alloc_id();
    p.loads.push(Load::new(lid, "L1", b2, 20.0, 15.0));

    let lf_before = run_load_flow(&p).expect("LF before");
    let v_before = lf_before.buses[1].v_pu;
    assert!(v_before < 0.98, "Expected sagged LV voltage before OLTC, got {v_before:.4}");

    let tap = rustypsa_solver::adjust_oltc_tap(&mut p, tid, b2, 1.0).expect("OLTC");
    let lf_after = run_load_flow(&p).expect("LF after");
    let v_after = lf_after.buses[1].v_pu;
    assert!(tap < 1.0, "OLTC must lower tap ({tap:.5}) to boost LV voltage");
    assert!((v_after - 1.0).abs() < 0.01, "OLTC must regulate V2 near 1.0 pu, got {v_after:.4}");

    // Kron reduction of a 3-node series chain (1 - 2 - 3) with x=0.1 each -> x_13 = 0.2 => Y_13 = -j5
    let n = 3;
    let mut y = vec![Complex64::new(0.0, 0.0); n * n];
    let y1 = Complex64::new(0.0, -10.0);
    y[0] += y1; y[4] += y1; y[1] -= y1; y[3] -= y1;
    y[4] += y1; y[8] += y1; y[5] -= y1; y[7] -= y1;
    let y_red = rustypsa_solver::kron_reduce_admittance(&y, n, &[0, 2]).expect("Kron");
    assert!((y_red[1].im - 5.0).abs() < 1e-6, "Expected off-diag j5.0, got {}", y_red[1]);
}

#[test]
fn planttest_6kv_motors_solves_cleanly() {
    let p = rustypsa_core::preset_industrial_plant_6kv_motors();
    assert_eq!(p.buses.len(), 7);
    assert_eq!(p.motors.len(), 6);
    assert_eq!(p.loads.len(), 3);
    assert_eq!(p.branches.len(), 7);

    let lf = run_load_flow(&p).expect("planttest LF");
    assert!(lf.converged, "planttest 110/6/0.4 kV must converge");
    assert!(lf.buses.iter().all(|b| b.v_pu > 0.85 && b.v_pu < 1.12), "Voltages out of bounds: {:?}", lf.buses);

    let sc = run_short_circuit(&p).expect("planttest SC");
    assert_eq!(sc.buses.len(), 7);
    assert!(sc.buses.iter().all(|b| b.ik_3ph_ka > 0.0));

    let ms = run_motor_starting(&p).expect("planttest MS");
    assert_eq!(ms.motors.len(), 6);

    // Verify Time Series 24h scales induction motors as well as static loads
    let ts = run_time_series(&p);
    let h0 = ts.points[0].total_load_mw;
    let h10 = ts.points[10].total_load_mw; // scale = 1.00
    assert!(
        (h0 - h10 * 0.58).abs() < 0.02,
        "Time Series must scale motors too: h0={h0:.3} MW vs 0.58*h10={:.3} MW",
        h10 * 0.58
    );

    println!("=== planttest_110_6kv Load Flow (loss={:.4} MW / {:.4} Mvar) ===", lf.total_loss_mw, lf.total_loss_mvar);
    for b in &lf.buses {
        println!("  BUS {:<18} V={:.5} pu  ang={:+7.3} deg  P_load={:.4}  Q_load={:.4}", b.bus_name, b.v_pu, b.angle_deg, b.p_load_mw, b.q_load_mvar);
    }
    for br in &lf.branches {
        println!("  BR  {:<24} P={:+7.4} MW  Q={:+7.4} Mvar  load={:5.2}%", br.branch_name, br.p_from_mw, br.q_from_mvar, br.loading_pct);
    }
    println!("=== planttest_110_6kv Short Circuit (IEC 60909) ===");
    for b in &sc.buses {
        println!("  SC  {:<18} c={:.2}  Ik3={:6.3} kA  ip={:6.3} kA  SLG={:6.3} kA  X/R={:5.2}", b.bus_name, b.c_factor, b.ik_3ph_ka, b.ip_3ph_ka, b.ik_slg_ka, b.x_over_r);
    }

    // Save ready-to-open .rpsa file under examples/ and verify round-trip open
    let _ = std::fs::create_dir_all("d:/RustyPSA/examples");
    let json = p.to_rpsa_json().expect("serialize planttest.rpsa");
    std::fs::write("d:/RustyPSA/examples/planttest_110_6kv.rpsa", &json).expect("write planttest.rpsa");
    let reopened = rustypsa_core::Project::from_json_str(&json).expect("reopen planttest.rpsa");
    assert_eq!(reopened.buses.len(), p.buses.len());
    assert_eq!(reopened.motors.len(), p.motors.len());
}
