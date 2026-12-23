use std::fmt::Write as _;
use std::path::Path;

use chrono::Utc;
use rust_xlsxwriter::{Color, Format, Workbook};
use rustypsa_core::{BranchKind, Project, APP_NAME, APP_VERSION};
use rustypsa_solver::{
    AdvancedResult, ArcFlashResult, CableSizingResult, ContingencyResult, DcPqRelResult,
    DesignExtResult, EigenvalueResult, EmissionsResult, GridCodeResult, GroundingResult,
    HarmonicsResult, LoadFlowResult, MotorStartingResult, NetworkHealth, OpfResult,
    PlanningResult, PvCurveResult, ShortCircuitResult, StabilityResult, TccResult,
    TimeSeriesResult,
};

pub struct ReportBundle<'a> {
    pub project: &'a Project,
    pub health: Option<&'a NetworkHealth>,
    pub lf: Option<&'a LoadFlowResult>,
    pub sc: Option<&'a ShortCircuitResult>,
    pub af: Option<&'a ArcFlashResult>,
    pub ms: Option<&'a MotorStartingResult>,
    pub cs: Option<&'a CableSizingResult>,
    pub harm: Option<&'a HarmonicsResult>,
    pub tcc: Option<&'a TccResult>,
    pub stab: Option<&'a StabilityResult>,
    pub gnd: Option<&'a GroundingResult>,
    pub cont: Option<&'a ContingencyResult>,
    pub ts: Option<&'a TimeSeriesResult>,
    pub pv: Option<&'a PvCurveResult>,
    pub opf: Option<&'a OpfResult>,
    pub eigen: Option<&'a EigenvalueResult>,
    pub gc: Option<&'a GridCodeResult>,
    pub plan: Option<&'a PlanningResult>,
    pub design: Option<&'a DesignExtResult>,
    pub dc_pq_rel: Option<&'a DcPqRelResult>,
    pub advanced: Option<&'a AdvancedResult>,
    pub v1_extras: Option<&'a EmissionsResult>,
}

