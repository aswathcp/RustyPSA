#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use egui::{Color32, CornerRadius, Pos2, Rect, Vec2};

const ICON_PNG: &[u8] = include_bytes!("../../../assets/icon.png");
#[cfg(all(target_os = "windows", has_embedded_app_exe))]
const APP_EXE_BYTES: &[u8] = include_bytes!(env!("RUSTYPSA_APP_EXE"));
#[cfg(not(all(target_os = "windows", has_embedded_app_exe)))]
const APP_EXE_BYTES: &[u8] = &[];
const APP_ICON_ICO: &[u8] = include_bytes!("../../../assets/icon.ico");
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone)]
struct ProgressState {
    fraction: f32,
    message: String,
    done: bool,
    error: Option<String>,
}

#[derive(PartialEq, Eq)]
enum Stage {
    Ready,
    Installing,
    Done,
    Error,
}

struct InstallerApp {
    stage: Stage,
    create_desktop_shortcut: bool,
    create_start_menu: bool,
    associate_rpsa: bool,
    launch_after: bool,
    install_dir: PathBuf,
    status_msg: String,
    progress: Arc<Mutex<ProgressState>>,
    icon_tex: Option<egui::TextureHandle>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>, icon_rgba: Option<(Vec<u8>, u32, u32)>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(11, 16, 27);
        visuals.override_text_color = None;
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        cc.egui_ctx.set_visuals(visuals);

