use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Ui, Vec2};
use rustypsa_solver::{
    ArcFlashResult, ContingencyResult, EigenvalueResult, GridCodeResult, GroundingResult,
    HarmonicsResult, HazardLevel, LoadFlowResult, MotorStartItem, PvCurveResult,
    ShortCircuitResult, StabilityResult, TccResult, TimeSeriesResult, VoltageViolation,
};

use crate::theme::Palette;

pub fn draw_voltage_profile_chart(ui: &mut Ui, lf: &LoadFlowResult, p: Palette, min_v: f64, max_v: f64) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.bg_elevated);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);

    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        "Bus Voltage Profile (pu)",
        FontId::proportional(12.0),
        p.text,
    );

    if lf.buses.is_empty() {
        return;
    }

    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 32.0), rect.max - Vec2::new(16.0, 28.0));
    let v_lo = 0.85_f64;
    let v_hi = 1.12_f64;
    let map_y = |v: f64| -> f32 {
        let t = ((v - v_lo) / (v_hi - v_lo)).clamp(0.0, 1.0) as f32;
        plot.max.y - t * plot.height()
    };

    // Grid & limit lines
    for &lvl in &[0.90, 0.95, 1.00, 1.05, 1.10] {
        let y = map_y(lvl);
        let is_lim = (lvl - min_v).abs() < 0.005 || (lvl - max_v).abs() < 0.005;
        let col = if is_lim { p.warn } else { p.border };
        painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], Stroke::new(1.0_f32, col));
        painter.text(
            Pos2::new(plot.min.x - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{lvl:.2}"),
            FontId::monospace(10.0),
            p.text_muted,
        );
    }

    let count = lf.buses.len().max(1);
    let slot_w = plot.width() / count as f32;
    let bar_w = (slot_w * 0.56).clamp(10.0, 44.0);

    for (i, b) in lf.buses.iter().enumerate() {
        let cx = plot.min.x + slot_w * (i as f32 + 0.5);
        let y_top = map_y(b.v_pu);
        let bar = Rect::from_min_max(Pos2::new(cx - bar_w * 0.5, y_top), Pos2::new(cx + bar_w * 0.5, plot.max.y));
        let col = match b.violation {
            VoltageViolation::Normal => p.accent,
            VoltageViolation::UnderVoltage => p.danger,
            VoltageViolation::OverVoltage => p.warn,
        };
        painter.rect_filled(bar, 3.0, col);
        painter.text(
            Pos2::new(cx, y_top - 4.0),
            Align2::CENTER_BOTTOM,
            format!("{:.3}", b.v_pu),
            FontId::monospace(9.5),
            p.text,
        );
        let short_name: String = b.bus_name.chars().take(10).collect();
        painter.text(
            Pos2::new(cx, plot.max.y + 8.0),
            Align2::CENTER_TOP,
            short_name,
            FontId::proportional(9.5),
            p.text_muted,
        );
    }
}

pub fn draw_short_circuit_chart(ui: &mut Ui, sc: &ShortCircuitResult, p: Palette) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.bg_elevated);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);

    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        "Fault Currents Comparison (kA):  3φ / SLG / LL",
        FontId::proportional(12.0),
        p.text,
    );

    if sc.buses.is_empty() {
        return;
    }

    let plot = Rect::from_min_max(rect.min + Vec2::new(48.0, 34.0), rect.max - Vec2::new(16.0, 28.0));
    let max_i = sc
        .buses
        .iter()
        .map(|b| b.ik_3ph_ka.max(b.ik_slg_ka).max(b.ik_ll_ka))
        .fold(1.0_f64, f64::max)
        * 1.15;

    let map_y = |v: f64| -> f32 {
        let t = (v / max_i).clamp(0.0, 1.0) as f32;
        plot.max.y - t * plot.height()
    };

    for step in 0..=4 {
        let v = max_i * (step as f64 / 4.0);
        let y = map_y(v);
        painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], Stroke::new(1.0_f32, p.border));
        painter.text(
            Pos2::new(plot.min.x - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{v:.1}"),
            FontId::monospace(9.5),
            p.text_muted,
        );
    }

    let count = sc.buses.len().max(1);
    let slot_w = plot.width() / count as f32;
    let group_w = (slot_w * 0.72).clamp(18.0, 66.0);
    let bw = group_w / 3.0 - 2.0;

    for (i, b) in sc.buses.iter().enumerate() {
        let cx = plot.min.x + slot_w * (i as f32 + 0.5);
        let vals = [(b.ik_3ph_ka, p.danger), (b.ik_slg_ka, p.warn), (b.ik_ll_ka, p.accent)];
        for (k, &(val, col)) in vals.iter().enumerate() {
            let x0 = cx - group_w * 0.5 + k as f32 * (bw + 2.0);
            let y_top = map_y(val);
            let bar = Rect::from_min_max(Pos2::new(x0, y_top), Pos2::new(x0 + bw, plot.max.y));
            painter.rect_filled(bar, 2.0, col);
        }
        let short_name: String = b.bus_name.chars().take(10).collect();
        painter.text(
            Pos2::new(cx, plot.max.y + 8.0),
            Align2::CENTER_TOP,
            short_name,
            FontId::proportional(9.5),
            p.text_muted,
        );
    }
}

