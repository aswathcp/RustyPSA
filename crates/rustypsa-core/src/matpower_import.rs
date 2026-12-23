use std::collections::HashMap;

use crate::model::{Branch, BusType, CoreError, Generator, Load, Project};

/// Parse a numeric matrix block `mpc.<field> = [ ... ];` from MATPOWER `.m` text.
fn extract_matrix(text: &str, key: &str) -> Vec<Vec<f64>> {
    let needle = format!("mpc.{key}");
    let Some(start_idx) = text.find(&needle) else {
        return Vec::new();
    };
    let rest = &text[start_idx..];
    let Some(open) = rest.find('[') else {
        return Vec::new();
    };
    let after_open = &rest[open + 1..];
    let Some(close) = after_open.find(']') else {
        return Vec::new();
    };
    let body = &after_open[..close];

    let mut rows = Vec::new();
    for raw_line in body.lines() {
        // Strip MATLAB % comments and trailing semicolons
        let no_comment = raw_line.split('%').next().unwrap_or("").trim();
        for stmt in no_comment.split(';') {
            let s = stmt.trim();
            if s.is_empty() {
                continue;
            }
            let vals: Vec<f64> = s
                .split_whitespace()
                .filter_map(|tok| tok.parse::<f64>().ok())
                .collect();
            if !vals.is_empty() {
                rows.push(vals);
            }
        }
    }
    rows
}

fn extract_base_mva(text: &str) -> f64 {
    if let Some(pos) = text.find("mpc.baseMVA") {
        let rest = &text[pos..];
        if let Some(eq) = rest.find('=') {
            let val_str = rest[eq + 1..]
                .split([';', '%', '\n'])
                .next()
                .unwrap_or("")
                .trim();
            if let Ok(v) = val_str.parse::<f64>() {
                if v > 0.0 {
                    return v;
                }
            }
        }
    }
    100.0
}

/// Import a MATPOWER `.m` case file (`mpc.baseMVA`, `mpc.bus`, `mpc.gen`, `mpc.branch`).
pub fn import_matpower_str(name: &str, text: &str) -> Result<Project, CoreError> {
    let bus_rows = extract_matrix(text, "bus");
    if bus_rows.is_empty() {
        return Err(CoreError::Validation("MATPOWER file has no mpc.bus entries".into()));
    }

    let mut proj = Project::new(name, "Imported from MATPOWER .m");
    proj.settings.base_mva = extract_base_mva(text);
    proj.settings.frequency_hz = 60.0;

    let mut num_to_id: HashMap<i64, u64> = HashMap::new();
    let mut num_to_kv: HashMap<i64, f64> = HashMap::new();

    for (idx, row) in bus_rows.iter().enumerate() {
        if row.len() < 10 {
            continue;
        }
        let bus_num = row[0].round() as i64;
        let btype = match row[1].round() as i32 {
            3 => BusType::Slack,
            2 => BusType::PV,
            _ => BusType::PQ,
        };
        let pd = row[2];
        let qd = row[3];
        let bs = row[5];
        let vm = if row[7] > 0.1 { row[7] } else { 1.0 };
        let va = row[8];
        let base_kv = if row[9] > 0.01 { row[9] } else { 138.0 };

        let x = ((idx % 6) as f32) * 300.0 + 120.0;
        let y = ((idx / 6) as f32) * 220.0 + 120.0;
        let id = proj.add_bus(format!("Bus {bus_num}"), base_kv, btype, x, y);
        if let Some(b) = proj.find_bus_mut(id) {
            b.v_set_pu = vm;
            b.angle_deg = va;
            b.shunt_b_mvar = bs;
        }
        num_to_id.insert(bus_num, id);
        num_to_kv.insert(bus_num, base_kv);

        if pd.abs() > 1e-6 || qd.abs() > 1e-6 {
            let lid = proj.alloc_id();
            proj.loads.push(Load::new(lid, format!("L-{bus_num}"), id, pd, qd));
        }
    }

    for (idx, row) in extract_matrix(text, "gen").iter().enumerate() {
        if row.len() < 8 {
            continue;
        }
        if row[7].round() as i32 == 0 {
            continue;
        }
        let bus_num = row[0].round() as i64;
        let Some(&bid) = num_to_id.get(&bus_num) else {
            continue;
        };
        let pg = row[1];
        let qg = row[2];
        let qmax = row[3];
        let qmin = row[4];
        let vg = if row[5] > 0.1 { row[5] } else { 1.0 };
        let mbase = if row[6] > 0.1 { row[6] } else { proj.settings.base_mva };
        let gid = proj.alloc_id();
        let mut g = Generator::new(gid, format!("G{}", idx + 1), bid, pg, mbase, vg);
        g.q_mvar = qg;
        g.q_max_mvar = qmax;
        g.q_min_mvar = qmin;
        if let Some(b) = proj.find_bus_mut(bid) {
            if b.bus_type == BusType::PQ {
                b.bus_type = BusType::PV;
            }
            b.v_set_pu = vg;
        }
        proj.generators.push(g);
    }

    for (idx, row) in extract_matrix(text, "branch").iter().enumerate() {
        if row.len() < 11 {
            continue;
        }
        if row[10].round() as i32 == 0 {
            continue;
        }
        let f_num = row[0].round() as i64;
        let t_num = row[1].round() as i64;
        let (Some(&fb), Some(&tb)) = (num_to_id.get(&f_num), num_to_id.get(&t_num)) else {
            continue;
        };
        let r = row[2];
        let x = row[3].max(1e-5);
        let b = row[4];
        let rate_a = if row[5] > 0.1 { row[5] } else { 250.0 };
        let ratio = if row[8].abs() > 1e-6 { row[8] } else { 1.0 };
        let shift = row[9];
        let f_kv = num_to_kv.get(&f_num).copied().unwrap_or(138.0);
        let t_kv = num_to_kv.get(&t_num).copied().unwrap_or(138.0);

        let br_id = proj.alloc_id();
        let mut br = if (ratio - 1.0).abs() > 1e-4 || (f_kv - t_kv).abs() > 0.5 || shift.abs() > 1e-3 {
            Branch::transformer(br_id, format!("T{}", idx + 1), fb, tb, r, x, rate_a, ratio)
        } else {
            Branch::line(br_id, format!("L{}", idx + 1), fb, tb, r, x, b, rate_a, 1.0)
        };
        br.phase_shift_deg = shift;
        proj.branches.push(br);
    }

    Ok(proj)
}
