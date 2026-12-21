# Contributing to RustyPSA

Thank you for helping build an open, fast, modern power system analysis tool in Rust!

## Workspace Layout

- `crates/rustypsa-core` — Domain model, units, project JSON serialization (`.rpsa.json`), and IEEE/IEC sample networks.
- `crates/rustypsa-solver` — Pure numerical & standards-compliant solvers (no GUI dependencies, easy to unit test and reuse as a library/CLI).
- `crates/rustypsa-ui` — Native GPU-accelerated `eframe`/`egui` desktop UI, themes, SLD canvas, and charts.

## Running Checks

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build --release -p rustypsa-ui
```

## Licensing

By submitting a pull request, you agree that your contribution is dual-licensed under `MIT OR Apache-2.0`.
