use egui::{Color32, CornerRadius, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    ObsidianDark,
    MidnightBlueprint,
    SolarizedLight,
    PaperWhite,
    CyberAmber,
}

impl ThemeKind {
    pub const ALL: &'static [ThemeKind] = &[
        ThemeKind::ObsidianDark,
        ThemeKind::MidnightBlueprint,
        ThemeKind::SolarizedLight,
        ThemeKind::PaperWhite,
        ThemeKind::CyberAmber,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemeKind::ObsidianDark => "Obsidian Dark",
            ThemeKind::MidnightBlueprint => "Midnight Blueprint",
            ThemeKind::SolarizedLight => "Solarized Light",
            ThemeKind::PaperWhite => "Paper White",
            ThemeKind::CyberAmber => "Cyber Amber",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(
            self,
            ThemeKind::ObsidianDark | ThemeKind::MidnightBlueprint | ThemeKind::CyberAmber
        )
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeKind::ObsidianDark => Palette {
                bg_app: Color32::from_rgb(10, 14, 23),
                bg_panel: Color32::from_rgb(15, 21, 34),
                bg_canvas: Color32::from_rgb(11, 16, 27),
                bg_elevated: Color32::from_rgb(23, 31, 48),
                border: Color32::from_rgb(44, 58, 84),
                grid_dot: Color32::from_rgb(35, 48, 72),
                text: Color32::from_rgb(236, 242, 252),
                text_muted: Color32::from_rgb(156, 173, 200),
                accent: Color32::from_rgb(34, 211, 238),
                accent_text: Color32::from_rgb(8, 15, 28),
                accent_alt: Color32::from_rgb(245, 158, 11),
                ok: Color32::from_rgb(34, 197, 94),
                warn: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
                phase_a: Color32::from_rgb(34, 211, 238),
                phase_b: Color32::from_rgb(96, 165, 250),
                phase_c: Color32::from_rgb(245, 158, 11),
                bus_hv: Color32::from_rgb(248, 113, 113),
                bus_mv: Color32::from_rgb(56, 189, 248),
                bus_lv: Color32::from_rgb(74, 222, 128),
            },
            ThemeKind::MidnightBlueprint => Palette {
                bg_app: Color32::from_rgb(7, 22, 44),
                bg_panel: Color32::from_rgb(10, 30, 58),
                bg_canvas: Color32::from_rgb(8, 26, 52),
                bg_elevated: Color32::from_rgb(16, 44, 82),
                border: Color32::from_rgb(42, 86, 142),
                grid_dot: Color32::from_rgb(26, 66, 114),
                text: Color32::from_rgb(228, 242, 255),
                text_muted: Color32::from_rgb(154, 188, 226),
                accent: Color32::from_rgb(96, 195, 255),
                accent_text: Color32::from_rgb(6, 20, 40),
                accent_alt: Color32::from_rgb(253, 224, 71),
                ok: Color32::from_rgb(52, 211, 153),
                warn: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                phase_a: Color32::from_rgb(96, 195, 255),
                phase_b: Color32::from_rgb(165, 180, 252),
                phase_c: Color32::from_rgb(253, 224, 71),
                bus_hv: Color32::from_rgb(252, 165, 165),
                bus_mv: Color32::from_rgb(125, 211, 252),
                bus_lv: Color32::from_rgb(110, 231, 183),
            },
            ThemeKind::SolarizedLight => Palette {
                bg_app: Color32::from_rgb(245, 240, 226),
                bg_panel: Color32::from_rgb(252, 248, 236),
                bg_canvas: Color32::from_rgb(248, 244, 231),
                bg_elevated: Color32::from_rgb(236, 230, 210),
                border: Color32::from_rgb(192, 182, 156),
                grid_dot: Color32::from_rgb(208, 200, 178),
                text: Color32::from_rgb(20, 36, 46),
                text_muted: Color32::from_rgb(82, 98, 108),
                accent: Color32::from_rgb(14, 116, 144),
                accent_text: Color32::from_rgb(255, 255, 255),
                accent_alt: Color32::from_rgb(180, 83, 9),
                ok: Color32::from_rgb(21, 128, 61),
                warn: Color32::from_rgb(180, 83, 9),
                danger: Color32::from_rgb(185, 28, 28),
                phase_a: Color32::from_rgb(14, 116, 144),
                phase_b: Color32::from_rgb(37, 99, 235),
                phase_c: Color32::from_rgb(217, 119, 6),
                bus_hv: Color32::from_rgb(190, 24, 93),
                bus_mv: Color32::from_rgb(3, 105, 161),
                bus_lv: Color32::from_rgb(21, 128, 61),
            },
            ThemeKind::PaperWhite => Palette {
                bg_app: Color32::from_rgb(241, 245, 249),
                bg_panel: Color32::from_rgb(255, 255, 255),
                bg_canvas: Color32::from_rgb(248, 250, 252),
                bg_elevated: Color32::from_rgb(236, 241, 247),
                border: Color32::from_rgb(203, 213, 225),
                grid_dot: Color32::from_rgb(210, 220, 232),
                text: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(71, 85, 105),
                accent: Color32::from_rgb(2, 132, 199),
                accent_text: Color32::from_rgb(255, 255, 255),
                accent_alt: Color32::from_rgb(217, 119, 6),
                ok: Color32::from_rgb(22, 163, 74),
                warn: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
                phase_a: Color32::from_rgb(2, 132, 199),
                phase_b: Color32::from_rgb(79, 70, 229),
                phase_c: Color32::from_rgb(217, 119, 6),
                bus_hv: Color32::from_rgb(220, 38, 38),
                bus_mv: Color32::from_rgb(2, 132, 199),
                bus_lv: Color32::from_rgb(22, 163, 74),
            },
            ThemeKind::CyberAmber => Palette {
                bg_app: Color32::from_rgb(14, 12, 10),
                bg_panel: Color32::from_rgb(22, 18, 14),
                bg_canvas: Color32::from_rgb(16, 13, 10),
                bg_elevated: Color32::from_rgb(35, 28, 21),
                border: Color32::from_rgb(80, 60, 34),
                grid_dot: Color32::from_rgb(56, 42, 24),
                text: Color32::from_rgb(252, 244, 228),
                text_muted: Color32::from_rgb(196, 170, 132),
                accent: Color32::from_rgb(251, 191, 36),
                accent_text: Color32::from_rgb(20, 14, 6),
                accent_alt: Color32::from_rgb(56, 189, 248),
                ok: Color32::from_rgb(74, 222, 128),
                warn: Color32::from_rgb(251, 146, 60),
                danger: Color32::from_rgb(248, 113, 113),
                phase_a: Color32::from_rgb(251, 191, 36),
                phase_b: Color32::from_rgb(251, 146, 60),
                phase_c: Color32::from_rgb(56, 189, 248),
                bus_hv: Color32::from_rgb(248, 113, 113),
                bus_mv: Color32::from_rgb(251, 191, 36),
                bus_lv: Color32::from_rgb(74, 222, 128),
            },
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = if self.is_dark() {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        // Do NOT set override_text_color so buttons/selections keep high contrast per widget state!
        visuals.override_text_color = None;
        visuals.panel_fill = p.bg_panel;
        visuals.window_fill = p.bg_panel;
        visuals.extreme_bg_color = p.bg_app;
        visuals.faint_bg_color = p.bg_elevated;
        visuals.window_stroke = Stroke::new(1.0_f32, p.border);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.menu_corner_radius = CornerRadius::same(8);

        visuals.widgets.noninteractive.bg_fill = p.bg_panel;
        visuals.widgets.noninteractive.weak_bg_fill = p.bg_panel;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
        visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

        visuals.widgets.inactive.bg_fill = p.bg_elevated;
        visuals.widgets.inactive.weak_bg_fill = p.bg_elevated;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

        visuals.widgets.hovered.bg_fill = p.border;
        visuals.widgets.hovered.weak_bg_fill = p.border;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, p.text);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

