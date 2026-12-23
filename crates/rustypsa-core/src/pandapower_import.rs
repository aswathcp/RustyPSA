use std::collections::HashMap;

use serde_json::Value;

use crate::model::{Branch, BusType, CoreError, Generator, Load, Project};

/// Parse a pandapower table stored either as pandas `split` format (`{"columns": [...], "data": [...]}`)
/// or as a JSON array of row objects (`[{"col": val}, ...]`).
fn extract_rows(root: &Value, table: &str) -> Vec<HashMap<String, Value>> {
    let Some(node) = root.get(table) else {
        return Vec::new();
    };
    if let Some(arr) = node.as_array() {
        return arr
            .iter()
            .filter_map(|v| v.as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()))
            .collect();
    }
    if let (Some(cols), Some(data)) = (
        node.get("columns").and_then(|v| v.as_array()),
        node.get("data").and_then(|v| v.as_array()),
    ) {
        let col_names: Vec<String> = cols
            .iter()
            .map(|c| c.as_str().unwrap_or("").to_string())
            .collect();
        return data
            .iter()
            .filter_map(|r| {
                let vals = r.as_array()?;
                let mut map = HashMap::new();
                for (i, name) in col_names.iter().enumerate() {
                    if let Some(v) = vals.get(i) {
                        map.insert(name.clone(), v.clone());
                    }
                }
                Some(map)
            })
            .collect();
    }
    Vec::new()
}

fn f64_field(row: &HashMap<String, Value>, key: &str, default: f64) -> f64 {
    row.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
}

fn bool_field(row: &HashMap<String, Value>, key: &str, default: bool) -> bool {
    row.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn i64_field(row: &HashMap<String, Value>, key: &str, default: i64) -> i64 {
    row.get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|x| x.round() as i64)))
        .unwrap_or(default)
}

fn str_field(row: &HashMap<String, Value>, key: &str, default: &str) -> String {
    row.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or(default)
        .to_string()
}