pub fn draw_arc_flash_chart(ui: &mut Ui, af: &ArcFlashResult, p: Palette) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.bg_elevated);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);

    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        "Incident Energy (cal/cm²) — IEEE 1584-2018",
        FontId::proportional(12.0),
        p.text,
    );

    if af.buses.is_empty() {
        return;
    }

    let plot = Rect::from_min_max(rect.min + Vec2::new(48.0, 34.0), rect.max - Vec2::new(16.0, 28.0));
    let max_e = af
        .buses
        .iter()
        .map(|b| b.incident_energy_cal_cm2)
        .fold(8.0_f64, f64::max)
        .max(10.0)
        * 1.15;

    let map_y = |v: f64| -> f32 {
        let t = (v / max_e).clamp(0.0, 1.0) as f32;
        plot.max.y - t * plot.height()
    };

    for &(lvl, label) in &[(1.2, "1.2"), (4.0, "4"), (8.0, "8"), (40.0, "40")] {
        if lvl <= max_e {
            let y = map_y(lvl);
            let col = if lvl >= 40.0 { p.danger } else if lvl >= 8.0 { p.warn } else { p.border };
            painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], Stroke::new(1.0_f32, col));
            painter.text(
                Pos2::new(plot.min.x - 6.0, y),
                Align2::RIGHT_CENTER,
                label,
                FontId::monospace(9.5),
                p.text_muted,
            );
        }
    }

    let count = af.buses.len().max(1);
    let slot_w = plot.width() / count as f32;
    let bar_w = (slot_w * 0.56).clamp(10.0, 44.0);

    for (i, b) in af.buses.iter().enumerate() {
        let cx = plot.min.x + slot_w * (i as f32 + 0.5);
        let y_top = map_y(b.incident_energy_cal_cm2);
        let col = match b.hazard_level {
            HazardLevel::Safe => p.ok,
            HazardLevel::Low => p.accent,
            HazardLevel::Moderate => Color32::from_rgb(250, 204, 21),
            HazardLevel::High => Color32::from_rgb(249, 115, 22),
            HazardLevel::Extreme => p.danger,
        };
        let bar = Rect::from_min_max(Pos2::new(cx - bar_w * 0.5, y_top), Pos2::new(cx + bar_w * 0.5, plot.max.y));
        painter.rect_filled(bar, 3.0, col);
        painter.text(
            Pos2::new(cx, y_top - 4.0),
            Align2::CENTER_BOTTOM,
            format!("{:.1}", b.incident_energy_cal_cm2),
            FontId::monospace(9.5),
            p.text,
        );
        let short_name: String = b.bus_name.chars().take(10).collect();
        painter.text(
            Pos2::new(cx, plot.max.y + 8.0),
            Align2::CENTER_TOP,
            short_name,
            FontId::proportional(9.5),
            p.text_muted,
        );
    }
}

