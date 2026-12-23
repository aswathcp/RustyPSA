use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use rustypsa_core::BranchKind;

use crate::{
    app::RustyPsaApp,
    sld_canvas::{Selection, ToolMode},
    theme::Palette,
};

/// Compact horizontal SLD drawing toolbar with crisp IEEE/IEC vector-icon chips above the diagram.
pub fn draw_canvas_toolbar(app: &mut RustyPsaApp, ui: &mut Ui) {
    let p = app.theme.palette();
    let tools = [
        ToolMode::Select,
        ToolMode::AddBus,
        ToolMode::AddDcBus,
        ToolMode::ConnectLine,
        ToolMode::ConnectTransformer,
        ToolMode::ConnectCable,
        ToolMode::ConnectBreaker,
        ToolMode::ConnectSwitch,
        ToolMode::ConnectFuse,
        ToolMode::ConnectCoupler,
        ToolMode::AddGrid,
        ToolMode::AddGen,
        ToolMode::AddPv,
        ToolMode::AddBess,
        ToolMode::AddCap,
        ToolMode::AddLoad,
        ToolMode::AddMotor,
        ToolMode::AddRelay,
        ToolMode::Delete,
    ];
    egui::Frame::NONE
        .fill(p.bg_panel)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .stroke(Stroke::new(1.0_f32, p.border))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for tool in tools {
                    let active = app.canvas.tool == tool;
                    let resp = draw_tool_card(ui, tool, active, p);
                    if resp.clicked() {
                        app.canvas.set_tool(tool);
                    }
                    if resp.drag_started() {
                        app.canvas.set_tool(tool);
                        app.canvas.dragging_palette_tool = Some(tool);
                    }
                    resp.on_hover_text(tool.hint());
                }
                ui.separator();
                if ui.add(egui::Button::new(RichText::new("Fit").small().strong()).min_size(Vec2::new(36.0, 26.0))).clicked() {
                    app.request_fit = true;
                }
            });
        });
}

