# Verification

## Evidence Boundary

This snapshot records the implementation's latest automated verification. A source implementation or a planned test is not a passing acceptance result. Native release acceptance remains incomplete.

| Area | Reported result | Limitation |
| --- | --- | --- |
| Frontend unit tests | 86 tests passed across 7 files. | Not a native desktop or installation test. |
| Frontend build and contracts | Production build passed, with 0 Svelte errors/warnings; 3 languages with 681 keys each; 2 themes with 24 required tokens. | Dynamic translations, native CSP and WebView rendering still need acceptance. |
| Rust/SQLite tests | 28 tests passed on a fresh reduced-artifact build. | Desktop features are disabled; this is not equivalence to the plan's 52-test target. |
| Browser with real Rust adapter | Setup/login, product/barcode/initial stock, register opening, split-payment checkout, pending-dialog protection, full cash refund, blind close and reconciled report passed. | In-memory SQLite and test-injected IPC; refund HTML captured with print transport stubbed. |
| Documents in browser | Unsaved sidebar/hash navigation guards, draft save, delivery validation, invoice conversion without double stock deduction, and transfer payment passed. | Native unload behavior and restart numbering remain unverified. |
| Themes and responsive languages | Light/dark selection, saved language, Arabic RTL and English LTR passed at 320, 375, 768, 1024 and 1440 pixels; screenshots reviewed; no browser page errors. | Not a complete native multilingual walkthrough. |
| Native `cargo check` | Blocked by C: disk exhaustion before application diagnostics. | Neither native compilation success nor an application-code failure was established. |
| Tauri executable and installer | NSIS configuration, icon dimensions/formats and asset paths checked; executable/installer not built. | Native compilation previously exhausted disk; only 0.81 GB was free before the final lean test builds. |
| Native IPC/CSP, durable data and physical printing | Not verified. | Browser/unit tests cannot close these gates. |

The plan's expected 52 Rust tests are a target, not the observed result. Test counts alone do not establish equivalent behavioral coverage; reconcile the actual suite against the requirements in [IMPLEMENTATION_PLAN.md](../IMPLEMENTATION_PLAN.md).

## Reproduce Automated Checks

Use the prerequisites in [README.md](../README.md). Run commands from the repository root and retain the exact command, output, source revision and environment for each new result.

```powershell
npm run check
npm test
npm run build
npm run test:rust
```

`npm run build` repeats the checks and builds frontend assets. `npm run test:rust` runs library tests without the `desktop` feature and disables debug information and incremental compilation to limit disk usage; it does not validate Tauri or WebView2. The final implementation run passed `npm run build`, `npm test` and `npm run test:rust`.

All test aliases are defined in [package.json](../package.json). Both `test:rust` and `test:ui:build` were exercised successfully.

### Real Backend Browser Tests

Prerequisites: Python with `pip`, the Python Playwright package, installed Google Chrome, a built harness and a running Vite server. The runner selects Chrome's browser channel by default, not Playwright's downloaded Chromium.

```powershell
python -m pip install playwright
npm run test:ui:build
```

Start Vite in a separate terminal and leave it running:

```powershell
npm run dev
```

Then run:

```powershell
npm run test:ui
```

The default backend is `src-tauri/target/debug/examples/ui_harness.exe`. If using a different Cargo target directory, pass the executable explicitly with `--backend`. The final browser run used a freshly rebuilt harness and the VS Code preview task on port 5173:

```powershell
npm run test:ui -- --url http://127.0.0.1:5173
```

Earlier low-storage runs used `test-results/ui_harness.exe`, a retained binary. The final run no longer depends on it. Rebuild the harness whenever backend code changes. The runner defaults to `http://127.0.0.1:1420`, matching plain `npm run dev`; use `--url` for another Vite address. To use installed Microsoft Edge, set this in the same terminal before running the test:

```powershell
$env:STOCKEASY_BROWSER = "msedge"
```

[scripts/test-ui.py](../scripts/test-ui.py) injects a Tauri-compatible test bridge and forwards requests to [src-tauri/examples/ui_harness.rs](../src-tauri/examples/ui_harness.rs). The harness uses the real Rust dispatcher, permissions, business handlers and SQLite via `State::memory()`. **Business responses are not mocked.** Each harness process starts with a fresh in-memory database; closing it discards those records. Screenshots are written under [test-results](../test-results).

The normal frontend has no production browser backend fallback. These tests do not exercise native Tauri IPC, WebView2, desktop CSP enforcement, disk-backed database recovery or the system print dialog. The browser runner replaces the iframe's `print()` transport only, captures real credit-note HTML and fires `afterprint`; it does not print physically.

On Windows, Vite excludes `src-tauri` and `test-results` from its watcher. Watching a locked SQLite object file during a Rust rebuild previously caused an `EBUSY` server crash; the browser suite passed after this exclusion and server recovery.

## Module Coverage and Remaining Gates

The following modules have implementation surfaces in the repository. This inventory is not a claim that every workflow has passed acceptance:

| Module | Remaining acceptance focus |
| --- | --- |
| Setup, login, settings, users and roles | Native first run; denied actions through the backend; cashier restrictions; logout and account changes. |
| Catalog, categories, price levels, customers and barcodes | Multi-price workflows, edits, duplicate barcodes, archiving and customer price selection. |
| Stock ledger, adjustments and receipts | Counted adjustments, receipt costs, reversals and ledger/cache agreement after reopening. |
| POS, payments and refunds | Refund quantities, stock and payment reconciliation; discount/price permissions; split tender and change. |
| Registers, cash movements and reports | Cash in/out, blind close, expected/counted variance, session history and X/Z report reconciliation. |
| Documents and numbering | Draft/validate/cancel; delivery/ticket conversion without duplicate stock; credits, payments and restart numbering continuity. |
| Print templates and rendering | Editor/preview, document-language independence, native print dialog, physical A4 and 80 mm output. |
| Sales journal, daily summary and activity | Reconcile a full day against documents, refunds, register totals and audit entries. |
| Themes, languages and preferences | Full French/English/Arabic walkthrough, RTL, focus/contrast, preference persistence and mixed-direction print output. |

## Native Release Acceptance

Keep these gates open until observed on the native application:

- [ ] Free sufficient system/target disk space, rerun `cargo check --manifest-path src-tauri/Cargo.toml` with default desktop features, and retain diagnostics.
- [ ] Launch with `npm run tauri dev`; verify real IPC, permission errors, CSP, assets, template previews and the print dialog under WebView2.
- [ ] Run `npm run tauri build` with the prepared NSIS configuration/icons, retain the actual executable/installer paths, and install and launch on a clean Windows test profile.
- [ ] Complete the plan's full-day shop workflow with administrator and cashier accounts: receipts, sales, refund, cash movement, blind close, conversion, journal and reports.
- [ ] Close and reopen the disk-backed app; verify users, settings, stock, documents, payments, register sessions and numbering persist correctly, with appropriate authentication after restart.
- [ ] Exercise the shutdown backup and coherent restore procedure in [README.md](../README.md) using a separate test profile; verify restored data and no stale WAL contamination.
- [ ] Print an invoice and an 80 mm receipt/Z report on the intended physical printers; check margins, pagination, fonts, totals and language direction.
- [ ] Complete the native multilingual/theme walkthrough without treating the passing refund/close/RTL browser scenarios as native acceptance.

## Updating This Record

After further verification, update the test counts, exact commands, source revision, environment, harness binary provenance, native build status, packaging artifact paths and persistence/printer gates. Update the README's release caveat only when observations justify it. Preserve blockers and partial coverage rather than replacing them with a general "all tests pass" statement.