pub fn draw_motor_starting_curve(ui: &mut Ui, motor: &MotorStartItem, p: Palette) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.bg_elevated);
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);

    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        format!("DOL Start Profile: {}   (Cyan = Speed %, Amber = Bus Voltage pu)", motor.motor_name),
        FontId::proportional(11.5),
        p.text,
    );

    if motor.curve.len() < 2 {
        return;
    }

    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(18.0, 26.0));
    let t_max = motor.curve.last().map(|c| c.time_s).unwrap_or(1.0).max(0.1);

    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let y = plot.max.y - frac * plot.height();
        painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], Stroke::new(1.0_f32, p.border));
        painter.text(
            Pos2::new(plot.min.x - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", frac * 100.0),
            FontId::monospace(9.5),
            p.text_muted,
        );
    }

    let speed_pts: Vec<Pos2> = motor
        .curve
        .iter()
        .map(|pt| {
            let x = plot.min.x + (pt.time_s / t_max) as f32 * plot.width();
            let y = plot.max.y - (pt.speed_pct / 100.0).clamp(0.0, 1.0) as f32 * plot.height();
            Pos2::new(x, y)
        })
        .collect();

    let volt_pts: Vec<Pos2> = motor
        .curve
        .iter()
        .map(|pt| {
            let x = plot.min.x + (pt.time_s / t_max) as f32 * plot.width();
            let y = plot.max.y - pt.voltage_pu.clamp(0.0, 1.05) as f32 * plot.height();
            Pos2::new(x, y)
        })
        .collect();

    painter.add(egui::Shape::line(speed_pts, Stroke::new(2.2_f32, p.accent)));
    painter.add(egui::Shape::line(volt_pts, Stroke::new(2.2_f32, p.accent_alt)));

    painter.text(
        Pos2::new(plot.center().x, plot.max.y + 8.0),
        Align2::CENTER_TOP,
        format!("Time (0 → {t_max:.1} s)   |   Min V = {:.3} pu   |   t_acc ≈ {:.2} s", motor.terminal_voltage_pu, motor.accel_time_s),
        FontId::monospace(9.5),
        p.text_muted,
    );
}

pub fn draw_harmonics_chart(ui: &mut Ui, harm: &HarmonicsResult, p: Palette) {
    let height = 160.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(rect.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, "Voltage THD (%) vs IEEE 519 Limit", FontId::proportional(12.0), p.text);

    if harm.buses.is_empty() { return; }
    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(16.0, 26.0));
    let max_v = harm.buses.iter().map(|b| b.thd_v_pct.max(b.limit_thd_v_pct)).fold(5.0_f64, f64::max) * 1.2;
    let map_y = |v: f64| plot.max.y - (v / max_v).clamp(0.0, 1.0) as f32 * plot.height();

    let count = harm.buses.len().max(1);
    let slot_w = plot.width() / count as f32;
    let bar_w = (slot_w * 0.52).clamp(10.0, 42.0);
    for (i, b) in harm.buses.iter().enumerate() {
        let cx = plot.min.x + slot_w * (i as f32 + 0.5);
        let y_top = map_y(b.thd_v_pct);
        let col = if b.compliant { p.ok } else { p.danger };
        painter.rect_filled(Rect::from_min_max(Pos2::new(cx - bar_w * 0.5, y_top), Pos2::new(cx + bar_w * 0.5, plot.max.y)), 3.0_f32, col);
        let yl = map_y(b.limit_thd_v_pct);
        painter.line_segment([Pos2::new(cx - bar_w * 0.65, yl), Pos2::new(cx + bar_w * 0.65, yl)], Stroke::new(1.8_f32, p.warn));
        painter.text(Pos2::new(cx, y_top - 4.0), Align2::CENTER_BOTTOM, format!("{:.2}%", b.thd_v_pct), FontId::monospace(9.5), p.text);
        let sn: String = b.bus_name.chars().take(10).collect();
        painter.text(Pos2::new(cx, plot.max.y + 8.0), Align2::CENTER_TOP, sn, FontId::proportional(9.5), p.text_muted);
    }
}