pub fn draw_sidebar(app: &mut RustyPsaApp, ui: &mut Ui) {
    let p = app.theme.palette();

    egui::ScrollArea::vertical().show(ui, |ui| {
        // Grouped Studies Navigator (Phase 4 layout) with live status badges
        egui::CollapsingHeader::new(RichText::new("STUDIES").strong().color(p.accent))
            .default_open(true)
            .show(ui, |ui| {
                use crate::app::ResultTab;
                let stale = app.results_stale;
                let badge = |present: bool, pass: bool| -> (&'static str, Color32) {
                    if !present {
                        ("N/R", p.text_muted)
                    } else if stale {
                        ("OUT", p.warn)
                    } else if pass {
                        ("PASS", p.ok)
                    } else {
                        ("FAIL", p.danger)
                    }
                };

                let lf_b = badge(
                    app.lf_result.is_some(),
                    app.lf_result.as_ref().map(|r| {
                        r.converged
                            && r.buses.iter().all(|b| matches!(b.violation, rustypsa_solver::VoltageViolation::Normal))
                            && r.branches.iter().all(|br| !br.overloaded)
                    }).unwrap_or(false),
                );
                let sc_b = badge(app.sc_result.is_some(), app.sc_result.as_ref().map(|s| s.buses.iter().all(|b| b.duty_pass)).unwrap_or(false));
                let af_b = match &app.af_result {
                    None => ("N/R", p.text_muted),
                    Some(_) if stale => ("OUT", p.warn),
                    Some(af) if af.buses.iter().any(|b| b.in_ieee1584_scope && b.incident_energy_cal_cm2 > 40.0) => ("FAIL", p.danger),
                    Some(af) if af.buses.iter().any(|b| b.in_ieee1584_scope && b.incident_energy_cal_cm2 > 12.0) => ("WARN", p.warn),
                    Some(_) => ("PASS", p.ok),
                };
                let tcc_b = match &app.tcc_result {
                    None => ("N/R", p.text_muted),
                    Some(_) if stale => ("OUT", p.warn),
                    Some(t) if t.cti_checks.iter().any(|c| c.status == "MISCOORD") => ("FAIL", p.danger),
                    Some(t) if t.cti_checks.iter().any(|c| c.status == "MARGINAL") => ("WARN", p.warn),
                    Some(_) => ("PASS", p.ok),
                };
                let harm_b = badge(app.harm_result.is_some(), app.harm_result.as_ref().map(|h| h.buses.iter().all(|b| b.compliant)).unwrap_or(false));
                let gnd_b = badge(app.gnd_result.is_some(), app.gnd_result.as_ref().map(|g| g.overall_safe).unwrap_or(false));
                let cont_b = badge(app.cont_result.is_some(), app.cont_result.as_ref().map(|c| c.items.iter().all(|i| i.severity == "SECURE")).unwrap_or(false));
                let stab_b = badge(app.stab_result.is_some(), app.stab_result.as_ref().map(|s| s.stable).unwrap_or(false));
                let cs_b = badge(app.cs_result.is_some(), app.cs_result.as_ref().map(|c| c.cables.iter().all(|x| x.overall_pass)).unwrap_or(false));
                let ms_b = badge(app.ms_result.is_some(), app.ms_result.as_ref().map(|m| m.motors.iter().all(|x| x.pass_dip_limit)).unwrap_or(false));

                let groups: &[(&str, &[(ResultTab, &str, (&str, Color32))])] = &[
                    ("Power Flow", &[
                        (ResultTab::LoadFlow, "Load Flow", lf_b),
                        (ResultTab::Contingency, "N-1 Security", cont_b),
                        (ResultTab::TimeSeries, "Time Series (24h)", if app.ts_result.is_some() { if stale { ("OUT", p.warn) } else { ("PASS", p.ok) } } else { ("N/R", p.text_muted) }),
                    ]),
                    ("Faults & Protection", &[
                        (ResultTab::ShortCircuit, "Short Circuit", sc_b),
                        (ResultTab::Tcc, "TCC / Relay", tcc_b),
                    ]),
                    ("Safety", &[
                        (ResultTab::ArcFlash, "Arc Flash (1584)", af_b),
                        (ResultTab::Grounding, "Grounding (80)", gnd_b),
                    ]),
                    ("Dynamics & PQ", &[
                        (ResultTab::Harmonics, "Harmonics (519)", harm_b),
                        (ResultTab::MotorStarting, "Motor Starting", ms_b),
                        (ResultTab::Stability, "Transient Stab.", stab_b),
                    ]),
                    ("Design", &[
                        (ResultTab::CableSizing, "Cable Sizing", cs_b),
                        (ResultTab::LoadList, "Load List", ("OK", p.text_muted)),
                    ]),
                ];

                for (grp_name, items) in groups {
                    ui.label(RichText::new(*grp_name).size(9.5).strong().color(p.text_muted));
                    for &(tab, label, (st_txt, st_col)) in *items {
                        let active = app.active_tab == tab;
                        ui.horizontal(|ui| {
                            let btn = egui::Button::new(
                                RichText::new(label).small().color(if active { p.accent_text } else { p.text }),
                            )
                            .fill(if active { p.accent } else { Color32::TRANSPARENT })
                            .min_size(Vec2::new(115.0, 18.0));
                            if ui.add(btn).clicked() {
                                app.active_tab = tab;
                                match tab {
                                    ResultTab::LoadFlow | ResultTab::Contingency | ResultTab::TimeSeries => {
                                        app.canvas.overlay = crate::sld_canvas::OverlayMode::LoadFlow;
                                    }
                                    ResultTab::ShortCircuit | ResultTab::Tcc | ResultTab::Grounding => {
                                        app.canvas.overlay = crate::sld_canvas::OverlayMode::ShortCircuit;
                                    }
                                    ResultTab::ArcFlash => {
                                        app.canvas.overlay = crate::sld_canvas::OverlayMode::ArcFlash;
                                    }
                                    _ => {}
                                }
                            }
                            ui.label(RichText::new(st_txt).size(9.0).strong().color(st_col));
                        });
                    }
                    ui.add_space(2.0);
                }

                // 1.9 / View menu: Experimental & Screening studies group shown when toggled ON
                if app.show_experimental_studies {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Experimental / Screening").size(9.5).strong().color(p.warn));
                    let exp_items: &[(ResultTab, &str)] = &[
                        (ResultTab::PvCurve, "P-V Curve"),
                        (ResultTab::Opf, "OPF Dispatch"),
                        (ResultTab::Eigenvalue, "Eigenvalues"),
                        (ResultTab::GridCode, "Grid Code (SCR)"),
                        (ResultTab::Planning, "Planning"),
                        (ResultTab::Design, "21 / CT / Filter"),
                        (ResultTab::DcPqRel, "DC / PQ / Rel"),
                        (ResultTab::Advanced, "WLS / MC / UFLS"),
                        (ResultTab::V1Extras, "87T / CO₂"),
                    ];
                    for &(tab, label) in exp_items {
                        let active = app.active_tab == tab;
                        ui.horizontal(|ui| {
                            let btn = egui::Button::new(
                                RichText::new(label).small().color(if active { p.accent_text } else { p.text_muted }),
                            )
                            .fill(if active { p.accent } else { Color32::TRANSPARENT })
                            .min_size(Vec2::new(115.0, 18.0));
                            if ui.add(btn).clicked() {
                                app.active_tab = tab;
                            }
                            ui.label(RichText::new("EXP").size(8.5).strong().color(p.warn));
                        });
                    }
                }
            });

        ui.separator();

        egui::CollapsingHeader::new(format!("Buses ({})", app.project.buses.len())).default_open(true).show(ui, |ui| {
            for b in &app.project.buses {
                let sel = app.selection == Selection::Bus(b.id);
                let col = if sel {
                    p.accent_text
                } else if b.system == rustypsa_core::BusSystem::DC {
                    p.accent_alt
                } else {
                    p.bus_voltage_color(b.nominal_kv)
                };
                let lbl = RichText::new(format!("[{}] {} ({} kV)", b.system.short(), b.name, b.nominal_kv)).color(col);
                let btn = if sel {
                    egui::Button::new(lbl.strong()).fill(p.accent)
                } else {
                    egui::Button::new(lbl).fill(Color32::TRANSPARENT)
                };
                if ui.add(btn).clicked() {
                    app.selection = Selection::Bus(b.id);
                    app.canvas.set_tool(ToolMode::Select);
                }
            }
        });

        egui::CollapsingHeader::new(format!("Branches ({})", app.project.branches.len())).default_open(true).show(ui, |ui| {
            for br in &app.project.branches {
                let sel = app.selection == Selection::Branch(br.id);
                let tag = match br.kind {
                    BranchKind::Line => "LN",
                    BranchKind::Transformer => "TX",
                    BranchKind::Cable => "CB",
                    BranchKind::Breaker => "BK",
                    BranchKind::Switch => "SW",
                    BranchKind::Fuse => "FU",
                    BranchKind::BusCoupler => "BC",
                };
                let text = format!("[{tag}] {}", br.name);
                let btn = if sel {
                    egui::Button::new(RichText::new(text).strong().color(p.accent_text)).fill(p.accent)
                } else {
                    egui::Button::new(RichText::new(text).color(p.text)).fill(Color32::TRANSPARENT)
                };
                if ui.add(btn).clicked() {
                    app.selection = Selection::Branch(br.id);
                    app.canvas.set_tool(ToolMode::Select);
                }
            }
        });

        egui::CollapsingHeader::new(format!("Generators / Grids ({})", app.project.generators.len())).default_open(false).show(ui, |ui| {
            for g in &app.project.generators {
                let sel = app.selection == Selection::Generator(g.id);
                let btn = if sel {
                    egui::Button::new(RichText::new(&g.name).strong().color(p.accent_text)).fill(p.accent)
                } else {
                    egui::Button::new(RichText::new(&g.name).color(p.text)).fill(Color32::TRANSPARENT)
                };
                if ui.add(btn).clicked() {
                    app.selection = Selection::Generator(g.id);
                    app.canvas.set_tool(ToolMode::Select);
                }
            }
        });

        egui::CollapsingHeader::new(format!("Loads ({})", app.project.loads.len())).default_open(false).show(ui, |ui| {
            for l in &app.project.loads {
                let sel = app.selection == Selection::Load(l.id);
                let txt = format!("{} ({:.1} MW)", l.name, l.p_mw);
                let btn = if sel {
                    egui::Button::new(RichText::new(txt).strong().color(p.accent_text)).fill(p.accent)
                } else {
                    egui::Button::new(RichText::new(txt).color(p.text)).fill(Color32::TRANSPARENT)
                };
                if ui.add(btn).clicked() {
                    app.selection = Selection::Load(l.id);
                    app.canvas.set_tool(ToolMode::Select);
                }
            }
        });

        egui::CollapsingHeader::new(format!("Motors ({})", app.project.motors.len())).default_open(false).show(ui, |ui| {
            for m in &app.project.motors {
                let sel = app.selection == Selection::Motor(m.id);
                let btn = if sel {
                    egui::Button::new(RichText::new(&m.name).strong().color(p.accent_text)).fill(p.accent)
                } else {
                    egui::Button::new(RichText::new(&m.name).color(p.text)).fill(Color32::TRANSPARENT)
                };
                if ui.add(btn).clicked() {
                    app.selection = Selection::Motor(m.id);
                    app.canvas.set_tool(ToolMode::Select);
                }
            }
        });

        egui::CollapsingHeader::new(format!("Relays ({})", app.project.relays.len())).default_open(false).show(ui, |ui| {
            for r in &app.project.relays {
                let sel = app.selection == Selection::Relay(r.id);
                let btn = if sel {
                    egui::Button::new(RichText::new(&r.name).strong().color(p.accent_text)).fill(p.accent)
                } else {
                    egui::Button::new(RichText::new(&r.name).color(p.text)).fill(Color32::TRANSPARENT)
                };
                if ui.add(btn).clicked() {
                    app.selection = Selection::Relay(r.id);
                    app.canvas.set_tool(ToolMode::Select);
                }
            }
        });

        let first_bus = app.project.buses.first().map(|b| b.id);
        let second_bus = app.project.buses.get(1).map(|b| b.id).or(first_bus);
        let third_bus = app.project.buses.get(2).map(|b| b.id).or(second_bus);
        let mut model_changed = false;

        egui::CollapsingHeader::new(format!("Solar PV ({})", app.project.solar_pvs.len())).default_open(false).show(ui, |ui| {
            if let Some(bid) = first_bus {
                if ui.small_button("+ Add Solar PV").clicked() {
                    let id = app.project.alloc_id();
                    let n = app.project.solar_pvs.len() + 1;
                    app.project.solar_pvs.push(rustypsa_core::SolarPv {
                        id, name: format!("PV-{n}"), bus_id: bid,
                        p_rated_mw: 1.0, p_set_mw: 0.8, q_set_mvar: 0.0,
                        inverter_kva: 1100.0, power_factor: 1.0, in_service: true,
                    });
                    model_changed = true;
                }
            }
            for pv in &mut app.project.solar_pvs {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&pv.name).small().color(p.accent));
                    model_changed |= ui.add(egui::DragValue::new(&mut pv.p_set_mw).range(0.0..=500.0).speed(0.1).suffix(" MW")).changed();
                });
            }
        });

        egui::CollapsingHeader::new(format!("Batteries ({})", app.project.batteries.len())).default_open(false).show(ui, |ui| {
            if let Some(bid) = first_bus {
                if ui.small_button("+ Add BESS").clicked() {
                    let id = app.project.alloc_id();
                    let n = app.project.batteries.len() + 1;
                    app.project.batteries.push(rustypsa_core::BatteryEss {
                        id, name: format!("BESS-{n}"), bus_id: bid,
                        p_rated_mw: 1.0, energy_mwh: 4.0, soc_pct: 80.0,
                        roundtrip_eff: 0.88, in_service: true,
                    });
                    model_changed = true;
                }
            }
            for bat in &mut app.project.batteries {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&bat.name).small().color(p.accent_alt));
                    model_changed |= ui.add(egui::DragValue::new(&mut bat.soc_pct).range(0.0..=100.0).speed(1.0).suffix("%")).changed();
                });
            }
        });

        egui::CollapsingHeader::new(format!("Converters ({})", app.project.converters.len())).default_open(false).show(ui, |ui| {
            if let (Some(fb), Some(tb)) = (first_bus, second_bus) {
                if ui.small_button("+ Add Rectifier").clicked() {
                    let id = app.project.alloc_id();
                    let n = app.project.converters.len() + 1;
                    app.project.converters.push(rustypsa_core::Converter {
                        id, name: format!("RECT-{n}"), kind: rustypsa_core::ConverterKind::Rectifier,
                        from_bus: fb, to_bus: tb, rated_mw: 0.5,
                        efficiency: 0.96, v_dc_set_pu: 1.0, in_service: true,
                    });
                    model_changed = true;
                }
            }
            for c in &mut app.project.converters {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&c.name).small().color(p.warn));
                    model_changed |= ui.add(egui::DragValue::new(&mut c.rated_mw).range(0.05..=200.0).speed(0.1).suffix(" MW")).changed();
                });
            }
        });

        if let (Some(b1), Some(b2), Some(b3)) = (first_bus, second_bus, third_bus) {
            if b1 != b2 && b2 != b3 && ui.small_button("+ Add 3-Winding Tx").clicked() {
                let n = app.project.branches.len() + 1;
                app.project.add_three_winding_transformer(format!("T3W-{n}"), b1, b2, b3, 0.12, 0.15, 0.09, 25.0, 15.0);
                model_changed = true;
            }
        }
        if model_changed {
            app.dirty = true;
            app.results_stale = true;
            app.needs_async_rerun = true;
        }
    });
}

