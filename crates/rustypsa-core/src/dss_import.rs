use std::collections::HashMap;

use crate::model::{
    Branch, BusType, ElementId, Generator, Load, Project, Standard,
};

/// Import a basic OpenDSS (`.dss`) script into a RustyPSA `Project`.
///
/// Supports `New Circuit`, `New Transformer`, `New Line`, `New Capacitor`, `New Load`,
/// `New Generator`, `New LineCode`, and `Set DefaultBaseFrequency`.
pub fn import_opendss(dss_text: &str, project_name: &str) -> Result<Project, String> {
    import_opendss_with_warnings(dss_text, project_name).map(|(p, _)| p)
}

/// Import an OpenDSS script and also return human-readable warnings for any skipped/unsupported lines.
pub fn import_opendss_with_warnings(dss_text: &str, project_name: &str) -> Result<(Project, Vec<String>), String> {
    let mut warnings: Vec<String> = Vec::new();
    let mut p = Project::new(
        project_name,
        "Imported from OpenDSS (.dss) script via pure-Rust parser.",
    );
    p.settings.standard = Standard::IEEE;
    p.settings.frequency_hz = 60.0;
    p.settings.base_mva = 100.0;

    let mut bus_map: HashMap<String, ElementId> = HashMap::new();
    let mut linecodes: HashMap<String, (f64, f64, f64)> = HashMap::new(); // (r1, x1, normamps)

    let ensure_bus = |p: &mut Project, bus_map: &mut HashMap<String, ElementId>, raw: &str, kv: f64, bt: BusType| -> ElementId {
        // Strip OpenDSS phase suffix like ".1.2.3"
        let clean = raw.split('.').next().unwrap_or(raw).trim().to_string();
        let key = clean.to_lowercase();
        if let Some(&id) = bus_map.get(&key) {
            if let Some(b) = p.find_bus_mut(id) {
                if b.nominal_kv <= 0.0 && kv > 0.0 {
                    b.nominal_kv = kv;
                }
                if bt == BusType::Slack {
                    b.bus_type = BusType::Slack;
                } else if bt == BusType::PV && b.bus_type == BusType::PQ {
                    b.bus_type = BusType::PV;
                }
            }
            return id;
        }
        let nom_kv = if kv > 0.0 { kv } else { 11.0 };
        let id = p.add_bus(&clean, nom_kv, bt, 0.0, 0.0);
        bus_map.insert(key, id);
        id
    };

    // Fold OpenDSS continuation lines ('~ ...') onto the preceding logical statement
    let mut statements: Vec<String> = Vec::new();
    for raw_line in dss_text.lines() {
        let stripped = raw_line
            .split('!')
            .next()
            .unwrap_or("")
            .split("//")
            .next()
            .unwrap_or("")
            .trim();
        if stripped.is_empty() {
            continue;
        }
        if let Some(rest) = stripped.strip_prefix('~') {
            if let Some(last) = statements.last_mut() {
                last.push(' ');
                last.push_str(rest.trim());
                continue;
            }
        }
        statements.push(stripped.to_string());
    }

    for line in &statements {
        let lower = line.to_lowercase();
        if lower.starts_with("clear") || lower.starts_with("solve") || lower.starts_with("show") {
            continue;
        }

        let kv_pairs = parse_kv_pairs(line);

        if lower.starts_with("set ") {
            if let Some(freq) = get_f64(&kv_pairs, "defaultbasefrequency") {
                p.settings.frequency_hz = freq;
                if (freq - 50.0).abs() < 1.0 {
                    p.settings.standard = Standard::IEC;
                }
            }
            continue;
        }

        if lower.starts_with("new linecode.") {
            let name = extract_obj_name(line, "linecode.").to_lowercase();
            let r1 = get_f64(&kv_pairs, "r1").unwrap_or(0.05);
            let x1 = get_f64(&kv_pairs, "x1").unwrap_or(0.15);
            let normamps = get_f64(&kv_pairs, "normamps").unwrap_or(400.0);
            linecodes.insert(name, (r1, x1, normamps));
            continue;
        }

        if lower.starts_with("new circuit.") {
            let name = extract_obj_name(line, "circuit.");
            let bus_name = kv_pairs.get("bus1").map(String::as_str).unwrap_or("SourceBus");
            let base_kv = get_f64(&kv_pairs, "basekv").unwrap_or(132.0);
            let pu = get_f64(&kv_pairs, "pu").unwrap_or(1.0);
            let sc_mva = get_f64(&kv_pairs, "mvasc3").unwrap_or(2000.0);
            let bid = ensure_bus(&mut p, &mut bus_map, bus_name, base_kv, BusType::Slack);
            if let Some(b) = p.find_bus_mut(bid) {
                b.v_set_pu = pu;
            }
            let gid = p.alloc_id();
            p.generators.push(Generator::utility_grid(gid, name, bid, sc_mva, 0.1, pu));
        } else if lower.starts_with("new line.") {
            let name = extract_obj_name(line, "line.");
            let Some(b1_raw) = kv_pairs.get("bus1") else { continue };
            let Some(b2_raw) = kv_pairs.get("bus2") else { continue };
            let len_km = get_f64(&kv_pairs, "length").unwrap_or(1.0).max(0.01);
            let lc_defaults = kv_pairs
                .get("linecode")
                .and_then(|lc| linecodes.get(&lc.to_lowercase()))
                .copied();
            let r1_ohm_per_unit = get_f64(&kv_pairs, "r1")
                .or_else(|| lc_defaults.map(|d| d.0))
                .unwrap_or(0.05);
            let x1_ohm_per_unit = get_f64(&kv_pairs, "x1")
                .or_else(|| lc_defaults.map(|d| d.1))
                .unwrap_or(0.15);
            let normamps = get_f64(&kv_pairs, "normamps")
                .or_else(|| lc_defaults.map(|d| d.2))
                .unwrap_or(400.0);

            let f_id = ensure_bus(&mut p, &mut bus_map, b1_raw, 0.0, BusType::PQ);
            let f_kv = p.find_bus(f_id).map(|b| b.nominal_kv).unwrap_or(11.0);
            let t_id = ensure_bus(&mut p, &mut bus_map, b2_raw, f_kv, BusType::PQ);

            let z_base = (f_kv * f_kv) / p.settings.base_mva.max(1.0);
            let r_pu = ((r1_ohm_per_unit * len_km) / z_base).max(0.0005);
            let x_pu = ((x1_ohm_per_unit * len_km) / z_base).max(0.001);
            let rating_mva = (3.0_f64.sqrt() * f_kv * normamps / 1000.0).max(1.0);

            let id = p.alloc_id();
            p.branches.push(Branch::line(id, name, f_id, t_id, r_pu, x_pu, 0.0, rating_mva, len_km));
        } else if lower.starts_with("new transformer.") {
            let name = extract_obj_name(line, "transformer.");
            let buses = extract_list(&kv_pairs, "buses");
            let kvs = extract_f64_list(&kv_pairs, "kvs");
            let kvas = extract_f64_list(&kv_pairs, "kvas");
            if buses.len() < 2 {
                continue;
            }
            let kv1 = kvs.first().copied().unwrap_or(132.0);
            let kv2 = kvs.get(1).copied().unwrap_or(11.0);
            let mva = (kvas.first().copied().unwrap_or(10_000.0) / 1000.0).max(0.1);
            let xhl_pct = get_f64(&kv_pairs, "xhl").unwrap_or(8.0);
            let r_pct = get_f64(&kv_pairs, "%r").unwrap_or(0.5);
            let tap = get_f64(&kv_pairs, "tap").unwrap_or(1.0);

            let f_id = ensure_bus(&mut p, &mut bus_map, &buses[0], kv1, BusType::PQ);
            let t_id = ensure_bus(&mut p, &mut bus_map, &buses[1], kv2, BusType::PQ);

            // Convert transformer %Z on rating MVA to system base MVA
            let scale = p.settings.base_mva / mva;
            let r_pu = ((r_pct / 100.0) * scale).max(0.0);
            let x_pu = ((xhl_pct / 100.0) * scale).max(0.001);

            let id = p.alloc_id();
            p.branches.push(Branch::transformer(id, name, f_id, t_id, r_pu, x_pu, mva, tap));
        } else if lower.starts_with("new capacitor.") {
            let Some(b1_raw) = kv_pairs.get("bus1") else { continue };
            let kv = get_f64(&kv_pairs, "kv").unwrap_or(11.0);
            let kvar = get_f64(&kv_pairs, "kvar").unwrap_or(0.0);
            let bid = ensure_bus(&mut p, &mut bus_map, b1_raw, kv, BusType::PQ);
            if let Some(b) = p.find_bus_mut(bid) {
                b.shunt_b_mvar += kvar / 1000.0;
            }
        } else if lower.starts_with("new load.") {
            let name = extract_obj_name(line, "load.");
            let Some(b1_raw) = kv_pairs.get("bus1") else { continue };
            let kv = get_f64(&kv_pairs, "kv").unwrap_or(11.0);
            let kw = get_f64(&kv_pairs, "kw").unwrap_or(100.0);
            let kvar = if let Some(q) = get_f64(&kv_pairs, "kvar") {
                q
            } else {
                let pf = get_f64(&kv_pairs, "pf").unwrap_or(0.9).clamp(0.1, 0.9999);
                kw * (1.0 - pf * pf).sqrt() / pf
            };
            let bid = ensure_bus(&mut p, &mut bus_map, b1_raw, kv, BusType::PQ);
            let id = p.alloc_id();
            p.loads.push(Load::new(id, name, bid, kw / 1000.0, kvar / 1000.0));
        } else if lower.starts_with("new generator.") {
            let name = extract_obj_name(line, "generator.");
            let Some(b1_raw) = kv_pairs.get("bus1") else { continue };
            let kv = get_f64(&kv_pairs, "kv").unwrap_or(11.0);
            let kw = get_f64(&kv_pairs, "kw").unwrap_or(1000.0);
            let kva = get_f64(&kv_pairs, "kva");
            let vpu = get_f64(&kv_pairs, "vpu")
                .or_else(|| get_f64(&kv_pairs, "pu"))
                .unwrap_or(1.0);
            let bid = ensure_bus(&mut p, &mut bus_map, b1_raw, kv, BusType::PV);
            if let Some(b) = p.find_bus_mut(bid) {
                b.v_set_pu = vpu.clamp(0.85, 1.15);
            }
            let gid = p.alloc_id();
            let pmw = kw / 1000.0;
            let s_mva = kva.map(|x| x / 1000.0).unwrap_or_else(|| (pmw * 1.25).max(1.0)).max(1.0);
            p.generators.push(Generator::new(gid, name, bid, pmw, s_mva, vpu));
        } else {
            warnings.push(format!("Skipped unsupported OpenDSS statement: {line}"));
        }
    }

    if p.buses.is_empty() {
        return Err("No valid OpenDSS Circuit/Bus/Line/Transformer definitions found.".to_string());
    }

    // Auto-layout imported buses by voltage tier (HV -> MV -> LV)
    let (mut hv, mut mv, mut lv) = (Vec::new(), Vec::new(), Vec::new());
    for (i, b) in p.buses.iter().enumerate() {
        if b.nominal_kv >= 66.0 {
            hv.push(i);
        } else if b.nominal_kv >= 1.0 {
            mv.push(i);
        } else {
            lv.push(i);
        }
    }
    for (indices, y) in [(hv, -260.0_f32), (mv, 0.0_f32), (lv, 260.0_f32)] {
        let count = indices.len() as f32;
        for (k, idx) in indices.into_iter().enumerate() {
            p.buses[idx].x = (k as f32 - (count - 1.0) * 0.5) * 320.0;
            p.buses[idx].y = y;
        }
    }

    Ok((p, warnings))
}