pub fn draw_tcc_chart(ui: &mut Ui, tcc: &TccResult, p: Palette) {
    let height = 170.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(rect.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, "TCC Coordination Curves (Log-Log: Current A vs Trip Time s)", FontId::proportional(12.0), p.text);

    if tcc.relays.is_empty() { return; }
    let plot = Rect::from_min_max(rect.min + Vec2::new(48.0, 34.0), rect.max - Vec2::new(16.0, 26.0));
    let log_i_min = 2.0_f64; // 100 A
    let log_i_max = 4.6_f64; // ~40 kA
    let log_t_min = -1.7_f64; // 0.02 s
    let log_t_max = 2.0_f64; // 100 s

    for &t_tick in &[0.02, 0.1, 1.0, 10.0, 100.0] {
        let ty = ((t_tick as f64).log10() - log_t_min) / (log_t_max - log_t_min);
        let y = plot.max.y - ty as f32 * plot.height();
        painter.line_segment([Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], Stroke::new(1.0_f32, p.border));
        painter.text(Pos2::new(plot.min.x - 6.0, y), Align2::RIGHT_CENTER, format!("{t_tick}"), FontId::monospace(9.0), p.text_muted);
    }

    let colors = [p.accent, p.accent_alt, p.ok, p.phase_b, p.danger];
    for (idx, r) in tcc.relays.iter().enumerate() {
        let col = colors[idx % colors.len()];
        let pts: Vec<Pos2> = r.curve_points.iter().map(|pt| {
            let tx = ((pt.current_a.max(10.0).log10() - log_i_min) / (log_i_max - log_i_min)).clamp(0.0, 1.0);
            let ty = ((pt.time_s.max(0.02).log10() - log_t_min) / (log_t_max - log_t_min)).clamp(0.0, 1.0);
            Pos2::new(plot.min.x + tx as f32 * plot.width(), plot.max.y - ty as f32 * plot.height())
        }).collect();
        painter.add(egui::Shape::line(pts, Stroke::new(2.2_f32, col)));
    }
    painter.text(Pos2::new(plot.center().x, plot.max.y + 8.0), Align2::CENTER_TOP, "100 A  ←  Log Current  →  40,000 A", FontId::monospace(9.5), p.text_muted);
}

pub fn draw_stability_chart(ui: &mut Ui, stab: &StabilityResult, p: Palette) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    let col = if stab.stable { p.ok } else { p.danger };
    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        format!("Transient Rotor Angle δ(t) — {}  (Max = {:.1}°, t_clear = {:.3}s, Est. CCT = {:.3}s)", if stab.stable { "STABLE" } else { "UNSTABLE" }, stab.max_angle_deg, stab.fault_clearing_time_s, stab.critical_clearing_est_s),
        FontId::proportional(11.5),
        col,
    );

    if stab.points.len() < 2 { return; }
    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(16.0, 26.0));
    let t_max = stab.points.last().map(|pt| pt.time_s).unwrap_or(1.0).max(0.1);
    let pts: Vec<Pos2> = stab.points.iter().map(|pt| {
        let x = plot.min.x + (pt.time_s / t_max) as f32 * plot.width();
        let y = plot.max.y - ((pt.angle_deg + 20.0) / 220.0).clamp(0.0, 1.0) as f32 * plot.height();
        Pos2::new(x, y)
    }).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.2_f32, col)));
    painter.text(Pos2::new(plot.center().x, plot.max.y + 8.0), Align2::CENTER_TOP, format!("Time (0 → {t_max:.1} s)"), FontId::monospace(9.5), p.text_muted);
}

pub fn draw_grounding_chart(ui: &mut Ui, gnd: &GroundingResult, p: Palette) {
    let height = 135.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(rect.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, "IEEE 80 Touch & Step Voltage vs Tolerable Limits (V)", FontId::proportional(12.0), p.text);

    let max_v = gnd.tolerable_step_v.max(gnd.actual_step_v).max(gnd.tolerable_touch_v).max(gnd.actual_mesh_touch_v).max(100.0) * 1.15;
    let bars = [
        ("Actual Touch", gnd.actual_mesh_touch_v, if gnd.touch_safe { p.ok } else { p.danger }),
        ("Limit Touch", gnd.tolerable_touch_v, p.accent),
        ("Actual Step", gnd.actual_step_v, if gnd.step_safe { p.ok } else { p.danger }),
        ("Limit Step", gnd.tolerable_step_v, p.accent_alt),
    ];
    let plot_x0 = rect.min.x + 110.0;
    let plot_w = (rect.width() - 180.0).max(80.0);
    for (i, (label, val, col)) in bars.iter().enumerate() {
        let y = rect.min.y + 36.0 + i as f32 * 22.0;
        let w = (val / max_v).clamp(0.02, 1.0) as f32 * plot_w;
        painter.text(Pos2::new(rect.min.x + 100.0, y + 7.0), Align2::RIGHT_CENTER, *label, FontId::proportional(10.5), p.text_muted);
        painter.rect_filled(Rect::from_min_size(Pos2::new(plot_x0, y), Vec2::new(w, 14.0)), 3.0_f32, *col);
        painter.text(Pos2::new(plot_x0 + w + 8.0, y + 7.0), Align2::LEFT_CENTER, format!("{val:.0} V"), FontId::monospace(10.0), p.text);
    }
}