/// Export a styled multi-sheet Excel (.xlsx) engineering report.
pub fn export_excel(path: &Path, b: &ReportBundle<'_>) -> Result<(), String> {
    let mut wb = Workbook::new();

    let hdr_fmt = Format::new().set_bold().set_font_color(Color::White).set_background_color(Color::RGB(0x0F172A));
    let title_fmt = Format::new().set_bold().set_font_size(14).set_font_color(Color::RGB(0x0284C7));
    let num2 = Format::new().set_num_format("0.00");
    let num3 = Format::new().set_num_format("0.000");
    let num4 = Format::new().set_num_format("0.0000");
    let pass_fmt = Format::new().set_bold().set_font_color(Color::RGB(0x15803D));
    let fail_fmt = Format::new().set_bold().set_font_color(Color::RGB(0xB91C1C));

    // 1. Summary + Individual Study Scores
    {
        let ws = wb.add_worksheet();
        ws.set_name("Summary").map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 0, "RustyPSA Power System Analysis Report", &title_fmt).map_err(|e| e.to_string())?;
        let mut rows = vec![
            ("Project Name", b.project.name.clone()),
            ("Author / Company", format!("{} / {}", b.project.settings.author, b.project.settings.company)),
            ("Standard", b.project.settings.standard.label().to_string()),
            ("Frequency / Base MVA", format!("{:.1} Hz / {:.1} MVA", b.project.settings.frequency_hz, b.project.settings.base_mva)),
            ("Generated At (UTC)", Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string()),
            ("Software", format!("{APP_NAME} v{APP_VERSION}")),
            ("AC Load Flow Method", "Newton-Raphson / Gauss-Seidel with ZIP loads (DC buses decoupled via G*V=I)".to_string()),
            ("Short Circuit Method", "IEC 60909 (c, K_T, K_G, 3*Zn NER, min/max cases) or ANSI C37.010".to_string()),
            ("Arc Flash Method", "IEEE 1584-2018 with bolted 3-ph I_bf (no IEC c/K_T/K_G) & relay clearing time".to_string()),
            ("Screening Disclaimer", "Stability and OPF sheets are marked [UNCHECKED / SCREENING]; do not rate equipment from them".to_string()),
        ];
        if let Some(h) = b.health {
            rows.push(("Overall Network Health Score", format!("{}/100 ({})", h.score, h.status_label)));
            rows.push(("Load Flow Score", format!("{}/100 ({})", h.lf_score, h.lf_status_label)));
            rows.push(("Short-Circuit Score", format!("{}/100 ({})", h.sc_score, h.sc_status_label)));
            rows.push(("Arc Flash Score", format!("{}/100 ({})", h.af_score, h.af_status_label)));
            rows.push(("Contingency N-1 Score", format!("{}/100", h.cont_score)));
            rows.push(("Harmonics Score", format!("{}/100", h.harm_score)));
            rows.push(("Grounding IEEE 80 Score", format!("{}/100", h.gnd_score)));
        }
        for (i, (k, v)) in rows.iter().enumerate() {
            ws.write_string_with_format((i + 2) as u32, 0, *k, &hdr_fmt).map_err(|e| e.to_string())?;
            ws.write_string((i + 2) as u32, 1, v).map_err(|e| e.to_string())?;
        }
        ws.set_column_width(0, 34).map_err(|e| e.to_string())?;
        ws.set_column_width(1, 50).map_err(|e| e.to_string())?;
    }

    if let Some(lf) = b.lf {
        let ws = wb.add_worksheet();
        ws.set_name("Load Flow Buses").map_err(|e| e.to_string())?;
        for (c, h) in ["Bus", "Type", "kV nom", "V (pu)", "V (kV)", "Angle (deg)", "P gen (MW)", "Q gen (Mvar)", "P load (MW)", "Q load (Mvar)", "Status"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, bus) in lf.buses.iter().enumerate() {
            let row = (r + 1) as u32;
            ws.write_string(row, 0, &bus.bus_name).map_err(|e| e.to_string())?;
            ws.write_string(row, 1, bus.bus_type.short()).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 2, bus.nominal_kv, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 3, bus.v_pu, &num4).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 4, bus.v_kv, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 5, bus.angle_deg, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 6, bus.p_gen_mw, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 7, bus.q_gen_mvar, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 8, bus.p_load_mw, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 9, bus.q_load_mvar, &num3).map_err(|e| e.to_string())?;
            let (st, fmt) = match bus.violation {
                rustypsa_solver::VoltageViolation::Normal => ("OK", &pass_fmt),
                rustypsa_solver::VoltageViolation::UnderVoltage => ("LOW V", &fail_fmt),
                rustypsa_solver::VoltageViolation::OverVoltage => ("HIGH V", &fail_fmt),
            };
            ws.write_string_with_format(row, 10, st, fmt).map_err(|e| e.to_string())?;
        }
        ws.autofit();

        let ws2 = wb.add_worksheet();
        ws2.set_name("Load Flow Branches").map_err(|e| e.to_string())?;
        for (c, h) in ["Branch", "From", "To", "P (MW)", "Q (Mvar)", "S (MVA)", "I (A)", "Loss (MW)", "Loading (%)", "Status"].iter().enumerate() {
            ws2.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, br) in lf.branches.iter().enumerate() {
            let row = (r + 1) as u32;
            ws2.write_string(row, 0, &br.branch_name).map_err(|e| e.to_string())?;
            ws2.write_string(row, 1, &br.from_name).map_err(|e| e.to_string())?;
            ws2.write_string(row, 2, &br.to_name).map_err(|e| e.to_string())?;
            ws2.write_number_with_format(row, 3, br.p_from_mw, &num3).map_err(|e| e.to_string())?;
            ws2.write_number_with_format(row, 4, br.q_from_mvar, &num3).map_err(|e| e.to_string())?;
            ws2.write_number_with_format(row, 5, br.s_from_mva, &num3).map_err(|e| e.to_string())?;
            ws2.write_number_with_format(row, 6, br.i_from_a, &num2).map_err(|e| e.to_string())?;
            ws2.write_number_with_format(row, 7, br.p_loss_mw, &num4).map_err(|e| e.to_string())?;
            ws2.write_number_with_format(row, 8, br.loading_pct, &num2).map_err(|e| e.to_string())?;
            let (st, fmt) = if br.overloaded { ("OVERLOAD", &fail_fmt) } else { ("OK", &pass_fmt) };
            ws2.write_string_with_format(row, 9, st, fmt).map_err(|e| e.to_string())?;
        }
        ws2.autofit();
    }

    if let Some(sc) = b.sc {
        let ws = wb.add_worksheet();
        ws.set_name("Short Circuit").map_err(|e| e.to_string())?;
        for (c, h) in ["Bus", "kV", "c-factor", "Ik\" 3ph (kA)", "ip Peak (kA)", "Ib (kA)", "Tau (ms)", "iDC (kA)", "DC (%)", "Ib asym (kA)", "SLG (kA)", "LL (kA)", "X/R"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, s) in sc.buses.iter().enumerate() {
            let row = (r + 1) as u32;
            ws.write_string(row, 0, &s.bus_name).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 1, s.nominal_kv, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 2, s.c_factor, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 3, s.ik_3ph_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 4, s.ip_3ph_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 5, s.ib_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 6, s.tau_ms, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 7, s.i_dc_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 8, s.dc_pct, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 9, s.ib_asym_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 10, s.ik_slg_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 11, s.ik_ll_ka, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 12, s.x_over_r, &num2).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(af) = b.af {
        let ws = wb.add_worksheet();
        ws.set_name("Arc Flash").map_err(|e| e.to_string())?;
        for (c, h) in ["Bus", "kV", "Electrode", "Ibf (kA)", "Iarc (kA)", "Time (s)", "WD (mm)", "Energy (cal/cm2)", "AFB (mm)", "PPE Category"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, a) in af.buses.iter().enumerate() {
            let row = (r + 1) as u32;
            ws.write_string(row, 0, &a.bus_name).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 1, a.nominal_kv, &num2).map_err(|e| e.to_string())?;
            ws.write_string(row, 2, format!("{:?}", a.electrode_config)).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 3, a.i_bf_ka, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 4, a.i_arc_ka, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 5, a.arcing_time_s, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 6, a.working_distance_mm, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 7, a.incident_energy_cal_cm2, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 8, a.arc_flash_boundary_mm, &num2).map_err(|e| e.to_string())?;
            ws.write_string(row, 9, &a.ppe_category).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(cont) = b.cont {
        let ws = wb.add_worksheet();
        ws.set_name("Contingency N-1").map_err(|e| e.to_string())?;
        for (c, h) in ["Outage Branch", "Converged", "Min V (pu)", "Max Load (%)", "Violations", "Severity"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, it) in cont.items.iter().enumerate() {
            let row = (r + 1) as u32;
            ws.write_string(row, 0, &it.outage_branch_name).map_err(|e| e.to_string())?;
            ws.write_string(row, 1, if it.converged { "YES" } else { "NO" }).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 2, it.min_bus_v_pu, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 3, it.max_branch_loading_pct, &num2).map_err(|e| e.to_string())?;
            ws.write_number(row, 4, it.violations as f64).map_err(|e| e.to_string())?;
            let fmt = if it.severity == "SECURE" { &pass_fmt } else { &fail_fmt };
            ws.write_string_with_format(row, 5, &it.severity, fmt).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(ts) = b.ts {
        let ws = wb.add_worksheet();
        ws.set_name("Time Series 24h").map_err(|e| e.to_string())?;
        for (c, h) in ["Hour", "Scale", "Load (MW)", "Loss (MW)", "Min V (pu)", "PV (MW)", "BESS (MW)"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, pt) in ts.points.iter().enumerate() {
            let row = (r + 1) as u32;
            ws.write_number(row, 0, pt.hour as f64).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 1, pt.load_scale, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 2, pt.total_load_mw, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 3, pt.total_loss_mw, &num4).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 4, pt.min_voltage_pu, &num4).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 5, pt.pv_gen_mw, &num3).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 6, pt.bess_mw, &num2).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(pl) = b.plan {
        let ws = wb.add_worksheet();
        ws.set_name("Planning & Sizing").map_err(|e| e.to_string())?;
        let rows = [
            ("Data Center Available MW", pl.dc_available_mw),
            ("Data Center N-1 Firm MW", pl.dc_n1_firm_mw),
            ("Data Center Score (/100)", pl.dc_suitability_score as f64),
            ("BESS Recommended MW", pl.bess_power_mw),
            ("BESS Recommended MWh", pl.bess_energy_mwh),
            ("Grid-Forming STATCOM MVA", pl.statcom_mva),
            ("Supercapacitor Reserve MJ", pl.supercap_mj),
            ("Export Capacity MW", pl.export_capacity_mw),
            ("Export Availability (%)", pl.export_availability_pct),
            ("Curtailment Est. (MWh/yr)", pl.curtailment_mwh_yr),
        ];
        ws.write_string_with_format(0, 0, "Metric", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 1, "Value", &hdr_fmt).map_err(|e| e.to_string())?;
        for (i, (k, v)) in rows.iter().enumerate() {
            ws.write_string((i + 1) as u32, 0, *k).map_err(|e| e.to_string())?;
            ws.write_number_with_format((i + 1) as u32, 1, *v, &num2).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(d) = b.design {
        let ws = wb.add_worksheet();
        ws.set_name("Design_21_CT").map_err(|e| e.to_string())?;
        for (c, h) in ["Bus", "Load (A)", "CT Ratio", "Fault (kA)", "Knee-Pt (V)", "Status"].iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *h, &hdr_fmt).map_err(|e| e.to_string())?;
        }
        for (r, ct) in d.ct_sizing.iter().enumerate() {
            let row = (r + 1) as u32;
            ws.write_string(row, 0, &ct.bus_name).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 1, ct.load_a, &num2).map_err(|e| e.to_string())?;
            ws.write_string(row, 2, &ct.ct_ratio).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 3, ct.fault_ka, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 4, ct.knee_point_v, &num2).map_err(|e| e.to_string())?;
            ws.write_string(row, 5, &ct.status).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(dp) = b.dc_pq_rel {
        let ws = wb.add_worksheet();
        ws.set_name("DC_PQ_Rel").map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 0, "Metric", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 1, "Value", &hdr_fmt).map_err(|e| e.to_string())?;
        let metrics = [
            ("DC Bus Voltage (V)", dp.dc_bus_v),
            ("IEC 61660 DC Ik (kA)", dp.dc_ik_ka),
            ("IEC 61660 DC ip Peak (kA)", dp.dc_ip_ka),
            ("DC Arc Energy (cal/cm2)", dp.dc_arc_energy_cal_cm2),
            ("Lightning Strikes Nd (/yr)", dp.lightning_nd_per_yr),
            ("Lightning Risk R1", dp.lightning_r1),
            ("Flicker Pst", dp.flicker_pst),
            ("Voltage Unbalance VUF (%)", dp.unbalance_vuf_pct),
            ("SAIFI (int/cust-yr)", dp.saifi),
            ("SAIDI (hr/cust-yr)", dp.saidi_hr),
            ("ASAI (%)", dp.asai_pct),
        ];
        for (i, (k, v)) in metrics.iter().enumerate() {
            ws.write_string((i + 1) as u32, 0, *k).map_err(|e| e.to_string())?;
            ws.write_number_with_format((i + 1) as u32, 1, *v, &num4).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(adv) = b.advanced {
        let ws = wb.add_worksheet();
        ws.set_name("WLS_MC_UFLS").map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 0, "Year", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 1, "Peak Load (MW)", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 2, "Annual Energy (MWh)", &hdr_fmt).map_err(|e| e.to_string())?;
        for (i, f) in adv.forecast.iter().enumerate() {
            let row = (i + 1) as u32;
            ws.write_number(row, 0, f.year as f64).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 1, f.peak_mw, &num2).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 2, f.energy_mwh, &num2).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    if let Some(v1) = b.v1_extras {
        let ws = wb.add_worksheet();
        ws.set_name("87T_CO2").map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 0, "Relay / Metric", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 1, "Value / Pickup", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string_with_format(0, 2, "Slope / Unit", &hdr_fmt).map_err(|e| e.to_string())?;
        ws.write_string(1, 0, "Annual CO2 Emissions").map_err(|e| e.to_string())?;
        ws.write_number_with_format(1, 1, v1.co2_tonnes_yr, &num2).map_err(|e| e.to_string())?;
        ws.write_string(1, 2, "tonnes/yr").map_err(|e| e.to_string())?;
        ws.write_string(2, 0, "Daily Fuel Cost").map_err(|e| e.to_string())?;
        ws.write_number_with_format(2, 1, v1.fuel_cost_usd_day, &num2).map_err(|e| e.to_string())?;
        ws.write_string(2, 2, "USD/day").map_err(|e| e.to_string())?;
        for (i, d) in v1.diff_87.iter().enumerate() {
            let row = (i + 3) as u32;
            ws.write_string(row, 0, &d.transformer_name).map_err(|e| e.to_string())?;
            ws.write_number_with_format(row, 1, d.pickup_pu, &num3).map_err(|e| e.to_string())?;
            ws.write_string(row, 2, format!("Slope {:.0}%", d.slope_pct)).map_err(|e| e.to_string())?;
        }
        ws.autofit();
    }

    wb.save(path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Modern publication-grade PDF 1.4 engineering report:
/// Page 1: Sleek Cover + Overall Score Gauge + 6-Study Scorecard Strip
/// Page 2: Executive Summary KPI Cards (2x4 grid with accent stripes) + Critical Issues
/// Page 3: Vector Single-Line Diagram (SLD) with CAD dot grid & badges
/// Page 4: 4-Panel Modern Engineering Charts (Voltage, Short Circuit Grouped, Arc Flash, 24h Time Series)
/// Pages 5+: Complete Detailed Tables for all 18 analyses
pub fn export_pdf(path: &Path, b: &ReportBundle<'_>) -> Result<(), String> {
    let mut detail_lines: Vec<(String, bool)> = Vec::new();
    let push_hdr = |lines: &mut Vec<(String, bool)>, title: &str| {
        lines.push((String::new(), false));
        lines.push((format!("=== {title} ==="), true));
    };

    push_hdr(&mut detail_lines, "0. METHODOLOGY, INPUTS, ASSUMPTIONS & LIMITS");
    detail_lines.push((format!("Standard: {} | Freq: {:.0} Hz | Base MVA: {:.1} | V limits: {:.3} - {:.3} pu", b.project.settings.standard.label(), b.project.settings.frequency_hz, b.project.settings.base_mva, b.project.settings.min_voltage_pu, b.project.settings.max_voltage_pu), false));
    detail_lines.push(("AC Load Flow: Newton-Raphson / Gauss-Seidel with ZIP loads (DC buses solved separately via G*V=I).".to_string(), false));
    detail_lines.push(("Short Circuit: IEC 60909 (c, K_T, K_G, 3*Zn NER, min/max cases) or ANSI C37.010.".to_string(), false));
    detail_lines.push(("Arc Flash: IEEE 1584-2018 using bolted 3-ph I_bf (no IEC c/K_T/K_G) & relay clearing time where available.".to_string(), false));
    detail_lines.push(("Note: Sections marked [UNCHECKED / SCREENING] (Stability, OPF) are simplified and not for equipment rating.".to_string(), false));

    if let Some(lf) = b.lf {
        push_hdr(&mut detail_lines, "1. LOAD FLOW - BUS RESULTS");
        detail_lines.push((format!("{:<22} {:<4} {:>8} {:>8} {:>9} {:>9} {:>9}", "Bus", "Type", "kV", "V(pu)", "Angle", "Pgen MW", "Pload MW"), true));
        for bus in &lf.buses {
            detail_lines.push((format!("{:<22} {:<4} {:>8.2} {:>8.4} {:>+9.2} {:>9.2} {:>9.2}", trunc(&bus.bus_name, 22), bus.bus_type.short(), bus.nominal_kv, bus.v_pu, bus.angle_deg, bus.p_gen_mw, bus.p_load_mw), false));
        }
        push_hdr(&mut detail_lines, "1b. LOAD FLOW - BRANCH FLOWS");
        detail_lines.push((format!("{:<18} {:<16} {:<16} {:>8} {:>8} {:>8} {:>8}", "Branch", "From", "To", "P MW", "Q Mvar", "I (A)", "Load %"), true));
        for br in &lf.branches {
            detail_lines.push((format!("{:<18} {:<16} {:<16} {:>8.2} {:>8.2} {:>8.1} {:>7.1}%", trunc(&br.branch_name, 18), trunc(&br.from_name, 16), trunc(&br.to_name, 16), br.p_from_mw, br.q_from_mvar, br.i_from_a, br.loading_pct), false));
        }
    }

    if let Some(sc) = b.sc {
        push_hdr(&mut detail_lines, "2. SHORT CIRCUIT FAULT LEVELS (IEC 60909 / IEEE C37)");
        detail_lines.push((format!("{:<22} {:>7} {:>6} {:>9} {:>9} {:>9} {:>9} {:>7}", "Bus", "kV", "c", "Ik\" kA", "ip kA", "SLG kA", "LL kA", "X/R"), true));
        for s in &sc.buses {
            detail_lines.push((format!("{:<22} {:>7.2} {:>6.2} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>7.1}", trunc(&s.bus_name, 22), s.nominal_kv, s.c_factor, s.ik_3ph_ka, s.ip_3ph_ka, s.ik_slg_ka, s.ik_ll_ka, s.x_over_r), false));
        }
        push_hdr(&mut detail_lines, &format!("2b. BREAKING CURRENTS AT CONTACT PARTING (t_min = {:.0} ms)", b.project.settings.short_circuit.contact_parting_ms));
        detail_lines.push((format!("{:<22} {:>9} {:>9} {:>7} {:>8} {:>9} {:>7} {:>10}", "Bus", "Ik\" kA", "Ib kA", "X/R", "Tau ms", "iDC kA", "DC %", "Ib asym kA"), true));
        for s in &sc.buses {
            detail_lines.push((format!("{:<22} {:>9.3} {:>9.3} {:>7.1} {:>8.1} {:>9.3} {:>6.1}% {:>10.3}", trunc(&s.bus_name, 22), s.ik_3ph_ka, s.ib_ka, s.x_over_r, s.tau_ms, s.i_dc_ka, s.dc_pct, s.ib_asym_ka), false));
        }
    }

    if let Some(af) = b.af {
        push_hdr(&mut detail_lines, "3. ARC FLASH (IEEE 1584-2018 - PE Sign-Off Required Before Field Use)");
        detail_lines.push((format!("{:<22} {:>7} {:>8} {:>8} {:>10} {:>9}  {}", "Bus", "kV", "Ibf kA", "Iarc kA", "E cal/cm2", "AFB mm", "PPE"), true));
        for a in &af.buses {
            detail_lines.push((format!("{:<22} {:>7.2} {:>8.2} {:>8.2} {:>10.2} {:>9.0}  {}", trunc(&a.bus_name, 22), a.nominal_kv, a.i_bf_ka, a.i_arc_ka, a.incident_energy_cal_cm2, a.arc_flash_boundary_mm, a.ppe_category), false));
        }
    }

    if let Some(ms) = b.ms {
        if !ms.motors.is_empty() {
            push_hdr(&mut detail_lines, "4. MOTOR STARTING ANALYSIS");
            detail_lines.push((format!("{:<24} {:>7} {:>9} {:>9} {:>8} {:>8}  {}", "Motor", "kW", "I_FL A", "I_St A", "Dip %", "t_acc s", "Status"), true));
            for m in &ms.motors {
                detail_lines.push((format!("{:<24} {:>7.0} {:>9.1} {:>9.1} {:>8.1} {:>8.2}  {}", trunc(&m.motor_name, 24), m.rated_kw, m.rated_current_a, m.starting_current_a, m.bus_voltage_dip_pct, m.accel_time_s, if m.pass_dip_limit { "PASS" } else { "HIGH DIP" }), false));
            }
        }
    }

    if let Some(cs) = b.cs {
        if !cs.cables.is_empty() {
            push_hdr(&mut detail_lines, "5. CABLE SIZING (IEC 60364)");
            detail_lines.push((format!("{:<20} {:>6} {:>9} {:>9} {:>8} {:>7} {:>9}  {}", "Cable", "kV", "I_load A", "Iz A", "Load %", "dV %", "Rec mm2", "Status"), true));
            for c in &cs.cables {
                detail_lines.push((format!("{:<20} {:>6.2} {:>9.1} {:>9.1} {:>8.1} {:>7.2} {:>9.0}  {}", trunc(&c.branch_name, 20), c.nominal_kv, c.load_current_a, c.derated_ampacity_a, c.loading_pct, c.voltage_drop_pct, c.recommended_size_mm2, if c.overall_pass { "PASS" } else { "UPSIZE" }), false));
            }
        }
    }

    if let Some(harm) = b.harm {
        push_hdr(&mut detail_lines, "6. HARMONICS (IEEE 519)");
        for h in &harm.buses {
            detail_lines.push((format!("{:<22} {:>7.2} kV  THD-V={:>5.2}%  THD-I={:>5.2}%  Limit={:>5.2}%  [{}]", trunc(&h.bus_name, 22), h.nominal_kv, h.thd_v_pct, h.thd_i_pct, h.limit_thd_v_pct, if h.compliant { "PASS" } else { "EXCEEDS" }), false));
        }
    }

    if let Some(tcc) = b.tcc {
        if !tcc.relays.is_empty() {
            push_hdr(&mut detail_lines, "7. PROTECTION / TCC COORDINATION");
            for r in &tcc.relays {
                detail_lines.push((format!("{:<22} {:<24} Pickup={:>6.0}A  TDS={:.2}  Fault={:>7.0}A  Trip={:.3}s", trunc(&r.name, 22), trunc(r.curve.label(), 24), r.pickup_a, r.tds, r.fault_current_a, r.trip_time_s), false));
            }
        }
    }

    if let Some(cont) = b.cont {
        push_hdr(&mut detail_lines, "8. CONTINGENCY ANALYSIS (N-1)");
        for it in &cont.items {
            detail_lines.push((format!("{:<24} Conv={}  MinV={:.3} pu  MaxLoad={:>5.1}%  Viols={}  [{}]", trunc(&it.outage_branch_name, 24), if it.converged { "Y" } else { "N" }, it.min_bus_v_pu, it.max_branch_loading_pct, it.violations, it.severity), false));
        }
    }

    if let Some(pv) = b.pv {
        push_hdr(&mut detail_lines, "9. VOLTAGE STABILITY MARGIN (P-V CURVE)");
        detail_lines.push((format!("Max Loading Factor: {:.2}x  |  Load Margin: {:.2} MW  |  Critical Bus: {}", pv.max_loading_factor, pv.load_margin_mw, pv.critical_bus), false));
    }

    if let Some(stab) = b.stab {
        push_hdr(&mut detail_lines, "10. TRANSIENT STABILITY (RK4 SWING EQ.) [UNCHECKED / SCREENING]");
        detail_lines.push((format!("Result: {}  |  Max Rotor Angle: {:.1} deg  |  Clearing: {:.3} s  |  Est. CCT: {:.3} s", if stab.stable { "STABLE" } else { "UNSTABLE" }, stab.max_angle_deg, stab.fault_clearing_time_s, stab.critical_clearing_est_s), false));
    }

    if let Some(opf) = b.opf {
        push_hdr(&mut detail_lines, "11. OPTIMAL POWER FLOW (ECONOMIC DISPATCH) [UNCHECKED / SCREENING]");
        detail_lines.push((format!("Base Loss: {:.3} MW  |  Optimal Loss: {:.3} MW  |  Delta: {:.1}%  |  Est. Cost: ${:.2}/hr", opf.base_loss_mw, opf.optimal_loss_mw, opf.savings_pct, opf.total_cost_per_hr), false));
    }

    if let Some(eig) = b.eigen {
        push_hdr(&mut detail_lines, "12. EIGENVALUE SMALL-SIGNAL STABILITY");
        for m in &eig.modes {
            detail_lines.push((format!("{:<26} sigma={:+.3}  omega={:.3}  f={:.2}Hz  damp={:.1}%  [{}]", trunc(&m.name, 26), m.real_sigma, m.imag_omega, m.freq_hz, m.damping_ratio_pct, if m.stable { "STABLE" } else { "UNSTABLE" }), false));
        }
    }

    if let Some(gc) = b.gc {
        push_hdr(&mut detail_lines, "13. GRID CODE & WEAK GRID (CIGRE TB 671)");
        detail_lines.push((format!("POI: {}  |  SCR: {:.2}  |  {}  |  Rec. BESS: {:.1} MWh", gc.poi_bus_name, gc.short_circuit_ratio_scr, gc.weak_grid_class, gc.bess_rec_mwh), false));
    }

    if let Some(gnd) = b.gnd {
        push_hdr(&mut detail_lines, "14. GROUNDING GRID (IEEE 80)");
        detail_lines.push((format!("Rg: {:.3} ohm  |  GPR: {:.0} V  |  Touch: {:.0}/{:.0} V ({})  |  Step: {:.0}/{:.0} V ({})", gnd.grid_resistance_ohm, gnd.ground_potential_rise_v, gnd.actual_mesh_touch_v, gnd.tolerable_touch_v, if gnd.touch_safe { "SAFE" } else { "UNSAFE" }, gnd.actual_step_v, gnd.tolerable_step_v, if gnd.step_safe { "SAFE" } else { "UNSAFE" }), false));
    }

    if let Some(pl) = b.plan {
        push_hdr(&mut detail_lines, "15. PLANNING & SIZING (DC / BESS / STATCOM / EXPORT)");
        detail_lines.push((format!("Data Center: {:.1} MW avail ({:.1} MW N-1)  |  Score {}/100 ({})", pl.dc_available_mw, pl.dc_n1_firm_mw, pl.dc_suitability_score, pl.dc_rating), false));
        detail_lines.push((format!("BESS: {:.2} MW / {:.2} MWh  |  STATCOM: {:.2} MVA ({:.1} MJ supercap)", pl.bess_power_mw, pl.bess_energy_mwh, pl.statcom_mva, pl.supercap_mj), false));
        detail_lines.push((format!("Export Availability: {:.2}%  |  Cap: {:.1} MW  |  Curtailment: {:.1} MWh/yr", pl.export_availability_pct, pl.export_capacity_mw, pl.curtailment_mwh_yr), false));
    }

    if let Some(d) = b.design {
        push_hdr(&mut detail_lines, "16. DESIGN / CT SIZING (5P20) & HARMONIC FILTERS");
        for ct in &d.ct_sizing {
            detail_lines.push((format!("{:<22} Load={:>6.1}A  CT={:<10} Fault={:>6.2}kA  Vk={:>5.0}V  {}", trunc(&ct.bus_name, 22), ct.load_a, ct.ct_ratio, ct.fault_ka, ct.knee_point_v, ct.status), false));
        }
        for hf in &d.harmonic_filters {
            detail_lines.push((format!("Filter h={:<2}  Q={:>5.2} Mvar  C={:>6.2} uF  L={:>6.2} mH  Rd={:>5.3} ohm", hf.tuned_order, hf.q_mvar, hf.c_uf, hf.l_mh, hf.r_damp_ohm), false));
        }
    }

    if let Some(dp) = b.dc_pq_rel {
        push_hdr(&mut detail_lines, "17. DC (IEC 61660) / LIGHTNING (IEC 62305) / PQ / RELIABILITY");
        detail_lines.push((format!("DC Bus: {:.0} V  |  Ik={:.2} kA  |  ip={:.2} kA  |  Arc={:.2} cal/cm2 ({})", dp.dc_bus_v, dp.dc_ik_ka, dp.dc_ip_ka, dp.dc_arc_energy_cal_cm2, dp.dc_ppe), false));
        detail_lines.push((format!("Lightning Nd: {:.4}/yr  |  Risk R1: {:.2e}  |  LPL: {}", dp.lightning_nd_per_yr, dp.lightning_r1, dp.lightning_lpl), false));
        detail_lines.push((format!("PQ: Pst={:.2}  |  VUF={:.2}%  |  Cap={:.2} Mvar  |  ASAI={:.3}%  |  SAIDI={:.2} hr", dp.flicker_pst, dp.unbalance_vuf_pct, dp.required_cap_mvar, dp.asai_pct, dp.saidi_hr), false));
    }

    if let Some(adv) = b.advanced {
        push_hdr(&mut detail_lines, "18. WLS / MONTE CARLO / HOSTING / UFLS / FORECAST");
        detail_lines.push((format!("WLS: {} meas, RMS err={:.4} pu  |  MC({} trials): Vmin={:.3} pu, P95 loss={:.3} MW", adv.wls_measurements, adv.wls_rms_error_pu, adv.mc_trials, adv.mc_min_v_pu, adv.mc_p95_loss_mw), false));
        detail_lines.push((format!("Hosting Cap: {:.2} MW ({})  |  UFLS Nadir: {:.2} Hz ({})", adv.hosting_capacity_mw, adv.hosting_limit_reason, adv.freq_nadir_hz, adv.ufls_stage), false));
    }

    if let Some(v1) = b.v1_extras {
        push_hdr(&mut detail_lines, "19. DIFFERENTIAL (87T) & CO2 EMISSIONS");
        detail_lines.push((format!("Gen: {:.1} MWh/day  |  Fuel Cost: ${:.2}/day  |  CO2: {:.1} t/day ({:.0} t/yr)", v1.total_gen_mwh_day, v1.fuel_cost_usd_day, v1.co2_tonnes_day, v1.co2_tonnes_yr), false));
        for d in &v1.diff_87 {
            detail_lines.push((format!("{:<22} I_HV={:>6.1}A  I_LV={:>6.1}A  Slope={:.0}%  Pickup={:.2}pu  {}", trunc(&d.transformer_name, 22), d.i_hv_a, d.i_lv_a, d.slope_pct, d.pickup_pu, d.status), false));
        }
    }

    let pdf_bytes = build_full_pdf(b, &detail_lines);
    std::fs::write(path, pdf_bytes).map_err(|e| e.to_string())?;
    Ok(())
}

fn build_full_pdf(b: &ReportBundle<'_>, detail_lines: &[(String, bool)]) -> Vec<u8> {
    let page_w = 842.0_f32;
    let page_h = 595.0_f32;
    let mut page_streams: Vec<String> = Vec::new();
    let title = format!("{APP_NAME} v{APP_VERSION} - Engineering Report");
    let ts_str = Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
    let score_rgb = |s: u32| if s >= 90 { "0.09 0.65 0.36" } else if s >= 75 { "0.90 0.58 0.05" } else { "0.86 0.20 0.20" };

    // PAGE 1: Modern Cover + Overall Gauge + 6-Study Individual Scorecard Strip
    {
        let mut s = String::new();
        let _ = writeln!(s, "0.05 0.08 0.16 rg 0 {:.1} {page_w:.1} 230 re f", page_h - 230.0);
        let _ = writeln!(s, "0.06 0.72 0.88 rg 0 {:.1} {page_w:.1} 5 re f", page_h - 235.0);
        let _ = writeln!(s, "0.08 0.55 0.85 rg 48 {:.1} 44 44 re f", page_h - 86.0);
        let _ = writeln!(s, "1 1 1 rg BT /F3 22 Tf 62 {:.1} Td (R) Tj ET", page_h - 72.0);
        let _ = writeln!(s, "1 1 1 rg BT /F3 13 Tf 104 {:.1} Td (RUSTYPSA) Tj ET", page_h - 62.0);
        let _ = writeln!(s, "0.65 0.74 0.86 rg BT /F1 10 Tf 104 {:.1} Td (Open-Source Power System Analysis Suite  -  Pure Rust) Tj ET", page_h - 78.0);
        let _ = writeln!(s, "1 1 1 rg BT /F3 34 Tf 48 {:.1} Td (Engineering Report) Tj ET", page_h - 148.0);
        let _ = writeln!(s, "0.78 0.86 0.96 rg BT /F1 13 Tf 48 {:.1} Td ({}) Tj ET", page_h - 176.0, pdf_escape(&b.project.name));
        let _ = writeln!(s, "0.55 0.65 0.78 rg BT /F1 10 Tf 48 {:.1} Td ({}  |  {:.0} Hz  |  Base {:.1} MVA  |  18 Analysis Modules) Tj ET", page_h - 198.0, pdf_escape(b.project.settings.standard.label()), b.project.settings.frequency_hz, b.project.settings.base_mva);

        let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 18 Tf 48 300 Td ({}) Tj ET", pdf_escape(&b.project.name));
        let _ = writeln!(s, "0.32 0.38 0.48 rg BT /F1 10.5 Tf 48 275 Td (Generated: {ts_str}) Tj ET");
        let _ = writeln!(s, "0.32 0.38 0.48 rg BT /F1 10.5 Tf 48 255 Td (Author / Company: {} / {}) Tj ET", pdf_escape(&b.project.settings.author), pdf_escape(&b.project.settings.company));
        let _ = writeln!(s, "0.32 0.38 0.48 rg BT /F1 10.5 Tf 48 235 Td (Network: {} buses - {} branches - {} sources - {} loads - {} motors) Tj ET", b.project.buses.len(), b.project.branches.len(), b.project.generators.len(), b.project.loads.len(), b.project.motors.len());

        if let Some(h) = b.health {
            let (gx, gy, r) = (645.0_f32, 222.0_f32, 78.0_f32);
            let _ = writeln!(s, "0.86 0.89 0.93 RG 16 w 1 J");
            write_pdf_arc(&mut s, gx, gy, r, 0.0, 180.0);
            let sweep = (h.score as f32 / 100.0) * 180.0;
            let _ = writeln!(s, "{} RG 16 w 1 J", score_rgb(h.score));
            write_pdf_arc(&mut s, gx, gy, r, 180.0 - sweep, 180.0);
            let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 34 Tf {:.1} {:.1} Td ({}) Tj ET", gx - 20.0, gy + 14.0, h.score);
            let _ = writeln!(s, "0.40 0.46 0.56 rg BT /F1 9 Tf {:.1} {:.1} Td (out of 100) Tj ET", gx - 22.0, gy - 4.0);
            let _ = writeln!(s, "{} rg BT /F3 13 Tf {:.1} {:.1} Td ({}) Tj ET", score_rgb(h.score), gx - 32.0, gy - 28.0, pdf_escape(&h.status_label));
            let _ = writeln!(s, "0.40 0.46 0.56 rg BT /F1 9.5 Tf {:.1} {:.1} Td (Overall Network Health) Tj ET", gx - 50.0, gy - 44.0);

            // Individual Study Scorecard Strip at bottom of cover page
            let studies = [
                ("LOAD FLOW", h.lf_score),
                ("SHORT CIRCUIT", h.sc_score),
                ("ARC FLASH", h.af_score),
                ("CONTINGENCY N-1", h.cont_score),
                ("HARMONICS", h.harm_score),
                ("GROUNDING", h.gnd_score),
            ];
            for (i, (lbl, sc_v)) in studies.iter().enumerate() {
                let cx = 48.0 + i as f32 * 126.0;
                let cy = 88.0_f32;
                let _ = writeln!(s, "0.96 0.97 0.99 rg 0.84 0.87 0.92 RG 1 w {cx:.1} {cy:.1} 114 62 re B");
                let _ = writeln!(s, "{} rg {cx:.1} {:.1} 114 4 re f", score_rgb(*sc_v), cy + 58.0);
                let _ = writeln!(s, "0.40 0.46 0.56 rg BT /F3 7 Tf {:.1} {:.1} Td ({lbl}) Tj ET", cx + 10.0, cy + 44.0);
                let _ = writeln!(s, "{} rg BT /F3 18 Tf {:.1} {:.1} Td ({sc_v}) Tj ET", score_rgb(*sc_v), cx + 10.0, cy + 16.0);
                let _ = writeln!(s, "0.45 0.50 0.60 rg BT /F1 8 Tf {:.1} {:.1} Td (/100) Tj ET", cx + 38.0, cy + 18.0);
            }
        }
        page_streams.push(s);
    }

    // PAGE 2: Executive Summary 2x4 Modern KPI Cards
    {
        let mut s = String::new();
        pdf_header(&mut s, "Executive Summary", &b.project.name, page_w, page_h);
        if let Some(h) = b.health {
            let cards = [
                ("LOAD FLOW SCORE", format!("{}/100", h.lf_score), h.lf_status_label.clone(), score_rgb(h.lf_score)),
                ("SHORT CIRCUIT SCORE", format!("{}/100", h.sc_score), h.sc_status_label.clone(), score_rgb(h.sc_score)),
                ("ARC FLASH SCORE", format!("{}/100", h.af_score), h.af_status_label.clone(), score_rgb(h.af_score)),
                ("MAX IKSS (3-PH)", format!("{:.2} kA", h.max_ik_ka), h.max_ik_bus.clone(), "0.86 0.22 0.22"),
                ("MAX IP PEAK", format!("{:.2} kA", h.max_ip_ka), format!("Ib asym {:.2} kA", h.max_ib_asym_ka), "0.02 0.48 0.85"),
                ("VOLTAGE RANGE", format!("{:.3}-{:.3} pu", h.min_v_pu, h.max_v_pu), format!("{}/{} in band", h.buses_in_band, h.total_buses), "0.09 0.65 0.36"),
                ("MAX LOADING", format!("{:.1}%", h.max_loading_pct), h.max_loading_name.clone(), if h.max_loading_pct > 100.0 { "0.86 0.20 0.20" } else { "0.09 0.65 0.36" }),
                ("VIOLATIONS", format!("{}", h.violation_count), format!("{} crit / {} warn", h.critical_count, h.warning_count), if h.critical_count > 0 { "0.86 0.20 0.20" } else { "0.09 0.65 0.36" }),
            ];
            for (idx, (lbl, val, sub, rgb)) in cards.iter().enumerate() {
                let col = (idx % 4) as f32;
                let row = (idx / 4) as f32;
                let cx = 42.0 + col * 194.0;
                let cy = 398.0 - row * 116.0;
                let _ = writeln!(s, "0.97 0.98 0.99 rg 0.84 0.87 0.92 RG 1 w {cx:.1} {cy:.1} 178 96 re B");
                let _ = writeln!(s, "{rgb} rg {cx:.1} {cy:.1} 4.5 96 re f");
                let _ = writeln!(s, "0.42 0.48 0.58 rg BT /F3 7.5 Tf {:.1} {:.1} Td ({lbl}) Tj ET", cx + 14.0, cy + 74.0);
                let _ = writeln!(s, "{rgb} rg BT /F3 17 Tf {:.1} {:.1} Td ({}) Tj ET", cx + 14.0, cy + 44.0, pdf_escape(val));
                let _ = writeln!(s, "0.42 0.48 0.58 rg BT /F1 8 Tf {:.1} {:.1} Td ({}) Tj ET", cx + 14.0, cy + 18.0, pdf_escape(&trunc(sub, 26)));
            }

            let _ = writeln!(s, "0.92 0.97 0.95 rg 42 224 758 38 re f");
            let _ = writeln!(s, "{} rg BT /F3 11.5 Tf 58 238 Td (Overall Status: {} ({}/100)  |  LF: {}  |  SC: {}  |  AF: {}  |  N-1: {}  |  Harm: {}  |  Gnd: {}) Tj ET", score_rgb(h.score), pdf_escape(&h.status_label), h.score, h.lf_score, h.sc_score, h.af_score, h.cont_score, h.harm_score, h.gnd_score);

            if !h.issues.is_empty() {
                let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 10.5 Tf 42 198 Td (Critical & Warning Issues ({})) Tj ET", h.issues.len());
                let mut iy = 178.0_f32;
                for issue in h.issues.iter().take(7) {
                    let ic = if issue.severity == "DANGER" { "0.86 0.20 0.20" } else { "0.85 0.55 0.05" };
                    let _ = writeln!(s, "{ic} rg BT /F3 8.2 Tf 42 {iy:.1} Td ([{}]) Tj ET", pdf_escape(&issue.severity));
                    let _ = writeln!(s, "0.10 0.14 0.22 rg BT /F1 8.2 Tf 96 {iy:.1} Td ({}  --  {}) Tj ET", pdf_escape(&trunc(&issue.title, 36)), pdf_escape(&trunc(&issue.detail, 70)));
                    iy -= 15.0;
                }
            }
        }
        page_streams.push(s);
    }

    // PAGE 3: Full Vector Single-Line Diagram (SLD)
    {
        let mut s = String::new();
        pdf_header(&mut s, "Single-Line Diagram", &format!("{} - {} buses, {} branches", b.project.name, b.project.buses.len(), b.project.branches.len()), page_w, page_h);
        if !b.project.buses.is_empty() {
            let _ = writeln!(s, "0.98 0.99 1.00 rg 0.84 0.88 0.93 RG 1 w 36 48 770 472 re B");
            let mut min_x = f32::MAX; let mut max_x = f32::MIN; let mut min_y = f32::MAX; let mut max_y = f32::MIN;
            for bus in &b.project.buses {
                min_x = min_x.min(bus.x - 140.0); max_x = max_x.max(bus.x + 140.0);
                min_y = min_y.min(bus.y - 110.0); max_y = max_y.max(bus.y + 110.0);
            }
            let scale = (740.0 / (max_x - min_x).max(200.0)).min(440.0 / (max_y - min_y).max(200.0)).min(1.05);
            let (cx, cy) = ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
            let map = |wx: f32, wy: f32| (page_w * 0.5 + (wx - cx) * scale, 278.0 - (wy - cy) * scale);

            for br in &b.project.branches {
                if let (Some(fb), Some(tb)) = (b.project.find_bus(br.from_bus), b.project.find_bus(br.to_bus)) {
                    let (x0, y0) = map(fb.x, fb.y); let (x1, y1) = map(tb.x, tb.y);
                    let (mx, my) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
                    let rgb = if fb.nominal_kv >= 66.0 { "0.82 0.22 0.22" } else if fb.nominal_kv >= 1.0 { "0.02 0.48 0.78" } else { "0.10 0.60 0.30" };
                    let _ = writeln!(s, "{rgb} RG 1.8 w {x0:.1} {y0:.1} m {x1:.1} {y1:.1} l S");
                    if br.kind == BranchKind::Transformer {
                        let _ = writeln!(s, "1 1 1 rg 0.90 0.55 0.05 RG 1.6 w"); write_pdf_circle(&mut s, mx - 5.0, my, 8.0);
                        let _ = writeln!(s, "1 1 1 rg 0.02 0.52 0.78 RG 1.6 w"); write_pdf_circle(&mut s, mx + 5.0, my, 8.0);
                    } else if br.kind == BranchKind::Cable {
                        let _ = writeln!(s, "0.02 0.52 0.78 rg {:.1} {:.1} 10 6 re f", mx - 5.0, my - 3.0);
                    }
                    let _ = writeln!(s, "0.15 0.20 0.30 rg BT /F1 6.5 Tf {:.1} {:.1} Td ({}) Tj ET", mx + 12.0, my + 2.0, pdf_escape(&trunc(&br.name, 16)));
                }
            }
            for g in &b.project.generators {
                if let Some(bus) = b.project.find_bus(g.bus_id) {
                    let (bx, by) = map(bus.x, bus.y); let gy = by + 34.0;
                    let _ = writeln!(s, "0.10 0.60 0.30 RG 1.4 w {bx:.1} {by:.1} m {bx:.1} {gy:.1} l S 1 1 1 rg 0.10 0.60 0.30 RG 1.5 w");
                    write_pdf_circle(&mut s, bx, gy, 10.0);
                    let _ = writeln!(s, "0.10 0.60 0.30 rg BT /F3 8 Tf {:.1} {:.1} Td ({}) Tj ET", bx - 3.0, gy - 3.0, if g.is_utility_grid { "G" } else { "~" });
                }
            }
            for m in &b.project.motors {
                if let Some(bus) = b.project.find_bus(m.bus_id) {
                    let (bx, by) = map(bus.x, bus.y); let my = by - 34.0;
                    let _ = writeln!(s, "0.85 0.50 0.05 RG 1.4 w {bx:.1} {by:.1} m {bx:.1} {my:.1} l S 1 1 1 rg 0.85 0.50 0.05 RG 1.5 w");
                    write_pdf_circle(&mut s, bx, my, 9.5);
                    let _ = writeln!(s, "0.85 0.50 0.05 rg BT /F3 7.5 Tf {:.1} {:.1} Td (M) Tj ET", bx - 3.0, my - 2.5);
                }
            }
            for bus in &b.project.buses {
                let (bx, by) = map(bus.x, bus.y);
                let bw_p = 76.0 * scale.clamp(0.65, 1.1);
                let rgb = if bus.nominal_kv >= 66.0 { "0.86 0.22 0.22" } else if bus.nominal_kv >= 1.0 { "0.02 0.48 0.78" } else { "0.10 0.62 0.32" };
                let _ = writeln!(s, "{rgb} rg {:.1} {:.1} {bw_p:.1} 6 re f", bx - bw_p * 0.5, by - 3.0);
                let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 7.5 Tf {:.1} {:.1} Td ({} ({} kV)) Tj ET", bx + bw_p * 0.5 + 5.0, by - 2.5, pdf_escape(&trunc(&bus.name, 16)), bus.nominal_kv);
                if let Some(lfb) = b.lf.and_then(|lf| lf.buses.iter().find(|x| x.bus_id == bus.id)) {
                    let _ = writeln!(s, "0.02 0.38 0.65 rg BT /F1 6.5 Tf {:.1} {:.1} Td ({:.3} pu) Tj ET", bx - bw_p * 0.5 - 38.0, by - 2.0, lfb.v_pu);
                }
            }
        }
        page_streams.push(s);
    }

    // PAGE 4: 4-Panel Modern Engineering Charts Page
    {
        let mut s = String::new();
        pdf_header(&mut s, "Engineering Charts", "Voltage Profile, Short Circuit, Arc Flash & 24h Time Series", page_w, page_h);

        // Top-Left: Bus Voltage Profile with shaded 0.95-1.05 band
        if let Some(lf) = b.lf {
            let (cx, cy, cw, ch) = (44.0_f32, 300.0_f32, 366.0_f32, 185.0_f32);
            let _ = writeln!(s, "0.97 0.98 0.99 rg 0.84 0.87 0.92 RG 1 w {cx:.1} {cy:.1} {cw:.1} {ch:.1} re B");
            let y95 = cy + (((0.95_f64 - 0.85) / 0.27) as f32) * ch;
            let y105 = cy + (((1.05_f64 - 0.85) / 0.27) as f32) * ch;
            let _ = writeln!(s, "0.90 0.98 0.93 rg {cx:.1} {y95:.1} {cw:.1} {:.1} re f", y105 - y95);
            let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 9.5 Tf {:.1} {:.1} Td (1. Bus Voltage Profile (pu)  [0.95-1.05 Band]) Tj ET", cx + 8.0, cy + ch + 8.0);
            let slot = cw / lf.buses.len().max(1) as f32;
            let bw = (slot * 0.52).clamp(10.0, 38.0);
            for (i, bus) in lf.buses.iter().enumerate() {
                let bx = cx + slot * (i as f32 + 0.5) - bw * 0.5;
                let bh = (((bus.v_pu - 0.85) / 0.27).clamp(0.03, 1.0) as f32) * ch;
                let rgb = if bus.v_pu < b.project.settings.min_voltage_pu { "0.86 0.18 0.18" } else { "0.02 0.52 0.80" };
                let _ = writeln!(s, "{rgb} rg {bx:.1} {cy:.1} {bw:.1} {bh:.1} re f");
                let _ = writeln!(s, "0.10 0.14 0.22 rg BT /F1 6.2 Tf {:.1} {:.1} Td ({:.3}) Tj ET", bx, cy + bh + 3.0, bus.v_pu);
            }
        }

        // Top-Right: Short Circuit Grouped Bars (Ik" 3ph vs ip Peak)
        if let Some(sc) = b.sc {
            let (cx, cy, cw, ch) = (432.0_f32, 300.0_f32, 366.0_f32, 185.0_f32);
            let _ = writeln!(s, "0.97 0.98 0.99 rg 0.84 0.87 0.92 RG 1 w {cx:.1} {cy:.1} {cw:.1} {ch:.1} re B");
            let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 9.5 Tf {:.1} {:.1} Td (2. Short Circuit: Ik\" 3ph (Red) vs ip Peak (Amber)) Tj ET", cx + 8.0, cy + ch + 8.0);
            let max_i = sc.buses.iter().map(|x| x.ip_3ph_ka).fold(1.0_f64, f64::max) * 1.15;
            let slot = cw / sc.buses.len().max(1) as f32;
            let bw = (slot * 0.30).clamp(6.0, 22.0);
            for (i, sb) in sc.buses.iter().enumerate() {
                let mid = cx + slot * (i as f32 + 0.5);
                let h1 = ((sb.ik_3ph_ka / max_i).clamp(0.02, 1.0) as f32) * ch;
                let h2 = ((sb.ip_3ph_ka / max_i).clamp(0.02, 1.0) as f32) * ch;
                let _ = writeln!(s, "0.86 0.22 0.22 rg {:.1} {cy:.1} {bw:.1} {h1:.1} re f", mid - bw - 1.0);
                let _ = writeln!(s, "0.92 0.60 0.06 rg {:.1} {cy:.1} {bw:.1} {h2:.1} re f", mid + 1.0);
            }
        }

        // Bottom-Left: Arc Flash Incident Energy (cal/cm2)
        if let Some(af) = b.af {
            let (cx, cy, cw, ch) = (44.0_f32, 65.0_f32, 366.0_f32, 185.0_f32);
            let _ = writeln!(s, "0.97 0.98 0.99 rg 0.84 0.87 0.92 RG 1 w {cx:.1} {cy:.1} {cw:.1} {ch:.1} re B");
            let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 9.5 Tf {:.1} {:.1} Td (3. Arc Flash Incident Energy (cal/cm2) - IEEE 1584) Tj ET", cx + 8.0, cy + ch + 8.0);
            let max_e = af.buses.iter().map(|x| x.incident_energy_cal_cm2).fold(10.0_f64, f64::max) * 1.15;
            let slot = cw / af.buses.len().max(1) as f32;
            let bw = (slot * 0.52).clamp(10.0, 38.0);
            for (i, ab) in af.buses.iter().enumerate() {
                let bx = cx + slot * (i as f32 + 0.5) - bw * 0.5;
                let bh = ((ab.incident_energy_cal_cm2 / max_e).clamp(0.02, 1.0) as f32) * ch;
                let rgb = if ab.incident_energy_cal_cm2 > 40.0 { "0.86 0.18 0.18" } else if ab.incident_energy_cal_cm2 > 8.0 { "0.92 0.52 0.05" } else { "0.10 0.65 0.34" };
                let _ = writeln!(s, "{rgb} rg {bx:.1} {cy:.1} {bw:.1} {bh:.1} re f");
                let _ = writeln!(s, "0.10 0.14 0.22 rg BT /F1 6.2 Tf {:.1} {:.1} Td ({:.1}) Tj ET", bx, cy + bh + 3.0, ab.incident_energy_cal_cm2);
            }
        }

        // Bottom-Right: 24-Hour Time Series (Load + Solar PV)
        if let Some(ts) = b.ts {
            let (cx, cy, cw, ch) = (432.0_f32, 65.0_f32, 366.0_f32, 185.0_f32);
            let _ = writeln!(s, "0.97 0.98 0.99 rg 0.84 0.87 0.92 RG 1 w {cx:.1} {cy:.1} {cw:.1} {ch:.1} re B");
            let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 9.5 Tf {:.1} {:.1} Td (4. 24-Hour Time Series: Load (Blue) & PV (Amber)) Tj ET", cx + 8.0, cy + ch + 8.0);
            let max_mw = ts.peak_load_mw.max(1.0) * 1.15;
            let _ = write!(s, "0.02 0.52 0.82 RG 2 w ");
            for (i, pt) in ts.points.iter().enumerate() {
                let x = cx + (i as f32 / 23.0) * cw;
                let y = cy + ((pt.total_load_mw / max_mw).clamp(0.0, 1.0) as f32) * ch;
                if i == 0 { let _ = write!(s, "{x:.1} {y:.1} m "); } else { let _ = write!(s, "{x:.1} {y:.1} l "); }
            }
            let _ = writeln!(s, "S");
            let _ = write!(s, "0.92 0.60 0.06 RG 1.8 w ");
            for (i, pt) in ts.points.iter().enumerate() {
                let x = cx + (i as f32 / 23.0) * cw;
                let y = cy + ((pt.pv_gen_mw / max_mw).clamp(0.0, 1.0) as f32) * ch;
                if i == 0 { let _ = write!(s, "{x:.1} {y:.1} m "); } else { let _ = write!(s, "{x:.1} {y:.1} l "); }
            }
            let _ = writeln!(s, "S");
        }
        page_streams.push(s);
    }

    // PAGES 5+: Complete Detailed Tables
    for chunk in detail_lines.chunks(38) {
        let mut s = String::new();
        pdf_header(&mut s, "Detailed Engineering Results", &b.project.name, page_w, page_h);
        let mut y = page_h - 72.0;
        for (text, bold) in chunk {
            if *bold {
                let _ = writeln!(s, "0.01 0.45 0.65 rg BT /F2 8.8 Tf 32 {y:.1} Td ({}) Tj ET", pdf_escape(text));
            } else {
                let _ = writeln!(s, "0.10 0.14 0.22 rg BT /F1 8.2 Tf 32 {y:.1} Td ({}) Tj ET", pdf_escape(text));
            }
            y -= 12.2;
        }
        page_streams.push(s);
    }

    let total_pages = page_streams.len();
    let mut objs: Vec<String> = Vec::with_capacity(5 + total_pages * 2);
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    let kids: Vec<String> = (0..total_pages).map(|p| format!("{} 0 R", 6 + 2 * p)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), total_pages));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_string());
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold >>".to_string());
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string());

    for (pi, mut stream) in page_streams.into_iter().enumerate() {
        let content_id = 7 + 2 * pi;
        let _ = writeln!(stream, "0.42 0.48 0.58 rg BT /F1 8 Tf 32 16 Td ({}  |  {ts_str}) Tj ET", pdf_escape(&title));
        let _ = writeln!(stream, "0.42 0.48 0.58 rg BT /F1 8 Tf {:.1} 16 Td (Page {} / {}) Tj ET", page_w - 86.0, pi + 1, total_pages);
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.0} {page_h:.0}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {content_id} 0 R >>"));
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", stream.len(), stream));
    }

    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = vec![0_usize];
    for (i, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{}\nendobj\n", i + 1, body);
    }
    let xref_pos = out.len();
    let _ = writeln!(out, "xref\n0 {}", objs.len() + 1);
    let _ = writeln!(out, "0000000000 65535 f ");
    for off in offsets.iter().skip(1) {
        let _ = writeln!(out, "{off:010} 00000 n ");
    }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", objs.len() + 1, xref_pos);
    out.into_bytes()
}

