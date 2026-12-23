# Changelog

All notable changes to **RustyPSA** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [1.9.1] - 2026-12-24

### Fixed
- **Stale / old results after UI edits** — inspector property edits (bus kV/type, load MW, generator P/Q, settings), `duplicate_selection`, and `paste_clipboard` now call `run_all_analyses()` immediately instead of only setting `results_stale`. The results panel and SLD overlays now show live values after every edit (fixes "old result is coming in calculation" and ETAP comparison mismatches caused by stale UI values).
- Includes antigravity calculation & UI changes (new presets, health/loadflow/timeseries/ybus solver improvements, sidebar/toolbar/inspector/sld_canvas/reports refinements, example project file).

All 34 tests pass (30 core/solver + 4 UI).

---

## [1.9.0] - 2026-12-23

### Added
- **Data Model & Sidebar Editors (3.3, 3.4, 3.5)** — dedicated `SolarPv`, `BatteryEss`, `Converter` (`Rectifier` / `BatteryCharger` / `Inverter` / `DcDc`) structs on `Project` (`#[serde(default)]`) with collapsible sidebar `+ Add` and inline editors, plus `+ Add 3-Winding Tx`.
- **Full Desktop UI Wiring (3.5, 4.2, 2.0+)** — wired `DC Load Flow (G*V=I)` table into `ResultTab::DcPqRel`, SMIB Equal-Area Criterion `δ_cr` into `ResultTab::Stability`, real Gauss-Newton `WLS State Estimation` and binary-search AC LF `Hosting Capacity` into `ResultTab::Advanced`, RK4 `Motor Run-Up ODE` chips into `ResultTab::MotorStarting`, `Pin Baseline Snapshot` scenario comparison KPIs into `ResultTab::Advanced`, and live inline `Pickup (A)` / `TDS` tuning controls above the TCC chart.
- **Data Importers (`File` Menu)** — added `Import MATPOWER (.m)...`, `Import pandapower (.json)...`, and `Import Spreadsheet (.csv)...` alongside OpenDSS (`.dss`), verified with AC load flow tests.
- **OLTC Tap Adjuster & Kron Reduction** — added `adjust_oltc_tap()` (quantized `0.00625` tap steps regulating target bus voltage) in `loadflow.rs` and `kron_reduce_admittance()` in `stability.rs`, both verified by tests.
- **OPF Cost Curves & IEC 60909 Multi-Voltage Benchmark (4.1)** — added optional `Generator.cost_usd_per_mwh` wired into `opf.rs`, and verified a 3-bus `132/11/0.4 kV` IEC 60909 radial benchmark against hand calculations.
- **Reports & Code Structure (3.7)** — mirrored methodology/assumptions/screening disclaimer in the Excel `Summary` sheet and extracted `io_dialogs.rs` (`-111` lines from `app.rs`; `-232` lines total with `updater.rs`).

---

## [1.8.0] - 2026-12-23

