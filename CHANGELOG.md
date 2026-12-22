# Changelog

All notable changes to **RustyPSA** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [1.1.1] - 2026-12-22

### Added
- **True One-Click Silent Auto-Updater** (`Help -> Check for Updates...`)
  - Non-blocking background check (`std::thread::spawn`) against GitHub Releases API.
  - Zero console/CMD flash on Windows (`CREATE_NO_WINDOW` / `-WindowStyle Hidden`).
  - Automatic detection of `*Setup*.exe` release assets, in-app download with animated progress bar, and **Install & Restart** action.
- **Full Reports Parity (Excel & PDF)**
  - Added Excel sheets: `Design_21_CT`, `DC_PQ_Rel`, `WLS_MC_UFLS`, and `87T_CO2`.
  - Added PDF detailed sections 16–19 covering CT sizing / harmonic filters, DC IEC 61660 / Lightning IEC 62305 / PQ / Reliability, WLS / Monte Carlo / Hosting / UFLS, and 87T Differential / CO₂ Emissions.
- **True 3-Phase Phase-Frame (`a-b-c`) Unbalanced Load Flow Solver** (`crates/rustypsa-solver/src/unbalanced.rs`)
  - Models coupled 3×3 self/mutual branch impedance matrices and solves phase voltages `[Va, Vb, Vc]` directly in phase frame.
  - Computes exact Fortescue symmetrical components and IEC Voltage Unbalance Factor (`VUF%`).
- **Multi-Machine Transient Stability** (`crates/rustypsa-solver/src/stability.rs`)
  - Added per-generator RK4 rotor-angle swing traces alongside the system SMIB response.
- **Interoperability Exporters** (`crates/rustypsa-core/src/cim_export.rs`)
  - **OpenDSS `.dss` Exporter** (`File -> Export OpenDSS (.dss)...`) — full round-trip compatibility with `import_opendss`.
  - **IEC 61970 CIM16 RDF/XML Exporter** (`File -> Export CIM16 XML (.xml)...`).

### Fixed
- **Stale Project Data After Creating Blank/New Projects** — consolidated `clear_all_results()` and `reset_project_view_state()` and invoked them on `create_blank_project()`, `load_preset()`, `open_project_dialog()`, `import_opendss_dialog()`, and at the start of `run_all_analyses()` (including empty-bus networks).
- **Element ID Collisions on Opened Projects** — added `Project::ensure_next_id()` inside `Project::from_json_str()` for both versioned `.rpsa` and legacy JSON files.
- **Dangling Modals on Project Switch** — closes open `New Project` and `Calculation Parameters` dialogs when switching/opening projects.
- **Update Checker Freeze & Flashing Console Window** — moved update check off the UI thread and suppressed Windows console creation.

---

## [1.1.0] - 2026-12-22

### Added
- **OpenDSS `.dss` Importer** (`crates/rustypsa-core/src/dss_import.rs`) — parses `New Circuit`, `New Transformer`, `New Line`, `New Load`, `New Generator`, and `Set DefaultBaseFrequency` directly into an auto-laid-out SLD (`File -> Import OpenDSS (.dss)...`).
- **IEEE 30-Bus Benchmark Preset** (`File -> Templates -> IEEE 30-Bus Benchmark`) — 132/33/11 kV, 100 MVA base, verified to converge with Newton-Raphson.
- **TCC Coordination Margin (`CTI` ms)** — evaluates operating time margins between adjacent relays and flags `OK (>= 250 ms)`, `MARGINAL`, or `MISCOORD`.
- **In-App Update Check Menu** (`Help -> Check for Updates...`).

---

## [1.0.1] - 2026-12-22

### Fixed
- Verified `cargo clippy` audit across the workspace and simplified `BusSystem` to `#[derive(Default)]`.
- Fixed Windows Defender archive lock note during local packaging and verified multiplatform GitHub Actions release builds.

---

## [1.0.0] - 2026-12-22

### Added
- **Transformer Differential Protection (`87T`)** and **Unit Commitment / CO₂ Emissions Analysis** (`v1_extras.rs`).
- **Scenario Baseline Pinning** for side-by-side MW/loss comparisons.
- **AC / DC Bus Identification & Study Applicability Tagging (`(N/A)`)** across the SLD, Explorer, Inspector, and all 22 result tabs.
- **Industrial Plant Preset** updated with `UPS DC Bus 0.48 kV`, `RECT-DC1`, and `TR-1` (`YNd11` vector group).
- **IEC 61660 DC Short Circuit** reading actual `BusSystem::DC` bus voltage and branch resistance from the model.

---

## [0.9.0] - 2026-12-22

### Added
- **Advanced Modules (`advanced.rs`)**: Unbalanced 3-Phase Summary, WLS State Estimation, 24-trial Monte Carlo Probabilistic Load Flow, PV/DER Hosting Capacity, Frequency Stability & UFLS, and 5-Year Load Forecasting.
- **DC / PQ / Reliability (`dc_pq_rel.rs`)**: IEC 61660 DC Short Circuit & DC Arc Flash, IEC 62305 Lightning Risk Assessment, Flicker/Unbalance/PF Capacitor Bank sizing, and Reliability Indices (`SAIFI`, `SAIDI`, `CAIDI`, `ASAI`, `EENS`).
- **Design Extensions (`design_ext.rs`)**: Distance Protection (`21`) Zones 1/2/3, CT Sizing (`5P20`), Passive Harmonic Filter sizing (5th/7th/11th), Overhead Line Constants, and Catenary Sag/Tension.

---

## [0.8.0] - 2026-12-22

### Added
- Modern 2-row non-overflowing top menu bar and action ribbon (`File`, `Edit`, `Studies`, `Reports`, `Dashboards`, `View`, `Help` + right-aligned theme switcher).
- Dynamic app version and module count logging.
- Public GitHub repository setup, `README.md`, `CONTRIBUTING.md`, dual `MIT OR Apache-2.0` licensing, and multiplatform GitHub Actions CI/CD (`.github/workflows/release.yml`).

---

## [0.7.0] - 2026-12-22

### Added
- Initial public release with GPU-accelerated `eframe`/`egui` Single-Line Diagram (CAD) editor, 5 themes, animated splash screen, threaded pure-Rust Windows installer (`rustypsa-setup.exe` with OneDrive-safe Desktop/Start Menu shortcuts and `.rpsa` association).
- Core solvers: Polar Newton-Raphson & Gauss-Seidel Load Flow, IEC 60909 / ANSI C37 Short Circuit & Breaking Currents, IEEE 1584-2018 Arc Flash + Printable NFPA 70E Labels PDF, Motor Starting, Cable Sizing (IEC 60364), Harmonics (IEEE 519), TCC/Relay (50/51), Transient Stability (RK4), Grounding (IEEE 80), `N-1` Contingency, 24h Time Series, P-V Curve, OPF, Eigenvalues, Grid Code/SCR, and Planning (Data Center / BESS / STATCOM / Export).
- Movable floating dashboards (`Network Health`, `Short-Circuit`, `Arc Flash`, `Solver Cross-Check`) with 0–100 study scores.
- Publication-grade PDF 1.4 reports (Cover gauge, KPI cards, vector SLD, 4-panel charts, tables) and styled multi-sheet Excel (`.xlsx`) exports.
- Presets: **Industrial Plant (132/11/0.4 kV)**, **IEEE 5-Bus**, **IEEE 9-Bus (WSCC)**, and **IEEE 14-Bus**.
