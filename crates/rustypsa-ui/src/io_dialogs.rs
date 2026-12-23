use rustypsa_core::{
    import_matpower_str, import_opendss, import_pandapower_json, import_spreadsheet_csv,
};

use crate::{app::RustyPsaApp, sld_canvas::ToolMode};

impl RustyPsaApp {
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
                            self.log(format!(
                                "Imported OpenDSS '{}': {nb} buses, {nbr} branches.",
                                path.display()
                            ));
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
}