### Added
- **ZIP Load Model Scaling (3.3)** — `LoadModel` (`ConstantPower`, `ConstantCurrent`, `ConstantImpedance`) on `Load`, Inspector `ZIP Model` dropdown, and exact scaling in `loadflow.rs` (Constant-Z folded into `Ybus`, Constant-I iterated to self-consistency); verified against hand-calculated 2-bus test.
- **Explicit Switching Devices (3.2)** — `BranchKind::Breaker`, `Switch`, `Fuse`, and `BusCoupler` with constructors, Inspector dropdown, sidebar tags (`BK`/`SW`/`FU`/`BC`), IEEE SLD symbols + `[OPEN]` label, and isolated AC island handling in `Y1`/`Y2` (`~0 kA` fault current) + `has_network_path` fix in `stability.rs`.
- **Transformer Neutral Earthing Impedance & 3-Winding Star Helper (3.4)** — `neutral_r_ohm` / `neutral_x_ohm` (`3*Z_n` in zero-sequence `ybus.rs`), Inspector inputs, hand-calculated 10 Ω NER test, and `Project::add_three_winding_transformer` exact star-equivalent conversion.
- **DC Network Load Flow Solver (3.5)** — `run_dc_load_flow` (`G * V = I` with Constant-P/I/Z DC loads) in `crates/rustypsa-solver/src/dc_network.rs` with hand-calculated 2-bus test.
- **Unified `StudyOutcome` Interface & `rustypsa-cli` Runner (3.7 / 2.0+)** — `StudyVerdict` / `StudyOutcome` covering 9 studies (`outcome.rs`), plus new `crates/rustypsa-cli` binary supporting `--demo`, `--ieee5`, `--ieee14`, `<file.rpsa>`, `--json`, and CI exit code `1` on failures.
- **Scenario Comparison Engine (2.0+)** — `compare_scenarios(base, alt)` in `scenarios.rs` reporting Load Flow loss/voltage/loading deltas and Short Circuit `Ik''` deltas across revisions.
- **SMIB Equal-Area Criterion (2.0+)** — textbook `equal_area_critical_angle_deg()` in `stability.rs` with hand-calculated test.
- **Report Methodology Block, Unchecked Labels & User Manual** — section `0. METHODOLOGY, INPUTS, ASSUMPTIONS & LIMITS` in PDF reports, `[UNCHECKED / SCREENING]` labels on Stability/OPF sections, and `docs/USER_MANUAL.md` with worked examples.
- **UI & Editing Polish (1.6, 2.2, 2.3, 2.6, 2.8, 3.6, 4.3, 4.4, 4.5, 4.8)** — `Shift+Drag` box selection, async rerun on undo/redo/delete, Violations `Copy CSV`, red `NOT CONVERGED` unbalanced LF badge, `import_opendss_with_warnings()`, `Project.format_version = 2`, `[MANUAL]` / `[Relay: ...]` markers on NFPA 70E PDF labels, full IEC 60364-5-52 ampacity table monotonicity test, editable `split_factor_sf`, collapsed-by-default Grounding/Stability headers in Inspector, and `updater.rs` extraction (`-121` lines from `app.rs`).

### Fixed
- **IEC 60909 Minimum Short-Circuit Case & LLG `z0_eff` Bug (4.1)** — excluded induction motor contributions in `ShortCircuitCase::Minimum` under IEC (per IEC 60909-0 §4.2) and fixed `ia0 = -v_a1 / z0_eff` for LLG faults with ground impedance.

### Performance (4.8)
- **1,000-bus release benchmark** verified under the 2 s target: Short Circuit **`79 ms`** (was `7.7 s`, **97× faster**), Harmonics **`147 ms`** (was `22 s`, **150× faster**).

---

## [1.7.0] - 2026-12-23

### Fixed
- **All `View` Menu Options Working** — wired `Show Experimental / Screening Studies` to display an `Experimental / Screening` group in the left sidebar (`EXP` badge), fixed `Auto Layout (HV -> MV -> LV)` to wrap tiers into tidy 6-bus rows (`340 × 230` spacing), and wired `Align Buses Horizontally / Vertically` to align **multi-selected** buses cleanly.
- **Cross-Platform Semver Auto-Updater & Startup Banner** — replaced string equality with strict numeric semver comparison (`is_version_newer`) so older GitHub releases (e.g., `v1.5.2`) never show as updates to newer builds. Added unified JSON + arch-specific matching on Windows/macOS/Linux and an automatic non-blocking startup check with an **`Update Now` / `Later`** confirmation banner.
- **Windows CI (`test (windows-latest)`)** — gated `rustypsa-setup` `include_bytes!` behind `cfg(has_embedded_app_exe)` emitted by `build.rs` when `rustypsa.exe` exists, so `cargo test --workspace` passes standalone on Windows.
- **SLD Canvas Declutter** — moved bus labels above and compact result pills below each bus bar, scaled label/pill fonts with zoom, shortened zoomed-out labels, hid noisy secondary sub-labels when `zoom < 0.62`, and widened IEEE 30-bus (`340 × 230`) & Industrial Plant spacing.

### Added
- **Multi-Select, Multi-Move & Copy/Paste (1.7)** — `Shift+Click` toggles buses in `multi_selected_buses`, `Ctrl+A` selects all buses, dragging moves all selected buses together, and `Ctrl+C` / `Ctrl+V` copies and pastes buses (with Undo snapshot).
- **UI Polish & Per-Study Dashboards** — removed duplicate `STUDIES` heading, restored IEEE/IEC vector-icon tool cards above the diagram, added a unified KPI dashboard strip for every active study, and included all computed studies in PDF/Excel reports.
- **Legacy `.rpsa` Migration Test (3.6)** — verifies older project JSON omitting newer `#[serde(default)]` fields loads cleanly.

