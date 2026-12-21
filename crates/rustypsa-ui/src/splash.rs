use std::f32::consts::{PI, TAU};

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use rustypsa_core::{APP_NAME, APP_VERSION};

use crate::theme::Palette;

pub struct SplashScreen {
    pub active: bool,
    pub elapsed: f32,
    pub duration: f32,
}

impl SplashScreen {
    pub fn new() -> Self {
        Self {
            active: true,
            elapsed: 0.0,
            duration: 2.35,
        }
    }

    pub fn replay(&mut self) {
        self.active = true;
        self.elapsed = 0.0;
    }

    pub fn draw(&mut self, ctx: &egui::Context, palette: Palette) {
        if !self.active {
            return;
        }
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
        self.elapsed += dt;
        let progress = (self.elapsed / self.duration).clamp(0.0, 1.0);
        let alpha = if progress < 0.80 {
            1.0
        } else {
            1.0 - ((progress - 0.80) / 0.20)
        };

        if self.elapsed >= self.duration {
            self.active = false;
            return;
        }

        ctx.request_repaint();

        egui::Area::new(egui::Id::new("rustypsa_splash_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                if resp.clicked() {
                    self.active = false;
                    return;
                }

                let p = ui.painter_at(rect);
                let fade = |c: Color32, m: f32| {
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * m * alpha) as u8)
                };

                // Backdrop
                p.rect_filled(rect, 0.0, fade(palette.bg_app, 0.985));

                let center = rect.center() - Vec2::new(0.0, 26.0);

                // Outer dashed rotating reference ring
                let outer_r = 74.0;
                let segs = 24;
                for i in 0..segs {
                    let a0 = self.elapsed * 0.55 + (i as f32 / segs as f32) * TAU;
                    let a1 = a0 + (TAU / segs as f32) * 0.45;
                    let p0 = center + Vec2::new(a0.cos(), a0.sin()) * outer_r;
                    let p1 = center + Vec2::new(a1.cos(), a1.sin()) * outer_r;
                    p.line_segment([p0, p1], Stroke::new(2.0_f32, fade(palette.border, 0.9)));
                }

                // Glowing 3-phase arc segments
                let ring_r = 56.0;
                let phases = [palette.phase_a, palette.phase_b, palette.phase_c];
                for (idx, col) in phases.iter().enumerate() {
                    let base_a = self.elapsed * 2.1 + idx as f32 * (TAU / 3.0);
                    let steps = 20;
                    let span = TAU * 0.24;
                    let mut pts = Vec::with_capacity(steps + 1);
                    for s in 0..=steps {
                        let a = base_a + (s as f32 / steps as f32) * span;
                        pts.push(center + Vec2::new(a.cos(), a.sin()) * ring_r);
                    }
                    p.add(egui::Shape::line(pts.clone(), Stroke::new(11.0_f32, fade(*col, 0.16))));
                    p.add(egui::Shape::line(pts, Stroke::new(5.5_f32, fade(*col, 0.95))));

                    let node = center + Vec2::new(base_a.cos(), base_a.sin()) * ring_r;
                    p.circle_filled(node, 7.0, fade(palette.bg_app, 1.0));
                    p.circle_filled(node, 5.0, fade(*col, 1.0));
                }

                // Central lightning bolt
                let bolt = [
                    center + Vec2::new(8.0, -34.0),
                    center + Vec2::new(-18.0, 4.0),
                    center + Vec2::new(-1.0, 4.0),
                    center + Vec2::new(-7.0, 34.0),
                    center + Vec2::new(20.0, -5.0),
                    center + Vec2::new(3.0, -5.0),
                ];
                let pulse = 0.85 + 0.15 * (self.elapsed * 6.0).sin();
                p.add(egui::Shape::convex_polygon(
                    bolt.to_vec(),
                    fade(palette.accent_alt, pulse),
                    Stroke::new(1.5_f32, fade(palette.bg_app, 0.9)),
                ));

                // Title & subtitle
                p.text(
                    center + Vec2::new(0.0, 98.0),
                    Align2::CENTER_CENTER,
                    APP_NAME,
                    FontId::proportional(34.0),
                    fade(palette.text, 1.0),
                );
                p.text(
                    center + Vec2::new(0.0, 128.0),
                    Align2::CENTER_CENTER,
                    format!("Power System Analysis Suite  •  v{APP_VERSION}  •  Pure Rust"),
                    FontId::proportional(13.5),
                    fade(palette.text_muted, 1.0),
                );

                // Animated 3-phase sine wave trace
                let wave_w = 290.0;
                let wave_h = 18.0;
                let wave_center = center + Vec2::new(0.0, 166.0);
                for (idx, col) in phases.iter().enumerate() {
                    let shift = idx as f32 * (TAU / 3.0);
                    let mut pts = Vec::with_capacity(65);
                    for s in 0..=64 {
                        let t = s as f32 / 64.0;
                        let env = (t * PI).sin();
                        let x = wave_center.x - wave_w * 0.5 + t * wave_w;
                        let y = wave_center.y + (t * TAU * 2.5 - self.elapsed * 5.0 + shift).sin() * wave_h * env;
                        pts.push(Pos2::new(x, y));
                    }
                    p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, fade(*col, 0.65))));
                }

                // Sleek progress bar
                let bar_w = 280.0;
                let bar_h = 4.0;
                let bar_rect = Rect::from_center_size(center + Vec2::new(0.0, 206.0), Vec2::new(bar_w, bar_h));
                p.rect_filled(bar_rect, 2.0, fade(palette.border, 0.8));
                let fill_w = (bar_w * ease_out_cubic(progress)).max(6.0);
                let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_h));
                p.rect_filled(fill_rect, 2.0, fade(palette.accent, 1.0));

                let stage = if progress < 0.28 {
                    "Initializing native GPU renderer…"
                } else if progress < 0.58 {
                    "Loading IEC 60909 / 60364 & IEEE C37 / 1584 engines…"
                } else if progress < 0.85 {
                    "Preparing interactive Single-Line Diagram workspace…"
                } else {
                    "Ready"
                };
                p.text(
                    center + Vec2::new(0.0, 224.0),
                    Align2::CENTER_CENTER,
                    stage,
                    FontId::proportional(11.5),
                    fade(palette.text_muted, 0.9),
                );
            });
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}
