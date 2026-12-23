use num_complex::Complex64;
use rustypsa_core::{BusSystem, ElementId, Project, Standard};
use serde::{Deserialize, Serialize};

use crate::{
    matrix::{invert_complex, invert_complex_diag_sparse},
    ybus::{build_bolted_y1, build_sequence_ybus, bus_c_factor, NetworkIndex, Sequence},
    SolverError,
};

fn z_diag(y: &[Complex64], n: usize) -> Result<Vec<Complex64>, SolverError> {
    if n >= 40 {
        invert_complex_diag_sparse(y, n)
    } else {
        let z = invert_complex(y, n)?;
        Ok((0..n).map(|i| z[i * n + i]).collect())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusShortCircuitResult {
    pub bus_id: ElementId,
    pub bus_name: String,
    pub nominal_kv: f64,
    pub c_factor: f64,
    pub r_over_x: f64,
    pub x_over_r: f64,
    pub kappa: f64,
    pub ik_3ph_ka: f64,
    pub ip_3ph_ka: f64,
    pub ib_ka: f64,
    pub tau_ms: f64,
    pub i_dc_ka: f64,
    pub dc_pct: f64,
    pub ib_asym_ka: f64,
    pub sk_3ph_mva: f64,
    pub ik_slg_ka: f64,
    pub ik_ll_ka: f64,
    pub ik_llg_ka: f64,
    pub z1_pu_mag: f64,
    pub z0_pu_mag: f64,
    pub i_base_ka: f64,
    // Breaker Duty Check
    pub breaker_rating_ka: f64,
    pub duty_pct: f64,
    pub duty_pass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortCircuitResult {
    pub standard: Standard,
    pub buses: Vec<BusShortCircuitResult>,
}

/// Compute bolted 3-phase fault currents (kA) at nominal 1.0 pu without IEC `c`, `K_T`, or `K_G` factors.
/// Used by IEEE 1584-2018 arc flash calculations.
pub fn compute_bolted_3ph_faults(project: &Project) -> Result<Vec<f64>, SolverError> {
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let base_mva = project.settings.base_mva.max(1e-6);
    let y1 = build_bolted_y1(project, &index)?;
    let z1 = z_diag(&y1, n)?;
    let sqrt3 = 3.0_f64.sqrt();

    let mut out = Vec::with_capacity(n);
    for (i, bus) in project.buses.iter().enumerate() {
        if bus.system == BusSystem::DC {
            out.push(0.0);
            continue;
        }
        let z1_ii = z1[i];
        let i_base_ka = base_mva / (sqrt3 * bus.nominal_kv.max(0.001));
        if z1_ii.norm() > 1e-12 {
            out.push((1.0 / z1_ii.norm()) * i_base_ka);
        } else {
            out.push(0.0);
        }
    }
    Ok(out)
}

/// Run short-circuit analysis per IEC 60909 (max fault current, c_max factors)
/// or ANSI/IEEE C37.010 (1.0/1.05 pre-fault voltage, asymmetrical multiplying factor).
pub fn run_short_circuit(project: &Project) -> Result<ShortCircuitResult, SolverError> {
    let index = NetworkIndex::build(project)?;
    let n = index.n;
    let base_mva = project.settings.base_mva.max(1e-6);

    let y1 = build_sequence_ybus(project, &index, Sequence::Positive)?;
    let y2 = build_sequence_ybus(project, &index, Sequence::Negative)?;
    let y0 = build_sequence_ybus(project, &index, Sequence::Zero)?;

    let z1 = z_diag(&y1, n)?;
    let z2 = z_diag(&y2, n)?;
    let z0 = z_diag(&y0, n)?;

    let a = Complex64::from_polar(1.0, 120.0_f64.to_radians());
    let a2 = a * a;
    let sqrt3 = 3.0_f64.sqrt();

    let mut results = Vec::with_capacity(n);

    for (i, bus) in project.buses.iter().enumerate() {
        if bus.system == BusSystem::DC {
            let brk_ka = bus.breaker_rating_ka.max(1.0);
            results.push(BusShortCircuitResult {
                bus_id: bus.id,
                bus_name: bus.name.clone(),
                nominal_kv: bus.nominal_kv,
                c_factor: 0.0,
                r_over_x: 0.0,
                x_over_r: 0.0,
                kappa: 0.0,
                ik_3ph_ka: 0.0,
                ip_3ph_ka: 0.0,
                ib_ka: 0.0,
                tau_ms: 0.0,
                i_dc_ka: 0.0,
                dc_pct: 0.0,
                ib_asym_ka: 0.0,
                sk_3ph_mva: 0.0,
                ik_slg_ka: 0.0,
                ik_ll_ka: 0.0,
                ik_llg_ka: 0.0,
                z1_pu_mag: 0.0,
                z0_pu_mag: 0.0,
                i_base_ka: 0.0,
                breaker_rating_ka: brk_ka,
                duty_pct: 0.0,
                duty_pass: true,
            });
            continue;
        }
        let z1_ii = z1[i];
        let z2_ii = z2[i];
        let z0_ii = z0[i];

        let scp = &project.settings.short_circuit;
        let c_factor = bus_c_factor(project, bus.nominal_kv);

        let i_base_ka = base_mva / (sqrt3 * bus.nominal_kv.max(0.001));
        let v_pre = Complex64::new(c_factor, 0.0);

        // Fault impedance Zf converted from Ohm to pu on bus base
        let z_base_ohm = (bus.nominal_kv * bus.nominal_kv) / base_mva.max(1e-6);
        let z_f = Complex64::new(scp.fault_resistance_ohm, scp.fault_reactance_ohm) / z_base_ohm.max(1e-9);

        // 3-phase balanced fault
        let i_3ph_pu = v_pre / (z1_ii + z_f);
        let ik_3ph_ka = i_3ph_pu.norm() * i_base_ka;

        // Single line-to-ground (SLG): Ia = 3 * Vf / (Z1 + Z2 + Z0 + 3*Zf)
        let i_slg_pu = (v_pre * 3.0) / (z1_ii + z2_ii + z0_ii + z_f * 3.0);
        let ik_slg_ka = i_slg_pu.norm() * i_base_ka;

        // Line-to-line (LL): Ib = -j*sqrt(3)*Vf / (Z1 + Z2 + Zf)
        let i_ll_pu = Complex64::new(0.0, -sqrt3) * v_pre / (z1_ii + z2_ii + z_f);
        let ik_ll_ka = i_ll_pu.norm() * i_base_ka;

        // Double line-to-ground (LLG)
        let z0_eff = z0_ii + z_f * 3.0;
        let z_par = (z2_ii * z0_eff) / (z2_ii + z0_eff);
        let ia1 = v_pre / (z1_ii + z_par);
        let v_a1 = v_pre - ia1 * z1_ii;
        let ia2 = -v_a1 / z2_ii;
        let ia0 = -v_a1 / z0_eff;
        let ib_llg = ia0 + a2 * ia1 + a * ia2;
        let ic_llg = ia0 + a * ia1 + a2 * ia2;
        let ik_llg_ka = ib_llg.norm().max(ic_llg.norm()) * i_base_ka;

        let r_over_x = if z1_ii.im.abs() > 1e-12 {
            (z1_ii.re / z1_ii.im).abs()
        } else {
            10.0
        };
        let x_over_r = if z1_ii.re.abs() > 1e-12 {
            (z1_ii.im / z1_ii.re).abs()
        } else {
            100.0
        };

        // IEC 60909 peak factor kappa = 1.02 + 0.98 * exp(-3 * R/X)
        let kappa = 1.02 + 0.98 * (-3.0 * r_over_x).exp();
        let ip_3ph_ka = kappa * 2.0_f64.sqrt() * ik_3ph_ka;
        let sk_3ph_mva = sqrt3 * bus.nominal_kv * ik_3ph_ka;

        // Breaking current & DC component at contact parting t_min (IEC 60909-0 4.4 / 4.5)
        let f_hz = project.settings.frequency_hz.max(50.0);
        let t_min_s = (scp.contact_parting_ms / 1000.0).max(0.01);
        let tau_s = x_over_r / (2.0 * std::f64::consts::PI * f_hz);
        let tau_ms = tau_s * 1000.0;
        let ib_ka = ik_3ph_ka; // symmetrical breaking current (close-in approx)
        let i_dc_ka = 2.0_f64.sqrt() * ik_3ph_ka * (-t_min_s / tau_s.max(1e-4)).exp();
        let ib_asym_ka = (ib_ka * ib_ka + i_dc_ka * i_dc_ka).sqrt();
        let dc_pct = if ib_ka > 1e-6 {
            (i_dc_ka / (2.0_f64.sqrt() * ib_ka)) * 100.0
        } else {
            0.0
        };

        let brk_ka = bus.breaker_rating_ka.max(1.0);
        let duty_pct = (ik_3ph_ka / brk_ka) * 100.0;
        let duty_pass = ik_3ph_ka <= brk_ka;

        results.push(BusShortCircuitResult {
            bus_id: bus.id,
            bus_name: bus.name.clone(),
            nominal_kv: bus.nominal_kv,
            c_factor,
            r_over_x,
            x_over_r,
            kappa,
            ik_3ph_ka,
            ip_3ph_ka,
            ib_ka,
            tau_ms,
            i_dc_ka,
            dc_pct,
            ib_asym_ka,
            sk_3ph_mva,
            ik_slg_ka,
            ik_ll_ka,
            ik_llg_ka,
            z1_pu_mag: z1_ii.norm(),
            z0_pu_mag: z0_ii.norm(),
            i_base_ka,
            breaker_rating_ka: brk_ka,
            duty_pct,
            duty_pass,
        });
    }

    Ok(ShortCircuitResult {
        standard: project.settings.standard,
        buses: results,
    })
}
