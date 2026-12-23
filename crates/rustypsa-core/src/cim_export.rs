use std::fmt::Write as _;

use crate::model::{BranchKind, BusType, Project};

/// Sanitize an element name into an OpenDSS-safe identifier.
fn dss_ident(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let t = out.trim_matches('_');
    if t.is_empty() { "Obj".to_string() } else { t.to_string() }
}

/// Escape text for XML attribute/content.
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Export a `Project` as a valid OpenDSS (`.dss`) script (round-trip compatible with `import_opendss`).
pub fn export_opendss(project: &Project) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "! Exported by {} v{}", crate::APP_NAME, crate::APP_VERSION);
    let _ = writeln!(out, "! Project: {}", project.name);
    let _ = writeln!(out, "Clear");
    let _ = writeln!(out, "Set DefaultBaseFrequency={:.1}", project.settings.frequency_hz);

    // Find slack bus for circuit source
    let slack_bus = project
        .buses
        .iter()
        .find(|b| b.bus_type == BusType::Slack)
        .or_else(|| project.buses.first());

    let mut source_gen_id = None;
    if let Some(sb) = slack_bus {
        let sg = project.generators.iter().find(|g| g.bus_id == sb.id && g.is_utility_grid)
            .or_else(|| project.generators.iter().find(|g| g.bus_id == sb.id));
        let sc_mva = sg.map(|g| g.sc_mva.max(100.0)).unwrap_or(2000.0);
        if let Some(g) = sg {
            source_gen_id = Some(g.id);
        }
        let _ = writeln!(
            out,
            "New Circuit.{} basekv={:.3} pu={:.4} mvasc3={:.1} bus1={}",
            dss_ident(&project.name),
            sb.nominal_kv.max(0.1),
            sb.v_set_pu.clamp(0.85, 1.15),
            sc_mva,
            dss_ident(&sb.name),
        );
    }

    // Branches (Transformers vs Lines/Cables)
    for br in &project.branches {
        if !br.in_service {
            continue;
        }
        let Some(fb) = project.find_bus(br.from_bus) else { continue };
        let Some(tb) = project.find_bus(br.to_bus) else { continue };
        let base_mva = project.settings.base_mva.max(1.0);
        if br.kind == BranchKind::Transformer {
            let kva = (br.rating_mva * 1000.0).max(10.0);
            let scale = br.rating_mva.max(0.1) / base_mva;
            let r_pct = (br.r_pu * scale * 100.0).max(0.0);
            let xhl_pct = (br.x_pu * scale * 100.0).max(0.1);
            let tap = if br.tap_ratio.abs() > 1e-6 { br.tap_ratio } else { 1.0 };
            let _ = writeln!(
                out,
                "New Transformer.{} buses=[{}, {}] kvs=[{:.3}, {:.3}] kvas=[{:.0}, {:.0}] XHL={:.4} %R={:.4} tap={:.4}",
                dss_ident(&br.name),
                dss_ident(&fb.name),
                dss_ident(&tb.name),
                fb.nominal_kv.max(0.1),
                tb.nominal_kv.max(0.1),
                kva,
                kva,
                xhl_pct,
                r_pct,
                tap,
            );
        } else {
            let len_km = br.length_km.max(0.01);
            let z_base = (fb.nominal_kv.max(0.1) * fb.nominal_kv.max(0.1)) / base_mva;
            let r1 = (br.r_pu * z_base / len_km).max(0.0);
            let x1 = (br.x_pu * z_base / len_km).max(0.0001);
            let normamps = ((br.rating_mva * 1000.0) / (3.0_f64.sqrt() * fb.nominal_kv.max(0.1))).max(10.0);
            let _ = writeln!(
                out,
                "New Line.{} bus1={} bus2={} length={:.3} r1={:.6} x1={:.6} normamps={:.1}",
                dss_ident(&br.name),
                dss_ident(&fb.name),
                dss_ident(&tb.name),
                len_km,
                r1,
                x1,
                normamps,
            );
        }
    }

    // Bus shunt capacitors
    for b in &project.buses {
        if b.system == crate::model::BusSystem::DC || b.shunt_b_mvar.abs() <= 1e-6 {
            continue;
        }
        let _ = writeln!(
            out,
            "New Capacitor.Cap_{} bus1={} kv={:.3} kVAR={:.2}",
            dss_ident(&b.name),
            dss_ident(&b.name),
            b.nominal_kv.max(0.1),
            b.shunt_b_mvar * 1000.0,
        );
    }

    // Additional generators (with PV voltage setpoint)
    for g in &project.generators {
        if !g.in_service || Some(g.id) == source_gen_id {
            continue;
        }
        let Some(b) = project.find_bus(g.bus_id) else { continue };
        let _ = writeln!(
            out,
            "New Generator.{} bus1={} kv={:.3} kW={:.1} kVA={:.1} vpu={:.4}",
            dss_ident(&g.name),
            dss_ident(&b.name),
            b.nominal_kv.max(0.1),
            g.p_mw * 1000.0,
            g.s_rated_mva.max(1.0) * 1000.0,
            b.v_set_pu.clamp(0.85, 1.15),
        );
    }

    // Induction motors (exported as equivalent kW/kVAR loads tagged for round-trip)
    for m in &project.motors {
        if !m.in_service {
            continue;
        }
        let Some(b) = project.find_bus(m.bus_id) else { continue };
        let _ = writeln!(
            out,
            "New Load.Motor_{} bus1={} kv={:.3} kW={:.2} kVAR={:.2}",
            dss_ident(&m.name),
            dss_ident(&b.name),
            b.nominal_kv.max(0.1),
            m.input_mw() * 1000.0,
            m.input_mvar() * 1000.0,
        );
    }

    // Static loads
    for l in &project.loads {
        if !l.in_service {
            continue;
        }
        let Some(b) = project.find_bus(l.bus_id) else { continue };
        let _ = writeln!(
            out,
            "New Load.{} bus1={} kv={:.3} kW={:.1} kvar={:.1}",
            dss_ident(&l.name),
            dss_ident(&b.name),
            b.nominal_kv.max(0.1),
            l.p_mw * 1000.0,
            l.q_mvar * 1000.0,
        );
    }

    let _ = writeln!(out, "Solve");
    out
}