---

## [1.6.1] - 2026-12-23

### Fixed
- **macOS & Linux Auto-Updater JSON Parsing & Download** — replaced naive string splitting on GitHub Releases API JSON (which parsed `","` as the version tag on macOS/Linux) with `serde_json` (`parse_github_release_json`), picking the OS/arch-matching `.dmg` / `.exe` / `.tar.gz` asset automatically. Added `curl` + `shasum -a 256` / `sha256sum` download & SHA-256 verification against `SHA256SUMS.txt` and `open` / `xdg-open` launching on macOS/Linux.
- **Transient Stability External Reactance (`X_ext`)** — removed hardcoded `"all lines out"` special case, clamps, and multi-machine `p_max` constants; subtracted the target generator's own `y_g` shunt so multiplying branch reactances by `5×` genuinely changes rotor angle and stability.

### Added (1.8 / 1.9 Progress — All Verified by Automated Tests)
- **Sparse Complex LU (`faer::c64`) for Short Circuit & Harmonics (4.8)** — `invert_complex_diag_sparse()` solves only diagonal entries `Z_ii` for `n >= 40`; verified exact parity (`< 1e-10`) against dense inversion.
- **N-1 Generator Outages (4.7)** — contingency screening now tests non-slack in-service generator outages (`GEN: <name>`) alongside branch outages.
- **Relay-Driven Arc Flash Clearing Time (4.3)** — wired `run_arc_flash_with_relays()` in the UI and added the `t Source` column (`"Relay: <name>"` vs `"Manual"`) in the Arc Flash results table.
- **User-Defined Harmonic Sources (4.6)** — added `#[serde(default)] harmonic_spectrum: Vec<(usize, f64)>` on `Load` and verified a custom 11th-harmonic load plus a tuned 5th-harmonic capacitor resonance (`S_k = 250 MVA`, `Q_c = 10 Mvar` → `h_r = 5.0`).
- **Nameplate Entry & Switch Badge (3.1, 3.2)** — added editable `%Z` / `X/R` (transformers) and `R`/`X` in `Ω/km` (lines/cables) in the Branch Inspector plus `Closed (In Service)` / `OPEN` switch label.
- **IEEE 80 Eq. (79) Decrement Factor & Relay Library (4.5, 4.2)** — added `ieee80_decrement_factor()` and `split_factor_sf` to grounding analysis, `RELAY_LIBRARY` presets in the Relay Inspector, and hand-calculated tests for IEC 60909 Eq. (55) `kappa`/`ip`, IEC 60255-151 TCC curve points, and IEC 60364-5-52 installation-method ampacity ordering.

---

## [1.6.0] - 2026-12-23

### Fixed (Release 1.6 Correctness — All Verified by Automated Tests)
- **IEC 60909 Utility Source `c`-Factor (1.1)** — applied `bus_c_factor()` consistently to utility feeder impedance (`z_Q = c * S_base / S_k''`); `1,000 MVA` at `132 kV` now gives **`4.374 kA`** (was `4.811 kA`).
- **DC Bus Isolation (1.2)** — excluded branches touching `BusSystem::DC` from AC load flow branch-flow/loss calculation and AC sequence matrices; demo plant AC losses drop from `1.83 MW` to **`< 0.2 MW`** (~`0.055 MW`), no rectifier shows `2663%` loading, and DC buses report `0.0 kA` AC fault current.
- **Arc Flash Bolted Fault Current (1.3)** — added `build_bolted_y1` / `compute_bolted_3ph_faults` (nominal `1.0 pu`, no IEC `c`, `K_T`, or `K_G`) for IEEE 1584-2018; verified against a hand-calculated 2-bus `11 kV` case (`52.486 kA` source bus).
- **Unearthed Zero-Sequence Islands (1.4)** — added `1e-8 S pu` grounding conductance to every diagonal entry of `Y0` so floating connected islands never return `"Singular matrix"`; verified with GTG-1 off and with all transformers `Dd0`.
- **Relay Coordination Instantaneous & CT Ratio (1.5)** — passed actual `inst_pickup_a` values and referred downstream fault current across transformers (`I_up = I_dn * kv_dn / kv_up`); verified two relays both tripping in `20 ms` across `11/0.4 kV` report **`MISCOORD`**.
- **Unbalanced 3-Phase Load Flow Parity (1.6)** — fixed 3× per-phase per-unit power scaling bug, removed hidden `[1.06, 0.98, 0.96]` load asymmetry from default call, and used symmetrical-component-exact `z_m = (z_0 - z_1) / 3`, `z_s = z_1 + z_m`; IEEE 5/9/14-bus converge and match balanced LF within **`< 0.001 pu`**.
- **OpenDSS Round Trip (1.7)** — exported transformer `tap`, generator `kVA` and `vpu`, bus shunt capacitors, and motors; imported `tap` and `New Capacitor.`; promoted existing PQ buses to `BusType::PV` when adding `New Generator.`; IEEE 14-bus round-trips cleanly.
- **Sidebar Badges & Default Reports (1.8, 1.9)** — Load Flow badge fails on voltage violations or overloads; TCC/AF/Time Series report `PASS`/`WARN`/`FAIL`/`OUT`/`N/R`; Stability & OPF gated behind `show_experimental_studies` and labelled unchecked on screen.
- **Updater SHA-256 Verification (1.10)** — CI now publishes `SHA256SUMS.txt` alongside release assets; updater downloads and compares SHA-256 hashes and deletes/refuses missing or altered installers (unit-tested).

