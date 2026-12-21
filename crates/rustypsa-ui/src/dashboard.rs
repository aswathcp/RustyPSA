use std::f32::consts::PI;

use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, Vec2};
use rustypsa_solver::{CrossCheckResult, NetworkHealth};

use crate::{sld_canvas::Selection, theme::Palette};

pub fn draw_score_gauge(ui: &mut Ui, score: u32, status: &str, subtitle: &str, p: Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(220.0), 92.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);

    let col = if score >= 90 { p.ok } else if score >= 75 { p.warn } else { p.danger };
    let cx = rect.min.x + 62.0;
    let cy = rect.min.y + 68.0;
    let r = 38.0_f32;
    let segs = 28;
    let bg_pts: Vec<Pos2> = (0..=segs).map(|i| {
        let a = PI - (i as f32 / segs as f32) * PI;
        Pos2::new(cx + a.cos() * r, cy - a.sin() * r)
    }).collect();
    painter.add(egui::Shape::line(bg_pts, Stroke::new(9.0_f32, p.border)));

    let frac = (score as f32 / 100.0).clamp(0.02, 1.0);
    let fg_pts: Vec<Pos2> = (0..=segs).map(|i| {
        let a = PI - (i as f32 / segs as f32) * PI * frac;
        Pos2::new(cx + a.cos() * r, cy - a.sin() * r)
    }).collect();
    painter.add(egui::Shape::line(fg_pts, Stroke::new(9.0_f32, col)));

    painter.text(Pos2::new(cx, cy - 16.0), Align2::CENTER_CENTER, format!("{score}"), FontId::proportional(21.0), p.text);
    painter.text(Pos2::new(cx, cy + 2.0), Align2::CENTER_CENTER, "/ 100", FontId::monospace(9.0), p.text_muted);

    painter.text(Pos2::new(rect.min.x + 120.0, rect.min.y + 20.0), Align2::LEFT_TOP, "STUDY STATUS", FontId::monospace(9.0), p.text_muted);
    painter.text(Pos2::new(rect.min.x + 120.0, rect.min.y + 38.0), Align2::LEFT_TOP, status, FontId::proportional(17.0), col);
    painter.text(Pos2::new(rect.min.x + 120.0, rect.min.y + 62.0), Align2::LEFT_TOP, subtitle, FontId::proportional(10.5), p.text_muted);
}