        visuals.widgets.active.bg_fill = p.accent;
        visuals.widgets.active.weak_bg_fill = p.accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.accent_text);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);

        visuals.widgets.open.bg_fill = p.bg_elevated;
        visuals.widgets.open.weak_bg_fill = p.bg_elevated;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
        visuals.widgets.open.corner_radius = CornerRadius::same(6);

        visuals.selection.bg_fill = p.accent;
        visuals.selection.stroke = Stroke::new(1.0_f32, p.accent_text);

        let mut style = (*ctx.style()).clone();
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(7.0, 5.0);
        style.spacing.button_padding = egui::vec2(8.0, 4.5);
        style.spacing.window_margin = egui::Margin::same(12);
        ctx.set_style(style);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_app: Color32,
    pub bg_panel: Color32,
    pub bg_canvas: Color32,
    pub bg_elevated: Color32,
    pub border: Color32,
    pub grid_dot: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub accent_alt: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
    pub phase_a: Color32,
    pub phase_b: Color32,
    pub phase_c: Color32,
    pub bus_hv: Color32,
    pub bus_mv: Color32,
    pub bus_lv: Color32,
}

impl Palette {
    pub fn bus_voltage_color(&self, nominal_kv: f64) -> Color32 {
        if nominal_kv >= 66.0 {
            self.bus_hv
        } else if nominal_kv >= 1.0 {
            self.bus_mv
        } else {
            self.bus_lv
        }
    }
}
