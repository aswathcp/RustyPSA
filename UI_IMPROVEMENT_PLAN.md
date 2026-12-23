# RustyPSA — UI Improvement Plan

**Goal:** Make the existing UI look professional, polished, and easy to read — without adding any new analysis features. Every item below is a visual/UX correction to current screens, panels, and widgets.

**Scope (no new features):** themes, layout, density, typography, component styling, canvas rendering, results presentation, feedback/status. No new studies, no new elements, no new import/export formats.

---

## 1. Root findings (bugs already fixed in `crates/rustypsa-ui/src/app.rs`)

### Fixed — stale / old results shown after edits
`results_stale` was set to `true` on inspector property edits, duplicate, and paste, but never consumed to recalculate. The results panel and SLD overlays kept showing values from before the edit until the user manually clicked "Run All" or dragged something on the canvas. This directly explains the "old result is coming in calculation" / "different result vs ETAP" complaint: the user was comparing stale UI numbers.

Corrections applied (all in `app.rs`):
- Inspector edits now call `run_all_analyses()` immediately (same as canvas drags).
- `duplicate_selection` (bus/load) now calls `run_all_analyses()`.
- `paste_clipboard` now calls `run_all_analyses()`.

Result: results are always live after any project edit. `results_stale` is now only a transient flag for the async path (delete / undo / redo).

### Verified — calculation core is correct
`cargo test -p rustypsa-core -p rustypsa-solver` = 30 passed, 0 failed, covering IEEE 5/9/14/30-bus load-flow convergence, IEC 60909 max/min fault current, IEC K_T/K_G factors, arc flash (IEEE 1584 Annex D), ZIP loads, and PV↔PQ switching. Short-circuit includes c-factor, K_T, K_G, generator/grid contribution, induction-motor contribution, and vector-group zero-sequence handling. The solver matches its published references.

Remaining explanation for ETAP differences (not a bug, but worth checking):
- **c-factor / voltage tolerance:** IEC LV default 6% (c=1.05), selectable 10% (c=1.10) in Calculation Parameters. ETAP may use a different c.
- **Motor contribution:** included here in positive/negative sequence (excluded for IEC minimum case per §4.2). Confirm ETAP includes the same motors.
- **Load modeling:** constant-power default; ZIP must match ETAP's load composition.
- **Transformer vector group / neutral earthing** and cable zero-sequence multipliers (2.0×/2.2× for cable, 2.5×/3.0× for line) must match ETAP's data.

Recommendation: export both RustyPSA and ETAP bus/branch data to CSV and compare per-element Z, then compare one bus at a time.

---

## 2. Theme & color system

