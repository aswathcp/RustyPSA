use egui::{RichText, Ui};
use rustypsa_core::{
    BranchKind, BusSystem, BusType, ConductorMaterial, ElectrodeConfig, InstallMethod,
    InsulationType, LoadModel, RelayCurve,
};

use crate::{app::RustyPsaApp, sld_canvas::Selection};

pub fn draw_inspector(app: &mut RustyPsaApp, ui: &mut Ui) -> bool {
    let p = app.theme.palette();
    ui.label(RichText::new("INSPECTOR").size(10.5).strong().color(p.text_muted));
    ui.add_space(6.0);

    let mut changed = false;
    let bus_choices: Vec<(u64, String)> = app.project.buses.iter().map(|b| (b.id, b.name.clone())).collect();
    let mut delete_sel = false;

    egui::ScrollArea::vertical().show(ui, |ui| match app.selection {
        Selection::None => {
            ui.label(RichText::new("System Settings").strong().color(p.accent));
            ui.add_space(4.0);
            egui::Grid::new("sys_settings_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                ui.label("Project");
                changed |= ui.text_edit_singleline(&mut app.project.name).changed();
                ui.end_row();
                ui.label("Author");
                changed |= ui.text_edit_singleline(&mut app.project.settings.author).changed();
                ui.end_row();
                ui.label("Company");
                changed |= ui.text_edit_singleline(&mut app.project.settings.company).changed();
                ui.end_row();
                ui.label("Freq (Hz)");
                changed |= ui.add(egui::DragValue::new(&mut app.project.settings.frequency_hz).range(50.0..=60.0).speed(10.0)).changed();
                ui.end_row();
                ui.label("Base MVA");
                changed |= ui.add(egui::DragValue::new(&mut app.project.settings.base_mva).range(1.0..=1000.0)).changed();
                ui.end_row();
                ui.label("Min V (pu)");
                changed |= ui.add(egui::DragValue::new(&mut app.project.settings.min_voltage_pu).range(0.8..=1.0).speed(0.005)).changed();
                ui.end_row();
                ui.label("Max V (pu)");
                changed |= ui.add(egui::DragValue::new(&mut app.project.settings.max_voltage_pu).range(1.0..=1.2).speed(0.005)).changed();
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.separator();
            egui::CollapsingHeader::new(RichText::new("Grounding Grid (IEEE 80)").strong().color(p.accent_alt))
                .default_open(false)
                .show(ui, |ui| {
                    let g = &mut app.project.settings.grounding;
                    egui::Grid::new("gnd_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label("Soil ρ (Ω·m)");
                        changed |= ui.add(egui::DragValue::new(&mut g.soil_resistivity_ohm_m).range(10.0..=2000.0)).changed();
                        ui.end_row();
                        ui.label("Surface ρs");
                        changed |= ui.add(egui::DragValue::new(&mut g.surface_layer_ohm_m).range(100.0..=10000.0)).changed();
                        ui.end_row();
                        ui.label("Grid L×W (m)");
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::DragValue::new(&mut g.grid_length_m).range(5.0..=300.0)).changed();
                            changed |= ui.add(egui::DragValue::new(&mut g.grid_width_m).range(5.0..=300.0)).changed();
                        });
                        ui.end_row();
                        ui.label("Fault Dur (s)");
                        changed |= ui.add(egui::DragValue::new(&mut g.fault_duration_s).range(0.05..=2.0).speed(0.02)).changed();
                        ui.end_row();
                        ui.label("Split Factor Sf");
                        changed |= ui.add(egui::DragValue::new(&mut g.split_factor_sf).range(0.1..=1.0).speed(0.02)).changed();
                        ui.end_row();
                    });
                });
            ui.add_space(4.0);
            egui::CollapsingHeader::new(RichText::new("Stability (RK4 Swing)").strong().color(p.ok))
                .default_open(false)
                .show(ui, |ui| {
                    let st = &mut app.project.settings.stability;
                    egui::Grid::new("stab_grid").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label("Clear Time (s)");
                        changed |= ui.add(egui::DragValue::new(&mut st.fault_clearing_time_s).range(0.04..=0.8).speed(0.01)).changed();
                        ui.end_row();
                        ui.label("Inertia H (s)");
                        changed |= ui.add(egui::DragValue::new(&mut st.inertia_h_s).range(1.0..=12.0).speed(0.1)).changed();
                        ui.end_row();
                    });
                });
        }

        Selection::Bus(id) => {
            if let Some(bus) = app.project.find_bus_mut(id) {
                ui.label(RichText::new(format!("{} Bus Properties", bus.system.short())).strong().color(if bus.system == BusSystem::DC { p.accent_alt } else { p.accent }));
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    changed |= ui.text_edit_singleline(&mut bus.name).changed();
                });
                egui::Grid::new("bus_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("System");
                    ui.horizontal(|ui| {
                        changed |= ui.selectable_value(&mut bus.system, BusSystem::AC, "AC").changed();
                        changed |= ui.selectable_value(&mut bus.system, BusSystem::DC, "DC").changed();
                    });
                    ui.end_row();
                    ui.label("Nominal kV");
                    changed |= ui.add(egui::DragValue::new(&mut bus.nominal_kv).range(0.05..=765.0).speed(0.5)).changed();
                    ui.end_row();
                    ui.label("Bus Type");
                    egui::ComboBox::from_id_salt("bus_type_cb").selected_text(format!("{:?}", bus.bus_type)).show_ui(ui, |ui| {
                        changed |= ui.selectable_value(&mut bus.bus_type, BusType::Slack, "Slack").changed();
                        changed |= ui.selectable_value(&mut bus.bus_type, BusType::PV, "PV").changed();
                        changed |= ui.selectable_value(&mut bus.bus_type, BusType::PQ, "PQ").changed();
                    });
                    ui.end_row();
                    ui.label("V Set (pu)");
                    changed |= ui.add(egui::DragValue::new(&mut bus.v_set_pu).range(0.85..=1.15).speed(0.005)).changed();
                    ui.end_row();
                    if bus.system == BusSystem::AC {
                        ui.label("Shunt (Mvar)");
                        changed |= ui.add(egui::DragValue::new(&mut bus.shunt_b_mvar).speed(0.5)).changed();
                        ui.end_row();
                    }
                    ui.label("Breaker (kA)");
                    changed |= ui.add(egui::DragValue::new(&mut bus.breaker_rating_ka).range(5.0..=100.0).speed(1.0)).changed();
                    ui.end_row();
                });
                ui.add_space(6.0);
                ui.separator();
                if bus.system == BusSystem::AC {
                    ui.label(RichText::new("Arc Flash (IEEE 1584-2018)").strong().color(p.accent_alt));
                    egui::Grid::new("af_bus_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                        ui.label("Electrode");
                        egui::ComboBox::from_id_salt("elec_cb").selected_text(format!("{:?}", bus.electrode_config)).show_ui(ui, |ui| {
                            for cfg in [ElectrodeConfig::VCB, ElectrodeConfig::VCBB, ElectrodeConfig::HCB, ElectrodeConfig::VOA, ElectrodeConfig::HOA] {
                                changed |= ui.selectable_value(&mut bus.electrode_config, cfg, cfg.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Gap (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut bus.gap_mm).range(10.0..=260.0)).changed();
                        ui.end_row();
                        ui.label("WD (mm)");
                        changed |= ui.add(egui::DragValue::new(&mut bus.working_distance_mm).range(300.0..=2500.0)).changed();
                        ui.end_row();
                        ui.label("Arc Time (s)");
                        changed |= ui.add(egui::DragValue::new(&mut bus.arcing_time_s).range(0.01..=2.0).speed(0.01)).changed();
                        ui.end_row();
                    });
                } else {
                    ui.label(RichText::new("DC Bus (IEC 61660 / DC Arc Flash)").strong().color(p.accent_alt));
                    ui.label(RichText::new("AC-only shunt Mvar & IEEE 1584 electrode box fields are hidden for DC buses.").small().color(p.text_muted));
                }
                ui.add_space(8.0);
                if ui.button(RichText::new("Delete Bus").color(p.danger)).clicked() {
                    delete_sel = true;
                }
            }
        }

        Selection::Branch(id) => {
            let base_mva = app.project.settings.base_mva;
            let from_kv = app.project.branches.iter().find(|x| x.id == id)
                .and_then(|br| app.project.find_bus(br.from_bus))
                .map(|b| b.nominal_kv)
                .unwrap_or(11.0);
            if let Some(br) = app.project.branches.iter_mut().find(|x| x.id == id) {
                ui.label(RichText::new(format!("{} Properties", br.kind.label())).strong().color(p.accent));
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    changed |= ui.text_edit_singleline(&mut br.name).changed();
                });
                ui.horizontal(|ui| {
                    let is_closed = br.in_service;
                    changed |= ui.checkbox(&mut br.in_service, if is_closed { "Closed (In Service)" } else { "OPEN (Out of Service)" }).changed();
                    if !br.in_service {
                        ui.label(RichText::new("OPEN").small().strong().color(p.danger));
                    }
                });
                egui::Grid::new("br_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("From Bus");
                    let fnm = bus_choices.iter().find(|(i, _)| *i == br.from_bus).map(|(_, n)| n.as_str()).unwrap_or("?");
                    egui::ComboBox::from_id_salt("br_from_cb").selected_text(fnm).show_ui(ui, |ui| {
                        for (bid, bnm) in &bus_choices { changed |= ui.selectable_value(&mut br.from_bus, *bid, bnm).changed(); }
                    });
                    ui.end_row();
                    ui.label("To Bus");
                    let tnm = bus_choices.iter().find(|(i, _)| *i == br.to_bus).map(|(_, n)| n.as_str()).unwrap_or("?");
                    egui::ComboBox::from_id_salt("br_to_cb").selected_text(tnm).show_ui(ui, |ui| {
                        for (bid, bnm) in &bus_choices { changed |= ui.selectable_value(&mut br.to_bus, *bid, bnm).changed(); }
                    });
                    ui.end_row();
                    ui.label("Type");
                    egui::ComboBox::from_id_salt("br_kind_cb").selected_text(br.kind.label()).show_ui(ui, |ui| {
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::Line, "Overhead Line").changed();
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::Transformer, "Transformer").changed();
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::Cable, "Cable").changed();
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::Breaker, "Circuit Breaker").changed();
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::Switch, "Isolator Switch").changed();
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::Fuse, "Fuse").changed();
                        changed |= ui.selectable_value(&mut br.kind, BranchKind::BusCoupler, "Bus Coupler").changed();
                    });
                    ui.end_row();
                    ui.label("R (pu)");
                    changed |= ui.add(egui::DragValue::new(&mut br.r_pu).range(0.0..=50.0).speed(0.002)).changed();
                    ui.end_row();
                    ui.label("X (pu)");
                    changed |= ui.add(egui::DragValue::new(&mut br.x_pu).range(0.0001..=50.0).speed(0.005)).changed();
                    ui.end_row();
                    if br.kind != BranchKind::Transformer {
                        ui.label("B (pu)");
                        changed |= ui.add(egui::DragValue::new(&mut br.b_pu).range(0.0..=5.0).speed(0.005)).changed();
                        ui.end_row();
                    }
                    ui.label("R0 (pu)");
                    changed |= ui.add(egui::DragValue::new(&mut br.r0_pu).range(0.0..=100.0).speed(0.005)).changed();
                    ui.end_row();
                    ui.label("X0 (pu)");
                    changed |= ui.add(egui::DragValue::new(&mut br.x0_pu).range(0.0..=100.0).speed(0.005)).changed();
                    ui.end_row();
                    ui.label("Rating (MVA)");
                    changed |= ui.add(egui::DragValue::new(&mut br.rating_mva).range(0.1..=2000.0)).changed();
                    ui.end_row();
                    if br.kind == BranchKind::Transformer {
                        let mut z_pct = br.nameplate_pct_z(base_mva);
                        let mut xr = if br.r_pu > 1e-6 { br.x_pu / br.r_pu } else { 15.0 };
                        ui.label("Nameplate %Z");
                        let z_chg = ui.add(egui::DragValue::new(&mut z_pct).range(0.5..=30.0).speed(0.1).suffix(" %")).changed();
                        ui.end_row();
                        ui.label("X/R Ratio");
                        let xr_chg = ui.add(egui::DragValue::new(&mut xr).range(0.5..=60.0).speed(0.2)).changed();
                        ui.end_row();
                        if z_chg || xr_chg {
                            br.set_from_nameplate_pct_z(z_pct, xr, base_mva);
                            changed = true;
                        }
                        ui.label("Tap Ratio");
                        changed |= ui.add(egui::DragValue::new(&mut br.tap_ratio).range(0.8..=1.2).speed(0.005)).changed();
                        ui.end_row();
                        ui.label("Phase Shift (°)");
                        changed |= ui.add(egui::DragValue::new(&mut br.phase_shift_deg).range(-180.0..=180.0).speed(1.0)).changed();
                        ui.end_row();
                        ui.label("Vector Group");
                        changed |= ui.text_edit_singleline(&mut br.vector_group).changed();
                        ui.end_row();
                        ui.label("Neutral R (Ω)");
                        changed |= ui.add(egui::DragValue::new(&mut br.neutral_r_ohm).range(0.0..=500.0).speed(0.5)).changed();
                        ui.end_row();
                        ui.label("Neutral X (Ω)");
                        changed |= ui.add(egui::DragValue::new(&mut br.neutral_x_ohm).range(0.0..=500.0).speed(0.5)).changed();
                        ui.end_row();
                    } else {
                        let z_base = (from_kv.max(0.05) * from_kv.max(0.05)) / base_mva.max(0.1);
                        let len = br.length_km.max(0.001);
                        let mut r_km = (br.r_pu * z_base) / len;
                        let mut x_km = (br.x_pu * z_base) / len;
                        ui.label("Length (km)");
                        changed |= ui.add(egui::DragValue::new(&mut br.length_km).range(0.0..=500.0).speed(0.05)).changed();
                        ui.end_row();
                        ui.label("R (Ω/km)");
                        let r_chg = ui.add(egui::DragValue::new(&mut r_km).range(0.0..=10.0).speed(0.005)).changed();
                        ui.end_row();
                        ui.label("X (Ω/km)");
                        let x_chg = ui.add(egui::DragValue::new(&mut x_km).range(0.0001..=10.0).speed(0.005)).changed();
                        ui.end_row();
                        if r_chg || x_chg {
                            br.set_from_ohm_per_km(r_km, x_km, from_kv, base_mva);
                            changed = true;
                        }
                    }
                });

                if br.kind == BranchKind::Cable {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("Cable Sizing (IEC 60364)").strong().color(p.accent_alt));
                    egui::Grid::new("cbl_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                        ui.label("Material");
                        egui::ComboBox::from_id_salt("cmat_cb").selected_text(br.cable.material.label()).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut br.cable.material, ConductorMaterial::Copper, "Copper").changed();
                            changed |= ui.selectable_value(&mut br.cable.material, ConductorMaterial::Aluminum, "Aluminum").changed();
                        });
                        ui.end_row();
                        ui.label("Insulation");
                        egui::ComboBox::from_id_salt("cins_cb").selected_text(br.cable.insulation.label()).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut br.cable.insulation, InsulationType::XLPE, "XLPE (90°C)").changed();
                            changed |= ui.selectable_value(&mut br.cable.insulation, InsulationType::PVC, "PVC (70°C)").changed();
                        });
                        ui.end_row();
                        ui.label("Install");
                        egui::ComboBox::from_id_salt("cinst_cb").selected_text(br.cable.install_method.label()).show_ui(ui, |ui| {
                            for m in [InstallMethod::TrayFreeAir, InstallMethod::ConduitInWall, InstallMethod::DirectBuried, InstallMethod::UndergroundDuct] {
                                changed |= ui.selectable_value(&mut br.cable.install_method, m, m.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("Size (mm²)");
                        changed |= ui.add(egui::DragValue::new(&mut br.cable.cross_section_mm2).range(1.5..=630.0)).changed();
                        ui.end_row();
                        ui.label("Runs");
                        changed |= ui.add(egui::DragValue::new(&mut br.cable.parallel_runs).range(1..=8)).changed();
                        ui.end_row();
                        ui.label("Ambient (°C)");
                        changed |= ui.add(egui::DragValue::new(&mut br.cable.ambient_temp_c).range(0.0..=70.0)).changed();
                        ui.end_row();
                        ui.label("Grouping");
                        changed |= ui.add(egui::DragValue::new(&mut br.cable.grouping_factor).range(0.3..=1.0).speed(0.02)).changed();
                        ui.end_row();
                        ui.label("Fault Time (s)");
                        changed |= ui.add(egui::DragValue::new(&mut br.cable.fault_clearing_time_s).range(0.02..=2.0).speed(0.01)).changed();
                        ui.end_row();
                    });
                }
                ui.add_space(8.0);
                if ui.button(RichText::new("Delete Branch").color(p.danger)).clicked() {
                    delete_sel = true;
                }
            }
        }

        Selection::Generator(id) => {
            if let Some(g) = app.project.generators.iter_mut().find(|x| x.id == id) {
                ui.label(RichText::new("Generator / Utility Grid").strong().color(p.ok));
                ui.horizontal(|ui| { ui.label("Name:"); changed |= ui.text_edit_singleline(&mut g.name).changed(); });
                changed |= ui.checkbox(&mut g.in_service, "In Service").changed();
                changed |= ui.checkbox(&mut g.is_utility_grid, "Utility Grid").changed();
                egui::Grid::new("gen_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Bus");
                    let bnm = bus_choices.iter().find(|(i, _)| *i == g.bus_id).map(|(_, n)| n.as_str()).unwrap_or("?");
                    egui::ComboBox::from_id_salt("gen_bus_cb").selected_text(bnm).show_ui(ui, |ui| {
                        for (bid, nm) in &bus_choices { changed |= ui.selectable_value(&mut g.bus_id, *bid, nm).changed(); }
                    });
                    ui.end_row();
                    ui.label("P Gen (MW)");
                    changed |= ui.add(egui::DragValue::new(&mut g.p_mw).speed(0.5)).changed();
                    ui.end_row();
                    ui.label("V Set (pu)");
                    changed |= ui.add(egui::DragValue::new(&mut g.v_set_pu).range(0.9..=1.1).speed(0.005)).changed();
                    ui.end_row();
                    ui.label("Rated MVA");
                    changed |= ui.add(egui::DragValue::new(&mut g.s_rated_mva).range(0.5..=5000.0)).changed();
                    ui.end_row();
                    if g.is_utility_grid {
                        ui.label("SC MVA");
                        changed |= ui.add(egui::DragValue::new(&mut g.sc_mva).range(10.0..=50000.0)).changed();
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                if ui.button(RichText::new("Delete Generator").color(p.danger)).clicked() { delete_sel = true; }
            }
        }

        Selection::Load(id) => {
            if let Some(l) = app.project.loads.iter_mut().find(|x| x.id == id) {
                ui.label(RichText::new("Static Load").strong().color(p.phase_b));
                ui.horizontal(|ui| { ui.label("Name:"); changed |= ui.text_edit_singleline(&mut l.name).changed(); });
                changed |= ui.checkbox(&mut l.in_service, "In Service").changed();
                egui::Grid::new("load_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Bus");
                    let bnm = bus_choices.iter().find(|(i, _)| *i == l.bus_id).map(|(_, n)| n.as_str()).unwrap_or("?");
                    egui::ComboBox::from_id_salt("load_bus_cb").selected_text(bnm).show_ui(ui, |ui| {
                        for (bid, nm) in &bus_choices { changed |= ui.selectable_value(&mut l.bus_id, *bid, nm).changed(); }
                    });
                    ui.end_row();
                    ui.label("P (MW)");
                    changed |= ui.add(egui::DragValue::new(&mut l.p_mw).range(0.0..=1000.0).speed(0.2)).changed();
                    ui.end_row();
                    ui.label("Q (Mvar)");
                    changed |= ui.add(egui::DragValue::new(&mut l.q_mvar).range(-500.0..=500.0).speed(0.2)).changed();
                    ui.end_row();
                    ui.label("ZIP Model");
                    let cur_model = match l.load_model {
                        LoadModel::ConstantPower => "Constant P",
                        LoadModel::ConstantCurrent => "Constant I",
                        LoadModel::ConstantImpedance => "Constant Z",
                    };
                    egui::ComboBox::from_id_salt("load_zip_cb").selected_text(cur_model).show_ui(ui, |ui| {
                        changed |= ui.selectable_value(&mut l.load_model, LoadModel::ConstantPower, "Constant P").changed();
                        changed |= ui.selectable_value(&mut l.load_model, LoadModel::ConstantCurrent, "Constant I").changed();
                        changed |= ui.selectable_value(&mut l.load_model, LoadModel::ConstantImpedance, "Constant Z").changed();
                    });
                    ui.end_row();
                });
                ui.add_space(8.0);
                if ui.button(RichText::new("Delete Load").color(p.danger)).clicked() { delete_sel = true; }
            }
        }

        Selection::Motor(id) => {
            if let Some(m) = app.project.motors.iter_mut().find(|x| x.id == id) {
                ui.label(RichText::new("Induction Motor").strong().color(p.accent_alt));
                ui.horizontal(|ui| { ui.label("Name:"); changed |= ui.text_edit_singleline(&mut m.name).changed(); });
                changed |= ui.checkbox(&mut m.in_service, "In Service").changed();
                egui::Grid::new("mot_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Bus");
                    let bnm = bus_choices.iter().find(|(i, _)| *i == m.bus_id).map(|(_, n)| n.as_str()).unwrap_or("?");
                    egui::ComboBox::from_id_salt("mot_bus_cb").selected_text(bnm).show_ui(ui, |ui| {
                        for (bid, nm) in &bus_choices { changed |= ui.selectable_value(&mut m.bus_id, *bid, nm).changed(); }
                    });
                    ui.end_row();
                    ui.label("Rated kW");
                    changed |= ui.add(egui::DragValue::new(&mut m.rated_kw).range(5.0..=25000.0).speed(10.0)).changed();
                    ui.end_row();
                    ui.label("Efficiency");
                    changed |= ui.add(egui::DragValue::new(&mut m.efficiency).range(0.5..=0.99).speed(0.005)).changed();
                    ui.end_row();
                    ui.label("Power Factor");
                    changed |= ui.add(egui::DragValue::new(&mut m.power_factor).range(0.5..=0.99).speed(0.005)).changed();
                    ui.end_row();
                    ui.label("LRC Mult");
                    changed |= ui.add(egui::DragValue::new(&mut m.lrc_multiplier).range(2.5..=10.0).speed(0.1)).changed();
                    ui.end_row();
                    ui.label("R/X Ratio (SC)");
                    changed |= ui.add(egui::DragValue::new(&mut m.rx_ratio).range(0.01..=2.0).speed(0.01)).changed();
                    ui.end_row();
                    ui.label("Inertia H (s)");
                    changed |= ui.add(egui::DragValue::new(&mut m.inertia_h_s).range(0.2..=12.0).speed(0.1)).changed();
                    ui.end_row();
                });
                ui.add_space(8.0);
                if ui.button(RichText::new("Delete Motor").color(p.danger)).clicked() { delete_sel = true; }
            }
        }

        Selection::Relay(id) => {
            if let Some(r) = app.project.relays.iter_mut().find(|x| x.id == id) {
                ui.label(RichText::new("Protective Relay (50/51)").strong().color(p.warn));
                ui.horizontal(|ui| { ui.label("Name:"); changed |= ui.text_edit_singleline(&mut r.name).changed(); });
                changed |= ui.checkbox(&mut r.in_service, "In Service").changed();
                egui::Grid::new("rly_grid").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Preset");
                    egui::ComboBox::from_id_salt("rly_preset_cb").selected_text("Apply library preset...").show_ui(ui, |ui| {
                        for preset in rustypsa_core::RELAY_LIBRARY {
                            if ui.selectable_label(false, preset.name).clicked() {
                                r.curve = preset.curve;
                                r.pickup_a = preset.pickup_a;
                                r.tds = preset.tds;
                                r.inst_pickup_a = preset.inst_pickup_a;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Bus");
                    let bnm = bus_choices.iter().find(|(i, _)| *i == r.bus_id).map(|(_, n)| n.as_str()).unwrap_or("?");
                    egui::ComboBox::from_id_salt("rly_bus_cb").selected_text(bnm).show_ui(ui, |ui| {
                        for (bid, nm) in &bus_choices { changed |= ui.selectable_value(&mut r.bus_id, *bid, nm).changed(); }
                    });
                    ui.end_row();
                    ui.label("Curve");
                    egui::ComboBox::from_id_salt("rly_crv_cb").selected_text(r.curve.label()).show_ui(ui, |ui| {
                        for c in [RelayCurve::IecStandardInverse, RelayCurve::IecVeryInverse, RelayCurve::IecExtremelyInverse, RelayCurve::IeeeModeratelyInverse, RelayCurve::IeeeVeryInverse] {
                            changed |= ui.selectable_value(&mut r.curve, c, c.label()).changed();
                        }
                    });
                    ui.end_row();
                    ui.label("Pickup (A)");
                    changed |= ui.add(egui::DragValue::new(&mut r.pickup_a).range(10.0..=10000.0)).changed();
                    ui.end_row();
                    ui.label("TDS");
                    changed |= ui.add(egui::DragValue::new(&mut r.tds).range(0.05..=2.0).speed(0.02)).changed();
                    ui.end_row();
                    ui.label("Inst. (A)");
                    changed |= ui.add(egui::DragValue::new(&mut r.inst_pickup_a).range(0.0..=50000.0)).changed();
                    ui.end_row();
                });
                ui.add_space(8.0);
                if ui.button(RichText::new("Delete Relay").color(p.danger)).clicked() { delete_sel = true; }
            }
        }
    });

    if delete_sel {
        app.delete_selection();
        false
    } else if changed {
        app.dirty = true;
        app.results_stale = true;
        true
    } else {
        false
    }
}