pub fn draw_pv_curve_chart(ui: &mut Ui, pv: &PvCurveResult, p: Palette) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        format!("Voltage Stability P-V Nose Curve  (Max λ = {:.2}x, Margin = {:.1} MW, Critical: {})", pv.max_loading_factor, pv.load_margin_mw, pv.critical_bus),
        FontId::proportional(11.5),
        p.text,
    );
    if pv.points.len() < 2 { return; }
    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(18.0, 26.0));
    let max_p = pv.points.iter().map(|x| x.total_load_mw).fold(1.0_f64, f64::max) * 1.05;
    let pts: Vec<Pos2> = pv.points.iter().map(|pt| {
        let x = plot.min.x + (pt.total_load_mw / max_p).clamp(0.0, 1.0) as f32 * plot.width();
        let y = plot.max.y - ((pt.min_voltage_pu - 0.5) / 0.6).clamp(0.0, 1.0) as f32 * plot.height();
        Pos2::new(x, y)
    }).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.4_f32, p.accent)));
    painter.text(Pos2::new(plot.center().x, plot.max.y + 8.0), Align2::CENTER_TOP, format!("Total Load (0 -> {max_p:.1} MW)"), FontId::monospace(9.5), p.text_muted);
}

pub fn draw_timeseries_chart(ui: &mut Ui, ts: &TimeSeriesResult, p: Palette) {
    let height = 165.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(
        rect.min + Vec2::new(12.0, 10.0),
        Align2::LEFT_TOP,
        format!("24-Hour Time Series  (Cyan = Load MW, Amber = Solar PV MW)  |  Peak: {:.2} MW  |  Energy: {:.1} MWh", ts.peak_load_mw, ts.energy_mwh),
        FontId::proportional(11.5),
        p.text,
    );
    if ts.points.len() < 2 { return; }
    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(18.0, 26.0));
    let max_mw = ts.peak_load_mw.max(1.0) * 1.15;
    let load_pts: Vec<Pos2> = ts.points.iter().map(|pt| {
        let x = plot.min.x + (pt.hour as f32 / 23.0) * plot.width();
        let y = plot.max.y - (pt.total_load_mw / max_mw).clamp(0.0, 1.0) as f32 * plot.height();
        Pos2::new(x, y)
    }).collect();
    let pv_pts: Vec<Pos2> = ts.points.iter().map(|pt| {
        let x = plot.min.x + (pt.hour as f32 / 23.0) * plot.width();
        let y = plot.max.y - (pt.pv_gen_mw / max_mw).clamp(0.0, 1.0) as f32 * plot.height();
        Pos2::new(x, y)
    }).collect();
    painter.add(egui::Shape::line(load_pts, Stroke::new(2.2_f32, p.accent)));
    painter.add(egui::Shape::line(pv_pts, Stroke::new(2.0_f32, p.accent_alt)));
    painter.text(Pos2::new(plot.center().x, plot.max.y + 8.0), Align2::CENTER_TOP, "Hour of Day (00:00 -> 23:00)", FontId::monospace(9.5), p.text_muted);
}