        let icon_tex = icon_rgba.map(|(rgba, w, h)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx.load_texture("setup_icon", img, egui::TextureOptions::LINEAR)
        });

        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\Users\\Public".to_string());
        let install_dir = PathBuf::from(local_app).join("Programs").join("RustyPSA");

        Self {
            stage: Stage::Ready,
            create_desktop_shortcut: true,
            create_start_menu: true,
            associate_rpsa: true,
            launch_after: true,
            install_dir,
            status_msg: format!("Ready to install RustyPSA v{APP_VERSION} (~5 MB native binary)"),
            progress: Arc::new(Mutex::new(ProgressState {
                fraction: 0.0,
                message: String::new(),
                done: false,
                error: None,
            })),
            icon_tex,
        }
    }

    fn start_install(&mut self) {
        self.stage = Stage::Installing;
        let dir = self.install_dir.clone();
        let do_desk = self.create_desktop_shortcut;
        let do_sm = self.create_start_menu;
        let do_assoc = self.associate_rpsa;
        let do_launch = self.launch_after;
        let prog = Arc::clone(&self.progress);

        thread::spawn(move || {
            let set = |f: f32, msg: &str| {
                if let Ok(mut st) = prog.lock() {
                    st.fraction = f;
                    st.message = msg.to_string();
                }
            };
            set(0.10, "Preparing installation directory...");
            thread::sleep(Duration::from_millis(120));
            if let Err(e) = std::fs::create_dir_all(&dir) {
                if let Ok(mut st) = prog.lock() { st.error = Some(format!("Failed to create folder: {e}")); st.done = true; }
                return;
            }

            set(0.28, "Extracting rustypsa.exe...");
            let exe_path = dir.join("rustypsa.exe");
            if let Err(e) = std::fs::write(&exe_path, APP_EXE_BYTES) {
                if let Ok(mut st) = prog.lock() { st.error = Some(format!("Failed to write rustypsa.exe: {e}")); st.done = true; }
                return;
            }
            thread::sleep(Duration::from_millis(140));

            set(0.48, "Installing brand icons...");
            let ico_path = dir.join("icon.ico");
            if let Err(e) = std::fs::write(&ico_path, APP_ICON_ICO) {
                if let Ok(mut st) = prog.lock() { st.error = Some(format!("Failed to write icon.ico: {e}")); st.done = true; }
                return;
            }
            thread::sleep(Duration::from_millis(100));

            let exe_s = exe_path.display().to_string().replace('\'', "''");
            let dir_s = dir.display().to_string().replace('\'', "''");
            let ico_s = ico_path.display().to_string().replace('\'', "''");

            let mut ps = String::from("$ws = New-Object -ComObject WScript.Shell; ");
            if do_desk {
                set(0.64, "Creating Desktop shortcut...");
                ps.push_str(&format!(
                    "$desk = [Environment]::GetFolderPath('Desktop'); \
                     if (-not (Test-Path $desk)) {{ New-Item -ItemType Directory -Force -Path $desk | Out-Null }}; \
                     $s = $ws.CreateShortcut((Join-Path $desk 'RustyPSA.lnk')); \
                     $s.TargetPath = '{exe_s}'; $s.WorkingDirectory = '{dir_s}'; $s.IconLocation = '{ico_s},0'; \
                     $s.Description = 'RustyPSA Power System Analysis Suite'; $s.Save(); "
                ));
            }
            if do_sm {
                set(0.76, "Adding Start Menu entry...");
                ps.push_str(&format!(
                    "$sm = [Environment]::GetFolderPath('Programs'); \
                     if (-not (Test-Path $sm)) {{ New-Item -ItemType Directory -Force -Path $sm | Out-Null }}; \
                     $s = $ws.CreateShortcut((Join-Path $sm 'RustyPSA.lnk')); \
                     $s.TargetPath = '{exe_s}'; $s.WorkingDirectory = '{dir_s}'; $s.IconLocation = '{ico_s},0'; \
                     $s.Description = 'RustyPSA Power System Analysis Suite'; $s.Save(); "
                ));
            }
            if do_assoc {
                set(0.86, "Registering .rpsa file association...");
                ps.push_str(&format!(
                    "New-Item -Path 'HKCU:\\Software\\Classes\\.rpsa' -Force | Out-Null; \
                     Set-ItemProperty -Path 'HKCU:\\Software\\Classes\\.rpsa' -Name '(Default)' -Value 'RustyPSA.Project'; \
                     New-Item -Path 'HKCU:\\Software\\Classes\\RustyPSA.Project\\DefaultIcon' -Force | Out-Null; \
                     Set-ItemProperty -Path 'HKCU:\\Software\\Classes\\RustyPSA.Project\\DefaultIcon' -Name '(Default)' -Value '{ico_s},0'; \
                     New-Item -Path 'HKCU:\\Software\\Classes\\RustyPSA.Project\\shell\\open\\command' -Force | Out-Null; \
                     Set-ItemProperty -Path 'HKCU:\\Software\\Classes\\RustyPSA.Project\\shell\\open\\command' -Name '(Default)' -Value '\"{exe_s}\" \"%1\"'; "
                ));
            }
            ps.push_str(&format!(
                "$un = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RustyPSA'; \
                 New-Item -Path $un -Force | Out-Null; \
                 Set-ItemProperty -Path $un -Name 'DisplayName' -Value 'RustyPSA'; \
                 Set-ItemProperty -Path $un -Name 'DisplayVersion' -Value '{APP_VERSION}'; \
                 Set-ItemProperty -Path $un -Name 'Publisher' -Value 'RustyPSA Contributors'; \
                 Set-ItemProperty -Path $un -Name 'DisplayIcon' -Value '{ico_s},0'; \
                 Set-ItemProperty -Path $un -Name 'InstallLocation' -Value '{dir_s}'; \
                 Set-ItemProperty -Path $un -Name 'UninstallString' -Value 'powershell -NoProfile -Command \"Remove-Item -Recurse -Force ''{dir_s}''\"';"
            ));

            set(0.92, "Finalizing Windows integration...");
            match Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
                .status()
            {
                Ok(s) if s.success() => {}
                Ok(_) => {
                    if let Ok(mut st) = prog.lock() {
                        st.error = Some("Files installed, but shortcut/registry setup reported a warning.".to_string());
                        st.done = true;
                    }
                    return;
                }
                Err(e) => {
                    if let Ok(mut st) = prog.lock() {
                        st.error = Some(format!("Integration step failed: {e}"));
                        st.done = true;
                    }
                    return;
                }
            }

            if do_launch {
                let _ = Command::new(&exe_path).spawn();
            }

            set(1.0, "RustyPSA installed successfully!");
            thread::sleep(Duration::from_millis(180));
            if let Ok(mut st) = prog.lock() {
                st.done = true;
            }
        });
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time) as f32;
        ctx.request_repaint();

        if self.stage == Stage::Installing {
            if let Ok(st) = self.progress.lock() {
                self.status_msg = st.message.clone();
                if st.done {
                    if let Some(ref e) = st.error {
                        self.stage = Stage::Error;
                        self.status_msg = e.clone();
                    } else {
                        self.stage = Stage::Done;
                        self.status_msg = "RustyPSA installed successfully!".to_string();
                    }
                }
            }
        }

        let accent = Color32::from_rgb(34, 211, 238);
        let amber = Color32::from_rgb(245, 158, 11);
        let ok = Color32::from_rgb(34, 197, 94);
        let text = Color32::from_rgb(236, 242, 252);
        let muted = Color32::from_rgb(156, 173, 200);

        egui::CentralPanel::default().show(ctx, |ui| {
            // Animated header shimmer bar
            let (strip, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), egui::Sense::hover());
            let p = ui.painter_at(strip);
            let wave_x = ((t * 0.6).sin() * 0.5 + 0.5) * strip.width();
            p.rect_filled(strip, 2.0_f32, Color32::from_rgb(30, 41, 59));
            p.rect_filled(
                Rect::from_center_size(Pos2::new(strip.min.x + wave_x, strip.center().y), Vec2::new(150.0, 4.0)),
                2.0_f32,
                accent,
            );

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                if let Some(tex) = &self.icon_tex {
                    ui.image((tex.id(), egui::vec2(58.0, 58.0)));
                }
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("RustyPSA Setup").strong().size(24.0).color(text));
                    ui.label(egui::RichText::new(format!("Power System Analysis Suite  •  v{APP_VERSION}  •  Pure Rust")).color(muted).size(12.5));
                });
            });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);

            match self.stage {
                Stage::Ready => {
                    ui.label(egui::RichText::new("Install Location (Per-User, No Admin Required):").small().color(muted));
                    ui.monospace(egui::RichText::new(self.install_dir.display().to_string()).color(text));
                    ui.add_space(10.0);
                    ui.checkbox(&mut self.associate_rpsa, "Associate .rpsa project files with RustyPSA");
                    ui.checkbox(&mut self.create_desktop_shortcut, "Create Desktop shortcut (OneDrive-safe)");
                    ui.checkbox(&mut self.create_start_menu, "Add to Start Menu");
                    ui.checkbox(&mut self.launch_after, "Launch RustyPSA after installing");
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            egui::RichText::new("Install RustyPSA").strong().size(14.0).color(Color32::from_rgb(8, 15, 28)),
                        )
                        .fill(accent)
                        .min_size(Vec2::new(175.0, 36.0));
                        if ui.add(btn).clicked() {
                            self.start_install();
                        }
                        if ui.add_sized([90.0, 36.0], egui::Button::new("Cancel")).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                }
                Stage::Installing => {
                    let frac = self.progress.lock().map(|s| s.fraction).unwrap_or(0.0);
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(format!("Installing RustyPSA v{APP_VERSION}...")).strong().size(16.0).color(text));
                    ui.add_space(10.0);
                    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 8.0, 14.0), egui::Sense::hover());
                    let bp = ui.painter_at(bar_rect);
                    bp.rect_filled(bar_rect, 7.0_f32, Color32::from_rgb(30, 41, 59));
                    let fill_w = (bar_rect.width() * frac.clamp(0.04, 1.0)).max(14.0);
                    bp.rect_filled(Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 14.0)), 7.0_f32, accent);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(format!("{:.0}%  —  {}", frac * 100.0, self.status_msg)).color(muted));
                }
                Stage::Done => {
                    ui.label(egui::RichText::new("Installation Complete!").strong().size(18.0).color(ok));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("Installed to: {}", self.install_dir.display())).color(text));
                    ui.label(egui::RichText::new("Desktop shortcut, Start Menu entry, and .rpsa association created.").small().color(muted));
                    ui.add_space(18.0);
                    if ui.add_sized([140.0, 34.0], egui::Button::new(egui::RichText::new("Finish & Close").strong())).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                Stage::Error => {
                    ui.label(egui::RichText::new("Setup encountered an issue").strong().size(16.0).color(amber));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&self.status_msg).color(text));
                    ui.add_space(16.0);
                    if ui.button("Close").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(&self.status_msg).small().color(muted));
            });
        });
    }
}

fn load_icon() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn main() -> eframe::Result<()> {
    let icon = load_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("RustyPSA Setup")
        .with_inner_size([490.0, 350.0])
        .with_resizable(false);
    if let Some((ref rgba, w, h)) = icon {
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba: rgba.clone(),
            width: w,
            height: h,
        }));
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("RustyPSA Setup", options, Box::new(move |cc| Ok(Box::new(InstallerApp::new(cc, icon)))))
}
