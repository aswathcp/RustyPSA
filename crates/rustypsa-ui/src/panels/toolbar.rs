use egui::{RichText, Ui};
use rustypsa_core::{LoadFlowMethod, Standard, APP_NAME, APP_VERSION};

use crate::{
    app::{ResultTab, RustyPsaApp},
    sld_canvas::OverlayMode,
    theme::ThemeKind,
};

/// Modern 2-row CAD/IDE top header that NEVER overflows at any window width (1024px+).
/// Row 1: Brand + grouped menus (File, Edit, Studies, Reports, Dashboards, View, Help) + right-aligned Theme picker.
/// Row 2: Compact quick-action ribbon (Save, Undo/Redo, Standard/Method, Run All, Params, Canvas View).
pub fn draw_toolbar(app: &mut RustyPsaApp, ui: &mut Ui) {
    let p = app.theme.palette();

    // === ROW 1: Menu Bar ===
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        if let Some(tex) = &app.icon_texture {
            ui.image((tex.id(), egui::vec2(18.0, 18.0)));
        }
        let dirty_mark = if app.dirty { "*" } else { "" };
        ui.label(RichText::new(format!("{APP_NAME}{dirty_mark}")).strong().size(13.5).color(p.text));
        ui.label(RichText::new(format!("v{APP_VERSION}")).size(10.0).color(p.text_muted));

        ui.separator();

        ui.menu_button("File", |ui| {
            if ui.button("New Blank Project...").clicked() { app.new_dialog.open = true; ui.close_menu(); }
            if ui.button("Open Project (.rpsa)...").clicked() { app.open_project_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Save Project (Ctrl+S)").clicked() { app.save_project(ui.ctx(), false); ui.close_menu(); }
            if ui.button("Save Project As...").clicked() { app.save_project(ui.ctx(), true); ui.close_menu(); }
            if ui.button("Import OpenDSS (.dss)...").clicked() { app.import_opendss_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Import MATPOWER (.m)...").clicked() { app.import_matpower_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Import pandapower (.json)...").clicked() { app.import_pandapower_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Import Spreadsheet (.csv)...").clicked() { app.import_csv_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Export OpenDSS (.dss)...").clicked() { app.export_opendss_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Export CIM16 XML (.xml)...").clicked() { app.export_cim_dialog(ui.ctx()); ui.close_menu(); }
            ui.separator();
            ui.label(RichText::new("TEMPLATES").small().strong().color(p.text_muted));
            if ui.button("Industrial Plant (132/11/0.4 kV)").clicked() { app.load_preset(0); ui.close_menu(); }
            if ui.button("Industrial Plant (110/6/0.4 kV Motors)").clicked() { app.load_preset(5); ui.close_menu(); }
            if ui.button("IEEE 9-Bus (WSCC 230 kV)").clicked() { app.load_preset(1); ui.close_menu(); }
            if ui.button("IEEE 14-Bus Benchmark").clicked() { app.load_preset(2); ui.close_menu(); }
            if ui.button("IEEE 30-Bus Benchmark").clicked() { app.load_preset(3); ui.close_menu(); }
            if ui.button("IEEE 5-Bus Benchmark").clicked() { app.load_preset(4); ui.close_menu(); }
        });

        ui.menu_button("Edit", |ui| {
            if ui.add_enabled(!app.undo_stack.is_empty(), egui::Button::new("Undo (Ctrl+Z)")).clicked() { app.undo(); ui.close_menu(); }
            if ui.add_enabled(!app.redo_stack.is_empty(), egui::Button::new("Redo (Ctrl+Y)")).clicked() { app.redo(); ui.close_menu(); }
            ui.separator();
            if ui.button("Duplicate Selected (Ctrl+D)").clicked() { app.duplicate_selection(); ui.close_menu(); }
            if ui.button("Delete Selected (Del)").clicked() { app.delete_selection(); ui.close_menu(); }
            if ui.button("Equipment Library (IEC/ANSI)...").clicked() { app.library_open = true; ui.close_menu(); }
            if ui.button("Calculation Parameters...").clicked() { app.params_dialog_open = true; ui.close_menu(); }
        });

        ui.menu_button("Studies", |ui| {
            ui.label(RichText::new("POWER FLOW").small().strong().color(p.text_muted));
            if ui.button("Load Flow (NR / GS)").clicked() { app.active_tab = ResultTab::LoadFlow; ui.close_menu(); }
            if ui.button("Contingency Analysis (N-1)").clicked() { app.active_tab = ResultTab::Contingency; ui.close_menu(); }
            if ui.button("Time Series Simulation (24h)").clicked() { app.active_tab = ResultTab::TimeSeries; ui.close_menu(); }
            if ui.button("Optimal Power Flow (OPF)").clicked() { app.active_tab = ResultTab::Opf; ui.close_menu(); }
            ui.separator();
            ui.label(RichText::new("SHORT CIRCUIT & PROTECTION").small().strong().color(p.text_muted));
            if ui.button("Short Circuit & Breaker Duty").clicked() { app.active_tab = ResultTab::ShortCircuit; ui.close_menu(); }
            if ui.button("Protection / TCC & Distance (21)").clicked() { app.active_tab = ResultTab::Tcc; ui.close_menu(); }
            if ui.button("Arc Flash (IEEE 1584-2018)").clicked() { app.active_tab = ResultTab::ArcFlash; ui.close_menu(); }
            ui.separator();
            ui.label(RichText::new("STABILITY & DYNAMICS").small().strong().color(p.text_muted));
            if ui.button("Voltage Stability (P-V Curve)").clicked() { app.active_tab = ResultTab::PvCurve; ui.close_menu(); }
            if ui.button("Motor Starting").clicked() { app.active_tab = ResultTab::MotorStarting; ui.close_menu(); }
            if ui.button("Transient Stability (RK4)").clicked() { app.active_tab = ResultTab::Stability; ui.close_menu(); }
            if ui.button("Eigenvalue Analysis").clicked() { app.active_tab = ResultTab::Eigenvalue; ui.close_menu(); }
            ui.separator();
            ui.label(RichText::new("PQ, DESIGN & PLANNING").small().strong().color(p.text_muted));
            if ui.button("Grid Code & Weak Grid (SCR)").clicked() { app.active_tab = ResultTab::GridCode; ui.close_menu(); }
            if ui.button("Harmonics & Filter Design").clicked() { app.active_tab = ResultTab::Harmonics; ui.close_menu(); }
            if ui.button("Cable Sizing (IEC 60364)").clicked() { app.active_tab = ResultTab::CableSizing; ui.close_menu(); }
            if ui.button("Line Constants / Sag & CT Sizing").clicked() { app.active_tab = ResultTab::Design; ui.close_menu(); }
            if ui.button("Grounding Grid (IEEE 80)").clicked() { app.active_tab = ResultTab::Grounding; ui.close_menu(); }
            if ui.button("DC / Lightning / PQ / Reliability").clicked() { app.active_tab = ResultTab::DcPqRel; ui.close_menu(); }
            if ui.button("WLS / Monte Carlo / Hosting / UFLS").clicked() { app.active_tab = ResultTab::Advanced; ui.close_menu(); }
            if ui.button("Planning (DC / BESS / Export)").clicked() { app.active_tab = ResultTab::Planning; ui.close_menu(); }
            if ui.button("Load List & Panel Schedule").clicked() { app.active_tab = ResultTab::LoadList; ui.close_menu(); }
        });

        ui.menu_button("Reports", |ui| {
            if ui.button("Export Excel Report (.xlsx)...").clicked() { app.export_excel_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Export Modern PDF Report (.pdf)...").clicked() { app.export_pdf_dialog(ui.ctx()); ui.close_menu(); }
            if ui.button("Export Arc Flash Labels (.pdf)...").on_hover_text("Requires manual engineer review & sign-off before exporting NFPA 70E single-basis labels.").clicked() {
                app.af_label_review_open = true;
                ui.close_menu();
            }
            if ui.button("Export Bus Table (.csv)...").clicked() { app.export_csv_dialog(ui.ctx()); ui.close_menu(); }
        });

        ui.menu_button("Dashboards", |ui| {
            ui.checkbox(&mut app.health_dashboard_open, "Network Health (Overall + Scores)");
            ui.checkbox(&mut app.sc_dashboard_open, "Short-Circuit Dashboard");
            ui.checkbox(&mut app.af_dashboard_open, "Arc Flash Dashboard");
            ui.checkbox(&mut app.crosscheck_open, "Solver Cross-Check (NR vs GS)");
        });

        ui.menu_button("View", |ui| {
            if ui.button("Fit SLD to Screen").clicked() { app.request_fit = true; ui.close_menu(); }
            if ui.button("Auto Layout (HV -> MV -> LV)").clicked() { app.auto_layout(); ui.close_menu(); }
            if ui.button("Align Buses Horizontally").clicked() { app.align_buses_horizontal(); ui.close_menu(); }
            if ui.button("Align Buses Vertically").clicked() { app.align_buses_vertical(); ui.close_menu(); }
            ui.checkbox(&mut app.canvas.snap_to_grid, "Snap to Grid");
            ui.checkbox(&mut app.canvas.show_grid, "Show Dot Grid");
            ui.checkbox(&mut app.canvas.animate_flow, "Animate Power Flow");
            ui.separator();
            ui.checkbox(&mut app.show_experimental_studies, "Show Experimental / Screening Studies");
        });

        ui.menu_button("Help", |ui| {
            if ui.button("Check for Updates...").clicked() { app.check_for_updates(ui.ctx()); ui.close_menu(); }
            if ui.button("Replay Startup Animation").clicked() { app.splash.replay(); ui.close_menu(); }
            ui.separator();
            ui.label(format!("{APP_NAME} v{APP_VERSION}"));
            ui.label("Pure Rust • MIT OR Apache-2.0");
        });

        // Right-aligned Theme switcher + project badge (never clips!)
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt("theme_combo")
                .selected_text(app.theme.name())
                .width(126.0)
                .show_ui(ui, |ui| {
                    for &t in ThemeKind::ALL {
                        if ui.selectable_value(&mut app.theme, t, t.name()).changed() {
                            app.theme.apply(ui.ctx());
                        }
                    }
                });
            let short_proj: String = app.project.name.chars().take(28).collect();
            ui.label(RichText::new(short_proj).small().color(p.text_muted));
        });
    });

    ui.add_space(3.0);
    ui.separator();
    ui.add_space(2.0);

    // === ROW 2: Sleek Action Ribbon ===
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;

        if ui.small_button("New").clicked() { app.new_dialog.open = true; }
        if ui.small_button("Open").clicked() { app.open_project_dialog(ui.ctx()); }
        if ui.small_button("Save").clicked() { app.save_project(ui.ctx(), false); }
        ui.separator();

        if ui.add_enabled(!app.undo_stack.is_empty(), egui::Button::new("Undo").small()).clicked() { app.undo(); }
        if ui.add_enabled(!app.redo_stack.is_empty(), egui::Button::new("Redo").small()).clicked() { app.redo(); }
        ui.separator();

        egui::ComboBox::from_id_salt("std_combo")
            .selected_text(match app.project.settings.standard { Standard::IEC => "IEC", Standard::IEEE => "IEEE" })
            .width(56.0)
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut app.project.settings.standard, Standard::IEC, Standard::IEC.label()).changed() { app.run_all_analyses(); }
                if ui.selectable_value(&mut app.project.settings.standard, Standard::IEEE, Standard::IEEE.label()).changed() { app.run_all_analyses(); }
            });

        egui::ComboBox::from_id_salt("lf_method_combo")
            .selected_text(match app.project.settings.load_flow_method { LoadFlowMethod::NewtonRaphson => "NR", LoadFlowMethod::GaussSeidel => "GS" })
            .width(48.0)
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut app.project.settings.load_flow_method, LoadFlowMethod::NewtonRaphson, LoadFlowMethod::NewtonRaphson.label()).changed() { app.run_all_analyses(); }
                if ui.selectable_value(&mut app.project.settings.load_flow_method, LoadFlowMethod::GaussSeidel, LoadFlowMethod::GaussSeidel.label()).changed() { app.run_all_analyses(); }
            });

        let run_btn = egui::Button::new(RichText::new(if app.running_analyses { "Running..." } else { "Run All" }).strong().color(p.accent_text)).fill(p.accent).small();
        if ui.add_enabled(!app.running_analyses, run_btn).on_hover_text("Run all analysis engines asynchronously in background").clicked() {
            app.start_analyses_async(ui.ctx());
        }
        if app.running_analyses {
            ui.spinner();
            ui.ctx().request_repaint();
        } else if app.results_stale {
            ui.label(RichText::new("Out of date").small().strong().color(p.warn));
        }
        if ui.small_button("Params").on_hover_text("Configure study parameters").clicked() { app.params_dialog_open = true; }
        if ui.small_button("Library").on_hover_text("Verified IEC/ANSI equipment library").clicked() { app.library_open = !app.library_open; }

        ui.separator();

        egui::ComboBox::from_id_salt("overlay_combo")
            .selected_text(format!("Overlay: {}", app.canvas.overlay.label()))
            .width(126.0)
            .show_ui(ui, |ui| {
                for mode in [OverlayMode::LoadFlow, OverlayMode::ShortCircuit, OverlayMode::ArcFlash, OverlayMode::Topology] {
                    ui.selectable_value(&mut app.canvas.overlay, mode, mode.label());
                }
            });
        ui.checkbox(&mut app.canvas.snap_to_grid, "Snap");
        ui.checkbox(&mut app.canvas.animate_flow, "Flow");
        if ui.small_button("Auto Layout").clicked() { app.auto_layout(); }
        if ui.small_button("Fit").clicked() { app.request_fit = true; }
    });
}