/// Freely MOVABLE Overall Network Health Dashboard with Individual Study Scorecard!
pub fn draw_health_window(
    ctx: &egui::Context,
    open: &mut bool,
    health: &NetworkHealth,
    total_gen_mw: f64,
    total_load_mw: f64,
    total_loss_mw: f64,
    selection: &mut Selection,
    p: Palette,
) {
    egui::Window::new("Network Health Dashboard")
        .open(open)
        .default_pos(Pos2::new(820.0, 58.0))
        .default_size([320.0, 540.0])
        .resizable(true)
        .movable(true)
        .show(ctx, |ui| {
            draw_score_gauge(
                ui,
                health.score,
                &health.status_label,
                &format!("Overall  •  {} buses  •  Drag title to move", health.total_buses),
                p,
            );
            ui.add_space(6.0);

            // Individual Study Scores mini-grid
            ui.label(RichText::new("INDIVIDUAL STUDY SCORES").small().strong().color(p.text_muted));
            egui::Grid::new("study_scores_mini").num_columns(2).spacing([6.0, 4.0]).show(ui, |ui| {
                score_chip(ui, "Load Flow", health.lf_score, p);
                score_chip(ui, "Short Circuit", health.sc_score, p);
                ui.end_row();
                score_chip(ui, "Arc Flash", health.af_score, p);
                score_chip(ui, "N-1 Security", health.cont_score, p);
                ui.end_row();
                score_chip(ui, "Harmonics", health.harm_score, p);
                score_chip(ui, "Grounding", health.gnd_score, p);
                ui.end_row();
                score_chip(ui, "P-V Stability", health.pv_score, p);
                score_chip(ui, "Transient", health.stab_score, p);
                ui.end_row();
            });

            ui.add_space(6.0);
            egui::Grid::new("dash_kpi_grid").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                kpi_card(ui, "TOTAL GEN", &format!("{total_gen_mw:.2} MW"), "Active supply", p.accent, p);
                kpi_card(ui, "TOTAL LOAD", &format!("{total_load_mw:.2} MW"), "Active demand", p.accent, p);
                ui.end_row();
                kpi_card(ui, "LOSSES", &format!("{total_loss_mw:.3} MW"), &format!("{:.2}% of gen", health.loss_pct_of_gen), p.ok, p);
                let v_col = if health.buses_in_band == health.total_buses { p.ok } else { p.danger };
                kpi_card(ui, "VOLTAGE RANGE", &format!("{:.2}-{:.2}", health.min_v_pu, health.max_v_pu), &format!("{}/{} in band", health.buses_in_band, health.total_buses), v_col, p);
                ui.end_row();
                kpi_card(ui, "MAX LOADING", &format!("{:.1}%", health.max_loading_pct), &health.max_loading_name, if health.max_loading_pct > 100.0 { p.danger } else { p.ok }, p);
                kpi_card(ui, "VIOLATIONS", &format!("{}", health.violation_count), &format!("{} crit • {} warn", health.critical_count, health.warning_count), if health.critical_count > 0 { p.danger } else { p.ok }, p);
                ui.end_row();
            });

            ui.add_space(6.0);
            ui.label(RichText::new("TOP LOADED (CLICK TO SELECT)").small().strong().color(p.text_muted));
            for (br_id, name, pct) in &health.top_loaded {
                ui.horizontal(|ui| {
                    if ui.link(format!("{:.12}", name)).clicked() { *selection = Selection::Branch(*br_id); }
                    let bar_w = ((pct / 120.0) * 90.0).clamp(8.0, 90.0) as f32;
                    let (br, _) = ui.allocate_exact_size(Vec2::new(92.0, 8.0), egui::Sense::hover());
                    ui.painter().rect_filled(br, 4.0_f32, p.border);
                    let col = if *pct > 100.0 { p.danger } else if *pct > 85.0 { p.warn } else { p.ok };
                    ui.painter().rect_filled(Rect::from_min_size(br.min, Vec2::new(bar_w, 8.0)), 4.0_f32, col);
                    ui.monospace(RichText::new(format!("{pct:.0}%")).small());
                });
            }
        });
}

/// Separate freely MOVABLE Short-Circuit Dashboard!
pub fn draw_sc_dashboard_window(
    ctx: &egui::Context,
    open: &mut bool,
    health: &NetworkHealth,
    selection: &mut Selection,
    p: Palette,
) {
    egui::Window::new("Short-Circuit Dashboard")
        .open(open)
        .default_pos(Pos2::new(470.0, 58.0))
        .default_size([310.0, 410.0])
        .resizable(true)
        .movable(true)
        .show(ctx, |ui| {
            draw_score_gauge(
                ui,
                health.sc_score,
                &health.sc_status_label,
                &format!("{} buses  •  IEC 60909 / IEEE C37", health.total_buses),
                p,
            );
            ui.add_space(6.0);
            egui::Grid::new("sc_dash_kpi").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                kpi_card(ui, "MAX IKSS", &format!("{:.2} kA", health.max_ik_ka), &health.max_ik_bus, p.danger, p);
                kpi_card(ui, "MIN IKSS", &format!("{:.2} kA", health.min_ik_ka), "Min fault bus", p.accent, p);
                ui.end_row();
                kpi_card(ui, "MAX IP PEAK", &format!("{:.2} kA", health.max_ip_ka), "Peak making", p.accent_alt, p);
                kpi_card(ui, "MAX IB ASYM", &format!("{:.2} kA", health.max_ib_asym_ka), "Contact parting", p.warn, p);
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.label(RichText::new("TOP FAULT LEVELS (CLICK TO SELECT)").small().strong().color(p.text_muted));
            let max_f = health.top_faults.first().map(|x| x.2).unwrap_or(1.0).max(0.1);
            for (bus_id, name, ik) in &health.top_faults {
                ui.horizontal(|ui| {
                    if ui.link(format!("{:.12}", name)).clicked() { *selection = Selection::Bus(*bus_id); }
                    let bar_w = ((ik / max_f) * 90.0).clamp(8.0, 90.0) as f32;
                    let (br, _) = ui.allocate_exact_size(Vec2::new(92.0, 8.0), egui::Sense::hover());
                    ui.painter().rect_filled(br, 4.0_f32, p.border);
                    ui.painter().rect_filled(Rect::from_min_size(br.min, Vec2::new(bar_w, 8.0)), 4.0_f32, p.danger);
                    ui.monospace(RichText::new(format!("{ik:.1} kA")).small());
                });
            }
        });
}