### Improved (Release 1.7 Editing & UI Layout)
- **One-Step Drag Undo & Zero Per-Frame JSON (2.1, 2.3)** — replaced per-frame `serde_json::to_string` diffing with `inspector_undo_pending` so dragging a value produces one undo step.
- **Align Guard (2.2)** — `align_buses_horizontal` / `align_buses_vertical` no longer flatten every bus in the diagram onto one line.
- **Single Study List, Toolbar Above Diagram, Study-Synced Red SC Overlay (2.4–2.9)** — moved drawing tools into a compact horizontal bar above the SLD canvas, removed the duplicate 22-tab strip, auto-synced canvas overlay with the selected study, highlighted failed SC breaker-duty buses in red with `FAIL <duty>%`, added a clickable **Violations** summary strip, and expanded `fit_to_project` margins so top bus icons/labels aren't cut off.
- **Demo Plant Note (2.10)** — documented that LV MCC-1/MCC-2 intentionally trigger 35 kA breaker-duty violations to demonstrate violation detection.

---

## [1.5.2] - 2026-12-23

### Fixed & Added
- **Multi-Arch Windows Installer Build Fix (`rustypsa-setup`)** — replaced the hardcoded `target/release/rustypsa.exe` path with `build.rs` target-aware resolution (`target/<TARGET>/<PROFILE>/rustypsa.exe`, falling back to `target/<PROFILE>/rustypsa.exe`) so both `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` installers build cleanly.
- **macOS `.dmg` Drag-to-Applications Installer** — added `scripts/package-macos-dmg.sh` (creates `RustyPSA.app` with generated `.icns` icon, `Info.plist`, ad-hoc `codesign`, and `/Applications` symlink inside a compressed `.dmg`) and integrated it into `.github/workflows/release.yml`.
- **Documentation & Packaging Hygiene** — updated `README.md` for `v1.5.2` with all 6 desktop architectures (`x86_64` & `arm64`), macOS `.dmg` install instructions, and local cross-build commands; added `/dist-local` to `.gitignore`.

---

## [1.5.1] - 2026-12-23

### Fixed & Improved
- **IEEE 30-Bus Reference Shunt Capacitors** — added Bus 10 (`19.0 Mvar`) and Bus 24 (`4.3 Mvar`) shunt susceptance (`shunt_b_mvar`) matching MATPOWER/pandapower `case_ieee30` alongside the existing off-nominal transformer taps.
- **Tightened Regression Tests** — verified exact `(11 / 0.4)^2 = 756.25x` cable `r_pu`/`x_pu` scaling in `library.rs`, IEEE 30-bus taps and shunt capacitors, and full Excel (`.xlsx` OOXML archive header & size) and PDF (`%PDF-1.4` header, `xref`, `%%EOF`) report exports including sections 16–19.
- **Multi-Architecture Desktop Release Matrix** — expanded `.github/workflows/release.yml` and `dist-workspace.toml` to build x86_64 and ARM64 binaries across Windows (`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`), Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`), and macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`), with arch-specific Windows installer names and updated fallback tag.

