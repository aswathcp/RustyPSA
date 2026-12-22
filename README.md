<div align="center">
  <img src="assets/icon.png" width="112" alt="RustyPSA Logo" />
  <h1>RustyPSA</h1>
  <p><strong>A modern, blazing-fast, standards-compliant open-source Power System Analysis suite built in pure Rust.</strong></p>
  <p>
    <a href="https://github.com/aswathcp/RustyPSA">GitHub</a> •
    <a href="LICENSE-MIT">MIT</a> OR <a href="LICENSE-APACHE">Apache-2.0</a> •
    Pure Rust (<code>eframe</code> / <code>egui</code>) •
    Zero Electron Bloat •
    Windows / Linux / macOS
  </p>
</div>

---

## Why RustyPSA?

Most commercial Power System Analysis tools (ETAP, SKM, EasyPower) are expensive, Windows-only, and heavy, while browser-based wrappers carry Electron/Chromium overhead. **RustyPSA** delivers a single **~5 MB native pure-Rust binary** with instant startup, GPU-accelerated Single-Line Diagram (SLD) CAD editing, live animated power flow, and **19 integrated engineering analysis modules** following **IEC** and **IEEE** standards.

## Key Features

### Interactive Single-Line Diagram (CAD) Editor
- **Click or drag-and-drop** elements directly from the vector-icon Palette (`Select`, `Bus`, `Line`, `Transformer`, `Cable`, `Utility Grid`, `Generator`, `Load`, `Motor`, `Relay`, `Delete`).
- Live rubber-band wiring between buses, **snap-to-grid**, **`Auto Layout` (HV → MV → LV)**, **Undo/Redo** (`Ctrl+Z` / `Ctrl+Y`), and **`Delete`** shortcut.
- **Animated power-flow particles** scaled to branch MW flow + live overlay badges (`Load Flow`, `Short Circuit`, `Arc Flash`, `Topology`).
- **5 Curated Modern Themes** (*Obsidian Dark*, *Midnight Blueprint*, *Solarized Light*, *Paper White*, *Cyber Amber*) + animated startup splash screen.
- **Versioned `.rpsa` Project Format** with New Project modal, Open, Save/Save As (`Ctrl+S`), and model validation.

### Movable Study Dashboards & Individual Health Scores (0–100)
- **Network Health Dashboard** (overall semicircle score gauge + individual scores for Load Flow, Short Circuit, Arc Flash, N-1, Harmonics, Grounding, P-V, and Transient Stability + clickable Top-5 loaded equipment).
- **Short-Circuit Dashboard** & **Arc Flash Dashboard** (dedicated gauges & clickable top-hazard buses).
- **Solver Cross-Check** (`Newton-Raphson` vs `Gauss-Seidel` parity scatter plot + `ΔV` gap chart).

### 22 Analysis, Design & Planning Modules (v1.1.1)
| Category | Modules & Standards |
|---|---|
| **Power Flow** | Balanced AC **Newton-Raphson** & **Gauss-Seidel**, Unbalanced 3-Phase Summary, **N-1 Contingency**, **24-Hour Time Series**, **Optimal Power Flow (OPF)**, **Monte Carlo Probabilistic LF**, **WLS State Estimation** |
| **Faults & Protection** | **IEC 60909 / ANSI C37** (`3φ`, `SLG`, `LL`, `LLG`, `Rf/Xf`, Max/Min), **Breaking Currents** (`Ib`, `Tau`, `iDC`, `DC%`, `Ib asym`), **Breaker Duty Checks**, **TCC / Overcurrent (50/51) + CTI Coordination Margin**, **Distance (21)**, **Differential (87T)**, **CT Sizing (5P20)** |
| **Safety** | **AC Arc Flash (IEEE 1584-2018)** + **Printable NFPA 70E Labels PDF**, **Grounding Grid (IEEE 80)**, **DC Short Circuit (IEC 61660) & DC Arc Flash**, **Lightning Risk (IEC 62305)** |
| **Stability & Dynamics** | **P-V Voltage Stability Curves**, **Motor Starting (DOL)**, **Transient Stability (RK4)**, **Eigenvalue Analysis**, **Frequency Stability & UFLS** |
| **Power Quality** | **Harmonics (IEEE 519)**, **Passive Filter Design**, **Flicker / Unbalance / PF Capacitor Sizing** |
| **Design, Planning & Ops** | **Cable Sizing (IEC 60364)**, **Line Constants & Sag/Tension**, **Load List**, **Grid Code / SCR**, **Data Center Screening**, **BESS / STATCOM**, **Export Availability**, **Reliability (`SAIFI/SAIDI`)**, **5-Year Load Forecast**, **CO₂ Emissions & Unit Commitment**, **Scenario Pin Baseline & CSV Export** |