fn draw_tool_card(ui: &mut Ui, tool: ToolMode, active: bool, p: Palette) -> egui::Response {
    let size = Vec2::new(72.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    let bg = if active {
        p.accent
    } else if resp.hovered() {
        p.border
    } else {
        p.bg_elevated
    };
    let fg = if active { p.accent_text } else { p.text };
    let border_col = if active || resp.hovered() { p.accent } else { p.border };

    painter.rect_filled(rect, 6.0_f32, bg);
    painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, border_col), egui::StrokeKind::Inside);

    // Mini IEEE/IEC vector symbol on the left
    let ic = Pos2::new(rect.min.x + 15.0, rect.center().y);
    let st = Stroke::new(1.6_f32, fg);
    match tool {
        ToolMode::Select => {
            let arrow = vec![
                ic + Vec2::new(-4.0, -6.0),
                ic + Vec2::new(-4.0, 6.0),
                ic + Vec2::new(0.0, 3.0),
                ic + Vec2::new(4.0, 5.0),
            ];
            painter.add(egui::Shape::convex_polygon(arrow, fg, Stroke::NONE));
        }
        ToolMode::AddBus => {
            painter.rect_filled(Rect::from_center_size(ic, Vec2::new(16.0, 4.5)), 1.5_f32, if active { fg } else { p.bus_mv });
        }
        ToolMode::AddDcBus => {
            painter.rect_filled(Rect::from_center_size(ic, Vec2::new(16.0, 4.5)), 1.5_f32, if active { fg } else { p.accent_alt });
            painter.text(ic + Vec2::new(0.0, -7.0), Align2::CENTER_CENTER, "DC", FontId::monospace(6.0), if active { fg } else { p.accent_alt });
        }
        ToolMode::AddPv => {
            painter.circle_stroke(ic, 5.5_f32, Stroke::new(1.4_f32, if active { fg } else { p.warn }));
            painter.text(ic, Align2::CENTER_CENTER, "PV", FontId::monospace(6.0), if active { fg } else { p.warn });
        }
        ToolMode::AddBess => {
            let r = Rect::from_center_size(ic, Vec2::new(13.0, 10.0));
            painter.rect_stroke(r, 1.5_f32, Stroke::new(1.4_f32, if active { fg } else { p.ok }), egui::StrokeKind::Inside);
            painter.line_segment([ic + Vec2::new(-3.0, 0.0), ic + Vec2::new(3.0, 0.0)], Stroke::new(1.4_f32, if active { fg } else { p.ok }));
        }
        ToolMode::AddCap => {
            painter.line_segment([ic + Vec2::new(-2.2, -5.5), ic + Vec2::new(-2.2, 5.5)], st);
            painter.line_segment([ic + Vec2::new(2.2, -5.5), ic + Vec2::new(2.2, 5.5)], st);
        }
        ToolMode::ConnectLine => {
            painter.line_segment([ic + Vec2::new(-7.0, 4.0), ic + Vec2::new(7.0, -4.0)], st);
            painter.circle_filled(ic + Vec2::new(-7.0, 4.0), 2.0_f32, fg);
            painter.circle_filled(ic + Vec2::new(7.0, -4.0), 2.0_f32, fg);
        }
        ToolMode::ConnectTransformer => {
            painter.circle_stroke(ic + Vec2::new(-3.2, 0.0), 4.8_f32, Stroke::new(1.5_f32, if active { fg } else { p.accent_alt }));
            painter.circle_stroke(ic + Vec2::new(3.2, 0.0), 4.8_f32, Stroke::new(1.5_f32, if active { fg } else { p.accent }));
        }
        ToolMode::ConnectCable => {
            painter.line_segment([ic + Vec2::new(-8.0, 0.0), ic + Vec2::new(8.0, 0.0)], st);
            painter.rect_filled(Rect::from_center_size(ic, Vec2::new(6.0, 4.0)), 1.0_f32, if active { fg } else { p.accent });
        }
        ToolMode::ConnectBreaker => {
            painter.line_segment([ic + Vec2::new(-8.0, 0.0), ic + Vec2::new(8.0, 0.0)], st);
            painter.rect_filled(Rect::from_center_size(ic, Vec2::splat(7.5)), 1.0_f32, if active { fg } else { p.danger });
        }
        ToolMode::ConnectSwitch => {
            painter.line_segment([ic + Vec2::new(-7.0, 2.0), ic + Vec2::new(5.0, -5.0)], st);
            painter.circle_filled(ic + Vec2::new(-7.0, 2.0), 1.8_f32, fg);
            painter.circle_filled(ic + Vec2::new(7.0, 2.0), 1.8_f32, fg);
        }
        ToolMode::ConnectFuse => {
            painter.line_segment([ic + Vec2::new(-8.0, 0.0), ic + Vec2::new(8.0, 0.0)], st);
            painter.rect_stroke(Rect::from_center_size(ic, Vec2::new(9.0, 5.0)), 1.0_f32, Stroke::new(1.4_f32, if active { fg } else { p.warn }), egui::StrokeKind::Inside);
        }
        ToolMode::ConnectCoupler => {
            painter.line_segment([ic + Vec2::new(-8.0, 0.0), ic + Vec2::new(8.0, 0.0)], st);
            painter.rect_stroke(Rect::from_center_size(ic, Vec2::splat(7.5)), 1.0_f32, Stroke::new(1.5_f32, if active { fg } else { p.ok }), egui::StrokeKind::Inside);
        }
        ToolMode::AddGrid => {
            let r = Rect::from_center_size(ic, Vec2::new(12.0, 12.0));
            painter.rect_stroke(r, 2.0_f32, Stroke::new(1.4_f32, if active { fg } else { p.accent_alt }), egui::StrokeKind::Inside);
            painter.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.1_f32, if active { fg } else { p.accent_alt }));
            painter.line_segment([r.right_top(), r.left_bottom()], Stroke::new(1.1_f32, if active { fg } else { p.accent_alt }));
        }
        ToolMode::AddGen => {
            painter.circle_stroke(ic, 6.5_f32, Stroke::new(1.5_f32, if active { fg } else { p.ok }));
            painter.text(ic, Align2::CENTER_CENTER, "~", FontId::proportional(11.0), if active { fg } else { p.ok });
        }
        ToolMode::AddLoad => {
            let tri = vec![ic + Vec2::new(-5.5, -4.5), ic + Vec2::new(5.5, -4.5), ic + Vec2::new(0.0, 5.5)];
            painter.add(egui::Shape::convex_polygon(tri, if active { fg } else { p.phase_b }, Stroke::NONE));
        }
        ToolMode::AddMotor => {
            painter.circle_stroke(ic, 6.5_f32, Stroke::new(1.5_f32, if active { fg } else { p.accent_alt }));
            painter.text(ic, Align2::CENTER_CENTER, "M", FontId::proportional(9.0), if active { fg } else { p.accent_alt });
        }
        ToolMode::AddRelay => {
            let r = Rect::from_center_size(ic, Vec2::new(13.0, 11.0));
            painter.rect_stroke(r, 2.0_f32, Stroke::new(1.4_f32, if active { fg } else { p.warn }), egui::StrokeKind::Inside);
            painter.text(ic, Align2::CENTER_CENTER, "51", FontId::monospace(7.0), if active { fg } else { p.warn });
        }
        ToolMode::Delete => {
            let dc = if active { fg } else { p.danger };
            painter.line_segment([ic + Vec2::new(-4.5, -4.5), ic + Vec2::new(4.5, 4.5)], Stroke::new(1.8_f32, dc));
            painter.line_segment([ic + Vec2::new(4.5, -4.5), ic + Vec2::new(-4.5, 4.5)], Stroke::new(1.8_f32, dc));
        }
    }

    let short = match tool {
        ToolMode::Select => "Select",
        ToolMode::AddBus => "AC Bus",
        ToolMode::AddDcBus => "DC Bus",
        ToolMode::ConnectLine => "Line",
        ToolMode::ConnectTransformer => "Xfmr",
        ToolMode::ConnectCable => "Cable",
        ToolMode::ConnectBreaker => "Breaker",
        ToolMode::ConnectSwitch => "Switch",
        ToolMode::ConnectFuse => "Fuse",
        ToolMode::ConnectCoupler => "Coupler",
        ToolMode::AddGrid => "Grid",
        ToolMode::AddGen => "Gen",
        ToolMode::AddPv => "PV",
        ToolMode::AddBess => "BESS",
        ToolMode::AddCap => "Cap",
        ToolMode::AddLoad => "Load",
        ToolMode::AddMotor => "Motor",
        ToolMode::AddRelay => "Relay",
        ToolMode::Delete => "Delete",
    };
    painter.text(Pos2::new(rect.min.x + 29.0, rect.center().y), Align2::LEFT_CENTER, short, FontId::proportional(11.5), fg);

    resp
}
