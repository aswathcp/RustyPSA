use rustypsa_core::{
    preset_ieee_14_bus, preset_ieee_5_bus, preset_ieee_9_bus, preset_industrial_plant,
    LoadFlowMethod, Standard,
};
use rustypsa_solver::{
    run_arc_flash, run_cable_sizing, run_grounding, run_harmonics, run_load_flow,
    run_motor_starting, run_short_circuit, run_tcc, run_transient_stability,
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
fn industrial_plant_full_suite() {
    let mut p = preset_industrial_plant();
    p.settings.standard = Standard::IEC;

    let lf = run_load_flow(&p).expect("Load flow");
    assert!(lf.converged, "Industrial plant LF did not converge");

    let sc = run_short_circuit(&p).expect("Short circuit");
    assert_eq!(sc.buses.len(), p.buses.len());
    assert!(sc.buses.iter().all(|b| b.ik_3ph_ka > 0.0 && b.ip_3ph_ka >= b.ik_3ph_ka));

    let af = run_arc_flash(&p, &sc);
    assert_eq!(af.buses.len(), p.buses.len());
    assert!(af.buses.iter().all(|b| b.incident_energy_cal_cm2 > 0.0 && b.arc_flash_boundary_mm > 0.0));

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

    // Round-trip versioned .rpsa file format
    let rpsa = p.to_rpsa_json().expect("Serialize .rpsa");
    assert!(rpsa.contains("RUSTYPSA"));
    let loaded = rustypsa_core::Project::from_json_str(&rpsa).expect("Deserialize .rpsa");
    assert_eq!(loaded.buses.len(), p.buses.len());
}