/// Export a `Project` in IEC 61970 Common Information Model (CIM16 RDF/XML) format.
pub fn export_cim_xml(project: &Project) -> String {
    let mut xml = String::new();
    let _ = writeln!(xml, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        xml,
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:cim="http://iec.ch/TC57/2013/CIM-schema-cim16#">"#
    );
    let _ = writeln!(xml, r#"  <cim:Substation rdf:ID="SUB_1">"#);
    let _ = writeln!(xml, "    <cim:IdentifiedObject.name>{}</cim:IdentifiedObject.name>", xml_escape(&project.name));
    let _ = writeln!(xml, "  </cim:Substation>");

    // Distinct BaseVoltages
    let mut kvs: Vec<u64> = project.buses.iter().map(|b| (b.nominal_kv * 1000.0).round() as u64).collect();
    kvs.sort_unstable();
    kvs.dedup();
    for kv_v in kvs {
        let kv = kv_v as f64 / 1000.0;
        let _ = writeln!(xml, r#"  <cim:BaseVoltage rdf:ID="BV_{kv_v}">"#);
        let _ = writeln!(xml, "    <cim:BaseVoltage.nominalVoltage>{kv:.3}</cim:BaseVoltage.nominalVoltage>");
        let _ = writeln!(xml, "  </cim:BaseVoltage>");
    }

    // Buses / TopologicalNodes
    for b in &project.buses {
        let kv_v = (b.nominal_kv * 1000.0).round() as u64;
        let _ = writeln!(xml, r#"  <cim:TopologicalNode rdf:ID="BUS_{}">"#, b.id);
        let _ = writeln!(xml, "    <cim:IdentifiedObject.name>{}</cim:IdentifiedObject.name>", xml_escape(&b.name));
        let _ = writeln!(xml, r##"    <cim:TopologicalNode.BaseVoltage rdf:resource="#BV_{kv_v}"/>"##);
        let _ = writeln!(xml, "  </cim:TopologicalNode>");
    }

    // Branches
    for br in &project.branches {
        if br.kind == BranchKind::Transformer {
            let _ = writeln!(xml, r#"  <cim:PowerTransformer rdf:ID="TX_{}">"#, br.id);
            let _ = writeln!(xml, "    <cim:IdentifiedObject.name>{}</cim:IdentifiedObject.name>", xml_escape(&br.name));
            let _ = writeln!(xml, "    <cim:PowerTransformer.vectorGroup>{}</cim:PowerTransformer.vectorGroup>", xml_escape(&br.vector_group));
            let _ = writeln!(xml, r##"    <cim:Equipment.MemberOf_Substation rdf:resource="#SUB_1"/>"##);
            let _ = writeln!(xml, "  </cim:PowerTransformer>");
        } else {
            let _ = writeln!(xml, r#"  <cim:ACLineSegment rdf:ID="LN_{}">"#, br.id);
            let _ = writeln!(xml, "    <cim:IdentifiedObject.name>{}</cim:IdentifiedObject.name>", xml_escape(&br.name));
            let _ = writeln!(xml, "    <cim:Conductor.length>{:.3}</cim:Conductor.length>", br.length_km);
            let _ = writeln!(xml, "    <cim:ACLineSegment.r>{:.6}</cim:ACLineSegment.r>", br.r_pu);
            let _ = writeln!(xml, "    <cim:ACLineSegment.x>{:.6}</cim:ACLineSegment.x>", br.x_pu);
            let _ = writeln!(xml, "  </cim:ACLineSegment>");
        }
    }

    // Generators
    for g in &project.generators {
        let _ = writeln!(xml, r#"  <cim:SynchronousMachine rdf:ID="GEN_{}">"#, g.id);
        let _ = writeln!(xml, "    <cim:IdentifiedObject.name>{}</cim:IdentifiedObject.name>", xml_escape(&g.name));
        let _ = writeln!(xml, "    <cim:RotatingMachine.ratedS>{:.3}</cim:RotatingMachine.ratedS>", g.s_rated_mva);
        let _ = writeln!(xml, "    <cim:SynchronousMachine.initialP>{:.3}</cim:SynchronousMachine.initialP>", g.p_mw);
        let _ = writeln!(xml, r##"    <cim:TopologicalNode rdf:resource="#BUS_{}"/>"##, g.bus_id);
        let _ = writeln!(xml, "  </cim:SynchronousMachine>");
    }

    // Loads
    for l in &project.loads {
        let _ = writeln!(xml, r#"  <cim:EnergyConsumer rdf:ID="LD_{}">"#, l.id);
        let _ = writeln!(xml, "    <cim:IdentifiedObject.name>{}</cim:IdentifiedObject.name>", xml_escape(&l.name));
        let _ = writeln!(xml, "    <cim:EnergyConsumer.pfixed>{:.3}</cim:EnergyConsumer.pfixed>", l.p_mw);
        let _ = writeln!(xml, "    <cim:EnergyConsumer.qfixed>{:.3}</cim:EnergyConsumer.qfixed>", l.q_mvar);
        let _ = writeln!(xml, r##"    <cim:TopologicalNode rdf:resource="#BUS_{}"/>"##, l.bus_id);
        let _ = writeln!(xml, "  </cim:EnergyConsumer>");
    }

    let _ = writeln!(xml, "</rdf:RDF>");
    xml
}
