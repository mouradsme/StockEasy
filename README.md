# StockEasy

StockEasy is a local desktop point-of-sale and stock application built with Tauri 2, Svelte 5, TypeScript, Rust and SQLite. It includes counter sales, registers, catalog and customer management, stock movements, sales documents, print templates, journals, users and roles. French, English and Arabic interfaces and light/dark themes are included.

Implementation is not release certification: native launch, installation, restart persistence and physical printing still require acceptance testing. See [docs/VERIFICATION.md](docs/VERIFICATION.md) for the reported results and remaining gates.

## Windows Prerequisites

- Node.js 22.12 or later; use a currently supported LTS release, with npm.
- Stable Rust installed with the Windows MSVC toolchain, normally `x86_64-pc-windows-msvc`.
- Visual Studio Build Tools with the **Desktop development with C++** workload, MSVC compiler/linker and Windows SDK. Bundled SQLite also needs the native toolchain.
- Microsoft Edge WebView2 Runtime for the desktop window. Verify it is installed rather than assuming it comes with Windows.
- Several GB of free disk space for dependencies, Rust artifacts and packaging, including on the system drive used for temporary files and caches. A previous native check exhausted the C: drive.

Initial dependency installation needs network access. Browser-test prerequisites are separate and documented in [docs/VERIFICATION.md](docs/VERIFICATION.md).

## Start Development

From the repository root:

```powershell
npm install
npm run tauri dev
```

Tauri starts Vite through its configured development hook on port 1420. Avoid starting a second server on that port; stop a separately running default preview before using this normal startup flow.

There are **no default credentials**. On a new database, create the administrator account in first-run setup, then sign in with that account. The administrator configures the shop, products, staff and registers. Select and open a register before selling.

`npm run dev` alone serves the frontend at `http://127.0.0.1:1420`. The optional VS Code frontend-preview task explicitly uses port 5173. Both are previews, not browser editions of StockEasy: business calls require desktop IPC. Only the dedicated UI test runner injects a test transport; there is no production browser fallback.

## Commands

The current scripts are defined in [package.json](package.json):

| Command | Purpose |
| --- | --- |
| `npm run dev` | Start the frontend Vite server. |
| `npm run check` | Check Svelte/TypeScript, language catalogs and theme contracts. |
| `npm test` | Run frontend unit tests with Vitest. |
| `npm run test:rust` | Test Rust/SQLite without desktop features, using reduced build artifacts. |
| `npm run test:ui:build` | Build the in-memory Rust harness for browser tests. |
| `npm run test:ui` | Run Playwright against Vite and the harness; requires Python Playwright and installed Chrome. |
| `npm run build` | Run checks and build frontend assets; does not build a native executable. |
| `npm run tauri dev` | Build and launch desktop development mode. |
| `npm run tauri build` | Request a native release build and any configured bundles. |

The UI runner defaults to port 1420; for the VS Code preview task use `npm run test:ui -- --url http://127.0.0.1:5173`. See [docs/VERIFICATION.md](docs/VERIFICATION.md) for prerequisites and evidence boundaries.

Windows packaging is configured for an NSIS current-user installer with French, English and Arabic installer languages. Icon assets are generated from [scripts/generate-icon.ps1](scripts/generate-icon.ps1); see [docs/ICON_DESIGN.md](docs/ICON_DESIGN.md). Configuration and asset checks passed, but no native executable or installer has been built or installed successfully yet.

## Architecture

- [src/screens](src/screens) contains the Svelte screens. [src/lib/api.ts](src/lib/api.ts) sends `execute(command, payload)` through Tauri IPC.
- [src-tauri/src/lib.rs](src-tauri/src/lib.rs) exposes the async command and runs backend work through `spawn_blocking`. The Rust state, permission checks, dispatcher and command handlers own business rules and the database; frontend calculations are for presentation.
- [src-tauri/src/db/mod.rs](src-tauri/src/db/mod.rs) opens SQLite, enables foreign keys and WAL, and applies schema migrations using `PRAGMA user_version`. Stock movements are the ledger, with cached product quantities maintained transactionally.
- [src/lib/print](src/lib/print) renders JSON print templates to HTML and handles frontend printing. Rendering tests do not establish that a physical printer or WebView2 print flow works.
- Languages and themes are bundled from source folders at build time. Interface preferences and the workstation's register selection use local storage; business records live in SQLite.

### Numeric Units

Business values use integer arithmetic, not floating-point currency storage:

| Value | Unit | Example |
| --- | --- | --- |
| Money | Currency minor units | With two decimals, `11900` = 119.00 DA. |
| Quantity | Thousandths of a unit | `1000` = 1 unit; `250` = 0.250 kg when the unit is kg. |
| Tax/discount | Basis points | `1900` = 19%; `1000` = 10%. |

Rounding is half away from zero. Selling prices are tax included (TTC); net (HT) and tax are derived from TTC. Rust stores integer amounts; TypeScript uses safe integer numbers with `BigInt` intermediates in [src/lib/money.ts](src/lib/money.ts).

## Local Data and Backups

The desktop backend creates `stockeasy.sqlite3` inside Tauri's `app_data_dir()`. With the identifier in [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json), the normal Windows location is:

```text
%APPDATA%\com.stockeasy.desktop\stockeasy.sqlite3
```

This is per Windows user, not the source folder or installation directory. Changing the application identifier changes the resolved data directory. Use the current code/configuration rather than the older example path in the implementation plan.

1. Finish operations and close every StockEasy instance. Wait for the application processes to exit before copying data.
2. Prefer a clean shutdown that checkpoints SQLite's WAL: when no WAL/SHM sidecars remain, copy the main database only.
3. If `stockeasy.sqlite3-wal` or `stockeasy.sqlite3-shm` remains, do not delete it or copy only the main file. With all instances still stopped, preserve the database and every existing sidecar together as one backup set. Never mix files from different backups or copy an active database this way.
4. Store the backup securely; it contains shop/customer records and credential hashes. Database copies do not include WebView local-storage preferences.

For restoration, keep the app closed, preserve the current database set separately, and restore a coherent backup set without stale sidecars from another database. Test restoration with a compatible build on a separate profile before relying on it. Backup/restore and restart persistence have not yet passed native acceptance testing.

## Guides

- [docs/ADDING_A_THEME.md](docs/ADDING_A_THEME.md)
- [docs/ADDING_A_LANGUAGE.md](docs/ADDING_A_LANGUAGE.md)
- [docs/VERIFICATION.md](docs/VERIFICATION.md)
- [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md): design intent and acceptance workflow; examples and expected counts are not evidence of completed verification.