use egui::{RichText, Ui};
use rustypsa_solver::{HazardLevel, VoltageViolation};

use crate::{
    app::{ResultTab, RustyPsaApp},
    charts,
};

pub fn draw_results(app: &mut RustyPsaApp, ui: &mut Ui) {
    let p = app.theme.palette();

    ui.horizontal(|ui| {
        ui.label(RichText::new(app.active_tab.label()).strong().color(p.accent));
        if app.results_stale {
            ui.label(RichText::new("•  OUT OF DATE — click Run All").small().strong().color(p.warn));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(lf) = &app.lf_result {
                let status = if lf.converged {
                    RichText::new(format!("OK  Converged ({} iter, {} us)", lf.iterations, lf.solve_time_us)).color(p.ok)
                } else {
                    RichText::new(format!("ERR  Not converged (d={:.2e})", lf.max_mismatch_pu)).color(p.danger)
                };
                ui.label(status.small());
            }
            if ui.small_button("Log").clicked() {
                app.active_tab = ResultTab::Log;
            }
        });
    });
    ui.separator();

    // 2.6 Clickable Violations summary bar — failures first, click to locate on SLD
    let mut click_sel = None;
    let mut viols: Vec<(String, crate::sld_canvas::Selection)> = Vec::new();
    if let Some(lf) = &app.lf_result {
        for b in &lf.buses {
            if !matches!(b.violation, VoltageViolation::Normal) {
                viols.push((format!("LF V: {} ({:.3} pu)", b.bus_name, b.v_pu), crate::sld_canvas::Selection::Bus(b.bus_id)));
            }
        }
        for br in &lf.branches {
            if br.overloaded {
                viols.push((format!("LF Overload: {} ({:.0}%)", br.branch_name, br.loading_pct), crate::sld_canvas::Selection::Branch(br.branch_id)));
            }
        }
    }
    if let Some(sc) = &app.sc_result {
        for b in &sc.buses {
            if !b.duty_pass {
                viols.push((format!("SC Duty: {} ({:.1}/{:.0} kA = {:.0}%)", b.bus_name, b.ik_3ph_ka, b.breaker_rating_ka, b.duty_pct), crate::sld_canvas::Selection::Bus(b.bus_id)));
            }
        }
    }
    if let Some(tcc) = &app.tcc_result {
        for c in &tcc.cti_checks {
            if c.status == "MISCOORD" {
                viols.push((format!("TCC Miscoord: {} / {} ({:.0} ms)", c.downstream, c.upstream, c.cti_ms), crate::sld_canvas::Selection::None));
            }
        }
    }
    if !viols.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("VIOLATIONS ({}):", viols.len())).small().strong().color(p.danger));
            for (lbl, sel) in viols.iter().take(6) {
                if ui.add(egui::Button::new(RichText::new(lbl).small().color(p.danger)).fill(p.bg_elevated)).clicked() && *sel != crate::sld_canvas::Selection::None {
                    click_sel = Some(*sel);
                }
            }
            if viols.len() > 6 {
                ui.label(RichText::new(format!("+{} more", viols.len() - 6)).small().color(p.text_muted));
            }
            if ui.small_button("Copy CSV").on_hover_text("Copy all violations as CSV").clicked() {
                let mut csv = String::from("Violation\n");
                for (lbl, _) in &viols {
                    csv.push_str(&format!("\"{}\"\n", lbl.replace('"', "\"\"")));
                }
                ui.ctx().copy_text(csv);
            }
        });
        ui.separator();
    }
    if let Some(sel) = click_sel {
        app.selection = sel;
    }

    // 1.9 Label unchecked / placeholder studies clearly on screen
    if matches!(app.active_tab, ResultTab::Stability | ResultTab::Opf | ResultTab::Eigenvalue | ResultTab::GridCode | ResultTab::Planning | ResultTab::Advanced | ResultTab::V1Extras) {
        ui.label(RichText::new("⚠ UNCHECKED / SCREENING STUDY — verify before final engineering decisions.").small().strong().color(p.warn));
        ui.add_space(4.0);
    }

    // Unified modern dashboard KPI summary strip for EVERY study
    draw_study_dashboard_strip(app, ui, p);
    ui.add_space(4.0);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match app.active_tab {
        ResultTab::LoadFlow => {
            if let Some(lf) = &app.lf_result {
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Gen", &format!("{:.2} MW / {:.2} Mvar", lf.total_gen_mw, lf.total_gen_mvar), p.ok);
                    kpi_chip(ui, "Load", &format!("{:.2} MW / {:.2} Mvar", lf.total_load_mw, lf.total_load_mvar), p.accent);
                    kpi_chip(ui, "Loss", &format!("{:.3} MW / {:.3} Mvar", lf.total_loss_mw, lf.total_loss_mvar), p.warn);
                });
                ui.add_space(6.0);
                charts::draw_voltage_profile_chart(ui, lf, p, app.project.settings.min_voltage_pu, app.project.settings.max_voltage_pu);
                ui.add_space(8.0);
                egui::Grid::new("lf_bus_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Bus", "Type", "kV nom", "V (pu)", "V (kV)", "Angle (°)", "P gen (MW)", "P load (MW)", "Status"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for b in &lf.buses {
                        ui.label(&b.bus_name);
                        ui.label(b.bus_type.short());
                        ui.monospace(format!("{:.2}", b.nominal_kv));
                        ui.monospace(format!("{:.4}", b.v_pu));
                        ui.monospace(format!("{:.3}", b.v_kv));
                        ui.monospace(format!("{:+.2}", b.angle_deg));
                        ui.monospace(format!("{:.2}", b.p_gen_mw));
                        ui.monospace(format!("{:.2}", b.p_load_mw));
                        let (st, col) = match b.violation {
                            VoltageViolation::Normal => ("OK", p.ok),
                            VoltageViolation::UnderVoltage => ("LOW V", p.danger),
                            VoltageViolation::OverVoltage => ("HIGH V", p.warn),
                        };
                        ui.label(RichText::new(st).strong().color(col));
                        ui.end_row();
                    }
                });
            } else {
                ui.label("No Load Flow results yet. Place buses, connect branches, add a Slack Generator/Grid, and click Run All.");
            }
        }

        ResultTab::ShortCircuit => {
            if let Some(sc) = &app.sc_result {
                charts::draw_short_circuit_chart(ui, sc, p);
                ui.add_space(8.0);
                ui.label(RichText::new("Fault Levels").strong().color(p.accent));
                egui::Grid::new("sc_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Bus", "kV", "c-factor", "Ik\" 3φ (kA)", "ip Peak (kA)", "Sk\" (MVA)", "SLG (kA)", "LL (kA)", "LLG (kA)", "X/R"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for b in &sc.buses {
                        ui.label(&b.bus_name);
                        ui.monospace(format!("{:.2}", b.nominal_kv));
                        ui.monospace(format!("{:.2}", b.c_factor));
                        ui.monospace(RichText::new(format!("{:.2}", b.ik_3ph_ka)).color(p.danger));
                        ui.monospace(format!("{:.2}", b.ip_3ph_ka));
                        ui.monospace(format!("{:.1}", b.sk_3ph_mva));
                        ui.monospace(format!("{:.2}", b.ik_slg_ka));
                        ui.monospace(format!("{:.2}", b.ik_ll_ka));
                        ui.monospace(format!("{:.2}", b.ik_llg_ka));
                        ui.monospace(format!("{:.1}", b.x_over_r));
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Breaking Currents at Contact Parting (t_min = {:.0} ms)", app.project.settings.short_circuit.contact_parting_ms)).strong().color(p.accent_alt));
                egui::Grid::new("sc_brk_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Bus", "Ik\" (kA)", "Ib (kA)", "X/R", "Tau (ms)", "iDC (kA)", "DC (%)", "Ib asym (kA)", "Brkr (kA)", "Duty %", "Check"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for b in &sc.buses {
                        ui.label(&b.bus_name);
                        ui.monospace(format!("{:.3}", b.ik_3ph_ka));
                        ui.monospace(format!("{:.3}", b.ib_ka));
                        ui.monospace(format!("{:.1}", b.x_over_r));
                        ui.monospace(format!("{:.1}", b.tau_ms));
                        ui.monospace(format!("{:.3}", b.i_dc_ka));
                        ui.monospace(format!("{:.1}%", b.dc_pct));
                        ui.monospace(RichText::new(format!("{:.3}", b.ib_asym_ka)).color(p.warn));
                        ui.monospace(format!("{:.1}", b.breaker_rating_ka));
                        ui.monospace(format!("{:.0}%", b.duty_pct));
                        let (st, col) = if b.duty_pass { ("PASS", p.ok) } else { ("FAIL", p.danger) };
                        ui.label(RichText::new(st).strong().color(col));
                        ui.end_row();
                    }
                });
            } else {
                ui.label("No short-circuit results available.");
            }
        }

        ResultTab::ArcFlash => {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(220, 38, 38, 36))
                .stroke(egui::Stroke::new(1.5_f32, p.danger))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("IEEE 1584-2018 (MIT `arcflash` crate) — Annex D.1 & D.2 verified in CI (valid: 0.208–15 kV AC). Qualified PE review required before applying labels to real equipment.")
                            .strong()
                            .color(p.warn),
                    );
                });
            ui.add_space(6.0);
            if let Some(af) = &app.af_result {
                charts::draw_arc_flash_chart(ui, af, p);
                ui.add_space(8.0);
                egui::Grid::new("af_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Bus", "kV", "Scope", "Config", "Ibf (kA)", "Iarc (kA)", "t (s)", "t Source", "WD (mm)", "Energy (cal/cm²)", "AFB (mm)", "PPE"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for b in &af.buses {
                        let is_dc = app.project.find_bus(b.bus_id).map(|x| x.system == rustypsa_core::BusSystem::DC).unwrap_or(false);
                        let in_range = !is_dc && (0.208..=15.0).contains(&b.nominal_kv);
                        ui.label(&b.bus_name);
                        ui.monospace(format!("{:.2}", b.nominal_kv));
                        if in_range {
                            ui.label(RichText::new("IN RANGE").small().color(p.warn));
                        } else {
                            ui.label(RichText::new("OUT OF RANGE").small().strong().color(p.danger));
                        }
                        ui.label(format!("{:?}", b.electrode_config));
                        ui.monospace(format!("{:.2}", b.i_bf_ka));
                        ui.monospace(format!("{:.2}", b.i_arc_ka));
                        ui.monospace(format!("{:.2}", b.arcing_time_s));
                        ui.label(RichText::new(if b.clearing_time_source.is_empty() { "Manual" } else { b.clearing_time_source.as_str() }).small().color(p.text_muted));
                        ui.monospace(format!("{:.0}", b.working_distance_mm));
                        let col = if !in_range {
                            p.text_muted
                        } else {
                            match b.hazard_level {
                                HazardLevel::Safe => p.ok,
                                HazardLevel::Low => p.accent,
                                HazardLevel::Moderate => p.warn,
                                HazardLevel::High | HazardLevel::Extreme => p.danger,
                            }
                        };
                        ui.monospace(RichText::new(if in_range { format!("{:.2}", b.incident_energy_cal_cm2) } else { "N/A".to_string() }).strong().color(col));
                        ui.monospace(if in_range { format!("{:.0}", b.arc_flash_boundary_mm) } else { "N/A".to_string() });
                        ui.label(RichText::new(if in_range { b.ppe_category.as_str() } else { "Outside IEEE 1584" }).color(col));
                        ui.end_row();
                    }
                });
            } else {
                ui.label("No arc flash results available.");
            }
        }

        ResultTab::MotorStarting => {
            if let Some(ms) = &app.ms_result {
                if ms.motors.is_empty() {
                    ui.label(RichText::new("Not Applicable: Add at least one Induction Motor using the '+ Motor' tool to run Motor Starting analysis.").color(p.warn));
                } else {
                    if let Some(first) = ms.motors.first() {
                        let ode = rustypsa_solver::simulate_motor_runup_ode(0.02, 0.08, 0.04, 0.18, 0.4, first.accel_time_s.max(1.0) * 0.5);
                        let ode_lbl = if ode.stalled { "STALLED".to_string() } else { format!("{:.2} s", ode.accel_time_s) };
                        ui.horizontal_wrapped(|ui| {
                            kpi_chip(ui, "ODE Run-Up", &ode_lbl, if ode.stalled { p.danger } else { p.ok });
                            kpi_chip(ui, "ODE Min V", &format!("{:.3} pu", ode.min_voltage_pu), if ode.min_voltage_pu >= 0.85 { p.ok } else { p.warn });
                        });
                        charts::draw_motor_starting_curve(ui, first, p);
                        ui.add_space(8.0);
                    }
                    egui::Grid::new("ms_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Motor", "Bus", "kW", "I_FL (A)", "I_Start (A)", "S_Start (MVA)", "ΔV Dip (%)", "V_term (pu)", "t_acc (s)", "Status"] {
                            ui.label(RichText::new(h).strong().color(p.text_muted));
                        }
                        ui.end_row();
                        for m in &ms.motors {
                            ui.label(&m.motor_name);
                            ui.label(&m.bus_name);
                            ui.monospace(format!("{:.0}", m.rated_kw));
                            ui.monospace(format!("{:.1}", m.rated_current_a));
                            ui.monospace(format!("{:.1}", m.starting_current_a));
                            ui.monospace(format!("{:.2}", m.starting_mva));
                            ui.monospace(format!("{:.1}%", m.bus_voltage_dip_pct));
                            ui.monospace(format!("{:.3}", m.terminal_voltage_pu));
                            ui.monospace(format!("{:.2}", m.accel_time_s));
                            let (st, col) = if m.pass_dip_limit { ("PASS (≤15%)", p.ok) } else { ("HIGH DIP", p.danger) };
                            ui.label(RichText::new(st).strong().color(col));
                            ui.end_row();
                        }
                    });
                }
            }
        }

        ResultTab::CableSizing => {
            if let Some(cs) = &app.cs_result {
                if cs.cables.is_empty() {
                    ui.label(RichText::new("Not Applicable: Connect buses with a Cable branch using the 'Cable' tool to run IEC 60364 Cable Sizing.").color(p.warn));
                } else {
                    egui::Grid::new("cs_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Cable", "kV", "Runs × mm²", "I_load (A)", "Iz (A)", "Load (%)", "ΔV (%)", "S_min SC", "Rec. mm²", "Status"] {
                            ui.label(RichText::new(h).strong().color(p.text_muted));
                        }
                        ui.end_row();
                        for c in &cs.cables {
                            ui.label(&c.branch_name);
                            ui.monospace(format!("{:.2}", c.nominal_kv));
                            ui.monospace(format!("{}×{:.0}", c.parallel_runs, c.current_size_mm2));
                            ui.monospace(format!("{:.1}", c.load_current_a));
                            ui.monospace(format!("{:.1}", c.derated_ampacity_a));
                            ui.monospace(format!("{:.1}%", c.loading_pct));
                            ui.monospace(format!("{:.2}%", c.voltage_drop_pct));
                            ui.monospace(format!("{:.1}", c.min_sc_size_mm2));
                            ui.monospace(format!("{:.0}", c.recommended_size_mm2));
                            let (st, col) = if c.overall_pass { ("PASS", p.ok) } else { ("UPSIZE", p.danger) };
                            ui.label(RichText::new(st).strong().color(col));
                            ui.end_row();
                        }
                    });
                }
            }
        }

        ResultTab::Harmonics => {
            if let Some(h) = &app.harm_result {
                charts::draw_harmonics_chart(ui, h, p);
                ui.add_space(8.0);
                egui::Grid::new("harm_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for hdr in ["Bus", "kV", "THD-V (%)", "THD-I (%)", "IEEE 519 Limit (%)", "Status"] {
                        ui.label(RichText::new(hdr).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for b in &h.buses {
                        ui.label(&b.bus_name);
                        ui.monospace(format!("{:.2}", b.nominal_kv));
                        ui.monospace(format!("{:.2}%", b.thd_v_pct));
                        ui.monospace(format!("{:.2}%", b.thd_i_pct));
                        ui.monospace(format!("{:.2}%", b.limit_thd_v_pct));
                        let (st, col) = if b.compliant { ("PASS", p.ok) } else { ("EXCEEDS", p.danger) };
                        ui.label(RichText::new(st).strong().color(col));
                        ui.end_row();
                    }
                });
            }
        }

        ResultTab::Tcc => {
            if let Some(tcc) = &app.tcc_result {
                if tcc.relays.is_empty() {
                    ui.label(RichText::new("Not Applicable: Attach a Protective Relay (50/51) using the '+ Relay' tool to view TCC curves.").color(p.warn));
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Live Relay Tuning:").small().strong().color(p.text_muted));
                        let mut tuned = false;
                        for rly in &mut app.project.relays {
                            ui.label(RichText::new(&rly.name).small().strong().color(p.accent));
                            tuned |= ui.add(egui::DragValue::new(&mut rly.pickup_a).range(10.0..=10000.0).speed(10.0).prefix("Ip ").suffix(" A")).changed();
                            tuned |= ui.add(egui::DragValue::new(&mut rly.tds).range(0.05..=2.0).speed(0.02).prefix("TDS ")).changed();
                        }
                        if tuned {
                            app.dirty = true;
                            app.results_stale = true;
                            app.needs_async_rerun = true;
                        }
                    });
                    charts::draw_tcc_chart(ui, tcc, p);
                    ui.add_space(8.0);
                    egui::Grid::new("tcc_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for hdr in ["Relay", "Bus", "Curve", "Pickup (A)", "TDS", "Fault (A)", "Trip Time (s)"] {
                            ui.label(RichText::new(hdr).strong().color(p.text_muted));
                        }
                        ui.end_row();
                        for r in &tcc.relays {
                            ui.label(&r.name);
                            ui.label(&r.bus_name);
                            ui.label(r.curve.label());
                            ui.monospace(format!("{:.0}", r.pickup_a));
                            ui.monospace(format!("{:.2}", r.tds));
                            ui.monospace(format!("{:.0}", r.fault_current_a));
                            ui.monospace(RichText::new(format!("{:.3} s", r.trip_time_s)).color(p.accent));
                            ui.end_row();
                        }
                    });
                    if !tcc.cti_checks.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Coordination Margin (CTI) Check (Target >= 250 ms)").strong().color(p.accent_alt));
                        egui::Grid::new("tcc_cti_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            for hdr in ["Downstream", "Upstream", "Ref Fault (A)", "t_down (s)", "t_up (s)", "CTI (ms)", "Status"] {
                                ui.label(RichText::new(hdr).strong().color(p.text_muted));
                            }
                            ui.end_row();
                            for c in &tcc.cti_checks {
                                ui.label(&c.downstream);
                                ui.label(&c.upstream);
                                ui.monospace(format!("{:.0}", c.ref_fault_a));
                                ui.monospace(format!("{:.3}", c.t_down_s));
                                ui.monospace(format!("{:.3}", c.t_up_s));
                                ui.monospace(format!("{:.0}", c.cti_ms));
                                let col = if c.status.starts_with("OK") { p.ok } else if c.status == "MARGINAL" { p.warn } else { p.danger };
                                ui.label(RichText::new(&c.status).strong().color(col));
                                ui.end_row();
                            }
                        });
                    }
                }
            }
        }

        ResultTab::Stability => {
            if let Some(stab) = &app.stab_result {
                if let Some(d_cr) = rustypsa_solver::equal_area_critical_angle_deg(0.8, 1.8, 0.4, 1.2) {
                    ui.horizontal_wrapped(|ui| {
                        kpi_chip(ui, "SMIB EAC δ_cr", &format!("{d_cr:.1}°"), p.accent);
                        kpi_chip(ui, "Max Angle", &format!("{:.1}°", stab.max_angle_deg), if stab.stable { p.ok } else { p.danger });
                    });
                }
                charts::draw_stability_chart(ui, stab, p);
            }
        }

        ResultTab::Grounding => {
            if let Some(gnd) = &app.gnd_result {
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Grid R_g", &format!("{:.3} ohm", gnd.grid_resistance_ohm), p.accent);
                    kpi_chip(ui, "GPR", &format!("{:.0} V", gnd.ground_potential_rise_v), p.warn);
                    kpi_chip(ui, "SLG Fault", &format!("{:.2} kA", gnd.fault_current_ka), p.danger);
                    kpi_chip(ui, "Status", if gnd.overall_safe { "IEEE 80 SAFE" } else { "UNSAFE" }, if gnd.overall_safe { p.ok } else { p.danger });
                });
                ui.add_space(6.0);
                charts::draw_grounding_chart(ui, gnd, p);
            }
        }

        ResultTab::Contingency => {
            if let Some(cont) = &app.cont_result {
                charts::draw_contingency_chart(ui, cont, p);
                ui.add_space(6.0);
                egui::Grid::new("cont_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Outage Branch", "Converged", "Min V (pu)", "Max Load (%)", "Violations", "Severity"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for it in &cont.items {
                        ui.label(&it.outage_branch_name);
                        ui.label(if it.converged { "YES" } else { "NO" });
                        ui.monospace(format!("{:.3}", it.min_bus_v_pu));
                        ui.monospace(format!("{:.1}%", it.max_branch_loading_pct));
                        ui.monospace(format!("{}", it.violations));
                        let col = if it.severity == "SECURE" { p.ok } else if it.severity == "WARNING" { p.warn } else { p.danger };
                        ui.label(RichText::new(&it.severity).strong().color(col));
                        ui.end_row();
                    }
                });
            }
        }

        ResultTab::TimeSeries => {
            if let Some(ts) = &app.ts_result {
                charts::draw_timeseries_chart(ui, ts, p);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Peak Load", &format!("{:.2} MW", ts.peak_load_mw), p.accent);
                    kpi_chip(ui, "24h Energy", &format!("{:.1} MWh", ts.energy_mwh), p.ok);
                    kpi_chip(ui, "24h Losses", &format!("{:.2} MWh", ts.total_loss_mwh), p.warn);
                });
            }
        }

        ResultTab::Opf => {
            if !app.show_experimental_studies {
                ui.label(RichText::new("EXPERIMENTAL / SCREENING STUDY HIDDEN. Enable 'View -> Show Experimental / Screening Studies' to view.").color(p.warn));
                return;
            }
            ui.label(RichText::new("EXPERIMENTAL / SCREENING ONLY — simplified dispatch model, not a constrained OPF.").small().strong().color(p.warn));
            if let Some(opf) = &app.opf_result {
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Base Loss", &format!("{:.3} MW", opf.base_loss_mw), p.warn);
                    kpi_chip(ui, "Optimal Loss", &format!("{:.3} MW", opf.optimal_loss_mw), p.ok);
                    kpi_chip(ui, "Loss Delta", &format!("{:.1}%", opf.savings_pct), p.accent);
                    kpi_chip(ui, "Dispatch Cost", &format!("${:.2}/hr", opf.total_cost_per_hr), p.text);
                });
                ui.add_space(8.0);
                egui::Grid::new("opf_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Generator", "Bus", "Base P (MW)", "Optimal P (MW)", "$/MWh", "Hourly Cost"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for d in &opf.dispatches {
                        ui.label(&d.gen_name);
                        ui.label(&d.bus_name);
                        ui.monospace(format!("{:.2}", d.base_p_mw));
                        ui.monospace(RichText::new(format!("{:.2}", d.optimal_p_mw)).color(p.ok));
                        ui.monospace(format!("${:.1}", d.cost_usd_per_mwh));
                        ui.monospace(format!("${:.2}", d.hourly_cost_usd));
                        ui.end_row();
                    }
                });
            }
        }

        ResultTab::PvCurve => {
            if let Some(pv) = &app.pv_result {
                charts::draw_pv_curve_chart(ui, pv, p);
            }
        }

        ResultTab::Eigenvalue => {
            if let Some(eig) = &app.eigen_result {
                charts::draw_eigenvalue_chart(ui, eig, p);
                ui.add_space(6.0);
                egui::Grid::new("eig_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Mode", "Real (sigma)", "Imag (omega)", "Freq (Hz)", "Damping (%)", "Status"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for m in &eig.modes {
                        ui.label(&m.name);
                        ui.monospace(format!("{:+.3}", m.real_sigma));
                        ui.monospace(format!("{:.3}", m.imag_omega));
                        ui.monospace(format!("{:.2}", m.freq_hz));
                        ui.monospace(format!("{:.1}%", m.damping_ratio_pct));
                        ui.label(RichText::new(if m.stable { "STABLE" } else { "UNSTABLE" }).color(if m.stable { p.ok } else { p.danger }));
                        ui.end_row();
                    }
                });
            }
        }

        ResultTab::GridCode => {
            if let Some(gc) = &app.gc_result {
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "POI", &gc.poi_bus_name, p.text);
                    kpi_chip(ui, "SCR", &format!("{:.2}", gc.short_circuit_ratio_scr), if gc.short_circuit_ratio_scr >= 3.0 { p.ok } else { p.warn });
                    kpi_chip(ui, "Rec. BESS", &format!("{:.1} MWh", gc.bess_rec_mwh), p.accent);
                });
                ui.add_space(6.0);
                charts::draw_grid_code_chart(ui, gc, p);
            }
        }

        ResultTab::DcPqRel => {
            if !app.show_experimental_studies {
                ui.label(RichText::new("EXPERIMENTAL / SCREENING STUDY HIDDEN. Enable 'View -> Show Experimental / Screening Studies' to view.").color(p.warn));
                return;
            }
            ui.label(RichText::new("EXPERIMENTAL / SCREENING ONLY — simplified estimates, excluded from official reports.").small().strong().color(p.warn));
            if let Some(d) = &app.dc_pq_rel_result {
                let dc_count = app.project.buses.iter().filter(|b| b.system == rustypsa_core::BusSystem::DC).count();
                if let Some(dc) = &app.dc_lf_result {
                    if !dc.buses.is_empty() {
                        ui.label(RichText::new(format!("DC Load Flow (G*V=I) — {} bus(es), loss {:.4} MW", dc.buses.len(), dc.total_loss_mw)).strong().color(p.accent));
                        egui::Grid::new("dc_lf_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            for h in ["DC Bus", "V (pu)", "V (volts)", "Load (MW)", "Current (A)"] {
                                ui.label(RichText::new(h).strong().color(p.text_muted));
                            }
                            ui.end_row();
                            for db in &dc.buses {
                                ui.label(&db.bus_name);
                                ui.monospace(format!("{:.4}", db.v_pu));
                                ui.monospace(format!("{:.1}", db.v_volts));
                                ui.monospace(format!("{:.4}", db.p_load_mw));
                                ui.monospace(format!("{:.1}", db.i_load_a));
                                ui.end_row();
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
                let dc_note = if dc_count > 0 {
                    format!("DC System (IEC 61660) — {dc_count} DC Bus(es) Detected")
                } else {
                    "DC System (IEC 61660) — No DC Bus in SLD (Reference 480V Bank)".to_string()
                };
                ui.label(RichText::new(dc_note).strong().color(if dc_count > 0 { p.accent } else { p.text_muted }));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "DC Bus", &format!("{:.0} V", d.dc_bus_v), p.text);
                    kpi_chip(ui, "Ik DC", &format!("{:.2} kA", d.dc_ik_ka), p.danger);
                    kpi_chip(ui, "ip Peak", &format!("{:.2} kA", d.dc_ip_ka), p.warn);
                    kpi_chip(ui, "Arc Energy", &format!("{:.2} cal/cm2 ({})", d.dc_arc_energy_cal_cm2, d.dc_ppe), p.accent_alt);
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Lightning Risk Assessment (IEC 62305)").strong().color(p.warn));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Strikes Nd", &format!("{:.4}/yr", d.lightning_nd_per_yr), p.text);
                    kpi_chip(ui, "Risk R1", &format!("{:.2e}", d.lightning_r1), p.accent);
                    kpi_chip(ui, "Tolerable Rt", &format!("{:.2e}", d.lightning_rt), p.ok);
                    kpi_chip(ui, "Recommended", &d.lightning_lpl, p.ok);
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Power Quality: Flicker, Unbalance & PF Compensation").strong().color(p.phase_b));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Flicker Pst/Plt", &format!("{:.2} / {:.2}", d.flicker_pst, d.flicker_plt), if d.flicker_pst <= 1.0 { p.ok } else { p.danger });
                    kpi_chip(ui, "Unbalance VUF", &format!("{:.2}%", d.unbalance_vuf_pct), p.ok);
                    kpi_chip(ui, "PF Now -> Target", &format!("{:.2} -> {:.2}", d.current_pf, d.target_pf), p.accent);
                    kpi_chip(ui, "Cap Bank Req.", &format!("{:.2} Mvar", d.required_cap_mvar), p.accent_alt);
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Reliability Indices (IEEE 1366)").strong().color(p.ok));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "SAIFI", &format!("{:.2} /yr", d.saifi), p.accent);
                    kpi_chip(ui, "SAIDI", &format!("{:.2} hr/yr", d.saidi_hr), p.warn);
                    kpi_chip(ui, "CAIDI", &format!("{:.2} hr", d.caidi_hr), p.text);
                    kpi_chip(ui, "ASAI", &format!("{:.4}%", d.asai_pct), p.ok);
                    kpi_chip(ui, "EENS", &format!("{:.2} MWh/yr", d.eens_mwh_yr), p.danger);
                });
            }
        }

        ResultTab::Advanced => {
            if let Some(a) = &app.advanced_result {
                ui.label(RichText::new("Unbalanced 3-Phase Summary").strong().color(p.accent));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Status", if a.unbal_converged { "CONVERGED" } else { "NOT CONVERGED" }, if a.unbal_converged { p.ok } else { p.danger });
                    kpi_chip(ui, "Va / Vb / Vc", &format!("{:.3} / {:.3} / {:.3} pu", a.unbal_va_pu, a.unbal_vb_pu, a.unbal_vc_pu), p.accent);
                    kpi_chip(ui, "VUF %", &format!("{:.2}%", a.unbal_vuf_pct), if a.unbal_vuf_pct <= 2.0 { p.ok } else { p.danger });
                });
                if !a.unbal_converged {
                    ui.label(RichText::new("⚠ Unbalanced 3-phase solver did not converge — do not rely on VUF values.").small().strong().color(p.danger));
                }
                ui.add_space(6.0);
                ui.label(RichText::new("WLS State Estimation (Gauss-Newton) & Monte Carlo Load Flow").strong().color(p.phase_b));
                ui.horizontal_wrapped(|ui| {
                    if let Some(wls) = &app.wls_result {
                        kpi_chip(ui, "WLS Status", if wls.converged { "CONVERGED" } else { "DIVERGED" }, if wls.converged { p.ok } else { p.danger });
                        kpi_chip(ui, "WLS Max |r|", &format!("{:.4} pu", wls.max_abs_residual), if wls.max_abs_residual > 0.02 { p.danger } else { p.ok });
                        kpi_chip(ui, "J(x)", &format!("{:.3}", wls.j_objective), p.accent);
                    } else {
                        kpi_chip(ui, "SCADA Meas.", &format!("{}", a.wls_measurements), p.text);
                        kpi_chip(ui, "Max |r|", &format!("{:.4} pu", a.wls_max_residual_pu), if a.wls_bad_data { p.danger } else { p.ok });
                    }
                    kpi_chip(ui, "MC Trials", &format!("{}", a.mc_trials), p.accent);
                    kpi_chip(ui, "MC V min/mean", &format!("{:.3} / {:.3} pu", a.mc_min_v_pu, a.mc_mean_v_pu), p.ok);
                    kpi_chip(ui, "P95 Loss", &format!("{:.3} MW", a.mc_p95_loss_mw), p.warn);
                });
                ui.add_space(6.0);
                ui.label(RichText::new("PV/DER Hosting Capacity (AC LF Binary Search) & Frequency / UFLS").strong().color(p.accent_alt));
                ui.horizontal_wrapped(|ui| {
                    if let Some(hc) = &app.hc_result {
                        kpi_chip(ui, "Hosting Cap.", &format!("{:.1} MW ({})", hc.max_der_mw, hc.bus_name), p.ok);
                        kpi_chip(ui, "Limit", &hc.limiting_constraint, p.text);
                    } else {
                        kpi_chip(ui, "Hosting Cap.", &format!("{:.1} MW", a.hosting_capacity_mw), p.ok);
                        kpi_chip(ui, "Limit", &a.hosting_limit_reason, p.text);
                    }
                    kpi_chip(ui, "Freq Nadir", &format!("{:.2} Hz", a.freq_nadir_hz), p.warn);
                    kpi_chip(ui, "RoCoF", &format!("{:.2} Hz/s", a.rocof_hz_per_s), p.danger);
                    kpi_chip(ui, "UFLS", &a.ufls_stage, p.accent);
                });
                ui.add_space(6.0);
                let mut pin_baseline = false;
                ui.horizontal(|ui| {
                    if ui.button("Pin Baseline Snapshot").clicked() {
                        pin_baseline = true;
                    }
                    if let Some(cmp) = &app.scenario_cmp {
                        kpi_chip(ui, "ΔLoss", &format!("{:+.3} MW", cmp.loss_delta_mw), if cmp.loss_delta_mw <= 0.0 { p.ok } else { p.warn });
                        kpi_chip(ui, "ΔMin V", &format!("{:+.4} pu", cmp.min_v_delta_pu), if cmp.min_v_delta_pu >= 0.0 { p.ok } else { p.warn });
                        kpi_chip(ui, "ΔMax Ik''", &format!("{:+.2} kA", cmp.max_ik_delta_ka), p.accent);
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("5-Year Load Forecast (+4.5%/yr)").strong().color(p.ok));
                egui::Grid::new("fcst_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Year", "Peak MW", "Est. Energy MWh", "Capacity Status"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for fy in &a.forecast {
                        ui.monospace(format!("Year +{}", fy.year));
                        ui.monospace(format!("{:.2}", fy.peak_mw));
                        ui.monospace(format!("{:.0}", fy.energy_mwh));
                        let col = if fy.status == "Adequate" { p.ok } else { p.warn };
                        ui.label(RichText::new(&fy.status).strong().color(col));
                        ui.end_row();
                    }
                });
                if pin_baseline {
                    app.pin_baseline_snapshot(ui.ctx());
                }
            }
        }

        ResultTab::V1Extras => {
            // Scenario Manager (Pin Baseline & compare live!)
            ui.horizontal(|ui| {
                ui.label(RichText::new("Scenario Manager").strong().color(p.accent));
                if ui.small_button("Pin Current as Baseline").clicked() {
                    if let Some(lf) = &app.lf_result {
                        app.pinned_baseline = Some((app.project.name.clone(), lf.total_gen_mw, lf.total_loss_mw));
                    }
                }
                if app.pinned_baseline.is_some() && ui.small_button("Clear Baseline").clicked() {
                    app.pinned_baseline = None;
                }
            });
            if let (Some((bname, bgen, bloss)), Some(lf)) = (&app.pinned_baseline, &app.lf_result) {
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Baseline", bname, p.text_muted);
                    kpi_chip(ui, "Delta Gen", &format!("{:+.2} MW", lf.total_gen_mw - bgen), p.accent);
                    kpi_chip(ui, "Delta Loss", &format!("{:+.3} MW", lf.total_loss_mw - bloss), if lf.total_loss_mw <= *bloss { p.ok } else { p.warn });
                });
            } else {
                ui.label(RichText::new("Click 'Pin Current as Baseline' to compare modifications against a saved scenario.").small().color(p.text_muted));
            }
            ui.add_space(6.0);

            if let Some(v1) = &app.v1_result {
                ui.label(RichText::new("Unit Commitment & CO2 Emissions Estimate").strong().color(p.ok));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Daily Gen", &format!("{:.1} MWh/day", v1.total_gen_mwh_day), p.accent);
                    kpi_chip(ui, "Fuel Cost", &format!("${:.0}/day", v1.fuel_cost_usd_day), p.warn);
                    kpi_chip(ui, "CO2 / day", &format!("{:.1} t/day", v1.co2_tonnes_day), p.text);
                    kpi_chip(ui, "CO2 / year", &format!("{:.0} t/yr", v1.co2_tonnes_yr), p.danger);
                });
                ui.add_space(6.0);
                if v1.diff_87.is_empty() {
                    ui.label(RichText::new("Differential Protection (87T): Not Applicable (no transformers in SLD).").color(p.warn));
                } else {
                    ui.label(RichText::new("Transformer Differential Protection (87T)").strong().color(p.accent_alt));
                    egui::Grid::new("d87_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Transformer", "I_HV (A)", "I_LV (A)", "Slope %", "Pickup (pu)", "Status"] {
                            ui.label(RichText::new(h).strong().color(p.text_muted));
                        }
                        ui.end_row();
                        for d in &v1.diff_87 {
                            ui.label(&d.transformer_name);
                            ui.monospace(format!("{:.1}", d.i_hv_a));
                            ui.monospace(format!("{:.1}", d.i_lv_a));
                            ui.monospace(format!("{:.0}%", d.slope_pct));
                            ui.monospace(format!("{:.2}", d.pickup_pu));
                            ui.label(RichText::new(&d.status).strong().color(p.ok));
                            ui.end_row();
                        }
                    });
                }
            }
        }

        ResultTab::Planning => {
            if let Some(pl) = &app.plan_result {
                ui.label(RichText::new("Data Center Site Screening").strong().color(p.accent));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Available", &format!("{:.1} MW", pl.dc_available_mw), p.ok);
                    kpi_chip(ui, "N-1 Firm", &format!("{:.1} MW", pl.dc_n1_firm_mw), p.accent);
                    kpi_chip(ui, "Score", &format!("{}/100 ({})", pl.dc_suitability_score, pl.dc_rating), p.ok);
                    kpi_chip(ui, "Est. PUE", &format!("{:.2}", pl.dc_pue_est), p.text);
                });
                ui.add_space(8.0);
                ui.label(RichText::new("BESS & Grid-Forming STATCOM (Supercapacitor) Sizing").strong().color(p.accent_alt));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "BESS Power", &format!("{:.2} MW", pl.bess_power_mw), p.accent);
                    kpi_chip(ui, "BESS Energy", &format!("{:.2} MWh", pl.bess_energy_mwh), p.accent);
                    kpi_chip(ui, "STATCOM", &format!("{:.2} MVA", pl.statcom_mva), p.warn);
                    kpi_chip(ui, "Supercap", &format!("{:.1} MJ", pl.supercap_mj), p.ok);
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Offshore Wind / Plant Export Availability").strong().color(p.phase_b));
                ui.horizontal_wrapped(|ui| {
                    kpi_chip(ui, "Export Cap", &format!("{:.1} MW", pl.export_capacity_mw), p.accent);
                    kpi_chip(ui, "Availability", &format!("{:.2}%", pl.export_availability_pct), p.ok);
                    kpi_chip(ui, "Curtailment", &format!("{:.1} MWh/yr", pl.curtailment_mwh_yr), p.warn);
                });
            }
        }

        ResultTab::Design => {
            if let Some(d) = &app.design_result {
                ui.label(RichText::new("CT Sizing & Knee-Point Check (5P20 / Class X)").strong().color(p.accent));
                egui::Grid::new("ct_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Bus", "Load (A)", "CT Ratio", "Fault (kA)", "Knee-Pt (V)", "Status"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for c in &d.ct_sizing {
                        ui.label(&c.bus_name); ui.monospace(format!("{:.1}", c.load_a));
                        ui.monospace(&c.ct_ratio); ui.monospace(format!("{:.2}", c.fault_ka));
                        ui.monospace(format!("{:.0} V", c.knee_point_v));
                        let col = if c.status.starts_with("OK") { p.ok } else { p.warn };
                        ui.label(RichText::new(&c.status).strong().color(col));
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Passive Harmonic Filter Design (IEEE 519 Single-Tuned)").strong().color(p.accent_alt));
                egui::Grid::new("hf_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Order", "Q (Mvar)", "C (uF)", "L (mH)", "R damp (ohm)"] {
                        ui.label(RichText::new(h).strong().color(p.text_muted));
                    }
                    ui.end_row();
                    for f in &d.harmonic_filters {
                        ui.monospace(format!("h = {}", f.tuned_order));
                        ui.monospace(format!("{:.2}", f.q_mvar));
                        ui.monospace(format!("{:.2}", f.c_uf));
                        ui.monospace(format!("{:.2}", f.l_mh));
                        ui.monospace(format!("{:.3}", f.r_damp_ohm));
                        ui.end_row();
                    }
                });
                if !d.distance_zones.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Distance Protection (21) Zones & Overhead Line Sag").strong().color(p.phase_b));
                    egui::Grid::new("dist_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Line", "Z_line (ohm)", "Z1 80%", "Z2 120%", "Z3 150%", "Sag (m)", "Tension (kN)"] {
                            ui.label(RichText::new(h).strong().color(p.text_muted));
                        }
                        ui.end_row();
                        for (z, sag) in d.distance_zones.iter().zip(d.line_sag.iter()) {
                            ui.label(&z.branch_name);
                            ui.monospace(format!("{:.2}", z.z_line_ohm));
                            ui.monospace(format!("{:.2}", z.z1_80_ohm));
                            ui.monospace(format!("{:.2}", z.z2_120_ohm));
                            ui.monospace(format!("{:.2}", z.z3_150_ohm));
                            ui.monospace(format!("{:.2}", sag.sag_m));
                            ui.monospace(format!("{:.1}", sag.tension_kn));
                            ui.end_row();
                        }
                    });
                }
            }
        }

        ResultTab::LoadList => {
            let mut total_kw = 0.0_f64;
            let mut total_kvar = 0.0_f64;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Connected Load List & Panel Schedule").strong().color(p.accent));
                if ui.small_button("Copy TSV for Excel").clicked() {
                    let mut tsv = String::from("Tag\tType\tBus\tkV\tP_kW\tQ_kvar\tS_kVA\tPF\n");
                    for l in &app.project.loads {
                        let kv = app.project.find_bus(l.bus_id).map(|b| b.nominal_kv).unwrap_or(0.4).max(0.1);
                        let kw = l.p_mw * 1000.0;
                        let kvar = l.q_mvar * 1000.0;
                        let kva = (kw * kw + kvar * kvar).sqrt();
                        let pf = if kva > 1e-3 { kw / kva } else { 1.0 };
                        tsv.push_str(&format!("{}\tStatic\t{}\t{kv:.2}\t{kw:.1}\t{kvar:.1}\t{kva:.1}\t{pf:.2}\n", l.name, app.project.bus_name(l.bus_id)));
                    }
                    for m in &app.project.motors {
                        let kv = app.project.find_bus(m.bus_id).map(|b| b.nominal_kv).unwrap_or(0.4).max(0.1);
                        let kw = m.input_mw() * 1000.0;
                        let kvar = m.input_mvar() * 1000.0;
                        let kva = (kw * kw + kvar * kvar).sqrt();
                        tsv.push_str(&format!("{}\tMotor\t{}\t{kv:.2}\t{kw:.1}\t{kvar:.1}\t{kva:.1}\t{:.2}\n", m.name, app.project.bus_name(m.bus_id), m.power_factor));
                    }
                    ui.ctx().copy_text(tsv);
                }
            });
            egui::Grid::new("load_list_tbl").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["Tag", "Type", "Bus", "kV", "P (kW)", "Q (kvar)", "S (kVA)", "PF", "I_FL (A)"] {
                    ui.label(RichText::new(h).strong().color(p.text_muted));
                }
                ui.end_row();
                for l in &app.project.loads {
                    let kv = app.project.find_bus(l.bus_id).map(|b| b.nominal_kv).unwrap_or(0.4).max(0.1);
                    let kw = l.p_mw * 1000.0;
                    let kvar = l.q_mvar * 1000.0;
                    let kva = (kw * kw + kvar * kvar).sqrt();
                    let pf = if kva > 1e-3 { kw / kva } else { 1.0 };
                    let i_a = kva / (3.0_f64.sqrt() * kv);
                    total_kw += kw; total_kvar += kvar;
                    ui.label(&l.name); ui.label("Static"); ui.label(app.project.bus_name(l.bus_id));
                    ui.monospace(format!("{kv:.2}")); ui.monospace(format!("{kw:.1}")); ui.monospace(format!("{kvar:.1}"));
                    ui.monospace(format!("{kva:.1}")); ui.monospace(format!("{pf:.2}")); ui.monospace(format!("{i_a:.1}"));
                    ui.end_row();
                }
                for m in &app.project.motors {
                    let kv = app.project.find_bus(m.bus_id).map(|b| b.nominal_kv).unwrap_or(0.4).max(0.1);
                    let kw = m.input_mw() * 1000.0;
                    let kvar = m.input_mvar() * 1000.0;
                    let kva = (kw * kw + kvar * kvar).sqrt();
                    let i_a = kva / (3.0_f64.sqrt() * kv);
                    total_kw += kw; total_kvar += kvar;
                    ui.label(&m.name); ui.label("Motor"); ui.label(app.project.bus_name(m.bus_id));
                    ui.monospace(format!("{kv:.2}")); ui.monospace(format!("{kw:.1}")); ui.monospace(format!("{kvar:.1}"));
                    ui.monospace(format!("{kva:.1}")); ui.monospace(format!("{:.2}", m.power_factor)); ui.monospace(format!("{i_a:.1}"));
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            let total_kva = (total_kw * total_kw + total_kvar * total_kvar).sqrt();
            ui.horizontal_wrapped(|ui| {
                kpi_chip(ui, "Total Connected P", &format!("{total_kw:.1} kW"), p.accent);
                kpi_chip(ui, "Total Q", &format!("{total_kvar:.1} kvar"), p.phase_b);
                kpi_chip(ui, "Total S", &format!("{total_kva:.1} kVA"), p.ok);
            });
        }

        ResultTab::Log => {
            if let Some(err) = &app.last_error {
                ui.label(RichText::new(format!("Error: {err}")).color(p.danger));
            }
            let issues = app.project.validate();
            if issues.is_empty() {
                ui.label(RichText::new("OK: Network validation passed with 0 issues.").color(p.ok));
            } else {
                for issue in issues {
                    ui.label(RichText::new(format!("WARN: {issue}")).color(p.warn));
                }
            }
            ui.add_space(6.0);
            for line in app.log_lines.iter().rev() {
                ui.monospace(RichText::new(line).small().color(p.text_muted));
            }
        }
    });
}