fn pdf_header(s: &mut String, title: &str, subtitle: &str, page_w: f32, page_h: f32) {
    let _ = writeln!(s, "0.05 0.08 0.16 rg 0 {:.1} {page_w:.1} 52 re f", page_h - 52.0);
    let _ = writeln!(s, "0.06 0.72 0.88 rg 0 {:.1} {page_w:.1} 3 re f", page_h - 55.0);
    let _ = writeln!(s, "1 1 1 rg BT /F3 15 Tf 32 {:.1} Td ({}) Tj ET", page_h - 28.0, pdf_escape(title));
    let _ = writeln!(s, "0.65 0.74 0.86 rg BT /F1 9 Tf 32 {:.1} Td ({}) Tj ET", page_h - 43.0, pdf_escape(subtitle));
}

fn write_pdf_arc(s: &mut String, cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32) {
    let steps = 28;
    for i in 0..=steps {
        let ang = (start_deg + (end_deg - start_deg) * (i as f32 / steps as f32)).to_radians();
        let x = cx + r * ang.cos();
        let y = cy + r * ang.sin();
        if i == 0 { let _ = write!(s, "{x:.1} {y:.1} m "); } else { let _ = write!(s, "{x:.1} {y:.1} l "); }
    }
    let _ = writeln!(s, "S");
}

