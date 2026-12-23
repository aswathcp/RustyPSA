use rustypsa_core::{
    export_cim_xml, export_opendss, import_matpower_str, import_opendss, import_pandapower_json,
    import_spreadsheet_csv, preset_ieee_14_bus, preset_ieee_30_bus, preset_ieee_5_bus,
    preset_ieee_9_bus, preset_industrial_plant, BREAKER_RATINGS_KA, CABLE_LIBRARY, Project,
    ShortCircuitCase, Standard, TRANSFORMER_LIBRARY,
};
use rustypsa_solver::{
    compare_scenarios, compute_network_health_full, run_advanced, run_arc_flash_with_relays,
    run_cable_sizing, run_contingency, run_dc_load_flow, run_dc_pq_rel, run_design_ext,
    run_eigenvalue, run_grid_code, run_grounding, run_harmonics, run_hosting_capacity,
    run_load_flow, run_motor_starting, run_opf, run_planning, run_pv_curve, run_short_circuit,
    run_solver_crosscheck, run_tcc, run_time_series, run_transient_stability, run_v1_extras,
    run_wls_state_estimation, AdvancedResult, ArcFlashResult, CableSizingResult,
    ContingencyResult, CrossCheckResult, DcLoadFlowResult, DcPqRelResult, DesignExtResult,
    EigenvalueResult, EmissionsResult, GridCodeResult, GroundingResult, HarmonicsResult,
    HostingCapacityResult, LoadFlowResult, MeasurementKind, MotorStartingResult, NetworkHealth,
    OpfResult, PlanningResult, PvCurveResult, ScenarioComparison, ShortCircuitResult,
    StabilityResult, StateMeasurement, TccResult, TimeSeriesResult, WlsEstimateResult,
};

use crate::{
    panels,
    reports::{export_excel, export_pdf, ReportBundle},
    sld_canvas::{Selection, SldCanvas, ToolMode},
    splash::SplashScreen,
    theme::ThemeKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultTab {
    LoadFlow,
    Contingency,
    TimeSeries,
    Opf,
    ShortCircuit,
    ArcFlash,
    Tcc,
    PvCurve,
    MotorStarting,
    Stability,
    Eigenvalue,
    GridCode,
    Harmonics,
    CableSizing,
    Design,
    Grounding,
    DcPqRel,
    Advanced,
    Planning,
    V1Extras,
    LoadList,
    Log,
}

impl ResultTab {
    pub const ALL: [ResultTab; 22] = [
        ResultTab::LoadFlow,
        ResultTab::Contingency,
        ResultTab::TimeSeries,
        ResultTab::Opf,
        ResultTab::ShortCircuit,
        ResultTab::ArcFlash,
        ResultTab::Tcc,
        ResultTab::PvCurve,
        ResultTab::MotorStarting,
        ResultTab::Stability,
        ResultTab::Eigenvalue,
        ResultTab::GridCode,
        ResultTab::Harmonics,
        ResultTab::CableSizing,
        ResultTab::Design,
        ResultTab::Grounding,
        ResultTab::DcPqRel,
        ResultTab::Advanced,
        ResultTab::Planning,
        ResultTab::V1Extras,
        ResultTab::LoadList,
        ResultTab::Log,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ResultTab::LoadFlow => "Load Flow",
            ResultTab::Contingency => "N-1",
            ResultTab::TimeSeries => "Time Series",
            ResultTab::Opf => "OPF",
            ResultTab::ShortCircuit => "Short Circuit",
            ResultTab::ArcFlash => "Arc Flash",
            ResultTab::Tcc => "TCC / Relay",
            ResultTab::PvCurve => "P-V Curve",
            ResultTab::MotorStarting => "Motor Start",
            ResultTab::Stability => "Stability",
            ResultTab::Eigenvalue => "Eigenvalues",
            ResultTab::GridCode => "Grid Code",
            ResultTab::Harmonics => "Harmonics",
            ResultTab::CableSizing => "Cables",
            ResultTab::Design => "Design / 21 / CT",
            ResultTab::Grounding => "Grounding",
            ResultTab::DcPqRel => "DC / PQ / Rel.",
            ResultTab::Advanced => "WLS / MC / UFLS",
            ResultTab::Planning => "Planning",
            ResultTab::V1Extras => "87T / CO2 / Scen.",
            ResultTab::LoadList => "Load List",
            ResultTab::Log => "Log",
        }
    }
}

pub struct NewProjectDraft {
    pub open: bool,
    pub name: String,
    pub author: String,
    pub company: String,
    pub frequency_hz: f64,
    pub base_mva: f64,
    pub standard: Standard,
}

impl Default for NewProjectDraft {
    fn default() -> Self {
        Self {
            open: false,
            name: "Untitled Power System".to_string(),
            author: "Engineer".to_string(),
            company: "RustyPSA Studio".to_string(),
            frequency_hz: 50.0,
            base_mva: 100.0,
            standard: Standard::IEC,
        }
    }
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    Available { latest: String, url: String, asset_url: Option<String> },
    Downloading { latest: String },
    ReadyToInstall { latest: String, installer_path: std::path::PathBuf, sha256: String },
    Error(String),
}

pub struct AsyncAnalysisResult {
    pub lf: Option<LoadFlowResult>,
    pub sc: Option<ShortCircuitResult>,
    pub af: Option<ArcFlashResult>,
    pub ms: Option<MotorStartingResult>,
    pub cs: Option<CableSizingResult>,
    pub harm: Option<HarmonicsResult>,
    pub tcc: Option<TccResult>,
    pub stab: Option<StabilityResult>,
    pub gnd: Option<GroundingResult>,
    pub cont: Option<ContingencyResult>,
    pub ts: Option<TimeSeriesResult>,
    pub pv: Option<PvCurveResult>,
    pub opf: Option<OpfResult>,
    pub eigen: Option<EigenvalueResult>,
    pub gc: Option<GridCodeResult>,
    pub plan: Option<PlanningResult>,
    pub design: Option<DesignExtResult>,
    pub dc_pq_rel: Option<DcPqRelResult>,
    pub dc_lf: Option<DcLoadFlowResult>,
    pub hc: Option<HostingCapacityResult>,
    pub wls: Option<WlsEstimateResult>,
    pub advanced: Option<AdvancedResult>,
    pub v1_extras: Option<EmissionsResult>,
    pub health: Option<NetworkHealth>,
    pub crosscheck: Option<CrossCheckResult>,
    pub error: Option<String>,
    pub log_line: String,
}

pub struct RustyPsaApp {
    pub project: Project,
    pub current_file: Option<std::path::PathBuf>,
    pub dirty: bool,
    pub undo_stack: Vec<Project>,
    pub redo_stack: Vec<Project>,
    pub inspector_undo_pending: Option<(Project, bool)>,
    pub new_dialog: NewProjectDraft,
    pub params_dialog_open: bool,
    pub params_draft: Option<(Standard, rustypsa_core::ShortCircuitParams)>,
    pub library_open: bool,
    pub health_dashboard_open: bool,
    pub sc_dashboard_open: bool,
    pub af_dashboard_open: bool,
    pub crosscheck_open: bool,
    pub show_experimental_studies: bool,
    pub sim_anim_until: f64,
    pub health: Option<NetworkHealth>,
    pub crosscheck: Option<CrossCheckResult>,
    pub plan_result: Option<PlanningResult>,
    pub design_result: Option<DesignExtResult>,
    pub dc_pq_rel_result: Option<DcPqRelResult>,
    pub dc_lf_result: Option<DcLoadFlowResult>,
    pub hc_result: Option<HostingCapacityResult>,
    pub wls_result: Option<WlsEstimateResult>,
    pub baseline_project: Option<Project>,
    pub scenario_cmp: Option<ScenarioComparison>,
    pub advanced_result: Option<AdvancedResult>,
    pub v1_result: Option<EmissionsResult>,
    pub pinned_baseline: Option<(String, f64, f64)>, // (name, gen_mw, loss_mw)
    pub theme: ThemeKind,
    pub splash: SplashScreen,
    pub canvas: SldCanvas,
    pub selection: Selection,
    pub active_tab: ResultTab,
    pub lf_result: Option<LoadFlowResult>,
    pub sc_result: Option<ShortCircuitResult>,
    pub af_result: Option<ArcFlashResult>,
    pub ms_result: Option<MotorStartingResult>,
    pub cs_result: Option<CableSizingResult>,
    pub harm_result: Option<HarmonicsResult>,
    pub tcc_result: Option<TccResult>,
    pub stab_result: Option<StabilityResult>,
    pub gnd_result: Option<GroundingResult>,
    pub cont_result: Option<ContingencyResult>,
    pub ts_result: Option<TimeSeriesResult>,
    pub pv_result: Option<PvCurveResult>,
    pub opf_result: Option<OpfResult>,
    pub eigen_result: Option<EigenvalueResult>,
    pub gc_result: Option<GridCodeResult>,
    pub last_error: Option<String>,
    pub status_toast: Option<(String, f64)>,
    pub log_lines: Vec<String>,
    pub request_fit: bool,
    pub icon_texture: Option<egui::TextureHandle>,
    pub update_dialog_open: bool,
    pub update_state: std::sync::Arc<std::sync::Mutex<UpdateStatus>>,
    pub auto_update_checked: bool,
    pub update_banner_dismissed: bool,
    pub clipboard_bus: Option<rustypsa_core::Bus>,
    pub needs_async_rerun: bool,
    pub confirm_close_open: bool,
    pub results_stale: bool,
    pub running_analyses: bool,
    pub pending_analysis: std::sync::Arc<std::sync::Mutex<Option<AsyncAnalysisResult>>>,
    pub af_label_review_open: bool,
    pub af_reviewer_name: String,
    pub af_review_confirmed: bool,
}