---

## [1.5.0] - 2026-12-22

### Added (100% of Improvement Plan Phases 1–5 Complete)
- **Full Sparse LU Factorization (`faer = "0.24"`)** — `solve_real_sparse` assembles only nonzero Jacobian entries directly from `adj[i]` for larger grids (`dim >= 40`), solving a **1,000-bus** meshed load flow in **`< 1 s`** (verified in CI).
- **SLD Duplicate & Align Tools** — `Edit -> Duplicate Selected (Ctrl+D)` for buses/loads (with Undo snapshot) and `View -> Align Buses Horizontally / Vertically`.
- Cleaned up `improvement_plan.md` so all 5 phases are accurately marked complete.

---

## [1.4.0] - 2026-12-22

### Added (Phases 4 & 5 Complete)
- **Engineer Review & Sign-Off Gate for Arc Flash Labels** (`Reports -> Export Arc Flash Labels (.pdf)...`)
  - Shows in-scope (`0.208–15 kV AC`) vs skipped (`>15 kV / DC / OOB`) bus counts.
  - Requires manual **Reviewer Name / PE License #** and verification confirmation checkbox before enabling export.
  - Generates **NFPA 70E 130.5(H) single-basis labels** (prints **Incident Energy** only, never both Incident Energy and PPE category, with user clearing time `t_arc` and reviewer stamp).
- **Async Background Solver Worker** — `start_analyses_async` runs the full analysis suite off the UI thread with a live toolbar spinner so the app stays responsive.
- **Grouped Left-Hand Studies Navigator** — studies grouped under *Power Flow*, *Faults & Protection*, *Safety*, *Dynamics & PQ*, and *Design* with live status badges (`PASS`, `FAIL`, `OUT`, `N/R`, `1584`, `RUN`).
- **Zoom-Aware SLD Labels** — hides detailed branch flow pills when `zoom < 0.45` (unless selected) to eliminate clutter.
- **One-Click `Copy TSV for Excel`** on the Load List tab.
- **Sparse-Aware NR Load Flow** — nonzero adjacency lists in mismatch evaluation + zero-row skipping in Gaussian elimination (`100-bus` convergence benchmark test passing `< 250 ms`).
- **Network-Coupled Transient Stability** — derives `P_max_pre` / `P_max_post` directly from positive-sequence Thevenin `X_th` (islanded networks lose synchronism).
- **True `Y(h)` Harmonic Frequency Scan** — builds and inverts `Y(h)` per harmonic order (`R*sqrt(h) + j*h*X`, shunt `j*h*B` captures capacitor resonance).
- **Real AC-LF WLS State Estimation Residuals** — derived from converged AC load-flow bus voltages.
- **Separate IEC 60364-5-52 Cable Ampacity Tables** — distinct lookup tables per installation method (`TrayFreeAir`, `ConduitInWall`, `DirectBuried`, `UndergroundDuct`).
- **Topology-Based TCC Relay Coordination** — pairs relays connected by actual in-service branches (upstream higher-kV vs downstream lower-kV).
- **Constrained Merit-Order OPF** — cheapest-first dispatch within `[0, 0.92 * S_rated]` verified with full AC load flow.
- **User-Entered Reliability Parameters** — `ReliabilityParams` (`failure_rate_per_branch_yr`, `mean_repair_time_hr`) directly drive `SAIFI`, `SAIDI`, `CAIDI`, `ASAI`, and `EENS`.

### Fixed
- Resolved remaining `clippy::too_many_arguments` warnings on `Branch` constructors (`0` compiler warnings workspace-wide).

---

## [1.3.0] - 2026-12-22

### Added (Phase 3 & Phase 4)
- **Validated IEEE 1584-2018 Arc Flash Engine** — replaced the custom screening equation with the MIT-licensed pure-Rust `arcflash` crate (`0.1.1`, port of `LiaungYip/arcflash` using `uom` units):
  - All 5 electrode configurations (`VCB`, `VCBB`, `HCB`, `VOA`, `HOA`) with exact `600 V / 2.7 kV / 14.3 kV` interpolation and enclosure size correction factor (`CF`).
  - Dual-current evaluation (**both** `I_arc` and reduced `I_arc_min` via `VarCf`), reporting the governing (higher) incident energy and AFB.
  - Strict model-bound rejection (`0.208–15 kV AC`, `I_bf` limits, enclosure dims, DC buses) returning `in_ieee1584_scope = false`.
  - **Annex D.1 (4.16 kV VCB)** and **Annex D.2 (480 V VCB)** reference tests passing in CI (`< 0.005 kA`, `< 0.01 J/cm²`, `< 2 mm`).
  - *(Note: real-world Arc Flash label PDF export remains disabled pending qualified PE review.)*
