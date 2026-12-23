# RustyPSA User Manual

RustyPSA is a cross-platform power system analysis suite built in Rust for industrial and commercial plant engineering.

## 1. Quick Start (Desktop & CLI)

### Desktop App
Launch `RustyPSA` to open the single-line diagram (SLD) workspace, grouped study sidebar, right-hand property Inspector, and results dashboard.

### Command-Line Runner (`rustypsa-cli`)
Run automated engineering checks on any `.rpsa` file or built-in template:

```bash
cargo run -p rustypsa-cli -- --ieee5
cargo run -p rustypsa-cli -- --demo
cargo run -p rustypsa-cli -- path/to/plant.rpsa --json
```

`rustypsa-cli` outputs a `PASS` / `WARN` / `FAIL` / `N/R` summary table (or JSON with `--json`) using the unified `StudyOutcome` interface, and exits with code `1` if any checked study fails.

## 2. Worked Examples

### A. Demo Industrial Plant (132 / 11 / 0.4 kV)
```bash
cargo run -p rustypsa-cli -- --demo
```
- **Load Flow**: `PASS` (`0.055 MW` AC loss; DC bus decoupled from AC equations).
- **Short Circuit**: `FAIL` on LV MCC-1 and LV MCC-2 (`48.26 kA` vs. deliberately undersized `35 kA` breakers).
- **Arc Flash**: `WARN` (`8.4 cal/cm²` max, computed with bolted `I_bf` without IEC `c`/`K_T`/`K_G`).

### B. Nameplate Data Entry
Select any branch in the Inspector:
- **Transformers**: enter nameplate `%Z`, `X/R`, `Tap Ratio`, `Vector Group` (e.g., `Dyn11`), and optional neutral earthing impedance `Neutral R (Ω)` / `Neutral X (Ω)` (adds `3 * Z_n` in the zero-sequence path).
- **Lines / Cables**: enter `Length (km)`, `R (Ω/km)`, and `X (Ω/km)` — automatically converted to per-unit on the system base.

### C. Switching Devices
Set branch `Type` to `Circuit Breaker`, `Isolator Switch`, `Fuse`, or `Bus Coupler`, and toggle `Closed (In Service)` vs. `OPEN`. Open switches isolate downstream bus sections cleanly in both Load Flow and Short Circuit (`~0 kA`).

### D. ZIP Load Models & DC Networks
- Static loads support **Constant P**, **Constant I**, and **Constant Z** in the Inspector dropdown.
- Buses marked `DC` are solved separately by the resistive DC solver (`G * V = I`) in `rustypsa_solver::run_dc_load_flow`.

## 3. Standards & Limits
- **Balanced Load Flow**: Newton-Raphson / Gauss-Seidel with PV→PQ reactive limits and ZIP loads.
- **Short Circuit**: IEC 60909 (`c_max`/`c_min`, `K_T`, `K_G`, `κ`, `i_p`, `3*Z_n`, motors excluded in minimum case) or ANSI/IEEE C37.010.
- **Arc Flash**: IEEE 1584-2018 with bolted 3-phase `I_bf` and relay-driven clearing times (`[MANUAL]` shown when overridden).
- **Cables**: IEC 60364-5-52 ampacity tables (`1.5–630 mm²`).
- **Grounding**: IEEE 80 with decrement factor `D_f` and editable split factor `S_f`.
- **Harmonics**: IEEE 519 frequency scan with user-defined `Load.harmonic_spectrum`.
- **Experimental / Screening Studies**: Transient Stability and OPF are labeled `[UNCHECKED / SCREENING]` in the UI and exported reports.