/// Separate freely MOVABLE Arc Flash Dashboard!
pub fn draw_af_dashboard_window(
    ctx: &egui::Context,
    open: &mut bool,
    health: &NetworkHealth,
    selection: &mut Selection,
    p: Palette,
) {
    egui::Window::new("Arc Flash Dashboard")
        .open(open)
        .default_pos(Pos2::new(260.0, 120.0))
        .default_size([310.0, 340.0])
        .resizable(true)
        .movable(true)
        .show(ctx, |ui| {
            draw_score_gauge(
                ui,
                health.af_score,
                &health.af_status_label,
                &format!("Max: {:.1} cal/cm² ({})", health.max_arc_energy_cal, health.max_arc_bus),
                p,
            );
            ui.add_space(8.0);
            ui.label(RichText::new("HIGHEST ARC ENERGY BUSES").small().strong().color(p.text_muted));
            let max_e = health.top_arc_flash.first().map(|x| x.2).unwrap_or(1.0).max(1.0);
            for (bus_id, name, e) in &health.top_arc_flash {
                ui.horizontal(|ui| {
                    if ui.link(format!("{:.12}", name)).clicked() { *selection = Selection::Bus(*bus_id); }
                    let bar_w = ((e / max_e) * 90.0).clamp(8.0, 90.0) as f32;
                    let (br, _) = ui.allocate_exact_size(Vec2::new(92.0, 8.0), egui::Sense::hover());
                    ui.painter().rect_filled(br, 4.0_f32, p.border);
                    let col = if *e > 40.0 { p.danger } else if *e > 8.0 { p.warn } else { p.ok };
                    ui.painter().rect_filled(Rect::from_min_size(br.min, Vec2::new(bar_w, 8.0)), 4.0_f32, col);
                    ui.monospace(RichText::new(format!("{e:.1}")).small());
                });
            }
        });
}

