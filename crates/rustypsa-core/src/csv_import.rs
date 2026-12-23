use std::collections::HashMap;

use crate::model::{Branch, BusType, CoreError, Generator, Load, Project};

/// Import a network from Excel-exported CSV text.
/// Expected columns (header row, case-insensitive):
/// - `kind` (`bus` | `line` | `tx` | `gen` | `grid` | `load`)
/// - `name`, `from` (or bus name), `to` (for branches), `kv_or_mva`, `p_or_r`, `q_or_x`
pub fn import_spreadsheet_csv(project_name: &str, csv_text: &str) -> Result<Project, CoreError> {
    let mut lines = csv_text.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with('#'));
    let Some(_header) = lines.next() else {
        return Err(CoreError::Validation("CSV input is empty".into()));
    };

    let mut proj = Project::new(project_name, "Imported from spreadsheet CSV");
    let mut bus_map: HashMap<String, u64> = HashMap::new();
    let mut pending: Vec<Vec<String>> = Vec::new();

    for raw in lines {
        let cols: Vec<String> = raw.split(',').map(|s| s.trim().to_string()).collect();
        if cols.len() < 4 {
            continue;
        }
        if cols[0].eq_ignore_ascii_case("bus") {
            let idx = bus_map.len();
            let bname = cols[1].clone();
            let btype = match cols[2].to_ascii_lowercase().as_str() {
                "slack" | "slk" => BusType::Slack,
                "pv" => BusType::PV,
                _ => BusType::PQ,
            };
            let kv = cols[4].parse::<f64>().unwrap_or(11.0).max(0.05);
            let x = ((idx % 6) as f32) * 300.0 + 120.0;
            let y = ((idx / 6) as f32) * 220.0 + 120.0;
            let id = proj.add_bus(bname.clone(), kv, btype, x, y);
            bus_map.insert(bname, id);
        } else {
            pending.push(cols);
        }
    }

    if bus_map.is_empty() {
        return Err(CoreError::Validation("CSV contains no 'bus' rows".into()));
    }

    for cols in pending {
        let kind = cols[0].to_ascii_lowercase();
        let name = cols[1].clone();
        let from_name = cols.get(2).map(|s| s.as_str()).unwrap_or("");
        let to_name = cols.get(3).map(|s| s.as_str()).unwrap_or("");
        let v1 = cols.get(4).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let v2 = cols.get(5).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let v3 = cols.get(6).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);

        match kind.as_str() {
            "line" | "tx" | "transformer" => {
                let (Some(&fb), Some(&tb)) = (bus_map.get(from_name), bus_map.get(to_name)) else {
                    continue;
                };
                let id = proj.alloc_id();
                let rating = if v1 > 0.01 { v1 } else { 100.0 };
                let r = v2.max(0.0);
                let x = v3.max(1e-5);
                let br = if kind == "line" {
                    Branch::line(id, name, fb, tb, r, x, 0.0, rating, 1.0)
                } else {
                    Branch::transformer(id, name, fb, tb, r, x, rating, 1.0)
                };
                proj.branches.push(br);
            }
            "grid" => {
                let Some(&bid) = bus_map.get(from_name) else { continue };
                let id = proj.alloc_id();
                let sc = if v1 > 0.1 { v1 } else { 1000.0 };
                proj.generators.push(Generator::utility_grid(id, name, bid, sc, 0.1, 1.0));
            }
            "gen" => {
                let Some(&bid) = bus_map.get(from_name) else { continue };
                let id = proj.alloc_id();
                let mva = if v1 > 0.1 { v1 } else { 10.0 };
                proj.generators.push(Generator::new(id, name, bid, v2, mva, 1.0));
            }
            "load" => {
                let Some(&bid) = bus_map.get(from_name) else { continue };
                let id = proj.alloc_id();
                proj.loads.push(Load::new(id, name, bid, v2, v3));
            }
            _ => {}
        }
    }

    Ok(proj)
}