pub use crate::updater::{
    is_version_newer, parse_expected_sha256, parse_github_release_json, verify_sha256_match,
};

impl RustyPsaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, icon_rgba: Option<(Vec<u8>, u32, u32)>) -> Self {
        let theme = ThemeKind::ObsidianDark;
        theme.apply(&cc.egui_ctx);

        let icon_texture = icon_rgba.map(|(rgba, w, h)| {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            cc.egui_ctx.load_texture("rustypsa_icon", img, egui::TextureOptions::LINEAR)
        });

        let mut app = Self {
            project: preset_industrial_plant(),
            current_file: None,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            inspector_undo_pending: None,
            new_dialog: NewProjectDraft::default(),
            params_dialog_open: false,
            params_draft: None,
            library_open: false,
            health_dashboard_open: false,
            sc_dashboard_open: false,
            af_dashboard_open: false,
            crosscheck_open: false,
            show_experimental_studies: false,
            sim_anim_until: 0.0,
            health: None,
            crosscheck: None,
            plan_result: None,
            design_result: None,
            dc_pq_rel_result: None,
            dc_lf_result: None,
            hc_result: None,
            wls_result: None,
            baseline_project: None,
            scenario_cmp: None,
            advanced_result: None,
            v1_result: None,
            pinned_baseline: None,
            theme,
            splash: SplashScreen::new(),
            canvas: SldCanvas::new(),
            selection: Selection::None,
            active_tab: ResultTab::LoadFlow,
            lf_result: None,
            sc_result: None,
            af_result: None,
            ms_result: None,
            cs_result: None,
            harm_result: None,
            tcc_result: None,
            stab_result: None,
            gnd_result: None,
            cont_result: None,
            ts_result: None,
            pv_result: None,
            opf_result: None,
            eigen_result: None,
            gc_result: None,
            last_error: None,
            status_toast: None,
            log_lines: Vec::new(),
            request_fit: true,
            icon_texture,
            update_dialog_open: false,
            update_state: std::sync::Arc::new(std::sync::Mutex::new(UpdateStatus::Idle)),
            auto_update_checked: false,
            update_banner_dismissed: false,
            clipboard_bus: None,
            needs_async_rerun: false,
            confirm_close_open: false,
            results_stale: false,
            running_analyses: false,
            pending_analysis: std::sync::Arc::new(std::sync::Mutex::new(None)),
            af_label_review_open: false,
            af_reviewer_name: String::new(),
            af_review_confirmed: false,
        };
        app.log(format!(
            "{} v{} initialized ({} analysis modules ready).",
            rustypsa_core::APP_NAME,
            rustypsa_core::APP_VERSION,
            ResultTab::ALL.len() - 1
        ));
        app.run_all_analyses();
        app
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.project.clone());
        if self.undo_stack.len() > 40 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.dirty = true;
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.project.clone());
            self.project = prev;
            self.selection = Selection::None;
            self.dirty = true;
            self.results_stale = true;
            self.needs_async_rerun = true;
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.project.clone());
            self.project = next;
            self.selection = Selection::None;
            self.dirty = true;
            self.results_stale = true;
            self.needs_async_rerun = true;
        }
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        self.log_lines.push(msg.into());
        if self.log_lines.len() > 250 {
            self.log_lines.remove(0);
        }
    }

    pub fn toast(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        self.status_toast = Some((msg.into(), now + 3.5));
    }

    pub fn trigger_sim_animation(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.sim_anim_until = now + 0.75;
        ctx.request_repaint();
    }

    pub fn clear_all_results(&mut self) {
        self.lf_result = None;
        self.sc_result = None;
        self.af_result = None;
        self.ms_result = None;
        self.cs_result = None;
        self.harm_result = None;
        self.tcc_result = None;
        self.stab_result = None;
        self.gnd_result = None;
        self.cont_result = None;
        self.ts_result = None;
        self.pv_result = None;
        self.opf_result = None;
        self.eigen_result = None;
        self.gc_result = None;
        self.plan_result = None;
        self.design_result = None;
        self.dc_pq_rel_result = None;
        self.advanced_result = None;
        self.v1_result = None;
        self.health = None;
        self.crosscheck = None;
        self.last_error = None;
    }

    fn reset_project_view_state(&mut self) {
        self.clear_all_results();
        self.pinned_baseline = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.selection = Selection::None;
        self.canvas.dragging_bus = None;
        self.canvas.dragging_palette_tool = None;
        self.canvas.pending_from_bus = None;
        self.canvas.pan = egui::Vec2::ZERO;
        self.canvas.zoom = 1.0;
        self.active_tab = ResultTab::LoadFlow;
        self.params_dialog_open = false;
        self.new_dialog.open = false;
        self.log_lines.clear();
        self.request_fit = true;
    }

    pub fn create_blank_project(&mut self) {
        let d = &self.new_dialog;
        let mut p = Project::new(d.name.trim(), "Custom power system model created in RustyPSA.");
        p.settings.author = d.author.clone();
        p.settings.company = d.company.clone();
        p.settings.frequency_hz = d.frequency_hz;
        p.settings.base_mva = d.base_mva;
        p.settings.standard = d.standard;
        self.project = p;
        self.current_file = None;
        self.dirty = true;
        self.reset_project_view_state();
        self.canvas.set_tool(ToolMode::AddBus);
        self.log(format!("Created blank project '{}'. Click or drag elements onto the canvas.", self.project.name));
    }

    pub fn load_preset(&mut self, idx: usize) {
        self.project = match idx {
            0 => preset_industrial_plant(),
            1 => preset_ieee_9_bus(),
            2 => preset_ieee_14_bus(),
            3 => preset_ieee_30_bus(),
            _ => preset_ieee_5_bus(),
        };
        self.current_file = None;
        self.dirty = false;
        self.reset_project_view_state();
        self.canvas.set_tool(ToolMode::Select);
        self.log(format!("Loaded preset: {}", self.project.name));
        self.run_all_analyses();
    }

    pub fn auto_layout(&mut self) {
        if self.project.buses.is_empty() { return; }
        self.push_undo();
        let (mut hv, mut mv, mut lv) = (Vec::new(), Vec::new(), Vec::new());
        for (i, b) in self.project.buses.iter().enumerate() {
            if b.nominal_kv >= 66.0 { hv.push(i); }
            else if b.nominal_kv >= 1.0 { mv.push(i); }
            else { lv.push(i); }
        }
        let mut cursor_y = -320.0_f32;
        let max_per_row = 6_usize;
        for indices in [hv, mv, lv] {
            if indices.is_empty() { continue; }
            for chunk in indices.chunks(max_per_row) {
                let count = chunk.len() as f32;
                for (k, &idx) in chunk.iter().enumerate() {
                    self.project.buses[idx].x = (k as f32 - (count - 1.0) * 0.5) * 340.0;
                    self.project.buses[idx].y = cursor_y;
                }
                cursor_y += 230.0;
            }
            cursor_y += 60.0;
        }
        self.request_fit = true;
        self.log("Applied automatic voltage-tier layout (HV -> MV -> LV).");
    }

    /// Run the full analysis suite asynchronously on a background thread so the UI never freezes.
    pub fn start_analyses_async(&mut self, ctx: &egui::Context) {
        if self.running_analyses || self.project.buses.is_empty() {
            if self.project.buses.is_empty() {
                self.clear_all_results();
                self.results_stale = false;
            }
            return;
        }
        self.running_analyses = true;
        let proj = self.project.clone();
        let slot = std::sync::Arc::clone(&self.pending_analysis);
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let mut error = None;
            let lf = match run_load_flow(&proj) {
                Ok(r) => Some(r),
                Err(e) => {
                    error = Some(e.to_string());
                    None
                }
            };
            let log_line = if let Some(ref r) = lf {
                format!(
                    "Load Flow ({}): converged={} ({} iter, {} us), loss={:.3} MW [async]",
                    r.method.label(), r.converged, r.iterations, r.solve_time_us, r.total_loss_mw
                )
            } else {
                format!("Load Flow error: {}", error.as_deref().unwrap_or("unknown"))
            };
            let (sc, af, tcc, gnd, gc) = match run_short_circuit(&proj) {
                Ok(sc_r) => {
                    let af_r = Some(run_arc_flash_with_relays(&proj, &sc_r));
                    let tcc_r = Some(run_tcc(&proj, Some(&sc_r)));
                    let gnd_r = Some(run_grounding(&proj, Some(&sc_r)));
                    let gc_r = Some(run_grid_code(&proj, Some(&sc_r)));
                    (Some(sc_r), af_r, tcc_r, gnd_r, gc_r)
                }
                Err(_) => (
                    None,
                    None,
                    Some(run_tcc(&proj, None)),
                    Some(run_grounding(&proj, None)),
                    Some(run_grid_code(&proj, None)),
                ),
            };
            let ms = run_motor_starting(&proj).ok();
            let cs = Some(run_cable_sizing(&proj, lf.as_ref(), sc.as_ref()));
            let harm = run_harmonics(&proj, lf.as_ref()).ok();
            let stab = Some(run_transient_stability(&proj, lf.as_ref()));
            let cont = Some(run_contingency(&proj));
            let ts = Some(run_time_series(&proj));
            let pv = Some(run_pv_curve(&proj));
            let opf = Some(run_opf(&proj));
            let eigen = Some(run_eigenvalue(&proj));
            let plan = Some(run_planning(&proj, lf.as_ref(), sc.as_ref()));
            let design = Some(run_design_ext(&proj, lf.as_ref(), sc.as_ref()));
            let dc_pq_rel = Some(run_dc_pq_rel(&proj, lf.as_ref()));
            let dc_lf = run_dc_load_flow(&proj).ok();
            let hc = proj.buses.iter().find(|b| b.bus_type == rustypsa_core::BusType::PQ && b.system == rustypsa_core::BusSystem::AC)
                .and_then(|b| run_hosting_capacity(&proj, b.id, 100.0).ok());
            let wls = lf.as_ref().and_then(|lfr| {
                let bmva = proj.settings.base_mva.max(1e-6);
                let mut meas = Vec::with_capacity(lfr.buses.len() * 3);
                for br in &lfr.buses {
                    meas.push(StateMeasurement { bus_id: br.bus_id, kind: MeasurementKind::VoltageMagPu, value: br.v_pu, sigma: 0.005 });
                    meas.push(StateMeasurement { bus_id: br.bus_id, kind: MeasurementKind::ActiveInjPu, value: (br.p_gen_mw - br.p_load_mw) / bmva, sigma: 0.01 });
                    meas.push(StateMeasurement { bus_id: br.bus_id, kind: MeasurementKind::ReactiveInjPu, value: (br.q_gen_mvar - br.q_load_mvar) / bmva, sigma: 0.01 });
                }
                run_wls_state_estimation(&proj, &meas).ok()
            });
            let advanced = Some(run_advanced(&proj, lf.as_ref()));
            let v1_extras = Some(run_v1_extras(&proj, lf.as_ref()));
            let health = Some(compute_network_health_full(
                &proj,
                lf.as_ref(),
                sc.as_ref(),
                af.as_ref(),
                cont.as_ref(),
                harm.as_ref(),
                pv.as_ref(),
                stab.as_ref(),
                gnd.as_ref(),
            ));
            let crosscheck = Some(run_solver_crosscheck(&proj));

            if let Ok(mut guard) = slot.lock() {
                *guard = Some(AsyncAnalysisResult {
                    lf, sc, af, ms, cs, harm, tcc, stab, gnd, cont, ts, pv, opf, eigen, gc,
                    plan, design, dc_pq_rel, dc_lf, hc, wls, advanced, v1_extras, health, crosscheck, error, log_line,
                });
            }
            ctx_clone.request_repaint();
        });
    }

    pub fn poll_background_analyses(&mut self) {
        let taken = self.pending_analysis.lock().ok().and_then(|mut g| g.take());
        if let Some(res) = taken {
            self.lf_result = res.lf;
            self.sc_result = res.sc;
            self.af_result = res.af;
            self.ms_result = res.ms;
            self.cs_result = res.cs;
            self.harm_result = res.harm;
            self.tcc_result = res.tcc;
            self.stab_result = res.stab;
            self.gnd_result = res.gnd;
            self.cont_result = res.cont;
            self.ts_result = res.ts;
            self.pv_result = res.pv;
            self.opf_result = res.opf;
            self.eigen_result = res.eigen;
            self.gc_result = res.gc;
            self.plan_result = res.plan;
            self.design_result = res.design;
            self.dc_pq_rel_result = res.dc_pq_rel;
            self.dc_lf_result = res.dc_lf;
            self.hc_result = res.hc;
            self.wls_result = res.wls;
            self.advanced_result = res.advanced;
            self.v1_result = res.v1_extras;
            self.health = res.health;
            self.crosscheck = res.crosscheck;
            self.last_error = res.error;
            self.log(res.log_line);
            self.results_stale = false;
            self.running_analyses = false;
        }
    }

    pub fn run_all_analyses(&mut self) {
        self.clear_all_results();
        self.results_stale = false;
        if self.project.buses.is_empty() { return; }

        match run_load_flow(&self.project) {
            Ok(res) => {
                self.log(format!("Load Flow ({}): converged={} ({} iter, {} us), loss={:.3} MW", res.method.label(), res.converged, res.iterations, res.solve_time_us, res.total_loss_mw));
                self.lf_result = Some(res);
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
                self.log(format!("Load Flow error: {e}"));
                self.lf_result = None;
            }
        }

        match run_short_circuit(&self.project) {
            Ok(sc) => {
                self.af_result = Some(run_arc_flash_with_relays(&self.project, &sc));
                self.tcc_result = Some(run_tcc(&self.project, Some(&sc)));
                self.gnd_result = Some(run_grounding(&self.project, Some(&sc)));
                self.gc_result = Some(run_grid_code(&self.project, Some(&sc)));
                self.sc_result = Some(sc);
            }
            Err(e) => {
                self.log(format!("Short Circuit error: {e}"));
                self.sc_result = None;
                self.af_result = None;
                self.tcc_result = Some(run_tcc(&self.project, None));
                self.gnd_result = Some(run_grounding(&self.project, None));
                self.gc_result = Some(run_grid_code(&self.project, None));
            }
        }

        self.ms_result = run_motor_starting(&self.project).ok();
        self.cs_result = Some(run_cable_sizing(&self.project, self.lf_result.as_ref(), self.sc_result.as_ref()));
        self.harm_result = run_harmonics(&self.project, self.lf_result.as_ref()).ok();
        self.stab_result = Some(run_transient_stability(&self.project, self.lf_result.as_ref()));
        self.cont_result = Some(run_contingency(&self.project));
        self.ts_result = Some(run_time_series(&self.project));
        self.pv_result = Some(run_pv_curve(&self.project));
        self.opf_result = Some(run_opf(&self.project));
        self.eigen_result = Some(run_eigenvalue(&self.project));
        self.plan_result = Some(run_planning(&self.project, self.lf_result.as_ref(), self.sc_result.as_ref()));
        self.design_result = Some(run_design_ext(&self.project, self.lf_result.as_ref(), self.sc_result.as_ref()));
        self.dc_pq_rel_result = Some(run_dc_pq_rel(&self.project, self.lf_result.as_ref()));
        self.dc_lf_result = run_dc_load_flow(&self.project).ok();
        self.hc_result = self.project.buses.iter()
            .find(|b| b.bus_type == rustypsa_core::BusType::PQ && b.system == rustypsa_core::BusSystem::AC)
            .and_then(|b| run_hosting_capacity(&self.project, b.id, 100.0).ok());
        self.wls_result = self.lf_result.as_ref().and_then(|lfr| {
            let bmva = self.project.settings.base_mva.max(1e-6);
            let mut meas = Vec::with_capacity(lfr.buses.len() * 3);
            for br in &lfr.buses {
                meas.push(StateMeasurement { bus_id: br.bus_id, kind: MeasurementKind::VoltageMagPu, value: br.v_pu, sigma: 0.005 });
                meas.push(StateMeasurement { bus_id: br.bus_id, kind: MeasurementKind::ActiveInjPu, value: (br.p_gen_mw - br.p_load_mw) / bmva, sigma: 0.01 });
                meas.push(StateMeasurement { bus_id: br.bus_id, kind: MeasurementKind::ReactiveInjPu, value: (br.q_gen_mvar - br.q_load_mvar) / bmva, sigma: 0.01 });
            }
            run_wls_state_estimation(&self.project, &meas).ok()
        });
        if let Some(ref base) = self.baseline_project {
            self.scenario_cmp = compare_scenarios(base, &self.project).ok();
        }
        self.advanced_result = Some(run_advanced(&self.project, self.lf_result.as_ref()));
        self.v1_result = Some(run_v1_extras(&self.project, self.lf_result.as_ref()));
        self.health = Some(compute_network_health_full(
            &self.project,
            self.lf_result.as_ref(),
            self.sc_result.as_ref(),
            self.af_result.as_ref(),
            self.cont_result.as_ref(),
            self.harm_result.as_ref(),
            self.pv_result.as_ref(),
            self.stab_result.as_ref(),
            self.gnd_result.as_ref(),
        ));
        self.crosscheck = Some(run_solver_crosscheck(&self.project));
    }

    pub fn open_project_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new().add_filter("RustyPSA Project (*.rpsa)", &["rpsa", "json"]).pick_file() {
            match std::fs::read_to_string(&path).and_then(|s| Project::from_json_str(&s).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))) {
                Ok(proj) => {
                    self.project = proj;
                    self.current_file = Some(path.clone());
                    self.dirty = false;
                    self.reset_project_view_state();
                    self.canvas.set_tool(ToolMode::Select);
                    self.log(format!("Opened project: {}", path.display()));
                    self.toast(ctx, format!("Opened {}", path.file_name().unwrap_or_default().to_string_lossy()));
                    self.run_all_analyses();
                }
                Err(e) => {
                    self.last_error = Some(format!("Failed to open project: {e}"));
                    self.toast(ctx, format!("Open ERROR: {e}"));
                }
            }
        }
    }

    pub fn save_project(&mut self, ctx: &egui::Context, save_as: bool) {
        let target = if !save_as { self.current_file.clone() } else { None }.or_else(|| {
            let safe_name = sanitize_filename(&self.project.name);
            rfd::FileDialog::new().set_file_name(format!("{safe_name}.rpsa")).add_filter("RustyPSA Project (*.rpsa)", &["rpsa"]).save_file()
        });
        if let Some(path) = target {
            match self.project.to_rpsa_json().and_then(|json| std::fs::write(&path, json).map_err(rustypsa_core::CoreError::Io)) {
                Ok(()) => {
                    self.current_file = Some(path.clone());
                    self.dirty = false;
                    self.log(format!("Saved project: {}", path.display()));
                    self.toast(ctx, format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()));
                }
                Err(e) => {
                    self.last_error = Some(format!("Failed to save project: {e}"));
                    self.toast(ctx, format!("Save ERROR: {e}"));
                }
            }
        }
    }

    fn report_bundle(&self) -> ReportBundle<'_> {
        ReportBundle {
            project: &self.project,
            health: self.health.as_ref(),
            lf: self.lf_result.as_ref(),
            sc: self.sc_result.as_ref(),
            af: self.af_result.as_ref(),
            ms: self.ms_result.as_ref(),
            cs: self.cs_result.as_ref(),
            harm: self.harm_result.as_ref(),
            tcc: self.tcc_result.as_ref(),
            stab: self.stab_result.as_ref(),
            gnd: self.gnd_result.as_ref(),
            cont: self.cont_result.as_ref(),
            ts: self.ts_result.as_ref(),
            pv: self.pv_result.as_ref(),
            opf: self.opf_result.as_ref(),
            eigen: self.eigen_result.as_ref(),
            gc: self.gc_result.as_ref(),
            plan: self.plan_result.as_ref(),
            design: self.design_result.as_ref(),
            dc_pq_rel: self.dc_pq_rel_result.as_ref(),
            advanced: self.advanced_result.as_ref(),
            v1_extras: self.v1_result.as_ref(),
        }
    }

    pub fn export_excel_dialog(&mut self, ctx: &egui::Context) {
        let safe_name = sanitize_filename(&self.project.name);
        if let Some(mut path) = rfd::FileDialog::new().set_file_name(format!("{safe_name}_report.xlsx")).add_filter("Excel Workbook (*.xlsx)", &["xlsx"]).save_file() {
            if path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() != "xlsx" {
                path.set_extension("xlsx");
            }
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            let res = export_excel(&path, &self.report_bundle());
            match res {
                Ok(()) => {
                    self.log(format!("Exported Excel report: {}", path.display()));
                    self.toast(ctx, format!("Saved Excel: {}", path.file_name().unwrap_or_default().to_string_lossy()));
                }
                Err(e) => {
                    self.last_error = Some(format!("Excel export failed: {e}"));
                    self.toast(ctx, format!("Excel ERROR: {e}"));
                }
            }
        }
    }

    pub fn export_pdf_dialog(&mut self, ctx: &egui::Context) {
        let safe_name = sanitize_filename(&self.project.name);
        if let Some(mut path) = rfd::FileDialog::new().set_file_name(format!("{safe_name}_report.pdf")).add_filter("PDF Report (*.pdf)", &["pdf"]).save_file() {
            if path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() != "pdf" {
                path.set_extension("pdf");
            }
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            let res = export_pdf(&path, &self.report_bundle());
            match res {
                Ok(()) => {
                    self.log(format!("Exported PDF report: {}", path.display()));
                    self.toast(ctx, format!("Saved PDF: {}", path.file_name().unwrap_or_default().to_string_lossy()));
                }
                Err(e) => {
                    self.last_error = Some(format!("PDF export failed: {e}"));
                    self.toast(ctx, format!("PDF ERROR: {e}"));
                }
            }
        }
    }

    pub fn import_opendss_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("OpenDSS Script (*.dss)", &["dss"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Imported OpenDSS");
                    match import_opendss(&text, stem) {
                        Ok(proj) => {
                            let nb = proj.buses.len();
                            let nbr = proj.branches.len();
                            self.project = proj;
                            self.current_file = None;
                            self.dirty = true;
                            self.reset_project_view_state();
                            self.canvas.set_tool(ToolMode::Select);
                            self.log(format!("Imported OpenDSS '{}': {nb} buses, {nbr} branches.", path.display()));
                            self.toast(ctx, format!("Imported OpenDSS ({nb} buses, {nbr} branches)"));
                            self.run_all_analyses();
                        }
                        Err(e) => {
                            self.last_error = Some(format!("OpenDSS import error: {e}"));
                            self.toast(ctx, format!("OpenDSS ERROR: {e}"));
                        }
                    }
                }
                Err(e) => {
                    self.last_error = Some(format!("Failed to read .dss file: {e}"));
                    self.toast(ctx, format!("File read ERROR: {e}"));
                }
            }
        }
    }

    pub fn import_matpower_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("MATPOWER Case (*.m)", &["m"])
            .pick_file()
        {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("MATPOWER Import");
                match import_matpower_str(stem, &text) {
                    Ok(proj) => {
                        let (nb, nbr) = (proj.buses.len(), proj.branches.len());
                        self.project = proj;
                        self.current_file = None;
                        self.dirty = true;
                        self.reset_project_view_state();
                        self.canvas.set_tool(ToolMode::Select);
                        self.toast(ctx, format!("Imported MATPOWER ({nb} buses, {nbr} branches)"));
                        self.run_all_analyses();
                    }
                    Err(e) => self.toast(ctx, format!("MATPOWER ERROR: {e}")),
                }
            }
        }
    }

    pub fn import_pandapower_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("pandapower JSON (*.json)", &["json"])
            .pick_file()
        {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("pandapower Import");
                match import_pandapower_json(stem, &text) {
                    Ok(proj) => {
                        let (nb, nbr) = (proj.buses.len(), proj.branches.len());
                        self.project = proj;
                        self.current_file = None;
                        self.dirty = true;
                        self.reset_project_view_state();
                        self.canvas.set_tool(ToolMode::Select);
                        self.toast(ctx, format!("Imported pandapower ({nb} buses, {nbr} branches)"));
                        self.run_all_analyses();
                    }
                    Err(e) => self.toast(ctx, format!("pandapower ERROR: {e}")),
                }
            }
        }
    }

    pub fn import_csv_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Spreadsheet CSV (*.csv)", &["csv"])
            .pick_file()
        {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("CSV Import");
                match import_spreadsheet_csv(stem, &text) {
                    Ok(proj) => {
                        let (nb, nbr) = (proj.buses.len(), proj.branches.len());
                        self.project = proj;
                        self.current_file = None;
                        self.dirty = true;
                        self.reset_project_view_state();
                        self.canvas.set_tool(ToolMode::Select);
                        self.toast(ctx, format!("Imported CSV ({nb} buses, {nbr} branches)"));
                        self.run_all_analyses();
                    }
                    Err(e) => self.toast(ctx, format!("CSV ERROR: {e}")),
                }
            }
        }
    }

    pub fn pin_baseline_snapshot(&mut self, ctx: &egui::Context) {
        self.baseline_project = Some(self.project.clone());
        self.scenario_cmp = compare_scenarios(&self.project, &self.project).ok();
        self.toast(ctx, format!("Pinned scenario baseline: {}", self.project.name));
    }

    pub fn check_for_updates(&mut self, ctx: &egui::Context) {
        self.update_dialog_open = true;
        {
            let mut st = self.update_state.lock().unwrap();
            if matches!(*st, UpdateStatus::Checking) {
                return;
            }
            *st = UpdateStatus::Checking;
        }
        let state = std::sync::Arc::clone(&self.update_state);
        let ctx_clone = ctx.clone();
        let current = rustypsa_core::APP_VERSION.to_string();

        std::thread::spawn(move || {
            let api_url = "https://api.github.com/repos/aswathcp/RustyPSA/releases/latest";
            let releases_url = "https://github.com/aswathcp/RustyPSA/releases/latest".to_string();

            let mut cmd = if cfg!(target_os = "windows") {
                let mut c = std::process::Command::new("powershell");
                c.args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &format!(
                        "try {{ (Invoke-RestMethod -Uri '{api_url}' -Headers @{{'User-Agent'='RustyPSA'}} -TimeoutSec 8) | ConvertTo-Json -Depth 4 -Compress }} catch {{ '' }}"
                    ),
                ]);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
                }
                c
            } else {
                let mut c = std::process::Command::new("curl");
                c.args(["-fsSL", "--max-time", "8", "-H", "User-Agent: RustyPSA", api_url]);
                c
            };

            let result = match cmd.output() {
                Ok(o) if o.status.success() => {
                    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    let (tag, asset_url) = if s.starts_with('{') {
                        parse_github_release_json(&s).unwrap_or_else(|| (String::new(), None))
                    } else if let Some((t, a)) = s.split_once('|') {
                        let asset = if a.trim().is_empty() { None } else { Some(a.trim().to_string()) };
                        (t.trim().to_string(), asset)
                    } else {
                        (s, None)
                    };
                    if tag.is_empty() {
                        UpdateStatus::Error("Could not reach GitHub Releases. Please check your internet connection.".to_string())
                    } else if is_version_newer(&tag, &current) {
                        UpdateStatus::Available {
                            latest: tag,
                            url: releases_url,
                            asset_url,
                        }
                    } else {
                        UpdateStatus::UpToDate(current)
                    }
                }
                Ok(_) => UpdateStatus::Error("GitHub API request failed or timed out.".to_string()),
                Err(e) => UpdateStatus::Error(format!("Update check failed: {e}")),
            };

            if let Ok(mut st) = state.lock() {
                *st = result;
            }
            ctx_clone.request_repaint();
        });
    }

    pub fn start_update_download(&mut self, ctx: &egui::Context, latest: String, asset_url: String) {
        let state = std::sync::Arc::clone(&self.update_state);
        let ctx_clone = ctx.clone();
        if let Ok(mut st) = state.lock() {
            *st = UpdateStatus::Downloading { latest: latest.clone() };
        }
        std::thread::spawn(move || {
            let asset_name = asset_url.rsplit('/').next().unwrap_or("RustyPSA-Update");
            let dest = std::env::temp_dir().join(asset_name);
            let ok = if cfg!(target_os = "windows") {
                let mut cmd = std::process::Command::new("powershell");
                cmd.args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &format!(
                        "Invoke-WebRequest -Uri '{asset_url}' -OutFile '{}' -UseBasicParsing -TimeoutSec 120",
                        dest.display()
                    ),
                ]);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                cmd.status().map(|s| s.success()).unwrap_or(false) && dest.exists()
            } else {
                std::process::Command::new("curl")
                    .args(["-fsSL", "--max-time", "120", "-o", &dest.to_string_lossy(), &asset_url])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                    && dest.exists()
            };

            let sha256 = if ok {
                if cfg!(target_os = "windows") {
                    let mut hc = std::process::Command::new("powershell");
                    hc.args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        &format!("(Get-FileHash -Algorithm SHA256 -Path '{}').Hash", dest.display()),
                    ]);
                    #[cfg(target_os = "windows")]
                    {
                        use std::os::windows::process::CommandExt;
                        hc.creation_flags(0x0800_0000);
                    }
                    hc.output()
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                        .unwrap_or_default()
                } else if cfg!(target_os = "macos") {
                    std::process::Command::new("shasum")
                        .args(["-a", "256", &dest.to_string_lossy()])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().next().map(String::from))
                        .unwrap_or_default()
                } else {
                    std::process::Command::new("sha256sum")
                        .arg(&dest)
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().next().map(String::from))
                        .unwrap_or_default()
                }
            } else {
                String::new()
            };
            // Verify against published SHA256SUMS.txt in the same GitHub release
            let sums_url = asset_url
                .rsplit_once('/')
                .map(|(base, _)| format!("{base}/SHA256SUMS.txt"))
                .unwrap_or_default();
            let sums_text = if ok && !sums_url.is_empty() {
                if cfg!(target_os = "windows") {
                    let mut sc = std::process::Command::new("powershell");
                    sc.args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-WindowStyle",
                        "Hidden",
                        "-Command",
                        &format!("try {{ (Invoke-WebRequest -Uri '{sums_url}' -UseBasicParsing -TimeoutSec 15).Content }} catch {{ '' }}"),
                    ]);
                    #[cfg(target_os = "windows")]
                    {
                        use std::os::windows::process::CommandExt;
                        sc.creation_flags(0x0800_0000);
                    }
                    sc.output()
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                        .unwrap_or_default()
                } else {
                    std::process::Command::new("curl")
                        .args(["-fsSL", "--max-time", "15", &sums_url])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                        .unwrap_or_default()
                }
            } else {
                String::new()
            };
            let verified = parse_expected_sha256(&sums_text, asset_name)
                .map(|exp| verify_sha256_match(&sha256, &exp))
                .unwrap_or(false);
            if !verified {
                let _ = std::fs::remove_file(&dest);
            }
            if let Ok(mut st) = state.lock() {
                if ok && verified {
                    *st = UpdateStatus::ReadyToInstall { latest, installer_path: dest, sha256 };
                } else {
                    *st = UpdateStatus::Error("Installer SHA-256 verification failed or SHA256SUMS.txt missing — update refused.".to_string());
                }
            }
            ctx_clone.request_repaint();
        });
    }

    pub fn export_opendss_dialog(&mut self, ctx: &egui::Context) {
        let safe_name = sanitize_filename(&self.project.name);
        if let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(format!("{safe_name}.dss"))
            .add_filter("OpenDSS Script (*.dss)", &["dss"])
            .save_file()
        {
            if path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() != "dss" {
                path.set_extension("dss");
            }
            match std::fs::write(&path, export_opendss(&self.project)) {
                Ok(()) => {
                    self.log(format!("Exported OpenDSS: {}", path.display()));
                    self.toast(ctx, "OpenDSS (.dss) exported!");
                }
                Err(e) => self.toast(ctx, format!("OpenDSS ERROR: {e}")),
            }
        }
    }

    pub fn export_cim_dialog(&mut self, ctx: &egui::Context) {
        let safe_name = sanitize_filename(&self.project.name);
        if let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(format!("{safe_name}_cim.xml"))
            .add_filter("CIM16 RDF/XML (*.xml)", &["xml"])
            .save_file()
        {
            if path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() != "xml" {
                path.set_extension("xml");
            }
            match std::fs::write(&path, export_cim_xml(&self.project)) {
                Ok(()) => {
                    self.log(format!("Exported CIM XML: {}", path.display()));
                    self.toast(ctx, "CIM16 XML exported!");
                }
                Err(e) => self.toast(ctx, format!("CIM ERROR: {e}")),
            }
        }
    }

    pub fn export_csv_dialog(&mut self, ctx: &egui::Context) {
        let Some(lf) = &self.lf_result else {
            self.toast(ctx, "Run Load Flow first to export CSV.");
            return;
        };
        let safe_name = sanitize_filename(&self.project.name);
        if let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(format!("{safe_name}_buses.csv"))
            .add_filter("CSV (*.csv)", &["csv"])
            .save_file()
        {
            if path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() != "csv" {
                path.set_extension("csv");
            }
            let mut csv = String::from("Bus,Type,Nominal_kV,V_pu,V_kV,Angle_deg,P_gen_MW,Q_gen_Mvar,P_load_MW,Q_load_Mvar\n");
            for b in &lf.buses {
                csv.push_str(&format!(
                    "\"{}\",{},{:.3},{:.5},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}\n",
                    b.bus_name, b.bus_type.short(), b.nominal_kv, b.v_pu, b.v_kv, b.angle_deg, b.p_gen_mw, b.q_gen_mvar, b.p_load_mw, b.q_load_mvar
                ));
            }
            match std::fs::write(&path, csv) {
                Ok(()) => {
                    self.log(format!("Exported CSV: {}", path.display()));
                    self.toast(ctx, "CSV bus table exported!");
                }
                Err(e) => self.toast(ctx, format!("CSV ERROR: {e}")),
            }
        }
    }

    pub fn export_af_labels_dialog(&mut self, ctx: &egui::Context) {
        let Some(af) = self.af_result.clone() else {
            self.toast(ctx, "Run analysis first to generate Arc Flash labels.");
            return;
        };
        let safe_name = sanitize_filename(&self.project.name);
        if let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(format!("{safe_name}_arc_flash_labels.pdf"))
            .add_filter("PDF Labels (*.pdf)", &["pdf"])
            .save_file()
        {
            if path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() != "pdf" {
                path.set_extension("pdf");
            }
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            let reviewer = self.af_reviewer_name.trim().to_string();
            match crate::reports::export_arc_flash_labels_pdf(&path, &self.project, &af, &reviewer) {
                Ok(()) => {
                    self.log(format!("Exported reviewed Arc Flash labels ({reviewer}): {}", path.display()));
                    self.toast(ctx, "NFPA 70E single-basis Arc Flash labels saved!");
                }
                Err(e) => self.toast(ctx, format!("Label export ERROR: {e}")),
            }
        }
    }

    pub fn duplicate_selection(&mut self) {
        match self.selection {
            Selection::Bus(id) => {
                if let Some(orig) = self.project.find_bus(id).cloned() {
                    self.push_undo();
                    let new_id = self.project.add_bus(format!("{} (Copy)", orig.name), orig.nominal_kv, rustypsa_core::BusType::PQ, orig.x + 80.0, orig.y + 40.0);
                    if let Some(nb) = self.project.find_bus_mut(new_id) {
                        nb.system = orig.system;
                        nb.breaker_rating_ka = orig.breaker_rating_ka;
                        nb.electrode_config = orig.electrode_config;
                        nb.gap_mm = orig.gap_mm;
                        nb.working_distance_mm = orig.working_distance_mm;
                        nb.arcing_time_s = orig.arcing_time_s;
                    }
                    self.selection = Selection::Bus(new_id);
                    self.results_stale = true;
                }
            }
            Selection::Load(id) => {
                if let Some(orig) = self.project.loads.iter().find(|l| l.id == id).cloned() {
                    self.push_undo();
                    let nid = self.project.alloc_id();
                    self.project.loads.push(rustypsa_core::Load::new(nid, format!("{} (Copy)", orig.name), orig.bus_id, orig.p_mw, orig.q_mvar));
                    self.selection = Selection::Load(nid);
                    self.results_stale = true;
                }
            }
            _ => {}
        }
    }

    pub fn align_buses_horizontal(&mut self) {
        let targets: Vec<u64> = self.canvas.multi_selected_buses.clone();
        if targets.len() >= 2 {
            self.push_undo();
            let ys: Vec<f32> = targets.iter().filter_map(|id| self.project.find_bus(*id).map(|b| b.y)).collect();
            if ys.is_empty() { return; }
            let avg_y = (ys.iter().sum::<f32>() / ys.len() as f32 / 20.0).round() * 20.0;
            for id in targets {
                if let Some(b) = self.project.find_bus_mut(id) { b.y = avg_y; }
            }
            self.log(format!("Aligned {} selected buses horizontally.", ys.len()));
        } else {
            self.log("Align: Shift+Click 2+ buses (or Ctrl+A) to align horizontally.");
        }
    }

    pub fn align_buses_vertical(&mut self) {
        let targets: Vec<u64> = self.canvas.multi_selected_buses.clone();
        if targets.len() >= 2 {
            self.push_undo();
            let xs: Vec<f32> = targets.iter().filter_map(|id| self.project.find_bus(*id).map(|b| b.x)).collect();
            if xs.is_empty() { return; }
            let avg_x = (xs.iter().sum::<f32>() / xs.len() as f32 / 20.0).round() * 20.0;
            for id in targets {
                if let Some(b) = self.project.find_bus_mut(id) { b.x = avg_x; }
            }
            self.log(format!("Aligned {} selected buses vertically.", xs.len()));
        } else {
            self.log("Align: Shift+Click 2+ buses (or Ctrl+A) to align vertically.");
        }
    }

    pub fn copy_selection(&mut self) {
        if let Selection::Bus(id) = self.selection {
            if let Some(b) = self.project.find_bus(id) {
                self.clipboard_bus = Some(b.clone());
                self.log(format!("Copied bus '{}' (Ctrl+V to paste).", b.name));
            }
        }
    }

    pub fn paste_clipboard(&mut self) {
        if let Some(src) = self.clipboard_bus.clone() {
            self.push_undo();
            let new_id = self.project.add_bus(format!("{} (Copy)", src.name), src.nominal_kv, src.bus_type, src.x + 80.0, src.y + 80.0);
            if let Some(nb) = self.project.find_bus_mut(new_id) {
                nb.system = src.system;
                nb.v_set_pu = src.v_set_pu;
                nb.shunt_b_mvar = src.shunt_b_mvar;
                nb.breaker_rating_ka = src.breaker_rating_ka;
            }
            self.selection = Selection::Bus(new_id);
            self.results_stale = true;
            self.log("Pasted bus copy.");
        }
    }

    pub fn delete_selection(&mut self) {
        match self.selection {
            Selection::Bus(id) => { self.push_undo(); self.project.remove_bus(id); }
            Selection::Branch(id) => { self.push_undo(); self.project.remove_branch(id); }
            Selection::Generator(id) => { self.push_undo(); self.project.remove_generator(id); }
            Selection::Load(id) => { self.push_undo(); self.project.remove_load(id); }
            Selection::Motor(id) => { self.push_undo(); self.project.remove_motor(id); }
            Selection::Relay(id) => { self.push_undo(); self.project.remove_relay(id); }
            Selection::None => return,
        }
        self.selection = Selection::None;
        self.results_stale = true;
        self.needs_async_rerun = true;
    }
}