pub fn draw_crosscheck_window(
    ctx: &egui::Context,
    open: &mut bool,
    cc: &CrossCheckResult,
    p: Palette,
) {
    egui::Window::new("Solver Cross-Check (Newton-Raphson vs Gauss-Seidel)")
        .open(open)
        .default_pos(Pos2::new(360.0, 140.0))
        .default_size([620.0, 390.0])
        .resizable(true)
        .movable(true)
        .show(ctx, |ui| {
            let banner_col = if cc.matches { p.ok } else { p.danger };
            egui::Frame::NONE
                .fill(p.bg_elevated)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .stroke(Stroke::new(1.2_f32, banner_col))
                .show(ui, |ui| {
                    let msg = if cc.matches {
                        format!("MATCH  —  {}/{} buses within ±0.005 pu  (Max |ΔV| = {:.5} pu)", cc.within_tol_count, cc.buses_compared, cc.max_delta_v_pu)
                    } else {
                        format!("DIFFERS  —  {}/{} buses within ±0.005 pu  (Max |ΔV| = {:.4} pu at {})", cc.within_tol_count, cc.buses_compared, cc.max_delta_v_pu, cc.max_delta_v_bus)
                    };
                    ui.label(RichText::new(msg).strong().color(banner_col));
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                kpi_card(ui, "BUSES COMPARED", &format!("{}", cc.buses_compared), &format!("{} in ±0.005 pu", cc.within_tol_count), p.accent, p);
                kpi_card(ui, "MAX |ΔV|", &format!("{:.5} pu", cc.max_delta_v_pu), &cc.max_delta_v_bus, banner_col, p);
                kpi_card(ui, "MEAN |ΔV|", &format!("{:.5} pu", cc.mean_delta_v_pu), "Average parity", p.text, p);
                kpi_card(ui, "LOADING GAP", &format!("{:.2} pp", cc.max_loading_gap_pp), "Max branch diff", p.accent_alt, p);
            });

            ui.add_space(10.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(520.0), 185.0), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
            painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);

            let left_plot = Rect::from_min_max(rect.min + Vec2::new(36.0, 28.0), Pos2::new(rect.min.x + 230.0, rect.max.y - 26.0));
            painter.text(Pos2::new(left_plot.min.x, rect.min.y + 8.0), Align2::LEFT_TOP, "Bus Voltage Parity (NR vs GS)", FontId::proportional(11.0), p.text);
            painter.line_segment([left_plot.left_bottom(), left_plot.right_top()], Stroke::new(1.5_f32, p.ok));
            for bp in &cc.bus_parity {
                let tx = ((bp.v_gs_pu - 0.88) / 0.22).clamp(0.0, 1.0) as f32;
                let ty = ((bp.v_nr_pu - 0.88) / 0.22).clamp(0.0, 1.0) as f32;
                let pt = Pos2::new(left_plot.min.x + tx * left_plot.width(), left_plot.max.y - ty * left_plot.height());
                let dc = if bp.delta_v_pu.abs() <= 0.005 { p.ok } else { p.danger };
                painter.circle_filled(pt, 4.0_f32, dc);
            }

            let right_plot = Rect::from_min_max(Pos2::new(rect.min.x + 270.0, rect.min.y + 28.0), rect.max - Vec2::new(18.0, 26.0));
            painter.text(Pos2::new(right_plot.min.x, rect.min.y + 8.0), Align2::LEFT_TOP, "ΔV = NR − GS per Bus (pu)", FontId::proportional(11.0), p.text);
            let mid_y = right_plot.center().y;
            painter.line_segment([Pos2::new(right_plot.min.x, mid_y), Pos2::new(right_plot.max.x, mid_y)], Stroke::new(1.0_f32, p.border));
            if !cc.bus_parity.is_empty() {
                let scale = cc.bus_parity.iter().map(|b| b.delta_v_pu.abs()).fold(0.005_f64, f64::max) * 1.3;
                let slot = right_plot.width() / cc.bus_parity.len() as f32;
                let bw = (slot * 0.56).clamp(8.0, 32.0);
                for (i, bp) in cc.bus_parity.iter().enumerate() {
                    let cx = right_plot.min.x + slot * (i as f32 + 0.5);
                    let h = ((bp.delta_v_pu / scale).clamp(-1.0, 1.0) as f32) * (right_plot.height() * 0.44);
                    let col = if bp.delta_v_pu.abs() <= 0.005 { p.ok } else { p.danger };
                    let y0 = if h >= 0.0 { mid_y - h } else { mid_y };
                    painter.rect_filled(Rect::from_min_size(Pos2::new(cx - bw * 0.5, y0), Vec2::new(bw, h.abs().max(2.0))), 2.0_f32, col);
                }
            }
        });
}

fn score_chip(ui: &mut Ui, label: &str, score: u32, p: Palette) {
    let col = if score >= 90 { p.ok } else if score >= 75 { p.warn } else { p.danger };
    egui::Frame::NONE
        .fill(p.bg_elevated)
        .corner_radius(5.0)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .stroke(Stroke::new(1.0_f32, p.border))
        .show(ui, |ui| {
            ui.set_min_width(134.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).small().color(p.text_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.monospace(RichText::new(format!("{score}")).small().strong().color(col));
                });
            });
        });
}

fn kpi_card(ui: &mut Ui, label: &str, value: &str, sub: &str, val_col: Color32, p: Palette) {
    egui::Frame::NONE
        .fill(p.bg_elevated)
        .corner_radius(7.0)
        .inner_margin(egui::Margin::symmetric(9, 6))
        .stroke(Stroke::new(1.0_f32, p.border))
        .show(ui, |ui| {
            ui.set_min_width(132.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(9.0).strong().color(p.text_muted));
                ui.label(RichText::new(value).size(15.0).strong().color(val_col));
                let s: String = sub.chars().take(20).collect();
                ui.label(RichText::new(s).size(9.5).color(p.text_muted));
            });
        });
}
