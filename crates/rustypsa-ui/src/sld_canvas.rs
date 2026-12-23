use std::collections::HashMap;

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use rustypsa_core::{
    Branch, BranchKind, BusSystem, BusType, CableSpec, ElementId, Generator, Load, Motor, Project,
    ProtectiveDevice, RelayCurve,
};
use rustypsa_solver::{
    ArcFlashResult, HazardLevel, LoadFlowResult, ShortCircuitResult, VoltageViolation,
};

use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    None,
    Bus(ElementId),
    Branch(ElementId),
    Generator(ElementId),
    Load(ElementId),
    Motor(ElementId),
    Relay(ElementId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    Select,
    AddBus,
    AddDcBus,
    ConnectLine,
    ConnectTransformer,
    ConnectCable,
    ConnectBreaker,
    ConnectSwitch,
    ConnectFuse,
    ConnectCoupler,
    AddGrid,
    AddGen,
    AddPv,
    AddBess,
    AddCap,
    AddLoad,
    AddMotor,
    AddRelay,
    Delete,
}

impl ToolMode {
    pub fn label(self) -> &'static str {
        match self {
            ToolMode::Select => "Select",
            ToolMode::AddBus => "+ AC Bus",
            ToolMode::AddDcBus => "+ DC Bus",
            ToolMode::ConnectLine => "Line",
            ToolMode::ConnectTransformer => "Xfmr",
            ToolMode::ConnectCable => "Cable",
            ToolMode::ConnectBreaker => "Breaker",
            ToolMode::ConnectSwitch => "Switch",
            ToolMode::ConnectFuse => "Fuse",
            ToolMode::ConnectCoupler => "Coupler",
            ToolMode::AddGrid => "+ Grid",
            ToolMode::AddGen => "+ Gen",
            ToolMode::AddPv => "+ PV",
            ToolMode::AddBess => "+ BESS",
            ToolMode::AddCap => "+ Cap",
            ToolMode::AddLoad => "+ Load",
            ToolMode::AddMotor => "+ Motor",
            ToolMode::AddRelay => "+ Relay",
            ToolMode::Delete => "Delete",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            ToolMode::Select => "Click element to inspect • Drag bus to move • Scroll to zoom",
            ToolMode::AddBus => "Click canvas to place a new AC Bus (Esc to cancel)",
            ToolMode::AddDcBus => "Click canvas to place a new DC Bus (IEC 61660)",
            ToolMode::ConnectLine => "Click FROM bus, then click TO bus to connect an Overhead Line",
            ToolMode::ConnectTransformer => "Click FROM (HV) bus, then click TO (LV) bus to add a Transformer",
            ToolMode::ConnectCable => "Click FROM bus, then click TO bus to connect a Cable",
            ToolMode::ConnectBreaker => "Click FROM bus, then click TO bus to connect a Circuit Breaker (CB)",
            ToolMode::ConnectSwitch => "Click FROM bus, then click TO bus to connect an Isolator / Switch",
            ToolMode::ConnectFuse => "Click FROM bus, then click TO bus to connect a Fuse",
            ToolMode::ConnectCoupler => "Click FROM bus, then click TO bus to connect a Bus Coupler / Tie Breaker",
            ToolMode::AddGen => "Click a Bus to attach a Synchronous Generator",
            ToolMode::AddGrid => "Click a Bus to attach a Utility Grid source",
            ToolMode::AddPv => "Click a Bus to attach a Solar PV Inverter source",
            ToolMode::AddBess => "Click a Bus to attach a Battery Energy Storage System (BESS)",
            ToolMode::AddCap => "Click a Bus to add a Shunt Capacitor Bank (+2 Mvar)",
            ToolMode::AddLoad => "Click a Bus to attach a Static Load",
            ToolMode::AddMotor => "Click a Bus to attach an Induction Motor",
            ToolMode::AddRelay => "Click a Bus to attach a Protective Relay (50/51)",
            ToolMode::Delete => "Click any Bus, Branch, or attached element to delete it",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    LoadFlow,
    ShortCircuit,
    ArcFlash,
    Topology,
}

impl OverlayMode {
    pub fn label(self) -> &'static str {
        match self {
            OverlayMode::LoadFlow => "Load Flow",
            OverlayMode::ShortCircuit => "Short Circuit",
            OverlayMode::ArcFlash => "Arc Flash",
            OverlayMode::Topology => "Topology",
        }
    }
}

pub struct SldCanvas {
    pub pan: Vec2,
    pub zoom: f32,
    pub dragging_bus: Option<ElementId>,
    pub dragging_palette_tool: Option<ToolMode>,
    pub overlay: OverlayMode,
    pub tool: ToolMode,
    pub pending_from_bus: Option<ElementId>,
    pub animate_flow: bool,
    pub show_grid: bool,
    pub snap_to_grid: bool,
    pub multi_selected_buses: Vec<ElementId>,
    pub box_select_start: Option<Pos2>,
    pub box_select_current: Option<Pos2>,
}