fn write_pdf_circle(s: &mut String, cx: f32, cy: f32, r: f32) {
    let k = 0.55228_f32 * r;
    let _ = writeln!(
        s,
        "{:.1} {:.1} m {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} c {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} c {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} c {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} c B",
        cx + r, cy, cx + r, cy + k, cx + k, cy + r, cx, cy + r,
        cx - k, cy + r, cx - r, cy + k, cx - r, cy,
        cx - r, cy - k, cx - k, cy - r, cx, cy - r,
        cx + k, cy - r, cx + r, cy - k, cx + r, cy
    );
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max.saturating_sub(1)).collect::<String>() + "." }
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

/// Export printable NFPA 70E Arc Flash Warning/Danger Labels (2x2 sticker grid per A4 page).
///
/// Follows NFPA 70E 130.5(H) single-basis labeling: prints **Incident Energy** (never both
/// Incident Energy and PPE Category on the same label), skips buses outside IEEE 1584-2018 scope,
/// and prints the user-entered clearing time (`t_arc`).
#[allow(dead_code)]
pub fn export_arc_flash_labels_pdf(
    path: &Path,
    project: &Project,
    af: &ArcFlashResult,
    reviewer: &str,
) -> Result<(), String> {
    let in_scope_buses: Vec<_> = af.buses.iter().filter(|b| b.in_ieee1584_scope).collect();
    if in_scope_buses.is_empty() {
        return Err("No buses are within IEEE 1584-2018 scope (0.208–15 kV AC).".to_string());
    }
    let page_w = 595.0_f32;
    let page_h = 842.0_f32;
    let mut page_streams = Vec::new();
    let ts_str = Utc::now().format("%Y-%m-%d").to_string();

    for chunk in in_scope_buses.chunks(4) {
        let mut s = String::new();
        for (idx, b) in chunk.iter().enumerate() {
            let col = (idx % 2) as f32;
            let row = (idx / 2) as f32;
            let lx = 26.0 + col * 278.0;
            let ly = 442.0 - row * 398.0;
            let lw = 262.0_f32;
            let lh = 356.0_f32;
            let is_danger = b.incident_energy_cal_cm2 > 40.0;
            let hdr_rgb = if is_danger { "0.82 0.12 0.12" } else { "0.94 0.45 0.04" };
            let hdr_txt = if is_danger { "DANGER" } else { "WARNING" };

            // Outer sticker border
            let _ = writeln!(s, "1 1 1 rg 0.15 0.18 0.24 RG 2 w {lx:.1} {ly:.1} {lw:.1} {lh:.1} re B");
            // Top NFPA 70E banner
            let _ = writeln!(s, "{hdr_rgb} rg {lx:.1} {:.1} {lw:.1} 54 re f", ly + lh - 54.0);
            let _ = writeln!(s, "1 1 1 rg BT /F3 22 Tf {:.1} {:.1} Td ({hdr_txt}) Tj ET", lx + if is_danger { 84.0 } else { 78.0 }, ly + lh - 32.0);
            let _ = writeln!(s, "1 1 1 rg BT /F3 8.5 Tf {:.1} {:.1} Td (ARC FLASH & SHOCK HAZARD) Tj ET", lx + 64.0, ly + lh - 47.0);

            // Equipment title
            let _ = writeln!(s, "0.08 0.12 0.20 rg BT /F3 13 Tf {:.1} {:.1} Td ({}) Tj ET", lx + 14.0, ly + lh - 80.0, pdf_escape(&trunc(&b.bus_name, 26)));
            let _ = writeln!(s, "0.35 0.40 0.48 rg BT /F1 9 Tf {:.1} {:.1} Td (Nominal Voltage: {:.2} kV   |   {}) Tj ET", lx + 14.0, ly + lh - 96.0, b.nominal_kv, pdf_escape(&project.name));

            // Incident Energy highlight box (NFPA 70E single-basis: no PPE category duplicated here)
            let _ = writeln!(s, "0.96 0.97 0.99 rg 0.80 0.84 0.90 RG 1 w {:.1} {:.1} {:.1} 64 re B", lx + 14.0, ly + lh - 174.0, lw - 28.0);
            let _ = writeln!(s, "0.35 0.40 0.48 rg BT /F3 8 Tf {:.1} {:.1} Td (INCIDENT ENERGY AT {:.0} mm) Tj ET", lx + 24.0, ly + lh - 126.0, b.working_distance_mm);
            let _ = writeln!(s, "{hdr_rgb} rg BT /F3 26 Tf {:.1} {:.1} Td ({:.2} cal/cm2) Tj ET", lx + 24.0, ly + lh - 160.0, b.incident_energy_cal_cm2);

            // Details list (single-basis incident energy method + user clearing time)
            let mut dy = ly + lh - 198.0;
            let details = [
                format!("Arc Flash Boundary:   {:.0} mm ({:.2} m)", b.arc_flash_boundary_mm, b.arc_flash_boundary_mm / 1000.0),
                format!("Arcing Current Iarc:  {:.2} kA (min {:.2} kA)", b.i_arc_ka, b.i_arc_min_ka),
                format!("Bolted Fault Ibf:     {:.2} kA", b.i_bf_ka),
                format!(
                    "Clearing Time t_arc:  {:.3} s [{}]",
                    b.arcing_time_s,
                    if b.clearing_time_source.is_empty() {
                        "MANUAL"
                    } else {
                        b.clearing_time_source.as_str()
                    }
                ),
                format!("Electrode Config:     {:?}", b.electrode_config),
            ];
            for line in details {
                let _ = writeln!(s, "0.12 0.16 0.22 rg BT /F2 8.2 Tf {:.1} {dy:.1} Td ({}) Tj ET", lx + 14.0, pdf_escape(&line));
                dy -= 20.0;
            }
            // Engineer review stamp + standard footer
            let rev_label = if reviewer.trim().is_empty() { "UNREVIEWED DRAFT" } else { reviewer.trim() };
            let _ = writeln!(s, "0.18 0.35 0.22 rg BT /F3 6.8 Tf {:.1} {:.1} Td (Reviewed by: {}) Tj ET", lx + 14.0, ly + 26.0, pdf_escape(&trunc(rev_label, 38)));
            let _ = writeln!(s, "0.42 0.48 0.56 rg BT /F1 7.0 Tf {:.1} {:.1} Td (IEEE 1584-2018 / NFPA 70E 130.5(H)  |  {ts_str}  |  RustyPSA) Tj ET", lx + 14.0, ly + 13.0);
        }
        page_streams.push(s);
    }

    let total_pages = page_streams.len().max(1);
    let mut objs = Vec::with_capacity(5 + total_pages * 2);
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    let kids: Vec<String> = (0..total_pages).map(|p| format!("{} 0 R", 6 + 2 * p)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), total_pages));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_string());
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold >>".to_string());
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string());
    for (pi, stream) in page_streams.into_iter().enumerate() {
        let cid = 7 + 2 * pi;
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.0} {page_h:.0}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {cid} 0 R >>"));
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", stream.len(), stream));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = vec![0_usize];
    for (i, body) in objs.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{}\nendobj\n", i + 1, body);
    }
    let xref_pos = out.len();
    let _ = writeln!(out, "xref\n0 {}", objs.len() + 1);
    let _ = writeln!(out, "0000000000 65535 f ");
    for off in offsets.iter().skip(1) { let _ = writeln!(out, "{off:010} 00000 n "); }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", objs.len() + 1, xref_pos);
    std::fs::write(path, out.into_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustypsa_core::preset_industrial_plant;
    use rustypsa_solver::{
        compute_network_health_full, run_arc_flash, run_cable_sizing, run_contingency,
        run_eigenvalue, run_grid_code, run_grounding, run_harmonics, run_load_flow,
        run_motor_starting, run_opf, run_planning, run_pv_curve, run_short_circuit, run_tcc,
        run_time_series, run_transient_stability,
    };

    #[test]
    fn exports_modern_v040_excel_and_pdf() {
        let p = preset_industrial_plant();
        let lf = run_load_flow(&p).unwrap();
        let sc = run_short_circuit(&p).unwrap();
        let af = run_arc_flash(&p, &sc);
        let cont = run_contingency(&p);
        let harm = run_harmonics(&p, Some(&lf)).unwrap();
        let pv = run_pv_curve(&p);
        let stab = run_transient_stability(&p, Some(&lf));
        let gnd = run_grounding(&p, Some(&sc));
        let health = compute_network_health_full(&p, Some(&lf), Some(&sc), Some(&af), Some(&cont), Some(&harm), Some(&pv), Some(&stab), Some(&gnd));
        let ms = run_motor_starting(&p).unwrap();
        let cs = run_cable_sizing(&p, Some(&lf), Some(&sc));
        let tcc = run_tcc(&p, Some(&sc));
        let ts = run_time_series(&p);
        let opf = run_opf(&p);
        let eigen = run_eigenvalue(&p);
        let gc = run_grid_code(&p, Some(&sc));
        let plan = run_planning(&p, Some(&lf), Some(&sc));
        let design = rustypsa_solver::run_design_ext(&p, Some(&lf), Some(&sc));
        let dc_pq_rel = rustypsa_solver::run_dc_pq_rel(&p, Some(&lf));
        let advanced = rustypsa_solver::run_advanced(&p, Some(&lf));
        let v1_extras = rustypsa_solver::run_v1_extras(&p, Some(&lf));

        let bundle = ReportBundle {
            project: &p, health: Some(&health), lf: Some(&lf), sc: Some(&sc), af: Some(&af),
            ms: Some(&ms), cs: Some(&cs), harm: Some(&harm), tcc: Some(&tcc), stab: Some(&stab),
            gnd: Some(&gnd), cont: Some(&cont), ts: Some(&ts), pv: Some(&pv), opf: Some(&opf),
            eigen: Some(&eigen), gc: Some(&gc), plan: Some(&plan),
            design: Some(&design), dc_pq_rel: Some(&dc_pq_rel), advanced: Some(&advanced), v1_extras: Some(&v1_extras),
        };

        let tmp = std::env::temp_dir();
        let xlsx_path = tmp.join("rustypsa_v040_test.xlsx");
        let pdf_path = tmp.join("rustypsa_v040_test.pdf");
        export_excel(&xlsx_path, &bundle).expect("Excel export failed");
        export_pdf(&pdf_path, &bundle).expect("PDF export failed");
        let xlsx = std::fs::read(&xlsx_path).unwrap();
        assert!(xlsx.len() > 2000, "Excel workbook unexpectedly small: {} bytes", xlsx.len());
        assert_eq!(&xlsx[..4], b"PK\x03\x04", "Excel output must be a valid OOXML ZIP archive");
        let pdf = std::fs::read(&pdf_path).unwrap();
        let txt = String::from_utf8_lossy(&pdf);
        assert!(txt.starts_with("%PDF-1.4"), "PDF header missing");
        assert!(txt.contains("\nxref\n") && txt.trim_end().ends_with("%%EOF"), "PDF trailer/xref missing");
        assert!(txt.contains("Single-Line Diagram"));
        assert!(txt.contains("Overall Network Health"));
        assert!(txt.contains("Arc Flash Incident Energy"));
        assert!(txt.contains("24-Hour Time Series"));
        assert!(txt.contains("PLANNING & SIZING"));
        let _ = std::fs::remove_file(xlsx_path);
        let _ = std::fs::remove_file(pdf_path);
    }
}