- **Parallel `N-1` Contingency Analysis** — branch-outage AC load flows now run across available CPU cores via `std::thread::scope` (zero extra crates, deterministic order).
- **Zero Idle-Frame Project Cloning** — SLD canvas and Inspector only snapshot/diff `Project` during active pointer/keyboard input.
- **`Out of date` Results Badge** — flags when Inspector/canvas edits make displayed results stale until **Run All** is executed.

---

## [1.2.0] - 2026-12-22

### Safety & Trust (Phase 1)
- **Disabled Arc Flash label PDF export** until full IEEE 1584-2018 polynomial tables are ported and validated against Annex D reference cases.
- Added prominent **`NOT VALIDATED — DO NOT USE ON REAL EQUIPMENT`** banners in the Arc Flash UI and reports, plus solver-level `in_ieee1584_scope` checks rejecting buses outside `0.208–15 kV AC` or `BusSystem::DC`.
- Fixed **Network Health Score** so any breaker duty failure, grounding failure, or load-flow non-convergence forces **`"Critical"` (`<= 54`)**, and unrun studies report **`0 / "Not run"`**.
- Gated placeholder/screening studies behind **`View -> Show Experimental / Screening Studies`** (default `false`) and excluded them from default PDF/Excel reports.
- Wired the real 3-phase phase-frame (`a-b-c`) unbalanced load flow solver (`run_unbalanced_load_flow`) instead of hardcoded offsets.
- Kept **Network Health Dashboard** closed by default at startup so it does not cover the SLD.

### Core Bug Fixes & Editing Safety (Phase 2)
- Enforced generator **`Qmin/Qmax` reactive power limits** with outer-loop **PV → PQ switching** in Newton-Raphson / Gauss-Seidel load flow.
- Fixed **OpenDSS importer** to fold `~` continuation lines and resolve `New LineCode.<name>` definitions.
- Converted **Equipment Library** cables (`ohm/km`) and transformers (`%Z`) onto the target bus kV & project base MVA, with Undo snapshot on apply.
- Fixed **Monte Carlo RNG scaling** (`seed >> 32` for full `0.85..=1.15` range).
- Excluded the starting motor from Thevenin source impedance in **Motor Starting**.
- Fixed **Time Series** to drive PV/BESS profiles strictly from real PV/Solar/BESS/Battery generators in the model (`0.0 MW` on IEEE 14-bus).
- Added reference off-nominal transformer taps for **IEEE 14-bus** (`T4-7=0.978`, `T4-9=0.969`, `T5-6=0.932`, plus Bus 9 `19 Mvar` cap) and **IEEE 30-bus** (`T6-9=0.978`, `T6-10=0.969`, `T4-12=0.932`, `T28-27=0.968`).
- Decoupled **`BusSystem::DC` buses** cleanly from the AC Y-bus and AC Jacobian.
- Added **Parameters modal draft copy** (working Cancel), **unsaved-changes close guard** (`Save & Close` / `Discard & Close` / `Cancel`), and **Inspector Undo history**.
- Added **updater SHA-256 verification** display and unsigned-binary warning before launching downloaded installers.
- Made **`rustypsa-setup`** cross-platform buildable (`#[cfg(target_os = "windows")]`) and added **`.github/workflows/ci.yml`** (`ubuntu-latest` & `windows-latest`).

### Standards Core Started (Phase 3)
- Modeled transformer vector-group zero-sequence connections (`YNyn`, `YNd`, `Dyn`, `Yy`, `Dd`) affecting SLG earth-fault current.
- Added **IEC 60909** transformer impedance correction factor **`K_T`** (Eq. 12b) and generator correction factor **`K_G`** (Eq. 18).
- Updated **Grounding (IEEE 80)** to evaluate the highest-kV HV substation bus instead of max fault current across all buses.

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