impl eframe::App for RustyPsaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_analyses();
        if self.needs_async_rerun && !self.running_analyses {
            self.needs_async_rerun = false;
            self.start_analyses_async(ctx);
        }
        let p = self.theme.palette();

        // Automatically check for updates once on startup (non-blocking, silent if up to date or offline)
        if !self.auto_update_checked && !self.splash.active {
            self.auto_update_checked = true;
            self.check_for_updates(ctx);
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) { self.undo(); }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) { self.redo(); }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) { self.save_project(ctx, false); }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::C)) && !ctx.wants_keyboard_input() { self.copy_selection(); }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V)) && !ctx.wants_keyboard_input() { self.paste_clipboard(); }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::A)) && !ctx.wants_keyboard_input() {
            self.canvas.multi_selected_buses = self.project.buses.iter().map(|b| b.id).collect();
            self.log(format!("Selected all {} buses.", self.canvas.multi_selected_buses.len()));
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::D)) && !ctx.wants_keyboard_input() { self.duplicate_selection(); }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !ctx.wants_keyboard_input() { self.delete_selection(); }

        egui::TopBottomPanel::top("top_toolbar")
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::symmetric(10, 7)).stroke(egui::Stroke::new(1.0_f32, p.border)))
            .show(ctx, |ui| panels::toolbar::draw_toolbar(self, ui));

        // Automatic update confirmation banner when a strictly newer release is found
        if !self.update_banner_dismissed && !self.update_dialog_open {
            let banner_info = self.update_state.lock().ok().and_then(|st| match &*st {
                UpdateStatus::Available { latest, asset_url, .. } => Some((latest.clone(), asset_url.clone())),
                _ => None,
            });
            if let Some((latest, asset_url)) = banner_info {
                let mut update_now = false;
                let mut dismiss = false;
                egui::TopBottomPanel::top("auto_update_banner")
                    .frame(egui::Frame::NONE.fill(p.accent).inner_margin(egui::Margin::symmetric(12, 5)))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("RustyPSA {latest} is available (current: v{}).", rustypsa_core::APP_VERSION)).strong().color(p.accent_text));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Later").clicked() {
                                    dismiss = true;
                                }
                                if ui.button(egui::RichText::new("Update Now").strong()).clicked() {
                                    update_now = true;
                                }
                            });
                        });
                    });
                if dismiss {
                    self.update_banner_dismissed = true;
                }
                if update_now {
                    self.update_dialog_open = true;
                    if let Some(url) = asset_url {
                        self.start_update_download(ctx, latest, url);
                    }
                }
            }
        }

        egui::SidePanel::left("left_sidebar")
            .resizable(true).default_width(225.0).width_range(185.0..=330.0)
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(10)).stroke(egui::Stroke::new(1.0_f32, p.border)))
            .show(ctx, |ui| panels::sidebar::draw_sidebar(self, ui));

        egui::SidePanel::right("right_inspector")
            .resizable(true).default_width(260.0).width_range(220.0..=390.0)
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(10)).stroke(egui::Stroke::new(1.0_f32, p.border)))
            .show(ctx, |ui| {
                // Capture ONE undo snapshot per finished drag/edit — zero JSON serialization per frame!
                let pointer_down = ui.input(|i| i.pointer.any_down());
                let pointer_released = ui.input(|i| i.pointer.any_released());
                if pointer_down && self.inspector_undo_pending.is_none() {
                    self.inspector_undo_pending = Some((self.project.clone(), false));
                }
                let pre_discrete = if !pointer_down && self.inspector_undo_pending.is_none() {
                    Some(self.project.clone())
                } else {
                    None
                };
                let changed = panels::inspector::draw_inspector(self, ui);
                if changed {
                    if let Some((_, ref mut dirty_flag)) = self.inspector_undo_pending {
                        *dirty_flag = true;
                    } else if let Some(prev) = pre_discrete {
                        self.undo_stack.push(prev);
                        if self.undo_stack.len() > 40 { self.undo_stack.remove(0); }
                        self.redo_stack.clear();
                    }
                    self.dirty = true;
                    self.results_stale = true;
                }
                if pointer_released || (!pointer_down && self.inspector_undo_pending.is_some()) {
                    if let Some((prev, true)) = self.inspector_undo_pending.take() {
                        self.undo_stack.push(prev);
                        if self.undo_stack.len() > 40 { self.undo_stack.remove(0); }
                        self.redo_stack.clear();
                    } else {
                        self.inspector_undo_pending = None;
                    }
                }
            });

        egui::TopBottomPanel::bottom("bottom_results")
            .resizable(true).default_height(265.0).height_range(140.0..=520.0)
            .frame(egui::Frame::NONE.fill(p.bg_panel).inner_margin(egui::Margin::same(10)).stroke(egui::Stroke::new(1.0_f32, p.border)))
            .show(ctx, |ui| panels::results::draw_results(self, ui));

        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.bg_canvas)).show(ctx, |ui| {
            panels::sidebar::draw_canvas_toolbar(self, ui);
            if self.request_fit {
                self.canvas.fit_to_project(&self.project, ui.available_size());
                self.request_fit = false;
            }
            // Only clone project snapshot when pointer/key input is active (eliminates idle-frame clones!)
            let active_input = ui.input(|i| i.pointer.any_down() || i.pointer.any_released() || i.pointer.any_pressed());
            let before = if active_input { Some(self.project.clone()) } else { None };
            let modified = self.canvas.draw(ui, &mut self.project, &mut self.selection, self.lf_result.as_ref(), self.sc_result.as_ref(), self.af_result.as_ref(), p);
            if modified {
                if let Some(prev) = before {
                    self.undo_stack.push(prev);
                    if self.undo_stack.len() > 40 { self.undo_stack.remove(0); }
                }
                self.dirty = true;
                self.results_stale = true;
                self.run_all_analyses();
            }
        });

        // New Project Modal
        if self.new_dialog.open {
            let mut open = self.new_dialog.open;
            let mut create_now = false;
            egui::Window::new("New Project").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
                egui::Grid::new("new_proj_grid").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Project Name"); ui.text_edit_singleline(&mut self.new_dialog.name); ui.end_row();
                    ui.label("Author"); ui.text_edit_singleline(&mut self.new_dialog.author); ui.end_row();
                    ui.label("Company"); ui.text_edit_singleline(&mut self.new_dialog.company); ui.end_row();
                    ui.label("Frequency (Hz)");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.new_dialog.frequency_hz, 50.0, "50 Hz");
                        ui.selectable_value(&mut self.new_dialog.frequency_hz, 60.0, "60 Hz");
                    });
                    ui.end_row();
                    ui.label("Base MVA"); ui.add(egui::DragValue::new(&mut self.new_dialog.base_mva).range(1.0..=1000.0)); ui.end_row();
                    ui.label("Standard");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.new_dialog.standard, Standard::IEC, "IEC");
                        ui.selectable_value(&mut self.new_dialog.standard, Standard::IEEE, "IEEE");
                    });
                    ui.end_row();
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(egui::RichText::new("Create Blank Project").strong().color(p.accent)).clicked() { create_now = true; }
                    if ui.button("Cancel").clicked() { self.new_dialog.open = false; }
                });
            });
            self.new_dialog.open = open;
            if create_now { self.new_dialog.open = false; self.create_blank_project(); }
        }

        // Study Parameters Modal — edits a draft copy so Cancel truly reverts all changes!
        if self.params_dialog_open {
            if self.params_draft.is_none() {
                self.params_draft = Some((self.project.settings.standard, self.project.settings.short_circuit.clone()));
            }
            let mut open = self.params_dialog_open;
            let mut calc_now = false;
            let mut cancel_now = false;
            if let Some((ref mut draft_std, ref mut draft_scp)) = self.params_draft {
                egui::Window::new("Calculation & Study Parameters").open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
                    ui.label(egui::RichText::new("Short Circuit (IEC 60909 / ANSI C37)").strong().color(p.accent));
                    egui::Grid::new("sc_params_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        ui.label("Standard");
                        ui.horizontal(|ui| {
                            ui.selectable_value(draft_std, Standard::IEC, "IEC 60909");
                            ui.selectable_value(draft_std, Standard::IEEE, "ANSI C37 (unvalidated)");
                        });
                        ui.end_row();
                        ui.label("Case");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut draft_scp.case, ShortCircuitCase::Maximum, "Maximum");
                            ui.selectable_value(&mut draft_scp.case, ShortCircuitCase::Minimum, "Minimum");
                        });
                        ui.end_row();
                        ui.label("LV Voltage Tol.");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut draft_scp.lv_tolerance_pct, 6.0, "6% (c=1.05)");
                            ui.selectable_value(&mut draft_scp.lv_tolerance_pct, 10.0, "10% (c=1.10)");
                        });
                        ui.end_row();
                        ui.label("Fault Resistance Rf (Ohm)");
                        ui.add(egui::DragValue::new(&mut draft_scp.fault_resistance_ohm).range(0.0..=50.0).speed(0.05));
                        ui.end_row();
                        ui.label("Fault Reactance Xf (Ohm)");
                        ui.add(egui::DragValue::new(&mut draft_scp.fault_reactance_ohm).range(0.0..=50.0).speed(0.05));
                        ui.end_row();
                        ui.label("Clearing Time tk (s)");
                        ui.add(egui::DragValue::new(&mut draft_scp.clearing_time_s).range(0.02..=5.0).speed(0.05));
                        ui.end_row();
                        ui.label("Contact Parting t_min (ms)");
                        ui.add(egui::DragValue::new(&mut draft_scp.contact_parting_ms).range(10.0..=200.0).speed(2.0));
                        ui.end_row();
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(egui::RichText::new("Calculate").strong().color(p.accent_text)).fill(p.accent);
                        if ui.add(btn).clicked() { calc_now = true; }
                        if ui.button("Cancel").clicked() { cancel_now = true; }
                    });
                });
            }
            if !open || cancel_now {
                self.params_dialog_open = false;
                self.params_draft = None;
            } else if calc_now {
                if let Some((std_val, scp_val)) = self.params_draft.take() {
                    self.push_undo();
                    self.project.settings.standard = std_val;
                    self.project.settings.short_circuit = scp_val;
                }
                self.params_dialog_open = false;
                self.trigger_sim_animation(ctx);
                self.run_all_analyses();
                self.toast(ctx, "Studies recalculated with updated parameters.");
            }
        }

        // Brief animated "Running Simulation..." badge
        let now = ctx.input(|i| i.time);
        if now < self.sim_anim_until {
            ctx.request_repaint();
            let pct = (1.0 - (self.sim_anim_until - now) / 0.75).clamp(0.0, 1.0) as f32;
            egui::Area::new(egui::Id::new("sim_anim")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 56.0)).order(egui::Order::Foreground).show(ctx, |ui| {
                egui::Frame::NONE.fill(p.bg_elevated).corner_radius(8.0).inner_margin(egui::Margin::symmetric(16, 8)).stroke(egui::Stroke::new(1.5_f32, p.accent)).show(ui, |ui| {
                    ui.label(egui::RichText::new(format!("Running Analysis Engines... {:.0}%", pct * 100.0)).strong().color(p.accent));
                });
            });
        } else if let Some((ref msg, until)) = self.status_toast {
            if now < until {
                egui::Area::new(egui::Id::new("toast_area")).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 56.0)).order(egui::Order::Foreground).show(ctx, |ui| {
                    egui::Frame::NONE.fill(p.bg_elevated).corner_radius(8.0).inner_margin(egui::Margin::symmetric(14, 7)).stroke(egui::Stroke::new(1.0_f32, p.accent)).show(ui, |ui| {
                        ui.label(egui::RichText::new(msg).color(p.text).strong());
                    });
                });
            } else {
                self.status_toast = None;
            }
        }

        // Floating MOVABLE Dashboards (Overall, Short-Circuit, Arc Flash, Solver Cross-Check)
        if self.health_dashboard_open {
            if let Some(ref h) = self.health {
                let gen_mw = self.lf_result.as_ref().map(|r| r.total_gen_mw).unwrap_or(0.0);
                let load_mw = self.lf_result.as_ref().map(|r| r.total_load_mw).unwrap_or(0.0);
                let loss_mw = self.lf_result.as_ref().map(|r| r.total_loss_mw).unwrap_or(0.0);
                crate::dashboard::draw_health_window(ctx, &mut self.health_dashboard_open, h, gen_mw, load_mw, loss_mw, &mut self.selection, p);
            }
        }
        if self.sc_dashboard_open {
            if let Some(ref h) = self.health {
                crate::dashboard::draw_sc_dashboard_window(ctx, &mut self.sc_dashboard_open, h, &mut self.selection, p);
            }
        }
        if self.af_dashboard_open {
            if let Some(ref h) = self.health {
                crate::dashboard::draw_af_dashboard_window(ctx, &mut self.af_dashboard_open, h, &mut self.selection, p);
            }
        }

        // Equipment Library Modal (verified IEC Cable / Transformer / Breaker catalogs)
        if self.library_open {
            let mut open = self.library_open;
            let mut applied = false;
            egui::Window::new("Equipment Library (IEC / ANSI Catalog)")
                .open(&mut open)
                .default_size([460.0, 390.0])
                .resizable(true)
                .movable(true)
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("Select a Bus or Branch on the SLD, then click Apply to assign verified specs.").small().color(p.text_muted));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Cables (IEC 60364)").strong().color(p.accent));
                    for entry in CABLE_LIBRARY {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}  ({:.0} A, {:.3} ohm/km)", entry.name, entry.ampacity_a, entry.r_ohm_per_km));
                            if let Selection::Branch(bid) = self.selection {
                                if ui.small_button("Apply").clicked() {
                                    let base_mva = self.project.settings.base_mva;
                                    let nom_kv = self.project.branches.iter().find(|x| x.id == bid)
                                        .and_then(|br| self.project.find_bus(br.from_bus))
                                        .map(|b| b.nominal_kv)
                                        .unwrap_or(11.0);
                                    if self.project.branches.iter().any(|x| x.id == bid) {
                                        self.undo_stack.push(self.project.clone());
                                        self.redo_stack.clear();
                                        let br = self.project.branches.iter_mut().find(|x| x.id == bid).unwrap();
                                        br.kind = rustypsa_core::BranchKind::Cable;
                                        br.cable.material = entry.material;
                                        br.cable.insulation = entry.insulation;
                                        br.cable.cross_section_mm2 = entry.size_mm2;
                                        br.r_pu = entry.r_pu(br.length_km, nom_kv, base_mva);
                                        br.x_pu = entry.x_pu(br.length_km, nom_kv, base_mva);
                                        applied = true;
                                    }
                                }
                            }
                        });
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Transformers").strong().color(p.accent_alt));
                    for tx in TRANSFORMER_LIBRARY {
                        ui.horizontal(|ui| {
                            ui.label(tx.name);
                            if let Selection::Branch(bid) = self.selection {
                                if ui.small_button("Apply").clicked() {
                                    let base_mva = self.project.settings.base_mva;
                                    if self.project.branches.iter().any(|x| x.id == bid) {
                                        self.undo_stack.push(self.project.clone());
                                        self.redo_stack.clear();
                                        let br = self.project.branches.iter_mut().find(|x| x.id == bid).unwrap();
                                        br.kind = rustypsa_core::BranchKind::Transformer;
                                        br.rating_mva = tx.mva;
                                        br.r_pu = tx.r_pu_on_base(base_mva);
                                        br.x_pu = tx.x_pu_on_base(base_mva);
                                        applied = true;
                                    }
                                }
                            }
                        });
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Circuit Breaker Ratings (kA rms)").strong().color(p.ok));
                    ui.horizontal_wrapped(|ui| {
                        for &ka in BREAKER_RATINGS_KA {
                            if ui.button(format!("{ka:.1} kA")).clicked() {
                                if let Selection::Bus(id) = self.selection {
                                    if let Some(bus) = self.project.find_bus_mut(id) {
                                        bus.breaker_rating_ka = ka;
                                        applied = true;
                                    }
                                }
                            }
                        }
                    });
                });
            self.library_open = open;
            if applied {
                self.dirty = true;
                self.run_all_analyses();
                self.toast(ctx, "Applied catalog spec to selected element!");
            }
        }

        // Solver Cross-Check Modal (NR vs GS parity)
        if self.crosscheck_open {
            if let Some(ref cc) = self.crosscheck {
                crate::dashboard::draw_crosscheck_window(ctx, &mut self.crosscheck_open, cc, p);
            }
        }

        // Non-blocking Update Check & One-Click Auto-Updater Dialog
        if self.update_dialog_open {
            let mut open = self.update_dialog_open;
            let status_snapshot = self.update_state.lock().map(|s| s.clone()).unwrap_or(UpdateStatus::Idle);
            let mut retry = false;
            let mut dl_req: Option<(String, String)> = None;
            let mut install_path: Option<std::path::PathBuf> = None;
            egui::Window::new("Check for Updates")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(320.0);
                    ui.label(egui::RichText::new(format!("Current version: v{}", rustypsa_core::APP_VERSION)).color(p.text_muted));
                    ui.add_space(8.0);
                    match status_snapshot {
                        UpdateStatus::Idle => {
                            ui.label("Click Check Now to query GitHub Releases.");
                            if ui.button("Check Now").clicked() { retry = true; }
                        }
                        UpdateStatus::Checking => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new("Checking GitHub Releases...").color(p.accent));
                            });
                            ctx.request_repaint();
                        }
                        UpdateStatus::UpToDate(ver) => {
                            ui.label(egui::RichText::new(format!("You are up to date (v{ver})!")).strong().color(p.ok));
                            ui.add_space(6.0);
                            if ui.button("Close").clicked() { self.update_dialog_open = false; }
                        }
                        UpdateStatus::Available { latest, url, asset_url } => {
                            ui.label(egui::RichText::new(format!("New version available: {latest}")).strong().color(p.accent));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if let Some(aurl) = asset_url {
                                    let btn = egui::Button::new(egui::RichText::new("Download & Update").strong().color(p.accent_text)).fill(p.accent);
                                    if ui.add(btn).clicked() {
                                        dl_req = Some((latest, aurl));
                                    }
                                }
                                if ui.button("Open Releases Page").clicked() {
                                    ctx.open_url(egui::OpenUrl::new_tab(url));
                                }
                            });
                        }
                        UpdateStatus::Downloading { latest } => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new(format!("Downloading RustyPSA {latest} installer...")).color(p.accent));
                            });
                            ui.add(egui::ProgressBar::new(0.6).animate(true));
                            ctx.request_repaint();
                        }
                        UpdateStatus::ReadyToInstall { latest, installer_path, sha256 } => {
                            ui.label(egui::RichText::new(format!("Installer {latest} ready!")).strong().color(p.ok));
                            ui.label(egui::RichText::new(format!("SHA-256: {}...", &sha256[..sha256.len().min(16)])).small().color(p.text_muted));
                            ui.label(egui::RichText::new("Warning: unsigned community binary — verify hash against GitHub Releases if needed.").small().color(p.warn));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let btn = egui::Button::new(egui::RichText::new("Install & Restart").strong().color(p.accent_text)).fill(p.ok);
                                if ui.add(btn).clicked() {
                                    install_path = Some(installer_path);
                                }
                                if ui.button("Later").clicked() { self.update_dialog_open = false; }
                            });
                        }
                        UpdateStatus::Error(msg) => {
                            ui.label(egui::RichText::new(msg).color(p.warn));
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.button("Retry").clicked() { retry = true; }
                                if ui.button("Open GitHub").clicked() {
                                    ctx.open_url(egui::OpenUrl::new_tab("https://github.com/aswathcp/RustyPSA/releases"));
                                }
                            });
                        }
                    }
                });
            if !open {
                self.update_dialog_open = false;
            }
            if retry {
                self.check_for_updates(ctx);
            }
            if let Some((latest, aurl)) = dl_req {
                self.start_update_download(ctx, latest, aurl);
            }
            if let Some(ip) = install_path {
                if cfg!(target_os = "macos") {
                    let _ = std::process::Command::new("open").arg(&ip).spawn();
                } else if cfg!(target_os = "linux") {
                    let _ = std::process::Command::new("xdg-open").arg(&ip).spawn();
                } else {
                    let _ = std::process::Command::new(&ip).spawn();
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // Unsaved-changes guard on window close
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close_open = true;
        }
        if self.confirm_close_open {
            egui::Window::new("Unsaved Changes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("You have unsaved changes. What would you like to do?");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let save_btn = egui::Button::new(egui::RichText::new("Save & Close").strong().color(p.accent_text)).fill(p.accent);
                        if ui.add(save_btn).clicked() {
                            self.save_project(ctx, false);
                            if !self.dirty {
                                self.confirm_close_open = false;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        if ui.button(egui::RichText::new("Discard & Close").color(p.danger)).clicked() {
                            self.dirty = false;
                            self.confirm_close_open = false;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_close_open = false;
                        }
                    });
                });
        }

        // Engineer Review & Sign-Off Gate before exporting NFPA 70E Arc Flash Labels PDF
        if self.af_label_review_open {
            let mut open = self.af_label_review_open;
            let mut export_now = false;
            let (in_scope, out_scope) = self.af_result.as_ref().map(|af| {
                let inc = af.buses.iter().filter(|b| b.in_ieee1584_scope).count();
                (inc, af.buses.len().saturating_sub(inc))
            }).unwrap_or((0, 0));

            egui::Window::new("Engineer Review & Sign-Off — Arc Flash Labels")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(420.0);
                    ui.label(egui::RichText::new("IEEE 1584-2018 / NFPA 70E 130.5(H) Single-Basis Labels").strong().color(p.accent));
                    ui.add_space(4.0);
                    ui.label(format!("In-scope AC buses (0.208–15 kV): {in_scope}   |   Skipped (>15 kV / DC / OOB): {out_scope}"));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Reviewer Name / PE License #:");
                        ui.text_edit_singleline(&mut self.af_reviewer_name);
                    });
                    ui.add_space(4.0);
                    ui.checkbox(
                        &mut self.af_review_confirmed,
                        "I have manually verified fault currents, clearing times, working distances, and electrode configs for this site model.",
                    );
                    ui.add_space(8.0);
                    let can_export = in_scope > 0 && self.af_review_confirmed && !self.af_reviewer_name.trim().is_empty();
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(egui::RichText::new("Export Labels PDF").strong().color(p.accent_text)).fill(if can_export { p.ok } else { p.border });
                        if ui.add_enabled(can_export, btn).clicked() {
                            export_now = true;
                        }
                        if ui.button("Cancel").clicked() {
                            self.af_label_review_open = false;
                        }
                    });
                    if !can_export {
                        ui.label(egui::RichText::new("Enter reviewer name/license and check confirmation to enable export.").small().color(p.warn));
                    }
                });
            if !open {
                self.af_label_review_open = false;
            }
            if export_now {
                self.af_label_review_open = false;
                self.export_af_labels_dialog(ctx);
            }
        }

        self.splash.draw(ctx, p);
    }
}

fn sanitize_filename(name: &str) -> String {
    let out: String = name.chars().map(|c| match c {
        'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => c,
        _ => '_',
    }).collect();
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() { "rustypsa_project".to_string() } else { trimmed.to_lowercase() }
}