/// Import a pandapower network exported as JSON (array-of-objects or pandas `split` tables).
pub fn import_pandapower_json(name: &str, json_text: &str) -> Result<Project, CoreError> {
    let root: Value = serde_json::from_str(json_text)?;
    let bus_rows = extract_rows(&root, "bus");
    if bus_rows.is_empty() {
        return Err(CoreError::Validation(
            "pandapower JSON has no 'bus' entries".into(),
        ));
    }

    let mut proj = Project::new(name, "Imported from pandapower JSON");
    proj.settings.base_mva = root.get("sn_mva").and_then(|v| v.as_f64()).unwrap_or(100.0).max(1.0);
    proj.settings.frequency_hz = root.get("f_hz").and_then(|v| v.as_f64()).unwrap_or(50.0);
    let base_mva = proj.settings.base_mva;

    let mut idx_to_id: HashMap<i64, u64> = HashMap::new();
    let mut idx_to_kv: HashMap<i64, f64> = HashMap::new();

    for (pos, row) in bus_rows.iter().enumerate() {
        let b_idx = i64_field(row, "index", pos as i64);
        let b_name = str_field(row, "name", &format!("Bus {b_idx}"));
        let vn_kv = f64_field(row, "vn_kv", 11.0).max(0.05);
        let x = ((pos % 6) as f32) * 300.0 + 120.0;
        let y = ((pos / 6) as f32) * 220.0 + 120.0;
        let id = proj.add_bus(b_name, vn_kv, BusType::PQ, x, y);
        idx_to_id.insert(b_idx, id);
        idx_to_kv.insert(b_idx, vn_kv);
    }

    for (pos, row) in extract_rows(&root, "ext_grid").iter().enumerate() {
        if !bool_field(row, "in_service", true) {
            continue;
        }
        let b_idx = i64_field(row, "bus", -1);
        let Some(&bid) = idx_to_id.get(&b_idx) else { continue };
        let vm = f64_field(row, "vm_pu", 1.0);
        let s_sc = f64_field(row, "s_sc_max_mva", 1000.0);
        let rx = f64_field(row, "rx_max", 0.1);
        if let Some(b) = proj.find_bus_mut(bid) {
            b.bus_type = BusType::Slack;
            b.v_set_pu = vm;
        }
        let gid = proj.alloc_id();
        let gname = str_field(row, "name", &format!("Grid {}", pos + 1));
        proj.generators.push(Generator::utility_grid(gid, gname, bid, s_sc, rx, vm));
    }

    for (pos, row) in extract_rows(&root, "gen").iter().enumerate() {
        if !bool_field(row, "in_service", true) {
            continue;
        }
        let b_idx = i64_field(row, "bus", -1);
        let Some(&bid) = idx_to_id.get(&b_idx) else { continue };
        let p_mw = f64_field(row, "p_mw", 0.0);
        let vm = f64_field(row, "vm_pu", 1.0);
        let sn = f64_field(row, "sn_mva", p_mw.abs().max(10.0));
        if let Some(b) = proj.find_bus_mut(bid) {
            if b.bus_type == BusType::PQ {
                b.bus_type = BusType::PV;
            }
            b.v_set_pu = vm;
        }
        let gid = proj.alloc_id();
        let gname = str_field(row, "name", &format!("G{}", pos + 1));
        proj.generators.push(Generator::new(gid, gname, bid, p_mw, sn, vm));
    }

    for (pos, row) in extract_rows(&root, "load").iter().enumerate() {
        if !bool_field(row, "in_service", true) {
            continue;
        }
        let b_idx = i64_field(row, "bus", -1);
        let Some(&bid) = idx_to_id.get(&b_idx) else { continue };
        let p_mw = f64_field(row, "p_mw", 0.0);
        let q_mvar = f64_field(row, "q_mvar", 0.0);
        let lid = proj.alloc_id();
        let lname = str_field(row, "name", &format!("L{}", pos + 1));
        proj.loads.push(Load::new(lid, lname, bid, p_mw, q_mvar));
    }

    for (pos, row) in extract_rows(&root, "shunt").iter().enumerate() {
        let _ = pos;
        if !bool_field(row, "in_service", true) {
            continue;
        }
        let b_idx = i64_field(row, "bus", -1);
        let Some(&bid) = idx_to_id.get(&b_idx) else { continue };
        // In pandapower, negative q_mvar is capacitive injection
        let q_cap = -f64_field(row, "q_mvar", 0.0);
        if let Some(b) = proj.find_bus_mut(bid) {
            b.shunt_b_mvar += q_cap;
        }
    }

    for (pos, row) in extract_rows(&root, "line").iter().enumerate() {
        if !bool_field(row, "in_service", true) {
            continue;
        }
        let fb_idx = i64_field(row, "from_bus", -1);
        let tb_idx = i64_field(row, "to_bus", -1);
        let (Some(&fb), Some(&tb)) = (idx_to_id.get(&fb_idx), idx_to_id.get(&tb_idx)) else {
            continue;
        };
        let len_km = f64_field(row, "length_km", 1.0).max(0.001);
        let r_ohm_km = f64_field(row, "r_ohm_per_km", 0.1);
        let x_ohm_km = f64_field(row, "x_ohm_per_km", 0.1);
        let vn_kv = idx_to_kv.get(&fb_idx).copied().unwrap_or(11.0);
        let z_base = (vn_kv * vn_kv) / base_mva;
        let r_pu = (r_ohm_km * len_km) / z_base;
        let x_pu = ((x_ohm_km * len_km) / z_base).max(1e-5);
        let i_ka = f64_field(row, "max_i_ka", 0.4);
        let rating_mva = (3.0_f64.sqrt() * vn_kv * i_ka).max(1.0);
        let br_id = proj.alloc_id();
        let lname = str_field(row, "name", &format!("Line {}", pos + 1));
        proj.branches.push(Branch::line(br_id, lname, fb, tb, r_pu, x_pu, 0.0, rating_mva, len_km));
    }

    for (pos, row) in extract_rows(&root, "trafo").iter().enumerate() {
        if !bool_field(row, "in_service", true) {
            continue;
        }
        let hv_idx = i64_field(row, "hv_bus", -1);
        let lv_idx = i64_field(row, "lv_bus", -1);
        let (Some(&hv), Some(&lv)) = (idx_to_id.get(&hv_idx), idx_to_id.get(&lv_idx)) else {
            continue;
        };
        let sn_mva = f64_field(row, "sn_mva", 10.0).max(0.1);
        let vk_pct = f64_field(row, "vk_percent", 6.0);
        let vkr_pct = f64_field(row, "vkr_percent", 0.5);
        let z_pu = (vk_pct / 100.0) * (base_mva / sn_mva);
        let r_pu = (vkr_pct / 100.0) * (base_mva / sn_mva);
        let x_pu = (z_pu * z_pu - r_pu * r_pu).max(1e-8).sqrt();
        let br_id = proj.alloc_id();
        let tname = str_field(row, "name", &format!("T{}", pos + 1));
        proj.branches.push(Branch::transformer(br_id, tname, hv, lv, r_pu, x_pu, sn_mva, 1.0));
    }

    Ok(proj)
}
