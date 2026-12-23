<div align="center">
  <img src="assets/icon.png" width="112" alt="RustyPSA Logo" />
  <h1>RustyPSA</h1>
  <p><strong>A modern, blazing-fast, standards-compliant open-source Power System Analysis suite built in pure Rust.</strong></p>
  <p>
    <a href="https://github.com/aswathcp/RustyPSA/releases/latest"><strong>Download Latest Release</strong></a> •
    <a href="CHANGELOG.md">Changelog</a> •
    <a href="https://github.com/aswathcp/RustyPSA/actions">CI/CD Builds</a> •
    <a href="LICENSE-MIT">MIT</a> OR <a href="LICENSE-APACHE">Apache-2.0</a>
  </p>
  <p>
    Pure Rust (<code>eframe</code> / <code>egui</code>) • Zero Electron / Python / Pandapower / OpenDSS Runtime • Windows / Linux / macOS
  </p>
</div>

---

> **⚠️ Safety & Validation Status (v1.9.0)**
> - **Arc Flash (IEEE 1584-2018):** Powered by the MIT-licensed pure-Rust [`arcflash`](https://crates.io/crates/arcflash) crate (`0.1.1`), verified in CI against **Annex D.1 (4.16 kV VCB)** and **Annex D.2 (480 V VCB)** to `< 0.005 kA`, `< 0.01 J/cm²`, and `< 2 mm`. Printable **NFPA 70E 130.5(H) single-basis labels** require manual **Engineer Review & Sign-Off** (reviewer name/license # + confirmation checkbox) before PDF export.
> - **Validated core:** Newton-Raphson AC load flow with `Qmin/Qmax` PV→PQ switching, AC/DC separation, **`faer` sparse LU** (`1,000-bus` test `< 1 s`), IEC 60909 `K_T`/`K_G` & zero-sequence vector groups, `Y(h)` harmonic frequency scan, Thevenin `X_th` transient stability, IEC 60364-5-52 cable ampacity tables, and topology-based TCC pairing.
> - **Screening / Experimental modules:** Secondary modules (Eigenvalues, Grid Code, Planning, Emissions, Lightning, Flicker) are gated behind `View -> Show Experimental / Screening Studies` and excluded from default reports.

## Why RustyPSA?

Most commercial Power System Analysis tools (ETAP, SKM, EasyPower) are expensive, Windows-only, and heavy, while web/Electron wrappers consume hundreds of megabytes of RAM. **RustyPSA** compiles to a **native pure-Rust GPU-accelerated desktop app** with instant startup, animated Single-Line Diagram (SLD) CAD editing, live power-flow visualization, and **22 integrated engineering analysis modules** following **IEC** and **IEEE** standards — with **zero external solver dependencies**.

## Download & Install

Pre-built binaries for **Windows**, **Linux**, and **macOS** (`x86_64` and `arm64`) are published automatically on every release:

👉 **[GitHub Releases (v1.9.0 Latest)](https://github.com/aswathcp/RustyPSA/releases/latest)**

- **Windows (`x86_64` & `arm64`):** Download `RustyPSA-windows-<arch>-Setup-v1.9.0.exe` (single-file animated installer, no admin required, OneDrive-safe Desktop/Start Menu shortcuts, `.rpsa` file association) or the portable `.zip`.
- **macOS (`arm64` & `x86_64`):** Download `RustyPSA-macos-<arch>-v1.9.0.dmg` (open and drag **RustyPSA** into **Applications**) or the `.tar.gz` archive.
- **Linux (`x86_64` & `arm64`):** Download `RustyPSA-linux-<arch>-v1.9.0.tar.gz`.
- **Checksums:** Every release publishes `SHA256SUMS.txt`; the built-in updater verifies installer SHA-256 before launching.
- **Updates:** Use **`Help -> Check for Updates...`** inside the app for silent, non-blocking update checks with **one-click download & Install & Restart**.

---

## Key Features

### Interactive Single-Line Diagram (CAD) Editor
- **Click or drag-and-drop** elements from the vector-icon Palette: `Select`, `AC Bus`, `DC Bus`, `Line`, `Transformer`, `Cable`, `Utility Grid`, `Generator`, `Solar PV`, `BESS`, `Shunt Cap`, `Load`, `Motor`, `Relay (50/51)`, and `Delete`.
- Live rubber-band wiring between buses, **snap-to-grid**, **`Auto Layout` (HV → MV → LV)**, **Undo/Redo** (`Ctrl+Z` / `Ctrl+Y`), and **`Delete`** shortcut.
- **Animated power-flow particles** scaled to branch MW flow + live overlay badges (`Load Flow`, `Short Circuit`, `Arc Flash`, `Topology`).
- **Proper AC / DC Bus Identification** — distinct badges, context-sensitive Inspector parameters, and automatic `(N/A)` applicability tags on study tabs.
- **5 Curated Modern Themes** (*Obsidian Dark*, *Midnight Blueprint*, *Solarized Light*, *Paper White*, *Cyber Amber*) + replayable GPU startup splash screen.
- **Versioned `.rpsa` Project Format** with automatic `ensure_next_id()` integrity protection, complete state reset when creating/opening projects, and model validation.

### Movable Study Dashboards & Individual Health Scores (0–100)
- **Network Health Dashboard** — overall semicircle score gauge + 8 individual study scores (*Load Flow*, *Short Circuit*, *Arc Flash*, *N-1*, *Harmonics*, *Grounding*, *P-V*, *Transient*) + clickable Top-5 loaded equipment.
- **Short-Circuit Dashboard** & **Arc Flash Dashboard** — dedicated gauges & clickable top-hazard buses.
- **Solver Cross-Check** (`Newton-Raphson` vs `Gauss-Seidel` parity scatter plot + `ΔV` gap chart).

### 22 Analysis, Design & Planning Modules (v1.9.0)
| Category | Modules & Standards |
|---|---|
| **Power Flow** | Balanced AC **Newton-Raphson** & **Gauss-Seidel**, **True 3-Phase Phase-Frame (`a-b-c`) Unbalanced Load Flow** (`VUF%`), **N-1 Contingency**, **24-Hour Time Series**, **Optimal Power Flow (OPF)**, **Monte Carlo Probabilistic LF**, **WLS State Estimation** |
| **Faults & Protection** | **IEC 60909 / ANSI C37** (`3φ`, `SLG`, `LL`, `LLG`, `Rf/Xf`, Max/Min), **Breaking Currents** (`Ib`, `Tau`, `iDC`, `DC%`, `Ib asym`), **Breaker Duty Checks**, **TCC / Overcurrent (50/51) + CTI Coordination Margin**, **Distance (21)**, **Differential (87T)**, **CT Sizing (5P20)** |
| **Safety** | **AC Arc Flash (IEEE 1584-2018)** + **Printable NFPA 70E Labels PDF**, **Grounding Grid (IEEE 80)**, **DC Short Circuit (IEC 61660) & DC Arc Flash**, **Lightning Risk (IEC 62305)** |
| **Stability & Dynamics** | **P-V Voltage Stability Curves**, **Motor Starting (DOL)**, **Multi-Machine & SMIB Transient Stability (RK4)**, **Eigenvalue Analysis**, **Frequency Stability & UFLS** |
| **Power Quality** | **Harmonics (IEEE 519)**, **Passive Filter Design**, **Flicker / Unbalance / PF Capacitor Sizing** |
| **Design, Planning & Ops** | **Cable Sizing (IEC 60364)**, **Line Constants & Sag/Tension**, **Load List**, **Grid Code / SCR**, **Data Center Screening**, **BESS / STATCOM**, **Export Availability**, **Reliability (`SAIFI/SAIDI/CAIDI/ASAI/EENS`)**, **5-Year Load Forecast**, **CO₂ Emissions & Unit Commitment**, **Scenario Pin Baseline** |

### Interoperability & Benchmarks
- **OpenDSS `.dss` Import & Export** (`File -> Import/Export OpenDSS (.dss)...`) — full round-trip compatibility for `Circuit`, `Transformer`, `Line`, `Load`, and `Generator` scripts.
- **IEC 61970 CIM16 RDF/XML Export** (`File -> Export CIM16 XML (.xml)...`).
- **CSV Bus Table Export** (`Reports -> Export Bus Table (.csv)...`).
- **Verified IEC/ANSI Equipment Library** modal (Cu/Al XLPE Cables, 1–100 MVA Transformers, 10–80 kA Circuit Breakers).
- **Ready-to-Run Templates:** *Industrial Plant (132/11/0.4 kV + 480 V DC UPS)*, *IEEE 5-Bus*, *IEEE 9-Bus (WSCC)*, *IEEE 14-Bus*, and *IEEE 30-Bus*.

### Publication-Grade Reports
- **Modern PDF Report (`.pdf`)** — dark cover page with **Overall Score Gauge** & **6-Study Scorecard Strip**, Executive Summary 2×4 KPI cards, **full vector Single-Line Diagram (SLD)**, **4-panel Engineering Charts** (Voltage Profile with `0.95–1.05` band, Short Circuit grouped bars, Arc Flash energy, 24h Time Series), and **19 detailed table sections**.
- **Arc Flash Labels PDF (`.pdf`)** — printable 2×2 NFPA 70E Danger/Warning stickers per A4 page.
- **Excel Workbook (`.xlsx`)** — styled multi-sheet workbook covering Summary, Scores, Load Flow, Short Circuit + Breaking Currents, Arc Flash, N-1, Time Series, Planning, `Design_21_CT`, `DC_PQ_Rel`, `WLS_MC_UFLS`, and `87T_CO2`.

---

## Workspace Structure

```text
RustyPSA/
├── assets/                   # Vector SVG, PNG, and multi-resolution ICO icons
├── crates/
│   ├── rustypsa-core/        # Domain model, .rpsa format, libraries, IEEE presets, OpenDSS/CIM I/O
│   ├── rustypsa-solver/      # Pure-Rust numerical & standards-compliant engineering solvers
│   ├── rustypsa-ui/          # Native eframe/egui desktop UI, SLD CAD editor, charts, PDF/XLSX export
│   └── rustypsa-setup/       # Pure-Rust threaded modern Windows installer (OneDrive-safe shortcuts)
├── scripts/                  # Icon generator & release packaging scripts
├── .github/workflows/        # Multiplatform CI/CD (Windows, Linux, macOS)
├── CHANGELOG.md              # Detailed release history
└── README.md
```

## Build & Test From Source

```powershell
# Run all automated solver, interoperability & report tests
cargo test --workspace

# Run the desktop application
cargo run --release -p rustypsa-ui

# Build the standalone Windows installer (rustypsa-setup.exe)
cargo build --release -p rustypsa-setup

# Package a macOS drag-to-Applications .dmg (from macOS)
bash scripts/package-macos-dmg.sh target/release/rustypsa dist-local/RustyPSA-macos.dmg 1.5.2

# Cross-compile Windows x86_64 / ARM64 installers from macOS (with cargo-xwin)
cargo-xwin xwin build --release --target aarch64-pc-windows-msvc -p rustypsa-ui
cargo-xwin xwin build --release --target aarch64-pc-windows-msvc -p rustypsa-setup
```

## Release History

See [CHANGELOG.md](CHANGELOG.md) for full details on every version (`v0.7.0` → `v1.9.0`). See [docs/USER_MANUAL.md](docs/USER_MANUAL.md) for worked examples and `rustypsa-cli` usage.

## Contributing

Contributions, bug reports, validation benchmarks, and new IEEE/IEC modules are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Dual-licensed under either [MIT License](LICENSE-MIT) or [Apache License, Version 2.0](LICENSE-APACHE) at your option.
