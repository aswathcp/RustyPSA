use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use rustypsa_core::BranchKind;

use crate::{
    app::RustyPsaApp,
    sld_canvas::{Selection, ToolMode},
    theme::Palette,
};

pub fn draw_sidebar(app: &mut RustyPsaApp, ui: &mut Ui) {
    let p = app.theme.palette();

    ui.label(RichText::new("SLD TOOLS  •  CLICK OR DRAG").size(10.0).strong().color(p.text_muted));
    ui.add_space(4.0);

    let tools = [
        ToolMode::Select,
        ToolMode::AddBus,
        ToolMode::AddDcBus,
        ToolMode::ConnectLine,
        ToolMode::ConnectTransformer,
        ToolMode::ConnectCable,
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

    egui::Grid::new("tool_grid").num_columns(2).spacing([5.0, 5.0]).show(ui, |ui| {
        for (i, &tool) in tools.iter().enumerate() {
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
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    ui.label(RichText::new("PROJECT EXPLORER").size(10.0).strong().color(p.text_muted));
    ui.add_space(4.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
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
    });
}

fn draw_tool_card(ui: &mut Ui, tool: ToolMode, active: bool, p: Palette) -> egui::Response {
    let size = Vec2::new(98.0, 28.0);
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