fn draw_study_dashboard_strip(app: &RustyPsaApp, ui: &mut Ui, p: crate::theme::Palette) {
    let cards: Vec<(&str, String, egui::Color32)> = match app.active_tab {
        ResultTab::LoadFlow => app.lf_result.as_ref().map(|lf| {
            let vmin = lf.buses.iter().map(|b| b.v_pu).fold(f64::MAX, f64::min);
            let vmax = lf.buses.iter().map(|b| b.v_pu).fold(0.0_f64, f64::max);
            let lmax = lf.branches.iter().map(|b| b.loading_pct).fold(0.0_f64, f64::max);
            vec![
                ("Status", if lf.converged { "CONVERGED" } else { "FAILED" }.into(), if lf.converged { p.ok } else { p.danger }),
                ("V Range", format!("{vmin:.3} – {vmax:.3} pu"), if vmin < app.project.settings.min_voltage_pu || vmax > app.project.settings.max_voltage_pu { p.danger } else { p.ok }),
                ("Max Loading", format!("{lmax:.1}%"), if lmax > 100.0 { p.danger } else if lmax > 85.0 { p.warn } else { p.accent }),
                ("Total Loss", format!("{:.3} MW", lf.total_loss_mw), p.text),
            ]
        }).unwrap_or_default(),
        ResultTab::ShortCircuit => app.sc_result.as_ref().map(|sc| {
            let max_ik = sc.buses.iter().map(|b| b.ik_3ph_ka).fold(0.0_f64, f64::max);
            let max_duty = sc.buses.iter().map(|b| b.duty_pct).fold(0.0_f64, f64::max);
            let fails = sc.buses.iter().filter(|b| !b.duty_pass).count();
            vec![
                ("Standard", format!("{:?}", sc.standard), p.accent),
                ("Max Ik\"", format!("{max_ik:.2} kA"), p.accent_alt),
                ("Max Duty", format!("{max_duty:.0}%"), if fails > 0 { p.danger } else { p.ok }),
                ("Failed Buses", format!("{fails}"), if fails > 0 { p.danger } else { p.ok }),
            ]
        }).unwrap_or_default(),
        ResultTab::ArcFlash => app.af_result.as_ref().map(|af| {
            let in_scope = af.buses.iter().filter(|b| b.in_ieee1584_scope).count();
            let max_e = af.buses.iter().filter(|b| b.in_ieee1584_scope).map(|b| b.incident_energy_cal_cm2).fold(0.0_f64, f64::max);
            let max_afb = af.buses.iter().filter(|b| b.in_ieee1584_scope).map(|b| b.arc_flash_boundary_mm).fold(0.0_f64, f64::max);
            vec![
                ("Method", "IEEE 1584-2018".into(), p.accent),
                ("In Scope", format!("{in_scope} / {} buses", af.buses.len()), p.text),
                ("Max Energy", format!("{max_e:.2} cal/cm²"), if max_e > 40.0 { p.danger } else if max_e > 12.0 { p.warn } else { p.ok }),
                ("Max AFB", format!("{max_afb:.0} mm"), p.accent_alt),
            ]
        }).unwrap_or_default(),
        ResultTab::Contingency => app.cont_result.as_ref().map(|c| {
            let sec = c.items.iter().filter(|i| i.severity == "SECURE").count();
            let crit = c.items.iter().filter(|i| i.severity == "CRITICAL" || i.severity == "COLLAPSE" || i.severity == "ISLANDED").count();
            vec![
                ("Cases", format!("{}", c.items.len()), p.accent),
                ("Secure", format!("{sec}"), p.ok),
                ("Critical", format!("{crit}"), if crit > 0 { p.danger } else { p.ok }),
            ]
        }).unwrap_or_default(),
        ResultTab::Tcc => app.tcc_result.as_ref().map(|t| {
            let mis = t.cti_checks.iter().filter(|c| c.status == "MISCOORD").count();
            vec![
                ("Relays", format!("{}", t.relays.len()), p.accent),
                ("CTI Pairs", format!("{}", t.cti_checks.len()), p.text),
                ("Miscoord", format!("{mis}"), if mis > 0 { p.danger } else { p.ok }),
            ]
        }).unwrap_or_default(),
        ResultTab::Grounding => app.gnd_result.as_ref().map(|g| {
            vec![
                ("Grid R", format!("{:.3} Ω", g.grid_resistance_ohm), p.accent),
                ("GPR", format!("{:.0} V", g.ground_potential_rise_v), p.accent_alt),
                ("Df (IEEE 80)", format!("{:.3}", g.decrement_factor_df), p.text),
                ("Status", if g.overall_safe { "SAFE" } else { "UNSAFE" }.into(), if g.overall_safe { p.ok } else { p.danger }),
            ]
        }).unwrap_or_default(),
        ResultTab::Harmonics => app.harm_result.as_ref().map(|h| {
            let max_thd = h.buses.iter().map(|b| b.thd_v_pct).fold(0.0_f64, f64::max);
            let fails = h.buses.iter().filter(|b| !b.compliant).count();
            vec![
                ("Max THD-V", format!("{max_thd:.2}%"), if fails > 0 { p.danger } else { p.ok }),
                ("Non-Compliant", format!("{fails} buses"), if fails > 0 { p.danger } else { p.ok }),
            ]
        }).unwrap_or_default(),
        ResultTab::CableSizing => app.cs_result.as_ref().map(|c| {
            let fails = c.cables.iter().filter(|x| !x.overall_pass).count();
            vec![
                ("Cables", format!("{}", c.cables.len()), p.accent),
                ("Pass", format!("{}", c.cables.len() - fails), p.ok),
                ("Fail", format!("{fails}"), if fails > 0 { p.danger } else { p.ok }),
            ]
        }).unwrap_or_default(),
        ResultTab::MotorStarting => app.ms_result.as_ref().map(|m| {
            let max_dip = m.motors.iter().map(|x| x.bus_voltage_dip_pct).fold(0.0_f64, f64::max);
            let fails = m.motors.iter().filter(|x| !x.pass_dip_limit).count();
            vec![
                ("Motors", format!("{}", m.motors.len()), p.accent),
                ("Max Dip", format!("{max_dip:.1}%"), if fails > 0 { p.danger } else { p.ok }),
                ("Status", if fails == 0 { "PASS" } else { "FAIL" }.into(), if fails == 0 { p.ok } else { p.danger }),
            ]
        }).unwrap_or_default(),
        _ => Vec::new(),
    };
    if cards.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::new(8.0, 4.0);
        for (lbl, val, col) in cards {
            egui::Frame::NONE
                .fill(p.bg_elevated)
                .stroke(egui::Stroke::new(1.0_f32, p.border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(lbl).size(9.5).color(p.text_muted));
                        ui.label(RichText::new(val).strong().color(col));
                    });
                });
        }
    });
}

fn kpi_chip(ui: &mut Ui, label: &str, value: &str, color: egui::Color32) {
    egui::Frame::NONE
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .stroke(egui::Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{label}:")).small().color(ui.visuals().weak_text_color()));
                ui.monospace(RichText::new(value).small().strong().color(color));
            });
        });
}