pub fn draw_contingency_chart(ui: &mut Ui, cont: &ContingencyResult, p: Palette) {
    let height = 140.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(rect.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, "N-1 Contingency Max Branch Loading (%)", FontId::proportional(11.5), p.text);
    if cont.items.is_empty() { return; }
    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(16.0, 24.0));
    let max_l = cont.items.iter().map(|i| i.max_branch_loading_pct).fold(100.0_f64, f64::max) * 1.1;
    let slot = plot.width() / cont.items.len() as f32;
    let bw = (slot * 0.56).clamp(12.0, 46.0);
    for (i, it) in cont.items.iter().enumerate() {
        let cx = plot.min.x + slot * (i as f32 + 0.5);
        let h = (it.max_branch_loading_pct / max_l).clamp(0.03, 1.0) as f32 * plot.height();
        let col = match it.severity.as_str() {
            "SECURE" => p.ok,
            "WARNING" => p.warn,
            _ => p.danger,
        };
        painter.rect_filled(Rect::from_min_max(Pos2::new(cx - bw * 0.5, plot.max.y - h), Pos2::new(cx + bw * 0.5, plot.max.y)), 3.0_f32, col);
        let sn: String = it.outage_branch_name.chars().take(10).collect();
        painter.text(Pos2::new(cx, plot.max.y + 6.0), Align2::CENTER_TOP, sn, FontId::proportional(9.0), p.text_muted);
    }
}

pub fn draw_eigenvalue_chart(ui: &mut Ui, eig: &EigenvalueResult, p: Palette) {
    let height = 155.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(rect.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, format!("Eigenvalue S-Plane  (Min Damping = {:.1}%)", eig.min_damping_pct), FontId::proportional(11.5), p.text);
    let plot = Rect::from_min_max(rect.min + Vec2::new(42.0, 34.0), rect.max - Vec2::new(24.0, 24.0));
    let x_zero = plot.min.x + plot.width() * 0.78;
    painter.line_segment([Pos2::new(x_zero, plot.min.y), Pos2::new(x_zero, plot.max.y)], Stroke::new(1.5_f32, p.danger));
    painter.line_segment([Pos2::new(plot.min.x, plot.center().y), Pos2::new(plot.max.x, plot.center().y)], Stroke::new(1.0_f32, p.border));
    for m in &eig.modes {
        let sx = (x_zero + (m.real_sigma as f32 / 1.0) * (plot.width() * 0.35)).clamp(plot.min.x + 8.0, plot.max.x - 8.0);
        let sy_off = (m.imag_omega as f32 / 14.0) * (plot.height() * 0.42);
        let col = if m.stable { p.ok } else { p.danger };
        painter.circle_filled(Pos2::new(sx, plot.center().y - sy_off), 4.5_f32, col);
        painter.circle_filled(Pos2::new(sx, plot.center().y + sy_off), 4.5_f32, col);
    }
    painter.text(Pos2::new(plot.center().x, plot.max.y + 6.0), Align2::CENTER_TOP, "Left Half-Plane (Stable)  <--  Re(λ) = 0  -->  Unstable", FontId::monospace(9.0), p.text_muted);
}

pub fn draw_grid_code_chart(ui: &mut Ui, gc: &GridCodeResult, p: Palette) {
    let height = 155.0;
    let width = ui.available_width().max(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0_f32, p.bg_elevated);
    painter.rect_stroke(rect, 8.0_f32, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    painter.text(rect.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, format!("Grid Code P-Q Envelope  |  SCR = {:.2}  ({})", gc.short_circuit_ratio_scr, gc.weak_grid_class), FontId::proportional(11.5), p.text);
    let plot = Rect::from_min_max(rect.min + Vec2::new(60.0, 34.0), rect.max - Vec2::new(60.0, 24.0));
    let pts: Vec<Pos2> = gc.pq_envelope.iter().map(|pt| {
        let x = plot.center().x + (pt.q_mvar_pu as f32 / 0.45) * (plot.width() * 0.45);
        let y = plot.max.y - (pt.p_mw_pu as f32 / 1.1) * plot.height();
        Pos2::new(x, y)
    }).collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.2_f32, p.accent)));
    painter.circle_filled(Pos2::new(plot.center().x, plot.max.y - 0.72 * plot.height()), 5.0_f32, p.ok);
    painter.text(Pos2::new(plot.center().x, plot.max.y + 6.0), Align2::CENTER_TOP, "Q/Pmax (Lagging -0.33  <-  0  ->  +0.33 Leading)", FontId::monospace(9.0), p.text_muted);
}