### Built-In Equipment Libraries, OpenDSS Import & IEEE Benchmarks
- **OpenDSS `.dss` Import/Export & CIM16 XML Export** (`File -> Import/Export OpenDSS (.dss)...`, `Export CIM16 XML (.xml)...`) with full round-trip compatibility.
- **One-Click Silent Auto-Updater** (`Help -> Check for Updates...`) — non-blocking background check (`CREATE_NO_WINDOW`), installer download with progress bar, and Install & Restart.
- Verified **IEC/ANSI Equipment Library** modal (Cu/Al XLPE Cables, 1–100 MVA Transformers, 10–80 kA Circuit Breakers).
- Ready-to-run templates: **Industrial Plant (132/11/0.4 kV)**, **IEEE 5-Bus**, **IEEE 9-Bus (WSCC)**, **IEEE 14-Bus**, and **IEEE 30-Bus**.

### Publication-Grade Reports
- **Modern PDF Report (`.pdf`)** — dark cover page with **Overall Score Gauge** & **6-Study Scorecard Strip**, Executive Summary 2×4 KPI cards, **full vector Single-Line Diagram (SLD)**, **4-panel Engineering Charts** (Voltage Profile with `0.95–1.05` band, Short Circuit grouped bars, Arc Flash energy, 24h Time Series), and full detailed tables.
- **Arc Flash Labels PDF (`.pdf`)** — printable 2×2 NFPA 70E Danger/Warning stickers per A4 page.
- **Excel Workbook (`.xlsx`)** — styled multi-sheet workbook covering Summary, Scores, Load Flow, Short Circuit + Breaking Currents, Arc Flash, N-1, Time Series, and Planning.

---

## Workspace Structure

```text
RustyPSA/
├── assets/                   # Vector SVG, PNG, and multi-resolution ICO icons
├── crates/
│   ├── rustypsa-core/        # Domain model, .rpsa format, equipment libraries, IEEE presets
│   ├── rustypsa-solver/      # Pure numerical & standards-compliant engineering solvers
│   ├── rustypsa-ui/          # Native eframe/egui desktop UI, SLD CAD editor, charts, PDF/XLSX export
│   └── rustypsa-setup/       # Pure-Rust threaded modern Windows installer (OneDrive-safe shortcuts)
├── scripts/                  # Icon generator & release packaging scripts
└── .github/workflows/        # Multiplatform CI/CD (Windows, Linux, macOS)
```

## Build & Run

```powershell
# Run all automated solver & report tests
cargo test --workspace

# Run the desktop application
cargo run --release -p rustypsa-ui

# Build the standalone Windows installer (rustypsa-setup.exe)
cargo build --release -p rustypsa-setup
```

### Modern Installer & Multiplatform Distribution
- **Windows:** `crates/rustypsa-setup` builds a single-file, non-freezing animated installer that installs to `%LOCALAPPDATA%\Programs\RustyPSA` (no admin required), creates Desktop/Start Menu shortcuts (OneDrive-safe), and registers `.rpsa` file associations.
- **Linux & macOS:** Automated cross-platform builds via GitHub Actions ([release.yml](.github/workflows/release.yml)) and `cargo-dist` ([dist-workspace.toml](dist-workspace.toml)).

## Contributing

Contributions, bug reports, and new IEEE/IEC modules are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Dual-licensed under either [MIT License](LICENSE-MIT) or [Apache License, Version 2.0](LICENSE-APACHE) at your option.
