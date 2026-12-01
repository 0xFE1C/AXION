# M0-05 Theme Snapshot & WCAG 2.1 AA Contrast Report

Date: 2026-12-01 · Traces: `AC-001-02`, `AC-001-06`, `NFR-001-01`, `NFR-001-04`, `A-008`
Test harness: [`crates/axion-app/tests/theme_snapshots.rs`](../../../crates/axion-app/tests/theme_snapshots.rs)
Baseline snapshots: [`tests/ui_snapshots/`](../../../tests/ui_snapshots/) (10 PNG files: 8 explicit palettes + System Sync Dark + System Sync Light)

## 1. Nine-Theme Coverage (10 Resolved Variants)

| # | Snapshot | `ThemeMode` | OS Scheme | Resolved Index | Polarity |
| --- | --- | --- | --- | ---: | --- |
| 1 | `01-obsidian-dark.png` | `ObsidianDark` | — | 0 | Dark |
| 2 | `02-crisp-light.png` | `Light` | — | 1 | Light |
| 3 | `03-nord-frost.png` | `NordFrost` | — | 2 | Dark |
| 4 | `04-aurora-violet.png` | `AuroraViolet` | — | 3 | Dark |
| 5 | `05-emerald-terminal.png` | `EmeraldTerminal` | — | 4 | Dark |
| 6 | `06-ember-dusk.png` | `EmberDusk` | — | 5 | Dark |
| 7 | `07-paper-sand.png` | `PaperSand` | — | 6 | Light |
| 8 | `08-sakura-rose.png` | `SakuraRose` | — | 7 | Light |
| 9 | `09-system-sync-dark.png` | `System` | Dark | 0 (`== 01-obsidian-dark`) | Dark |
| 10 | `10-system-sync-light.png` | `System` | Light | 1 (`== 02-crisp-light`) | Light |

## 2. WCAG 2.1 AA Contrast Ratios (Measured from Live `Theme` Global)

| Palette | `text-primary / bg-canvas` | `text-primary / bg-surface` | `text-primary / bg-surface-elevated` | `text-secondary / bg-canvas` | `text-secondary / bg-surface` | `on-accent / action-fill` | `text-muted / bg-surface` (AA Normal >= 4.5) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Obsidian Dark (incl. System Dark) | 17.58:1 | 15.61:1 | 13.54:1 | 9.29:1 | 8.25:1 | 12.71:1 | 5.43:1 |
| Crisp Light (incl. System Light) | 16.79:1 | 17.85:1 | 16.17:1 | 7.13:1 | 7.58:1 | 5.17:1 | 5.48:1 |
| Nord Frost | 15.84:1 | 13.80:1 | 12.09:1 | 8.45:1 | 7.36:1 | 9.19:1 | 5.46:1 |
| Aurora Violet | 17.49:1 | 15.97:1 | 14.45:1 | 8.64:1 | 7.88:1 | 7.20:1 | 5.72:1 |
| Emerald Terminal | 17.71:1 | 15.93:1 | 14.12:1 | 9.10:1 | 8.18:1 | 9.97:1 | 6.32:1 |
| Ember Dusk | 17.60:1 | 16.12:1 | 14.67:1 | 9.36:1 | 8.57:1 | 8.36:1 | 5.65:1 |
| Paper Sand | 14.50:1 | 15.37:1 | 12.80:1 | 7.47:1 | 7.92:1 | 5.02:1 | 5.53:1 |
| Sakura Rose | 16.62:1 | 17.53:1 | 14.43:1 | 8.58:1 | 9.05:1 | 4.70:1 | 5.86:1 |

- **Body text WCAG AA (>= 4.5:1):** PASS across all 9 themes (10 variants); every `text-primary` and `text-secondary` body pair exceeds 7.1:1 (WCAG AAA).
- **Primary action fill (`on-accent / action-fill`):** PASS (>= 4.5:1) across all 9 themes.
- **Muted metadata labels (`text-muted / bg-canvas`, `bg-surface`, `bg-surface-elevated`):** PASS strict WCAG 2.1 AA normal-text contrast (>= 4.5:1) across all 9 themes after G5-M0 approved token polish (min 4.61:1 on `bg-surface-elevated`, 5.43:1–6.32:1 on `bg-surface`).

## 3. Live Theme Switch Timing (`AC-001-02`, `NFR-001-01`)

All 10 live transitions without window recreation completed under the `< 100 ms` budget even under unoptimized debug CPU software rendering (`MinimalSoftwareWindow`). Exact run log: [m0-05-theme-snapshots.log](m0-05-theme-snapshots.log).