fn extract_obj_name(line: &str, prefix: &str) -> String {
    let lower = line.to_lowercase();
    if let Some(pos) = lower.find(prefix) {
        let rest = &line[pos + prefix.len()..];
        rest.split_whitespace().next().unwrap_or("Obj").to_string()
    } else {
        "Obj".to_string()
    }
}

fn parse_kv_pairs(line: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let k_start = i;
        while i < chars.len() && chars[i] != '=' && !chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() || chars[i] != '=' {
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            continue;
        }
        let key: String = chars[k_start..i].iter().collect::<String>().to_lowercase();
        i += 1; // skip '='
        let val = if i < chars.len() && (chars[i] == '[' || chars[i] == '(') {
            let close = if chars[i] == '[' { ']' } else { ')' };
            let v_start = i + 1;
            i += 1;
            while i < chars.len() && chars[i] != close {
                i += 1;
            }
            let s: String = chars[v_start..i].iter().collect();
            if i < chars.len() {
                i += 1;
            }
            s
        } else {
            let v_start = i;
            while i < chars.len() && !chars[i].is_whitespace() {
                i += 1;
            }
            chars[v_start..i].iter().collect()
        };
        map.insert(key, val);
    }
    map
}

fn get_f64(map: &HashMap<String, String>, key: &str) -> Option<f64> {
    map.get(key).and_then(|v| v.trim().parse::<f64>().ok())
}

fn extract_list(map: &HashMap<String, String>, key: &str) -> Vec<String> {
    map.get(key)
        .map(|s| {
            s.split(|c: char| c == ',' || c.is_whitespace())
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn extract_f64_list(map: &HashMap<String, String>, key: &str) -> Vec<f64> {
    extract_list(map, key)
        .into_iter()
        .filter_map(|t| t.parse::<f64>().ok())
        .collect()
}
