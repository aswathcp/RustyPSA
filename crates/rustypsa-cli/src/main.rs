use std::{env, fs, process::ExitCode};

use rustypsa_core::{preset_ieee_14_bus, preset_ieee_5_bus, preset_industrial_plant, Project};
use rustypsa_solver::{
    run_arc_flash_with_relays, run_cable_sizing, run_contingency, run_dc_load_flow, run_grounding,
    run_harmonics, run_load_flow, run_short_circuit, run_tcc, StudyOutcome,
    StudyVerdict,
};

fn print_usage() {
    eprintln!("RustyPSA CLI runner");
    eprintln!("Usage:");
    eprintln!("  rustypsa-cli <file.rpsa> [--json]");
    eprintln!("  rustypsa-cli --demo [--json]");
    eprintln!("  rustypsa-cli --ieee5 [--json]");
    eprintln!("  rustypsa-cli --ieee14 [--json]");
}

fn load_project(arg: &str) -> Result<Project, String> {
    match arg {
        "--demo" => Ok(preset_industrial_plant()),
        "--ieee5" => Ok(preset_ieee_5_bus()),
        "--ieee14" => Ok(preset_ieee_14_bus()),
        path => {
            let text = fs::read_to_string(path).map_err(|e| format!("Failed to read {path}: {e}"))?;
            Project::from_json_str(&text).map_err(|e| format!("Failed to parse {path}: {e}"))
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let as_json = args.iter().any(|a| a == "--json");
    let Some(target) = args.iter().find(|a| *a != "--json") else {
        print_usage();
        return ExitCode::FAILURE;
    };

    let project = match load_project(target) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut outcomes: Vec<StudyOutcome> = Vec::new();
    let lf = run_load_flow(&project).ok();
    if let Some(ref r) = lf {
        outcomes.push(StudyOutcome::from_load_flow(r));
    }
    if let Ok(dc) = run_dc_load_flow(&project) {
        outcomes.push(StudyOutcome::from_dc_load_flow(&dc));
    }
    let sc = run_short_circuit(&project).ok();
    if let Some(ref r) = sc {
        outcomes.push(StudyOutcome::from_short_circuit(r));
    }
    let tcc = sc.as_ref().map(|r| run_tcc(&project, Some(r)));
    if let Some(ref r) = tcc {
        outcomes.push(StudyOutcome::from_tcc(r));
    }
    if let Some(ref r) = sc {
        let af = run_arc_flash_with_relays(&project, r);
        outcomes.push(StudyOutcome::from_arc_flash(&af));
        outcomes.push(StudyOutcome::from_grounding(&run_grounding(&project, Some(r))));
    }
    if let Ok(hm) = run_harmonics(&project, lf.as_ref()) {
        outcomes.push(StudyOutcome::from_harmonics(&hm));
    }
    outcomes.push(StudyOutcome::from_contingency(&run_contingency(&project)));
    outcomes.push(StudyOutcome::from_cable_sizing(&run_cable_sizing(
        &project,
        lf.as_ref(),
        sc.as_ref(),
    )));

    if as_json {
        println!("{}", serde_json::to_string_pretty(&outcomes).unwrap());
    } else {
        println!("Project: {} ({} buses, {} branches)", project.name, project.buses.len(), project.branches.len());
        println!("{:<24} {:<6} {}", "Study", "Status", "Summary");
        println!("{}", "-".repeat(72));
        for o in &outcomes {
            println!("{:<24} {:<6} {}", o.study, o.verdict.label(), o.summary);
            for w in &o.warnings {
                println!("    ! {w}");
            }
        }
    }

    if outcomes.iter().any(|o| o.verdict == StudyVerdict::Fail) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