impl SldCanvas {
    pub fn new() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            dragging_bus: None,
            dragging_palette_tool: None,
            overlay: OverlayMode::LoadFlow,
            tool: ToolMode::Select,
            pending_from_bus: None,
            animate_flow: true,
            show_grid: true,
            snap_to_grid: true,
            multi_selected_buses: Vec::new(),
            box_select_start: None,
            box_select_current: None,
        }
    }

    pub fn set_tool(&mut self, tool: ToolMode) {
        self.tool = tool;
        self.pending_from_bus = None;
    }

    pub fn fit_to_project(&mut self, project: &Project, canvas_size: Vec2) {
        if project.buses.is_empty() {
            self.pan = Vec2::ZERO;
            self.zoom = 1.0;
            return;
        }
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for b in &project.buses {
            // Account for left/right bus badges/labels and generator/grid icons above top buses
            min_x = min_x.min(b.x - 190.0);
            max_x = max_x.max(b.x + 190.0);
            min_y = min_y.min(b.y - 145.0);
            max_y = max_y.max(b.y + 120.0);
        }
        let bw = (max_x - min_x).max(200.0);
        let bh = (max_y - min_y).max(200.0);
        let zx = (canvas_size.x * 0.88) / bw;
        let zy = (canvas_size.y * 0.84) / bh;
        self.zoom = zx.min(zy).clamp(0.20, 2.0);
        let cx = (min_x + max_x) * 0.5;
        let cy = (min_y + max_y) * 0.5;
        self.pan = Vec2::new(-cx * self.zoom, -cy * self.zoom);
    }

    /// Returns true if the project topology was modified and analyses should re-run.
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        project: &mut Project,
        selection: &mut Selection,
        lf: Option<&LoadFlowResult>,
        sc: Option<&ShortCircuitResult>,
        af: Option<&ArcFlashResult>,
        palette: Palette,
    ) -> bool {
        let mut modified = false;
        let size = ui.available_size();
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let center = rect.center();
        let time = ui.input(|i| i.time) as f32;

        if self.animate_flow && lf.is_some() {
            ui.ctx().request_repaint();
        }
        if self.pending_from_bus.is_some() {
            ui.ctx().request_repaint();
        }

        // Cancel tool on Escape
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.set_tool(ToolMode::Select);
        }

        // Scroll zoom anchored around pointer
        if resp.hovered() {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let old_zoom = self.zoom;
                let factor = if scroll > 0.0 { 1.1 } else { 0.91 };
                self.zoom = (self.zoom * factor).clamp(0.3, 3.0);
                if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) {
                    let p_rel = pointer - center;
                    self.pan = p_rel - (p_rel - self.pan) * (self.zoom / old_zoom);
                }
            }
        }

        let to_screen = |wx: f32, wy: f32, pan: Vec2, zoom: f32| -> Pos2 {
            center + pan + Vec2::new(wx * zoom, wy * zoom)
        };
        let to_world = |sp: Pos2, pan: Vec2, zoom: f32| -> (f32, f32) {
            let rel = (sp - center - pan) / zoom;
            (rel.x, rel.y)
        };

        // Precompute attachment screen positions for click hit-testing & drawing
        let mut bus_top_count = HashMap::<ElementId, i32>::new();
        let mut bus_bot_count = HashMap::<ElementId, i32>::new();
        let mut gen_pos = HashMap::<ElementId, Pos2>::new();
        let mut load_pos = HashMap::<ElementId, Pos2>::new();
        let mut motor_pos = HashMap::<ElementId, Pos2>::new();
        let mut relay_pos = HashMap::<ElementId, Pos2>::new();

        for g in &project.generators {
            if let Some(bus) = project.find_bus(g.bus_id) {
                let idx = *bus_top_count.entry(g.bus_id).or_default();
                *bus_top_count.get_mut(&g.bus_id).unwrap() += 1;
                let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
                gen_pos.insert(g.id, bp + Vec2::new((idx as f32 - 0.5) * 62.0 * self.zoom, -58.0 * self.zoom));
            }
        }
        for r in &project.relays {
            if let Some(bus) = project.find_bus(r.bus_id) {
                let idx = *bus_top_count.entry(r.bus_id).or_default();
                *bus_top_count.get_mut(&r.bus_id).unwrap() += 1;
                let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
                relay_pos.insert(r.id, bp + Vec2::new((idx as f32 - 0.5) * 62.0 * self.zoom, -58.0 * self.zoom));
            }
        }
        for l in &project.loads {
            if let Some(bus) = project.find_bus(l.bus_id) {
                let idx = *bus_bot_count.entry(l.bus_id).or_default();
                *bus_bot_count.get_mut(&l.bus_id).unwrap() += 1;
                let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
                load_pos.insert(l.id, bp + Vec2::new((idx as f32 - 0.5) * 60.0 * self.zoom, 58.0 * self.zoom));
            }
        }
        for m in &project.motors {
            if let Some(bus) = project.find_bus(m.bus_id) {
                let idx = *bus_bot_count.entry(m.bus_id).or_default();
                *bus_bot_count.get_mut(&m.bus_id).unwrap() += 1;
                let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
                motor_pos.insert(m.id, bp + Vec2::new((idx as f32 - 0.5) * 60.0 * self.zoom, 58.0 * self.zoom));
            }
        }

        let hit_bus = |pos: Pos2, proj: &Project, pan: Vec2, zoom: f32| -> Option<ElementId> {
            proj.buses.iter().find_map(|b| {
                let bp = to_screen(b.x, b.y, pan, zoom);
                if Rect::from_center_size(bp, Vec2::new(118.0 * zoom, 34.0 * zoom)).contains(pos) {
                    Some(b.id)
                } else {
                    None
                }
            })
        };

        let hit_any = |pos: Pos2, proj: &Project, pan: Vec2, zoom: f32| -> Selection {
            if let Some(id) = hit_bus(pos, proj, pan, zoom) {
                return Selection::Bus(id);
            }
            for (&id, &gp) in &gen_pos {
                if gp.distance(pos) < 18.0 * zoom {
                    return Selection::Generator(id);
                }
            }
            for (&id, &rp) in &relay_pos {
                if rp.distance(pos) < 16.0 * zoom {
                    return Selection::Relay(id);
                }
            }
            for (&id, &lp) in &load_pos {
                if lp.distance(pos) < 18.0 * zoom {
                    return Selection::Load(id);
                }
            }
            for (&id, &mp) in &motor_pos {
                if mp.distance(pos) < 18.0 * zoom {
                    return Selection::Motor(id);
                }
            }
            for br in &proj.branches {
                if let (Some(f), Some(t)) = (proj.find_bus(br.from_bus), proj.find_bus(br.to_bus)) {
                    let p0 = to_screen(f.x, f.y, pan, zoom);
                    let p1 = to_screen(t.x, t.y, pan, zoom);
                    let mid = Pos2::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5);
                    if mid.distance(pos) < 28.0 * zoom || dist_to_seg(pos, p0, p1) < 9.0 {
                        return Selection::Branch(br.id);
                    }
                }
            }
            Selection::None
        };

        // Dragging behavior (only move buses in Select mode)
        let pointer_pos = ui.input(|i| i.pointer.interact_pos());
        if resp.drag_started() {
            if self.tool == ToolMode::Select {
                if let Some(pos) = pointer_pos {
                    self.dragging_bus = hit_bus(pos, project, self.pan, self.zoom);
                    if let Some(id) = self.dragging_bus {
                        *selection = Selection::Bus(id);
                    } else if ui.input(|i| i.modifiers.shift) {
                        self.box_select_start = Some(pos);
                        self.box_select_current = Some(pos);
                    }
                }
            }
        }
        if resp.dragged() {
            let delta = resp.drag_delta();
            if let Some(bus_id) = self.dragging_bus {
                let dx = delta.x / self.zoom;
                let dy = delta.y / self.zoom;
                if self.multi_selected_buses.len() >= 2 && self.multi_selected_buses.contains(&bus_id) {
                    let ids = self.multi_selected_buses.clone();
                    for mid in ids {
                        if let Some(b) = project.find_bus_mut(mid) {
                            b.x += dx;
                            b.y += dy;
                        }
                    }
                } else if let Some(bus) = project.find_bus_mut(bus_id) {
                    bus.x += dx;
                    bus.y += dy;
                }
            } else if self.box_select_start.is_some() {
                self.box_select_current = pointer_pos;
            } else {
                self.pan += delta;
            }
        }
        if resp.drag_stopped() {
            if let (Some(a), Some(b)) = (self.box_select_start.take(), self.box_select_current.take()) {
                let sel_rect = Rect::from_two_pos(a, b);
                self.multi_selected_buses = project
                    .buses
                    .iter()
                    .filter(|bus| sel_rect.contains(to_screen(bus.x, bus.y, self.pan, self.zoom)))
                    .map(|bus| bus.id)
                    .collect();
                if let Some(&first) = self.multi_selected_buses.first() {
                    *selection = Selection::Bus(first);
                }
            }
            if let Some(bus_id) = self.dragging_bus {
                if self.snap_to_grid {
                    if let Some(bus) = project.find_bus_mut(bus_id) {
                        bus.x = (bus.x / 20.0).round() * 20.0;
                        bus.y = (bus.y / 20.0).round() * 20.0;
                    }
                }
            }
            self.dragging_bus = None;
        }

        // Click behavior based on active ToolMode
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                match self.tool {
                    ToolMode::Select => {
                        let shift = ui.input(|i| i.modifiers.shift);
                        let hit = hit_any(pos, project, self.pan, self.zoom);
                        if shift {
                            if let Selection::Bus(bid) = hit {
                                if let Some(idx) = self.multi_selected_buses.iter().position(|&x| x == bid) {
                                    self.multi_selected_buses.remove(idx);
                                } else {
                                    self.multi_selected_buses.push(bid);
                                }
                            }
                        } else {
                            self.multi_selected_buses.clear();
                            if let Selection::Bus(bid) = hit {
                                self.multi_selected_buses.push(bid);
                            }
                        }
                        *selection = hit;
                    }
                    ToolMode::AddBus => {
                        let (mut wx, mut wy) = to_world(pos, self.pan, self.zoom);
                        if self.snap_to_grid {
                            wx = (wx / 20.0).round() * 20.0;
                            wy = (wy / 20.0).round() * 20.0;
                        }
                        let n = project.buses.len() + 1;
                        let btype = if project.buses.is_empty() { BusType::Slack } else { BusType::PQ };
                        let kv = if project.buses.is_empty() { 11.0 } else { project.buses.last().map(|b| b.nominal_kv).unwrap_or(11.0) };
                        let id = project.add_bus(format!("Bus {n}"), kv, btype, wx, wy);
                        *selection = Selection::Bus(id);
                        modified = true;
                    }
                    ToolMode::ConnectLine
                    | ToolMode::ConnectTransformer
                    | ToolMode::ConnectCable
                    | ToolMode::ConnectBreaker
                    | ToolMode::ConnectSwitch
                    | ToolMode::ConnectFuse
                    | ToolMode::ConnectCoupler => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            if let Some(from_id) = self.pending_from_bus {
                                if from_id != bus_id {
                                    let id = project.alloc_id();
                                    let n = project.branches.len() + 1;
                                    let br = match self.tool {
                                        ToolMode::ConnectLine => {
                                            Branch::line(id, format!("L-{n}"), from_id, bus_id, 0.02, 0.08, 0.02, 100.0, 15.0)
                                        }
                                        ToolMode::ConnectTransformer => {
                                            Branch::transformer(id, format!("TR-{n}"), from_id, bus_id, 0.02, 0.25, 20.0, 1.0)
                                        }
                                        ToolMode::ConnectBreaker => {
                                            let mut b = Branch::line(id, format!("CB-{n}"), from_id, bus_id, 0.0005, 0.0005, 0.0, 50.0, 0.01);
                                            b.kind = BranchKind::Breaker;
                                            b
                                        }
                                        ToolMode::ConnectSwitch => {
                                            let mut b = Branch::line(id, format!("SW-{n}"), from_id, bus_id, 0.0005, 0.0005, 0.0, 50.0, 0.01);
                                            b.kind = BranchKind::Switch;
                                            b
                                        }
                                        ToolMode::ConnectFuse => {
                                            let mut b = Branch::line(id, format!("FU-{n}"), from_id, bus_id, 0.0005, 0.0005, 0.0, 20.0, 0.01);
                                            b.kind = BranchKind::Fuse;
                                            b
                                        }
                                        ToolMode::ConnectCoupler => {
                                            let mut b = Branch::line(id, format!("BC-{n}"), from_id, bus_id, 0.0005, 0.0005, 0.0, 50.0, 0.01);
                                            b.kind = BranchKind::BusCoupler;
                                            b
                                        }
                                        _ => {
                                            Branch::cable(id, format!("CBL-{n}"), from_id, bus_id, 0.015, 0.035, 0.004, 15.0, 0.4, CableSpec::default())
                                        }
                                    };
                                    project.branches.push(br);
                                    *selection = Selection::Branch(id);
                                    self.pending_from_bus = None;
                                    modified = true;
                                }
                            } else {
                                self.pending_from_bus = Some(bus_id);
                                *selection = Selection::Bus(bus_id);
                            }
                        } else {
                            self.pending_from_bus = None;
                        }
                    }
                    ToolMode::AddDcBus => {
                        let (mut wx, mut wy) = to_world(pos, self.pan, self.zoom);
                        if self.snap_to_grid { wx = (wx / 20.0).round() * 20.0; wy = (wy / 20.0).round() * 20.0; }
                        let n = project.buses.len() + 1;
                        let id = project.add_bus(format!("DC Bus {n}"), 0.48, BusType::PQ, wx, wy);
                        if let Some(b) = project.find_bus_mut(id) { b.system = BusSystem::DC; }
                        *selection = Selection::Bus(id);
                        modified = true;
                    }
                    ToolMode::AddPv => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.generators.len() + 1;
                            project.generators.push(Generator::new(id, format!("PV-{n} (Solar)"), bus_id, 2.0, 2.5, 1.0));
                            *selection = Selection::Generator(id);
                            modified = true;
                        }
                    }
                    ToolMode::AddBess => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.generators.len() + 1;
                            project.generators.push(Generator::new(id, format!("BESS-{n}"), bus_id, 1.0, 2.0, 1.0));
                            *selection = Selection::Generator(id);
                            modified = true;
                        }
                    }
                    ToolMode::AddCap => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            if let Some(b) = project.find_bus_mut(bus_id) {
                                b.shunt_b_mvar += 2.0;
                            }
                            *selection = Selection::Bus(bus_id);
                            modified = true;
                        }
                    }
                    ToolMode::AddGen => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.generators.len() + 1;
                            project.generators.push(Generator::new(id, format!("G-{n}"), bus_id, 5.0, 12.0, 1.0));
                            *selection = Selection::Generator(id);
                            modified = true;
                        }
                    }
                    ToolMode::AddGrid => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.generators.len() + 1;
                            project.generators.push(Generator::utility_grid(id, format!("Grid-{n}"), bus_id, 2500.0, 0.08, 1.02));
                            if let Some(b) = project.find_bus_mut(bus_id) {
                                b.bus_type = BusType::Slack;
                            }
                            *selection = Selection::Generator(id);
                            modified = true;
                        }
                    }
                    ToolMode::AddLoad => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.loads.len() + 1;
                            project.loads.push(Load::new(id, format!("Load {n}"), bus_id, 1.5, 0.7));
                            *selection = Selection::Load(id);
                            modified = true;
                        }
                    }
                    ToolMode::AddMotor => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.motors.len() + 1;
                            project.motors.push(Motor::new(id, format!("M-{n} (500kW)"), bus_id, 500.0, 0.94, 0.87, 6.2));
                            *selection = Selection::Motor(id);
                            modified = true;
                        }
                    }
                    ToolMode::AddRelay => {
                        if let Some(bus_id) = hit_bus(pos, project, self.pan, self.zoom) {
                            let id = project.alloc_id();
                            let n = project.relays.len() + 1;
                            project.relays.push(ProtectiveDevice::new(id, format!("R-51 #{n}"), bus_id, 600.0, 0.15, RelayCurve::IecStandardInverse));
                            *selection = Selection::Relay(id);
                            modified = true;
                        }
                    }
                    ToolMode::Delete => {
                        match hit_any(pos, project, self.pan, self.zoom) {
                            Selection::Bus(id) => { project.remove_bus(id); *selection = Selection::None; modified = true; }
                            Selection::Branch(id) => { project.remove_branch(id); *selection = Selection::None; modified = true; }
                            Selection::Generator(id) => { project.remove_generator(id); *selection = Selection::None; modified = true; }
                            Selection::Load(id) => { project.remove_load(id); *selection = Selection::None; modified = true; }
                            Selection::Motor(id) => { project.remove_motor(id); *selection = Selection::None; modified = true; }
                            Selection::Relay(id) => { project.remove_relay(id); *selection = Selection::None; modified = true; }
                            Selection::None => {}
                        }
                    }
                }
            }
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, palette.bg_canvas);

        // Engineering dot grid
        if self.show_grid {
            let spacing = (40.0 * self.zoom).clamp(14.0, 96.0);
            let offset_x = (center.x + self.pan.x).rem_euclid(spacing);
            let offset_y = (center.y + self.pan.y).rem_euclid(spacing);
            let mut y = rect.min.y + offset_y;
            while y < rect.max.y {
                let mut x = rect.min.x + offset_x;
                while x < rect.max.x {
                    painter.circle_filled(Pos2::new(x, y), 1.2_f32, palette.grid_dot);
                    x += spacing;
                }
                y += spacing;
            }
        }

        // Rubber-band wire preview while connecting
        if let Some(from_id) = self.pending_from_bus {
            if let (Some(fb), Some(hover)) = (project.find_bus(from_id), ui.input(|i| i.pointer.hover_pos())) {
                let p0 = to_screen(fb.x, fb.y, self.pan, self.zoom);
                painter.line_segment([p0, hover], Stroke::new(2.5_f32, palette.accent));
                painter.circle_filled(hover, 5.0_f32, palette.accent);
            }
        }

        let connected_ids = project.connected_bus_ids();

        // Draw Branches
        for br in &project.branches {
            let (Some(fb), Some(tb)) = (project.find_bus(br.from_bus), project.find_bus(br.to_bus)) else {
                continue;
            };
            let p0 = to_screen(fb.x, fb.y, self.pan, self.zoom);
            let p1 = to_screen(tb.x, tb.y, self.pan, self.zoom);
            let mid = Pos2::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5);
            let is_sel = *selection == Selection::Branch(br.id);

            let bf = lf.and_then(|r| r.branches.iter().find(|x| x.branch_id == br.id));
            let base_col = if !br.in_service {
                palette.text_muted
            } else if let Some(bfr) = bf {
                if bfr.overloaded {
                    palette.danger
                } else if bfr.loading_pct > 80.0 {
                    palette.warn
                } else {
                    palette.bus_voltage_color(fb.nominal_kv)
                }
            } else {
                palette.bus_voltage_color(fb.nominal_kv)
            };

            let stroke_w = if is_sel { 3.6_f32 } else if br.kind == BranchKind::Cable { 2.6_f32 } else { 2.2_f32 };
            if is_sel {
                painter.line_segment(
                    [p0, p1],
                    Stroke::new(8.0_f32, Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), 60)),
                );
            }
            painter.line_segment([p0, p1], Stroke::new(stroke_w, base_col));

            if self.animate_flow && br.in_service {
                if let Some(bfr) = bf {
                    let speed = (bfr.p_from_mw.abs() / 60.0).clamp(0.18, 1.35) as f32;
                    let dir = if bfr.p_from_mw >= 0.0 { 1.0_f32 } else { -1.0_f32 };
                    for k in 0..3 {
                        let phase = ((time * speed * 0.45 * dir) + k as f32 / 3.0).rem_euclid(1.0);
                        let pos = Pos2::new(p0.x + (p1.x - p0.x) * phase, p0.y + (p1.y - p0.y) * phase);
                        painter.circle_filled(pos, 3.2_f32 * self.zoom.clamp(0.8, 1.3), palette.accent);
                    }
                }
            }

            if br.kind == BranchKind::Transformer {
                let dir = (p1 - p0).normalized();
                let r = 10.5_f32 * self.zoom;
                let c1 = mid - dir * (r * 0.6);
                let c2 = mid + dir * (r * 0.6);
                painter.circle_filled(c1, r, palette.bg_canvas);
                painter.circle_stroke(c1, r, Stroke::new(2.0_f32, palette.accent_alt));
                painter.circle_filled(c2, r, palette.bg_canvas);
                painter.circle_stroke(c2, r, Stroke::new(2.0_f32, palette.accent));
            } else if br.kind == BranchKind::Cable {
                painter.rect_filled(Rect::from_center_size(mid, Vec2::new(14.0 * self.zoom, 7.0 * self.zoom)), 2.0_f32, palette.accent);
            } else if br.kind == BranchKind::Breaker || br.kind == BranchKind::BusCoupler {
                let s = 12.0_f32 * self.zoom.clamp(0.7, 1.4);
                let r = Rect::from_center_size(mid, Vec2::splat(s));
                if br.in_service {
                    painter.rect_filled(r, 1.5_f32, palette.danger);
                } else {
                    painter.rect_filled(r, 1.5_f32, palette.bg_canvas);
                    painter.rect_stroke(r, 1.5_f32, Stroke::new(2.0_f32, palette.ok), egui::StrokeKind::Inside);
                }
            } else if br.kind == BranchKind::Switch {
                let d = 8.0_f32 * self.zoom.clamp(0.7, 1.4);
                let a = Pos2::new(mid.x - d, mid.y);
                let b = if br.in_service { Pos2::new(mid.x + d, mid.y) } else { Pos2::new(mid.x + d * 0.7, mid.y - d * 0.9) };
                painter.circle_filled(a, 2.5, palette.text);
                painter.circle_filled(Pos2::new(mid.x + d, mid.y), 2.5, palette.text);
                painter.line_segment([a, b], Stroke::new(2.2_f32, if br.in_service { palette.danger } else { palette.ok }));
            } else if br.kind == BranchKind::Fuse {
                let r = Rect::from_center_size(mid, Vec2::new(15.0 * self.zoom.clamp(0.7, 1.4), 7.5 * self.zoom.clamp(0.7, 1.4)));
                painter.rect_filled(r, 1.0_f32, palette.bg_canvas);
                painter.rect_stroke(r, 1.0_f32, Stroke::new(1.8_f32, if br.in_service { palette.warn } else { palette.danger }), egui::StrokeKind::Inside);
            }

            // Hide detailed branch label pills when zoomed far out to prevent clutter/overlap
            if self.zoom >= 0.45 || is_sel {
                let label = if !br.in_service {
                    format!("{} [OPEN]", br.name)
                } else if self.overlay == OverlayMode::LoadFlow {
                    if let Some(bfr) = bf {
                        format!("{}  {:.1} MW ({:.0}%)", br.name, bfr.p_from_mw.abs(), bfr.loading_pct)
                    } else {
                        br.name.clone()
                    }
                } else {
                    br.name.clone()
                };
                let pill_pos = mid + Vec2::new(0.0, -18.0 * self.zoom);
                let pill_rect = Rect::from_center_size(pill_pos, Vec2::new((label.len() as f32 * 5.8 + 12.0).max(52.0), 18.0));
                painter.rect_filled(pill_rect, 4.0_f32, Color32::from_rgba_unmultiplied(palette.bg_panel.r(), palette.bg_panel.g(), palette.bg_panel.b(), 220));
                painter.rect_stroke(pill_rect, 4.0_f32, Stroke::new(1.0_f32, if is_sel { palette.accent } else { palette.border }), egui::StrokeKind::Inside);
                painter.text(pill_pos, Align2::CENTER_CENTER, label, FontId::monospace(9.5), palette.text);
            }
        }

        // Draw Generators, Utility Grids, Solar PV, and BESS with distinct IEEE symbols
        for g in &project.generators {
            let (Some(bus), Some(&gp)) = (project.find_bus(g.bus_id), gen_pos.get(&g.id)) else { continue };
            let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
            let is_sel = *selection == Selection::Generator(g.id);
            let is_pv = g.name.to_uppercase().starts_with("PV");
            let is_bess = g.name.to_uppercase().starts_with("BESS");
            let col = if g.is_utility_grid {
                palette.accent_alt
            } else if is_pv {
                palette.warn
            } else if is_bess {
                palette.accent
            } else {
                palette.ok
            };
            painter.line_segment([Pos2::new(gp.x, bp.y), gp], Stroke::new(2.0_f32, col));
            let r = 13.5_f32 * self.zoom;
            if is_sel {
                painter.circle_stroke(gp, r + 4.0, Stroke::new(2.0_f32, palette.accent));
            }
            if is_bess {
                let br = Rect::from_center_size(gp, Vec2::new(r * 2.0, r * 1.5));
                painter.rect_filled(br, 3.0_f32, palette.bg_panel);
                painter.rect_stroke(br, 3.0_f32, Stroke::new(2.2_f32, col), egui::StrokeKind::Inside);
                painter.text(gp, Align2::CENTER_CENTER, "B", FontId::proportional(11.5 * self.zoom.clamp(0.8, 1.3)), col);
            } else if g.is_utility_grid {
                let gr = Rect::from_center_size(gp, Vec2::splat(r * 1.8));
                painter.rect_filled(gr, 2.0_f32, palette.bg_panel);
                painter.rect_stroke(gr, 2.0_f32, Stroke::new(2.0_f32, col), egui::StrokeKind::Inside);
                painter.line_segment([gr.left_top(), gr.right_bottom()], Stroke::new(1.3_f32, col));
                painter.line_segment([gr.right_top(), gr.left_bottom()], Stroke::new(1.3_f32, col));
            } else {
                painter.circle_filled(gp, r, palette.bg_panel);
                painter.circle_stroke(gp, r, Stroke::new(2.2_f32, col));
                let sym = if is_pv { "PV" } else { "~" };
                let fsz = if is_pv { 9.5 } else { 13.0 };
                painter.text(gp, Align2::CENTER_CENTER, sym, FontId::proportional(fsz * self.zoom.clamp(0.8, 1.3)), col);
            }
            if self.zoom >= 0.62 || is_sel {
                painter.text(gp + Vec2::new(0.0, -r - 6.0), Align2::CENTER_BOTTOM, &g.name, FontId::proportional(9.5 * self.zoom.clamp(0.75, 1.1)), palette.text_muted);
            }
        }

        // Draw Relays
        for rl in &project.relays {
            let (Some(bus), Some(&rp)) = (project.find_bus(rl.bus_id), relay_pos.get(&rl.id)) else { continue };
            let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
            let is_sel = *selection == Selection::Relay(rl.id);
            painter.line_segment([Pos2::new(rp.x, bp.y), rp], Stroke::new(1.8_f32, palette.warn));
            let sz = 11.0_f32 * self.zoom;
            let rr = Rect::from_center_size(rp, Vec2::splat(sz * 2.0));
            if is_sel {
                painter.rect_stroke(rr.expand(4.0), 4.0_f32, Stroke::new(2.0_f32, palette.accent), egui::StrokeKind::Outside);
            }
            painter.rect_filled(rr, 3.0_f32, palette.bg_panel);
            painter.rect_stroke(rr, 3.0_f32, Stroke::new(1.8_f32, palette.warn), egui::StrokeKind::Inside);
            painter.text(rp, Align2::CENTER_CENTER, "51", FontId::monospace(9.5 * self.zoom.clamp(0.8, 1.2)), palette.warn);
            if self.zoom >= 0.62 || is_sel {
                painter.text(rp + Vec2::new(0.0, -sz - 6.0), Align2::CENTER_BOTTOM, &rl.name, FontId::proportional(9.0 * self.zoom.clamp(0.75, 1.1)), palette.text_muted);
            }
        }

        // Draw Loads
        for l in &project.loads {
            let (Some(bus), Some(&lp)) = (project.find_bus(l.bus_id), load_pos.get(&l.id)) else { continue };
            let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
            let is_sel = *selection == Selection::Load(l.id);
            painter.line_segment([Pos2::new(lp.x, bp.y), lp], Stroke::new(2.0_f32, palette.phase_b));
            let s = 9.0_f32 * self.zoom;
            let tri = vec![lp + Vec2::new(-s, -s * 0.4), lp + Vec2::new(s, -s * 0.4), lp + Vec2::new(0.0, s)];
            painter.add(egui::Shape::convex_polygon(tri, palette.phase_b, if is_sel { Stroke::new(2.0_f32, palette.accent) } else { Stroke::NONE }));
            if self.zoom >= 0.62 || is_sel {
                painter.text(lp + Vec2::new(0.0, s + 6.0), Align2::CENTER_TOP, format!("{:.1}MW", l.p_mw), FontId::monospace(9.0 * self.zoom.clamp(0.75, 1.1)), palette.text_muted);
            }
        }

        // Draw Motors
        for m in &project.motors {
            let (Some(bus), Some(&mp)) = (project.find_bus(m.bus_id), motor_pos.get(&m.id)) else { continue };
            let bp = to_screen(bus.x, bus.y, self.pan, self.zoom);
            let is_sel = *selection == Selection::Motor(m.id);
            painter.line_segment([Pos2::new(mp.x, bp.y), mp], Stroke::new(2.0_f32, palette.accent_alt));
            let r = 12.0_f32 * self.zoom;
            if is_sel {
                painter.circle_stroke(mp, r + 4.0, Stroke::new(2.0_f32, palette.accent));
            }
            painter.circle_filled(mp, r, palette.bg_panel);
            painter.circle_stroke(mp, r, Stroke::new(2.0_f32, palette.accent_alt));
            painter.text(mp, Align2::CENTER_CENTER, "M", FontId::proportional(11.5 * self.zoom.clamp(0.8, 1.3)), palette.accent_alt);
            if self.zoom >= 0.62 || is_sel {
                painter.text(mp + Vec2::new(0.0, r + 6.0), Align2::CENTER_TOP, format!("{:.0}kW", m.rated_kw), FontId::monospace(9.0 * self.zoom.clamp(0.75, 1.1)), palette.text_muted);
            }
        }

        // Draw Buses
        for b in &project.buses {
            let bp = to_screen(b.x, b.y, self.pan, self.zoom);
            let is_sel = *selection == Selection::Bus(b.id) || self.multi_selected_buses.contains(&b.id);
            let is_pending = self.pending_from_bus == Some(b.id);
            let is_isolated = project.buses.len() > 1 && !connected_ids.contains(&b.id);
            let bw = 104.0_f32 * self.zoom;
            let bh = 9.0_f32 * self.zoom;

            let bus_col = match self.overlay {
                OverlayMode::LoadFlow => lf
                    .and_then(|r| r.buses.iter().find(|x| x.bus_id == b.id))
                    .map(|x| match x.violation {
                        VoltageViolation::Normal => palette.bus_voltage_color(b.nominal_kv),
                        VoltageViolation::UnderVoltage => palette.danger,
                        VoltageViolation::OverVoltage => palette.warn,
                    })
                    .unwrap_or_else(|| palette.bus_voltage_color(b.nominal_kv)),
                OverlayMode::ShortCircuit => sc
                    .and_then(|r| r.buses.iter().find(|x| x.bus_id == b.id))
                    .map(|x| {
                        if !x.duty_pass {
                            palette.danger
                        } else if x.duty_pct >= 85.0 {
                            palette.warn
                        } else {
                            palette.bus_voltage_color(b.nominal_kv)
                        }
                    })
                    .unwrap_or_else(|| palette.bus_voltage_color(b.nominal_kv)),
                OverlayMode::ArcFlash => af
                    .and_then(|r| r.buses.iter().find(|x| x.bus_id == b.id))
                    .map(|x| match x.hazard_level {
                        HazardLevel::Safe => palette.ok,
                        HazardLevel::Low => palette.accent,
                        HazardLevel::Moderate => Color32::from_rgb(250, 204, 21),
                        HazardLevel::High => Color32::from_rgb(249, 115, 22),
                        HazardLevel::Extreme => palette.danger,
                    })
                    .unwrap_or_else(|| palette.bus_voltage_color(b.nominal_kv)),
                _ => palette.bus_voltage_color(b.nominal_kv),
            };

            let bar_rect = Rect::from_center_size(bp, Vec2::new(bw, bh));
            if is_isolated {
                painter.rect_stroke(bar_rect.expand(6.0), 6.0_f32, Stroke::new(1.5_f32, palette.warn), egui::StrokeKind::Outside);
            }
            if is_sel || is_pending {
                painter.rect_stroke(bar_rect.expand(4.0), 5.0_f32, Stroke::new(2.2_f32, palette.accent), egui::StrokeKind::Outside);
            }
            painter.rect_filled(bar_rect, 3.0_f32, if b.system == BusSystem::DC { palette.accent_alt } else { bus_col });

            // Draw visible IEEE Shunt Capacitor Bank symbol (||) when bus has shunt_b_mvar != 0
            if b.shunt_b_mvar.abs() > 1e-6 {
                let cap_col = if b.shunt_b_mvar > 0.0 { palette.ok } else { palette.warn };
                let cx = bp.x + bw * 0.5 - 12.0 * self.zoom;
                let cy_top = bp.y + bh * 0.5;
                let cy_mid = cy_top + 16.0 * self.zoom;
                painter.line_segment([Pos2::new(cx, cy_top), Pos2::new(cx, cy_mid - 2.5 * self.zoom)], Stroke::new(1.8_f32, cap_col));
                painter.line_segment([Pos2::new(cx - 7.5 * self.zoom, cy_mid - 2.5 * self.zoom), Pos2::new(cx + 7.5 * self.zoom, cy_mid - 2.5 * self.zoom)], Stroke::new(2.2_f32, cap_col));
                painter.line_segment([Pos2::new(cx - 7.5 * self.zoom, cy_mid + 2.5 * self.zoom), Pos2::new(cx + 7.5 * self.zoom, cy_mid + 2.5 * self.zoom)], Stroke::new(2.2_f32, cap_col));
                painter.line_segment([Pos2::new(cx, cy_mid + 2.5 * self.zoom), Pos2::new(cx, cy_mid + 9.0 * self.zoom)], Stroke::new(1.8_f32, cap_col));
                painter.line_segment([Pos2::new(cx - 5.5 * self.zoom, cy_mid + 9.0 * self.zoom), Pos2::new(cx + 5.5 * self.zoom, cy_mid + 9.0 * self.zoom)], Stroke::new(1.6_f32, cap_col));
                painter.line_segment([Pos2::new(cx - 3.0 * self.zoom, cy_mid + 12.0 * self.zoom), Pos2::new(cx + 3.0 * self.zoom, cy_mid + 12.0 * self.zoom)], Stroke::new(1.3_f32, cap_col));
                if self.zoom >= 0.5 || is_sel {
                    painter.text(Pos2::new(cx, cy_mid + 15.0 * self.zoom), Align2::CENTER_TOP, format!("{:.1} Mvar", b.shunt_b_mvar), FontId::monospace(8.5 * self.zoom.clamp(0.75, 1.1)), cap_col);
                }
            }

            let show_detail = self.zoom >= 0.62 || is_sel;
            let name_font = (11.0 * self.zoom.clamp(0.68, 1.15)).max(8.0);
            let name_txt = if show_detail {
                format!("[{}] {} ({} kV)", b.system.short(), b.name, b.nominal_kv)
            } else {
                format!("{}", b.name)
            };
            // Place bus label neatly just above-right of the bar to avoid colliding with neighbor badges
            painter.text(
                bp + Vec2::new(0.0, -bh * 0.5 - 6.0 * self.zoom.clamp(0.75, 1.1) - 4.0),
                Align2::CENTER_BOTTOM,
                name_txt,
                FontId::proportional(name_font),
                palette.text,
            );

            let badge = match self.overlay {
                OverlayMode::LoadFlow => lf.and_then(|r| r.buses.iter().find(|x| x.bus_id == b.id)).map(|x| {
                    if show_detail {
                        format!("{:.3} pu ∠{:+.1}°", x.v_pu, x.angle_deg)
                    } else {
                        format!("{:.2} pu", x.v_pu)
                    }
                }),
                OverlayMode::ShortCircuit => sc.and_then(|r| r.buses.iter().find(|x| x.bus_id == b.id)).map(|x| {
                    if b.system == BusSystem::DC {
                        "DC".to_string()
                    } else if !x.duty_pass {
                        if show_detail {
                            format!("Ik\"={:.1} kA FAIL {:.0}%", x.ik_3ph_ka, x.duty_pct)
                        } else {
                            format!("{:.1}kA!", x.ik_3ph_ka)
                        }
                    } else if show_detail {
                        format!("Ik\"={:.2} kA SLG={:.2}", x.ik_3ph_ka, x.ik_slg_ka)
                    } else {
                        format!("{:.1} kA", x.ik_3ph_ka)
                    }
                }),
                OverlayMode::ArcFlash => af.and_then(|r| r.buses.iter().find(|x| x.bus_id == b.id)).map(|x| {
                    if !x.in_ieee1584_scope {
                        "N/A".to_string()
                    } else if show_detail {
                        format!("{:.1} cal ({:.0} mm)", x.incident_energy_cal_cm2, x.arc_flash_boundary_mm)
                    } else {
                        format!("{:.1} cal", x.incident_energy_cal_cm2)
                    }
                }),
                OverlayMode::Topology => Some(if show_detail {
                    format!("{} • {:.0} kV", b.bus_type.short(), b.nominal_kv)
                } else {
                    format!("{:.0}kV", b.nominal_kv)
                }),
            };
            if let Some(txt) = badge {
                let badge_font = (9.5 * self.zoom.clamp(0.70, 1.1)).max(7.5);
                let char_w = badge_font * 0.62;
                let pill_w = txt.len() as f32 * char_w + 10.0;
                let pill_h = (badge_font + 6.0).max(13.0);
                // Place compact result pill cleanly centered directly BELOW the bus bar
                let pill_center = bp + Vec2::new(0.0, bh * 0.5 + pill_h * 0.5 + 4.0);
                let brect = Rect::from_center_size(pill_center, Vec2::new(pill_w, pill_h));
                painter.rect_filled(brect, 4.0_f32, palette.bg_panel);
                painter.rect_stroke(brect, 4.0_f32, Stroke::new(1.0_f32, bus_col), egui::StrokeKind::Inside);
                painter.text(brect.center(), Align2::CENTER_CENTER, txt, FontId::monospace(badge_font), palette.text);
            }
        }

        // Selection box overlay (Shift+Drag on empty canvas)
        if let (Some(a), Some(b)) = (self.box_select_start, self.box_select_current) {
            let r = Rect::from_two_pos(a, b);
            painter.rect_filled(r, 2.0_f32, Color32::from_rgba_unmultiplied(56, 189, 248, 35));
            painter.rect_stroke(r, 2.0_f32, Stroke::new(1.5_f32, palette.accent), egui::StrokeKind::Inside);
        }
        // Empty-canvas helper text for new blank projects
        if project.buses.is_empty() {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                "Blank Canvas  •  Click '+ Bus' in the left Palette, then click here to build your Single-Line Diagram",
                FontId::proportional(14.0),
                palette.text_muted,
            );
        }

        // Handle drag-and-drop from the left Palette onto the canvas!
        if let Some(tool) = self.dragging_palette_tool {
            if ui.input(|i| i.pointer.any_released()) {
                if let Some(drop_pos) = ui.input(|i| i.pointer.hover_pos()) {
                    if rect.contains(drop_pos) {
                        match tool {
                            ToolMode::AddBus | ToolMode::AddDcBus => {
                                let (mut wx, mut wy) = to_world(drop_pos, self.pan, self.zoom);
                                if self.snap_to_grid {
                                    wx = (wx / 20.0).round() * 20.0;
                                    wy = (wy / 20.0).round() * 20.0;
                                }
                                let n = project.buses.len() + 1;
                                let btype = if project.buses.is_empty() { BusType::Slack } else { BusType::PQ };
                                let kv = if tool == ToolMode::AddDcBus { 0.48 } else { 11.0 };
                                let name = if tool == ToolMode::AddDcBus { format!("DC Bus {n}") } else { format!("Bus {n}") };
                                let id = project.add_bus(name, kv, btype, wx, wy);
                                if tool == ToolMode::AddDcBus {
                                    if let Some(b) = project.find_bus_mut(id) { b.system = BusSystem::DC; }
                                }
                                *selection = Selection::Bus(id);
                                modified = true;
                            }
                            ToolMode::AddGen | ToolMode::AddGrid | ToolMode::AddPv | ToolMode::AddBess | ToolMode::AddCap | ToolMode::AddLoad | ToolMode::AddMotor | ToolMode::AddRelay => {
                                if let Some(bus_id) = hit_bus(drop_pos, project, self.pan, self.zoom) {
                                    let id = project.alloc_id();
                                    match tool {
                                        ToolMode::AddPv => {
                                            let n = project.generators.len() + 1;
                                            project.generators.push(Generator::new(id, format!("PV-{n} (Solar)"), bus_id, 2.0, 2.5, 1.0));
                                            *selection = Selection::Generator(id);
                                        }
                                        ToolMode::AddBess => {
                                            let n = project.generators.len() + 1;
                                            project.generators.push(Generator::new(id, format!("BESS-{n}"), bus_id, 1.0, 2.0, 1.0));
                                            *selection = Selection::Generator(id);
                                        }
                                        ToolMode::AddCap => {
                                            if let Some(b) = project.find_bus_mut(bus_id) { b.shunt_b_mvar += 2.0; }
                                            *selection = Selection::Bus(bus_id);
                                        }
                                        ToolMode::AddGen => {
                                            let n = project.generators.len() + 1;
                                            project.generators.push(Generator::new(id, format!("G-{n}"), bus_id, 5.0, 12.0, 1.0));
                                            *selection = Selection::Generator(id);
                                        }
                                        ToolMode::AddGrid => {
                                            let n = project.generators.len() + 1;
                                            project.generators.push(Generator::utility_grid(id, format!("Grid-{n}"), bus_id, 2500.0, 0.08, 1.02));
                                            if let Some(b) = project.find_bus_mut(bus_id) { b.bus_type = BusType::Slack; }
                                            *selection = Selection::Generator(id);
                                        }
                                        ToolMode::AddLoad => {
                                            let n = project.loads.len() + 1;
                                            project.loads.push(Load::new(id, format!("Load {n}"), bus_id, 1.5, 0.7));
                                            *selection = Selection::Load(id);
                                        }
                                        ToolMode::AddMotor => {
                                            let n = project.motors.len() + 1;
                                            project.motors.push(Motor::new(id, format!("M-{n} (500kW)"), bus_id, 500.0, 0.94, 0.87, 6.2));
                                            *selection = Selection::Motor(id);
                                        }
                                        _ => {
                                            let n = project.relays.len() + 1;
                                            project.relays.push(ProtectiveDevice::new(id, format!("R-51 #{n}"), bus_id, 600.0, 0.15, RelayCurve::IecStandardInverse));
                                            *selection = Selection::Relay(id);
                                        }
                                    }
                                    modified = true;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                self.dragging_palette_tool = None;
            }
        }

        // Bottom HUD banner showing active tool & guidance
        let hint = format!("Tool: {}  |  {}  |  Zoom: {:.0}%", self.tool.label(), self.tool.hint(), self.zoom * 100.0);
        let hud_w = (hint.len() as f32 * 5.9 + 24.0).min(rect.width() - 140.0).max(240.0);
        let hud_rect = Rect::from_min_size(rect.min + Vec2::new(14.0, rect.height() - 40.0), Vec2::new(hud_w, 26.0));
        painter.rect_filled(hud_rect, 6.0_f32, Color32::from_rgba_unmultiplied(palette.bg_panel.r(), palette.bg_panel.g(), palette.bg_panel.b(), 235));
        painter.rect_stroke(hud_rect, 6.0_f32, Stroke::new(1.0_f32, if self.tool != ToolMode::Select { palette.accent } else { palette.border }), egui::StrokeKind::Inside);
        painter.text(hud_rect.center(), Align2::CENTER_CENTER, hint, FontId::proportional(10.5), palette.text_muted);

        // Quick floating Zoom - / 100% / + controls on bottom-right of canvas
        let z_rect = Rect::from_min_size(Pos2::new(rect.max.x - 116.0, rect.max.y - 40.0), Vec2::new(102.0, 26.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(z_rect), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if ui.small_button(" - ").clicked() {
                    self.zoom = (self.zoom * 0.85).clamp(0.3, 3.0);
                }
                if ui.small_button("100%").clicked() {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                }
                if ui.small_button(" + ").clicked() {
                    self.zoom = (self.zoom * 1.18).clamp(0.3, 3.0);
                }
            });
        });

        modified
    }
}

fn dist_to_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let denom = ab.length_sq();
    let t = if denom > 1e-6 { ((p - a).dot(ab) / denom).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}