### 2.1 Fix contrast ratios (dark themes)
- `text_muted` (~#9CADC8 on Obsidian) against `bg_panel` (~#0F1522) is below WCAG AA for small labels. Raise muted text lightness or darken panels slightly so captions, units, and "secondary" text remain readable.
- `danger` (#EF4444) on `bg_elevated` in violation chips: ensure ≥ 4.5:1.
- Keep `accent_text` (dark on accent) for white-text-on-accent buttons — already correct, don't regress.

### 2.2 Add a real elevation ramp
Currently `bg_panel` and `bg_elevated` differ by only ~8–12 RGB levels (almost flat). Panels, cards, modals, and tooltips need a clearer step: `bg_app` → `bg_panel` → `bg_elevated` → `bg_raised` (new, ~+18 levels over elevated). Use `bg_raised` for modals, the violations bar, KPI cards, and dropdown popups so they pop off the canvas.

### 2.3 Reserve accent for interactive/action only
Accent is currently used for buttons, selection, tab labels, AND the update banner. Restrict `accent` to: primary buttons, active/hovered widget states, selected-element highlight, and the running spinner. Use `text` / `text_muted` for headings and labels so the UI isn't "everything neon."

### 2.4 Light themes
PaperWhite and SolarizedLight are close in value to their panels; increase panel/app separation and darken `text` slightly for body copy. Add subtle borders (`border`) to define card edges instead of relying on fill contrast alone.

---

## 3. Layout & density (8-point grid)

### 3.1 Breathing room
Current `item_spacing = (7, 5)` and `button_padding = (8, 4.5)` feel cramped. Adopt a consistent 8px base grid:
- `item_spacing = (8, 8)`, `window_margin = (12, 12)`, `button_padding = (10, 6)` minimum.
- Panels: inner margin `(12, 12)` instead of `(10, 10)`.
- Add `add_space(8.0)` between logical sections (currently 4–6 in several grids).

### 3.2 Panel widths
- Left sidebar `default_width 225` / range `185..=330` is too narrow for element lists with long names; widen to `default 270 / range 220..=400`.
- Right inspector `default 260 / range 220..=390` → `default 300 / range 240..=460`.
- Bottom results `default_height 265 / range 140..=520` → `default 300 / range 180..=620`.

### 3.3 Two-row toolbar
Keep the compact ribbon but increase row-2 item spacing to `(8, 6)` and make "Run All" a filled accent button with a clear label; keep "Out of date" spinner + warning adjacent to it.

---

## 4. Typography

- Numbers and readings (kV, MW, kA, pu, %) → monospace (`egui::TextStyle::Monospace`) right-aligned in tables so digits column-align.
- Section headings → `RichText::new(...).strong().small().color(text_muted)`, letter-spaced feel via tracking (small uppercase).
- Body values → `text`, units/captions → `text_muted` (after contrast fix).
- Avoid all-caps long sentences; reserve ALL CAPS for short section labels only.

---

## 5. Components

### 5.1 Buttons
- Primary: filled `accent`, `accent_text` label, corner radius 6, padding `(10, 6)`.
- Secondary/outline: transparent fill, `border` stroke, `text` label; hover fills `bg_elevated`.
- Danger (delete): subtle `danger` tint on hover only, not a full red button by default.
- Small buttons in ribbons: keep, but consistent padding.

### 5.2 Collapsible headers (`CollapsingHeader`)
Currently flat (`open.bg_fill = bg_elevated`, accent stroke). Style as a raised card: `bg_elevated` fill, `border` stroke, `text` heading, chevron icon; open state gets a slightly lighter fill or a bottom border separator.

### 5.3 Tables / grids
- Striped rows (`egui::Grid::striped(true)`) already used; keep, use a faint alternate row fill.
- Header row: bold, `text_muted`, with a bottom `border` line.
- Numeric columns right-aligned; status/violation cells colored (`ok`/`warn`/`danger`) with a small filled chip.
- Fix horizontal scroll: wide tables (Load Flow bus table) should not squash the canvas; allow horizontal scroll inside the results panel.

### 5.4 Chips / badges / KPI cards
- KPI cards: `bg_elevated` fill, `border` stroke, corner radius 7, label `text_muted` small, value `text` large strong, sub-caption `text_muted`.
- Pass/fail / PASS-FAIL badges in the sidebar: filled `ok`/`danger`, `accent_text` or white label, corner radius 4, padding `(4, 2)`.
- Violations summary bar: keep clickable chips; make each chip `bg_elevated` + `danger` text with hover `accent` stroke.

---

## 6. Single-line diagram (canvas)

### 6.1 Visual hierarchy
- Bus bars: thicker for HV, color by `bus_voltage_color()` (already exists) — make HV bars visibly thicker than MV/LV.
- Branch flow animation dots: keep, but slow and make them subtle (`text_muted` alpha) so they don't vibrate.
- Selection highlight: strong `accent` ring (3px) + filled handle dots; multi-select shows a translucent `accent` rect.
- Hover: subtle `border` glow before selecting.

### 6.2 Labels & badges
- Bus name labels: small, `text`, with a thin `bg_elevated` pill background so they read over the canvas grid.
- Badges below bars (study overlay values): monospace, color-coded by severity (`ok`/`warn`/`danger`), right-aligned under the bus.
- Zoom +/- buttons: consistent style with other secondary buttons; show current zoom % as a chip.

### 6.3 Grid
- Dot grid: `grid_dot` should be clearly lighter than `border` so it recedes; optional snap-to-grid indicator in the status bar.

---

## 7. Results panel (per-study dashboards)

### 7.1 Dashboard strip
`draw_study_dashboard_strip()` already draws KPI cards per tab. Make it consistent:
- 4 cards per row, fixed min-width, `ok`/`warn`/`danger` value colors by threshold.
- Add a small "studies computed at" timestamp so the user sees results are live (ties into the fixed freshness bug).

### 7.2 Tab consistency
Every study tab: KPI strip → chart → table → notes. Keep this order in all 22 tabs so the UI feels like one system.

### 7.3 Log tab
Monospace, line-wrapped, auto-scroll to bottom, "Clear" button, copy-to-clipboard. Keep validation issues + `log_lines`.

---

## 8. Feedback & status

- Toasts: corner-anchored, auto-dismiss 3s, `bg_elevated` + `border`, strong `text`.
- "Running Analysis..." animation: keep, but make it a small pill next to Run All rather than a full-width banner.
- "Out of date" indicator: now only transient during async delete/undo/redo — keep the spinner + warning, positioned beside Run All.
- Convergence: show NR/GS converged + iterations + solve time (already shown) with an `ok`/`danger` dot.

---

## 9. Suggested order of work (safe, incremental)

1. **Theme contrast + elevation ramp** (`theme.rs`): fix `text_muted` contrast, add `bg_raised`, restrict accent to interactive. (Highest visual impact, zero behavior change.)
2. **Layout grid + panel widths** (`app.rs` panel frames): 8px spacing, wider sidebar/inspector/taller results.
3. **Typography pass**: monospace numbers in tables, strong headings, muted captions.
4. **Component restyle**: buttons, collapsibles, KPI cards, badges, chips.
5. **Canvas polish**: bar thickness by voltage, selection rings, bus name pills, severity badges.
6. **Results strip & log tab**: KPI consistency, timestamp, monospace log.
7. **Review all 22 result tabs** for the KPI → chart → table order and aligned numerics.

---

## 10. How to verify

- `cargo check --workspace` must stay clean (no new warnings).
- `cargo test -p rustypsa-core -p rustypsa-solver` = 30/30.
- Open an IEEE preset, edit a load MW in the inspector → the Load Flow tab numbers must update immediately (this is the bug fix).
- Duplicate/paste a bus → results update immediately.
- Delete/undo/redo → results update within one frame (async).
- Screenshot each theme at 1080p and confirm no overlapping text, cramped buttons, or unreadable muted captions.
