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

## Version without sign-in

A separate build for a shop where nobody should ever sign in. It opens straight into the owner's account: first-run setup asks only for the owner's name, and there is no login screen, password, sign-out, "Require sign-in" switch or Users page.

```powershell
npm run build:no-login
```

The installer is written to `src-tauri/target/release/bundle/nsis/` as `StockEasy_<version>_x64-no-login-setup.exe`. Use `npm run dev:no-login` to run it in development. The release workflow does not build it; build it locally.

It is the same application to Windows: it installs over the normal version and uses the same database. A database with sign-in turned on opens directly (into the owner, or the first active administrator if the owner is disabled or has limited rights). Accounts and the sign-in setting are left unchanged, so reinstalling the normal version asks for passwords again; a shop first set up without sign-in has no password to ask for and keeps opening directly. Anyone who can use the computer has full access.

The difference is the `no-login` cargo feature ([src-tauri/Cargo.toml](src-tauri/Cargo.toml)), enforced by the backend and reported to the interface by `setup_status`. Tests: `npm run test:rust` covers both behaviours, `npm run test:rust:no-login` checks the feature itself, and `npm run test:ui:build:no-login` followed by `npm run test:ui:no-login` runs the browser flow.

## Version without cash registers

For a shop that does not keep a till at all. It has no sign-in either, and on top of that no Registers page, till status, opening or closing, cash movements, Z-report or "take from the drawer" choice. Sales, refunds and payments work at once and record their method (cash, card, ...) with no till session.

```powershell
npm run build:no-registers
```

The installer is `StockEasy_<version>_x64-no-registers-setup.exe`, in the same folder; `npm run dev:no-registers` runs it in development. It is the installer the release workflow publishes. Like the no-login version it replaces the installed StockEasy and uses the same database: till history from another version is kept but not shown. With no till there is no expected cash, no counted difference, and supplier payments in cash are not checked against a drawer.

The switch is the `no-registers` cargo feature, independent of `no-login`: `npm run tauri build -- --features no-registers` gives a build with sign-in and no registers. Tests: `npm run test:rust`, `npm run test:rust:no-registers`, then `npm run test:ui:build:no-registers` and `npm run test:ui:no-registers`.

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