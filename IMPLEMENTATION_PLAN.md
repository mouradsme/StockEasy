# StockEasy Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build StockEasy, a simple desktop point-of-sale and stock application for small shops. It covers counter sales, cash registers (caisses) with opening and closing sessions, users and permissions, products with several selling prices, stock, a sales journal, bons and factures printed from customizable templates, and a multilingual interface. New themes can be added by dropping in a folder.

**Architecture:** Tauri 2 desktop app. The Rust backend owns the SQLite database and every business rule. The Svelte 5 frontend talks to it through one async command, `execute(command, payload)`. A central dispatcher checks the logged-in user's permissions before any handler runs, so the UI only hides what the backend already forbids. Printing happens entirely in the frontend: the backend returns a document's print data, a JSON template turns it into HTML, and a hidden iframe prints it.

**Tech Stack:** Tauri 2, Rust (edition 2021), rusqlite 0.32 (bundled SQLite), argon2 0.5, Svelte 5 (runes) + TypeScript 5.9 + Vite 7, lucide-svelte icons, Vitest 3, svelte-check.

## Global Constraints

- Project root: `C:\Projects\StockEasy`. The frontend is at the root; the backend is in `src-tauri/`.
- Money is stored as an **integer count of minor units** (`i64` in Rust, `number` in TypeScript). For 2 decimals, 1 = 0.01 DA. Never store a money value as a float.
- Quantities are stored as **integer thousandths**: 1000 = 1 unit, so 0.250 kg is 250.
- Percentages are stored as **basis points**: 1900 = 19 %, and a discount of 1000 = 10 %.
- Every rounding uses **half away from zero**, with the same algorithm in Rust (`money.rs`) and TypeScript (`money.ts`).
- Selling prices are entered **tax included (TTC)**. HT and the tax amount are derived from TTC.
- Dates are ISO strings: `YYYY-MM-DD` for document dates and `YYYY-MM-DD HH:MM:SS` local time for timestamps.
- Every Tauri command is `async` and runs its work in `spawn_blocking`, because a sync command that blocks can freeze the Windows WebView.
- Backend error texts are **i18n keys** (`errors.*`), never sentences, so the backend stays language-neutral.
- Every UI text goes through `t('namespace.key')`. French (`fr`) is the reference language; `en` and `ar` must have the same keys, and `npm run check` fails otherwise. Arabic is right-to-left.
- Components use **only theme tokens** (`var(--…)`) for colours, never a hex value. `npm run check` fails on a hex colour in `src/screens` or `src/lib`.
- No default passwords. The first run creates the administrator.
- Commit after every task with a Conventional Commit message (`feat:`, `test:`, `chore:` and so on).

## How to read this plan

- **Backend tasks carry complete code and tests.** Money, stock, numbering, permissions, documents and checkout are where bugs cost money.
- **Screen tasks carry complete code for their logic** (stores, pure functions, renderer, editor schema), plus a precise behaviour spec for the markup: what each control does, the commands it calls and the i18n keys it uses. Each one ends with a manual acceptance checklist run in `npm run tauri dev`.
- Phases are ordered so that the app runs and is testable after each phase.
- Task map:

| Phase | Tasks |
|---|---|
| 0 — Scaffold | 1 Project scaffold |
| 1 — Backend core | 2 Database, errors, money · 3 Sessions, permissions, dispatcher, users and roles |
| 2 — Frontend foundation | 4 API, money, i18n, themes, session, router, UI primitives · 5 Setup, login, shell, preferences |
| 3 — Settings, catalog, customers | 6 Settings · 7 Catalog backend · 8 Catalog screens · 9 Customers |
| 4 — Stock | 10 Stock ledger and numbering · 11 Stock screens |
| 5 — Registers, documents, POS (backend) | 12 Cash registers · 13 Documents · 14 POS checkout and refunds |
| 6 — Printing and back-office screens | 15 Print engine and templates backend · 16 Documents screens · 17 Register screens · 18 POS screen |
| 7 — Customization, journal, users, delivery | 19 Template editor · 20 Journal · 21 Users and roles screens · 22 Packaging and guides |

- Expected test counts: `npm run test:rust` reaches 52 tests after Task 20. `npm test` runs the money, words, render, zreport, documents, cart and blocks files.

---

## 1. Architecture

```
┌─────────────────────────── Svelte 5 (WebView) ───────────────────────────┐
│ screens/*.svelte ── lib/api.ts: execute(command, payload) ── invoke()    │
│ lib/i18n · lib/themes · lib/session (can()) · lib/print (render, print)  │
└──────────────────────────────────┬───────────────────────────────────────┘
                                   │ tauri::command execute (async → spawn_blocking)
┌──────────────────────────────────▼───────────────────────────────────────┐
│ dispatch.rs: need(command) → check(session) → match command → handler    │
│ commands/{users,settings,catalog,customers,stock,documents,registers,    │
│           pos,journal,templates}.rs                                      │
│ money.rs · numbering.rs · activity (log) · state.rs (Mutex<Connection>,  │
│ Mutex<Option<Session>>)                                                  │
│ db/mod.rs: open + migrations (PRAGMA user_version)  →  stockeasy.sqlite3 │
└──────────────────────────────────────────────────────────────────────────┘
```

The design rests on these decisions:

1. **One command, one dispatcher.** All permissions live in one table (`permissions::need`), so it is easy to review and to test. Handlers refine a check only when it depends on stored data, such as a document's kind.
2. **The backend recomputes everything.** Line totals, document totals, prices for a price level and stock are computed in Rust. The frontend computes the same values only for display.
3. **Stock is a ledger.** `stock_movements` is the truth. `products.stock_qty` is a cache updated in the same transaction, and a test checks that it always equals the sum of the movements.
4. **Cash registers are sessions.** A register (caisse) is opened with a counted float and closed with a counted amount. Every POS sale, refund and cash entry belongs to the open session of the workstation's register, so each session has an exact expected cash amount, a variance and a Z report.
5. **Validated documents are immutable.** A mistake is fixed by cancelling the document, which reverses its stock movements, or by issuing a credit note (avoir).
6. **Templates are data.** A print template is JSON: paper size, margins and an ordered list of blocks. A pure TypeScript function renders it to HTML. The editor edits the JSON and shows a live preview.
7. **Themes are folders.** `src/themes/<id>/theme.json` and `theme.css` are discovered with `import.meta.glob`. A theme only sets the CSS custom properties listed in `src/styles/base.css`.
8. **Languages are folders.** `src/langs/<code>/language.json` plus one JSON file per namespace, also discovered with `import.meta.glob`. A language is added by copying `fr/` and translating it.

## 2. File structure

```
StockEasy/
  IMPLEMENTATION_PLAN.md  README.md  app-icon.png
  package.json  vite.config.ts  svelte.config.js  tsconfig.json  index.html
  docs/ADDING_A_THEME.md  docs/ADDING_A_LANGUAGE.md
  scripts/check-langs.mjs            # every language has the reference keys
  scripts/check-themes.mjs           # every theme sets every token; no hex colours in components
  src/
    main.ts  App.svelte
    styles/base.css                  # token contract + defaults + reset
    styles/components.css            # buttons, inputs, tables, badges (tokens only)
    themes/clair/{theme.json,theme.css}
    themes/nuit/{theme.json,theme.css}
    langs/{fr,en,ar}/{language.json,common.json,errors.json,auth.json,nav.json,permissions.json,settings.json,
                      products.json,customers.json,stock.json,documents.json,print.json,registers.json,pos.json,
                      templates.json,journal.json,users.json}
    lib/
      api.ts  errors.ts  money.ts  money.test.ts
      i18n.svelte.ts  themes.svelte.ts  session.svelte.ts  router.svelte.ts  settings.svelte.ts
      catalog.ts                     # Product, PriceLevel, Category, Customer types + priceOf
      documents.ts  documents.test.ts  # document types, totals (mirror of the backend), drafts
      cart.ts  cart.test.ts          # POS cart, payments and change
      register.svelte.ts             # this workstation's register (local storage) + its open session
      ui/Dialog.svelte  ui/MoneyInput.svelte  ui/QtyInput.svelte  ui/Toast.svelte  ui/toast.svelte.ts  ui/CustomerPicker.svelte
      print/types.ts  print/fields.ts  print/words.ts  print/render.ts  print/defaults.ts  print/sample.ts
      print/blocks.ts  print/zreport.ts  print/print.ts
      print/words.test.ts  print/render.test.ts  print/zreport.test.ts  print/blocks.test.ts
    screens/
      Setup.svelte  Login.svelte  Shell.svelte  Preferences.svelte  Settings.svelte
      Products.svelte  ProductEditor.svelte  Categories.svelte  PriceLevels.svelte
      Customers.svelte  CustomerEditor.svelte
      Stock.svelte  StockAdjustDialog.svelte  StockMovements.svelte
      documents/Documents.svelte  DocumentEditor.svelte  DocumentView.svelte  AddPaymentDialog.svelte  CancelDialog.svelte
      registers/Registers.svelte  CloseDialog.svelte  CashMoveDialog.svelte  ReportDialog.svelte  RegisterEditor.svelte
      pos/Pos.svelte  PaymentDialog.svelte  RefundDialog.svelte
      templates/Templates.svelte  TemplateEditor.svelte  BlockFields.svelte
      journal/Journal.svelte
      users/Users.svelte  UserEditor.svelte  RoleEditor.svelte
  src-tauri/
    Cargo.toml  build.rs  tauri.conf.json  capabilities/default.json  icons/
    src/
      main.rs  lib.rs  error.rs  money.rs  state.rs  permissions.rs  dispatch.rs  numbering.rs  test_support.rs
      db/mod.rs  db/migrations/0001_init.sql
      commands/mod.rs  commands/activity.rs  commands/users.rs  commands/settings.rs  commands/catalog.rs
      commands/customers.rs  commands/stock.rs  commands/registers.rs  commands/documents.rs  commands/pos.rs
      commands/templates.rs  commands/journal.rs
```

## 3. Data model

These definitions are final. Task 2 creates them all in one migration.

| Table | Purpose |
|---|---|
| `settings(key, value)` | Company identity, currency, numbering prefixes, POS and stock options |
| `roles`, `role_permissions` | Named roles with a set of permission keys; `is_admin` = every permission |
| `users` | Login name, display name, argon2 hash, role, active flag, preferred language |
| `categories` | Product families |
| `price_levels` | Selling price lists ("Retail", "Wholesale"…); exactly one `is_default` |
| `products` | Article master; `stock_qty` is the cached sum of its movements |
| `product_barcodes` | Any number of barcodes per product; one barcode belongs to one product |
| `product_prices` | One price per (product, price level) |
| `customers` | Optional default price level |
| `documents` | ticket · delivery (bon de livraison) · invoice (facture) · credit (avoir) · receipt (bon de réception) |
| `document_lines` | Lines carry a snapshot of the label, SKU, unit, price and tax at the time of the sale |
| `payments` | cash · card · transfer · cheque · other; linked to the register session when taken at a register |
| `registers` | The cash registers (caisses) of the shop: "Caisse 1", "Caisse 2"… |
| `register_sessions` | One opening → closing cycle of a register: float, who and when, expected and counted cash. At most one open session per register |
| `cash_movements` | Cash put into (`in`) or taken out of (`out`) a register during a session, with a reason |
| `stock_movements` | sale · return · receipt · adjustment · cancel, as signed thousandths |
| `sequences` | Per kind and per year, the last number issued |
| `print_templates` | JSON template body per kind and language; one default per kind |
| `activity_log` | Who did what, and when |

How each document kind moves stock when it is validated:

| Kind | Stock sign | Movement kind | Notes |
|---|---|---|---|
| `ticket` | −qty | `sale` | Created and validated in one step by the POS |
| `delivery` | −qty | `sale` | |
| `invoice` | −qty, or **0 when converted from a delivery or a ticket** | `sale` | Converting never moves stock twice |
| `credit` | +qty | `return` | Usually converted from a ticket or an invoice |
| `receipt` | +qty | `receipt` | Also sets the product's `cost` to the receipt's unit price |
| cancel | the opposite of each movement of the document | `cancel` | Only a validated document can be cancelled |

Register rules:

- A workstation chooses its register once; the choice is kept in local storage. The POS cannot sell until that register has an open session, and it offers to open one with a counted float.
- **Expected cash** = opening float + cash received by tickets of the session − cash refunded by credits of the session + cash received by `add_payment` with this session + cash `in` − cash `out`.
- Closing records the counted cash, the expected cash and therefore the variance. With the setting `registers.blindClose = 1` (the default) the cashier types the counted amount **before** seeing the expected amount.
- A closed session cannot be reopened. The Z report (`register_report`) of a session can be printed at any time on the 80 mm printer.

The default numbering is `{prefix}{year}-{seq:05}`. The prefixes are `TK`, `BL`, `FA`, `AV` and `BR`, so the first invoice of 2026 is `FA2026-00001`. The prefixes can be changed in Settings.

## 4. Permission catalogue

| Key | Allows |
|---|---|
| `pos.sell` | Using the POS, reprinting tickets |
| `pos.discount` | Line or ticket discounts in the POS |
| `pos.price_override` | Changing a unit price in the POS |
| `pos.refund` | Refunding a ticket (creates a credit) |
| `products.view` | Product list and product details |
| `products.edit` | Creating and editing products and categories |
| `products.delete` | Deleting (or archiving) products |
| `prices.edit` | Editing selling prices and price levels |
| `customers.edit` | Creating and editing customers |
| `stock.view` | Stock list and movements |
| `stock.adjust` | Stock corrections (counted quantity) |
| `stock.receive` | Creating and validating bons de réception |
| `documents.view` | Document list, details, printing |
| `documents.create` | Creating and editing drafts, converting, recording payments |
| `documents.validate` | Validating deliveries, invoices and credits |
| `documents.cancel` | Cancelling validated documents |
| `journal.view` | Sales journal and daily summary |
| `journal.activity` | Activity log |
| `registers.operate` | Opening and closing a register, cash in and out, the Z report of one's own sessions |
| `registers.manage` | Creating and renaming registers, every session and every Z report |
| `templates.edit` | Print template editor |
| `users.manage` | Users and roles |
| `settings.edit` | Company and application settings |

At setup the app creates two roles. The **administrator** role has `is_admin = 1` and therefore every permission. The **cashier** role has `pos.sell`, `registers.operate`, `products.view` and `stock.view`.

## 5. Command API

Every call is `execute(command, payload)`. Payloads and results are camelCase JSON. An error is `{ code, message, params? }`, where `code` is one of `unauthenticated`, `denied`, `not_found`, `invalid`, `conflict`, `db` or `internal`. `message` is an i18n key (`errors.…`) or, for `denied`, the missing permission.

| Command | Need | Payload → Result |
|---|---|---|
| `setup_status` | public | `{}` → `{ needsAdmin }` |
| `create_first_admin` | public (only while there are no users) | `{ username, displayName, password, language, adminRole, cashierRole, priceLevels[], registerName }` → `{ id }` |
| `login` | public | `{ username, password }` → `Session` |
| `session` | public | `{}` → `Session \| null` |
| `logout` | logged in | `{}` → `null` |
| `change_own_password` | logged in | `{ current, next }` → `null` |
| `set_own_language` | logged in | `{ language }` → `null` |
| `list_users` | users.manage | `{}` → `User[]` |
| `save_user` | users.manage | `{ id?, username, displayName, roleId, active, password? }` → `{ id }` |
| `list_roles` | users.manage | `{}` → `Role[]` |
| `save_role` | users.manage | `{ id?, name, permissions[] }` → `{ id }` |
| `delete_role` | users.manage | `{ id }` → `null` |
| `get_settings` | logged in | `{}` → `{ [key]: string }` |
| `save_settings` | settings.edit | `{ values: { [key]: string } }` → `null` |
| `list_categories` | logged in | `{}` → `Category[]` |
| `save_category` / `delete_category` | products.edit | `{ id?, name }` / `{ id }` |
| `list_price_levels` | logged in | `{}` → `PriceLevel[]` |
| `save_price_level` / `delete_price_level` | prices.edit | `{ id?, name, position, isDefault }` / `{ id }` |
| `search_products` | logged in | `{ query, categoryId?, includeInactive?, limit, offset }` → `{ rows: ProductRow[], total }` |
| `lookup_barcode` | logged in | `{ code }` → `ProductRow \| null` |
| `get_product` | products.view or pos.sell | `{ id }` → `Product` |
| `save_product` | products.edit (+ prices.edit when prices change, + stock.adjust for an initial stock) | `ProductInput` → `{ id }` |
| `delete_product` | products.delete | `{ id }` → `{ deleted } \| { archived }` |
| `list_customers` | logged in | `{ query, limit, offset }` → `{ rows, total }` |
| `save_customer` | customers.edit | `CustomerInput` → `{ id }` |
| `stock_list` | stock.view | `{ query, lowOnly, limit, offset }` → `{ rows, total, value }` |
| `stock_movements` | stock.view | `{ productId?, from?, to?, limit, offset }` → `{ rows, total }` |
| `stock_adjust` | stock.adjust | `{ productId, countedQty, reason }` → `{ delta }` |
| `list_documents` | documents.view | `{ kind?, status?, from?, to?, customerId?, query?, limit, offset }` → `{ rows, total, sumTtc }` |
| `get_document` | documents.view, or pos.refund (to pick the lines of a ticket) | `{ id }` → `Document` |
| `save_document` | documents.create, or stock.receive for receipts | `DocumentInput` → `{ id }` |
| `delete_draft` | same as save | `{ id }` → `null` |
| `validate_document` | documents.validate, or stock.receive for receipts | `{ id }` → `{ number }` |
| `cancel_document` | documents.cancel | `{ id, reason }` → `null` |
| `convert_document` | documents.create | `{ id, to }` → `{ id }` |
| `add_payment` | documents.create | `{ documentId, method, amount, sessionId? }` → `{ paid }` |
| `document_print_data` | documents.view or pos.sell | `{ id }` → `PrintData` |
| `list_registers` | logged in | `{}` → `Register[]` (each with its open session or null) |
| `save_register` | registers.manage | `{ id?, name, active }` → `{ id }` |
| `register_open` | registers.operate | `{ registerId, openingFloat }` → `{ sessionId }` |
| `register_current` | logged in | `{ registerId }` → `OpenSession \| null` |
| `cash_move` | registers.operate | `{ sessionId, kind: 'in'\|'out', amount, reason }` → `{ id }` |
| `register_close` | registers.operate | `{ sessionId, countedCash, note }` → `{ expected, counted, difference }` |
| `register_sessions` | registers.manage | `{ registerId?, from, to, limit, offset }` → `{ rows, total }` |
| `register_report` | registers.operate (own sessions) or registers.manage | `{ sessionId }` → `RegisterReport` |
| `pos_checkout` | pos.sell (+ pos.discount, + pos.price_override); needs an open session | `CheckoutInput` (includes `sessionId`) → `{ id, number, change }` |
| `pos_refund` | pos.refund; needs an open session | `{ sessionId, ticketId, lines: [{ lineId, qty }], method }` → `{ id, number }` |
| `pos_recent_tickets` | pos.sell | `{ limit }` → `DocumentRow[]` |
| `sales_journal` | journal.view | `{ from, to, kinds?, userId? }` → `{ rows, summary }` |
| `daily_summary` | journal.view | `{ date }` → `DailySummary` |
| `activity_log` | journal.activity | `{ from, to, userId?, limit, offset }` → `{ rows, total }` |
| `list_templates` | logged in | `{ kind? }` → `TemplateRow[]` |
| `save_template` / `delete_template` | templates.edit | `{ id?, kind, name, language, body, isDefault }` / `{ id }` |

---

## Phase 0 — Scaffold

### Task 1: Project scaffold (Tauri 2 + Svelte 5 + Vite + Vitest)

**Files:**
- Create: `package.json`, `vite.config.ts`, `svelte.config.js`, `tsconfig.json`, `index.html`, `src/main.ts`, `src/App.svelte`, `.gitignore`
- Create (by `tauri init`, then overwritten): `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/icons/*`

**Interfaces:**
- Produces: the Tauri command `execute(command: String, payload: Value)` (a stub here, real in Task 3); `npm run dev|build|check|test|test:rust|tauri`.

- [ ] **Step 1: Initialise the repository and the frontend files**

```powershell
cd C:\Projects\StockEasy
git init
```

`package.json`:

```json
{
  "name": "stockeasy",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "npm run check && vite build",
    "check": "svelte-check --tsconfig ./tsconfig.json",
    "test": "vitest run",
    "test:rust": "cargo test --manifest-path src-tauri/Cargo.toml",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.9.0",
    "lucide-svelte": "^0.468.0",
    "svelte": "^5.43.0"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^6.2.0",
    "@tauri-apps/cli": "^2.9.0",
    "@tsconfig/svelte": "^5.0.4",
    "@types/node": "^22.19.0",
    "svelte-check": "^4.3.0",
    "typescript": "^5.9.0",
    "vite": "^7.2.0",
    "vitest": "^3.2.0"
  }
}
```

`vite.config.ts`:

```ts
/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: '127.0.0.1', watch: { ignored: ['**/src-tauri/**'] } },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
});
```

`svelte.config.js`:

```js
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
export default { preprocess: vitePreprocess() };
```

`tsconfig.json`:

```json
{
  "extends": "@tsconfig/svelte/tsconfig.json",
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "resolveJsonModule": true,
    "strict": true,
    "noEmit": true,
    "verbatimModuleSyntax": true,
    "isolatedModules": true,
    "types": ["vite/client"]
  },
  "include": ["src/**/*.ts", "src/**/*.svelte"]
}
```

`index.html`:

```html
<!doctype html>
<html lang="fr">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>StockEasy</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

`src/main.ts`:

```ts
import { mount } from 'svelte';
import App from './App.svelte';

mount(App, { target: document.getElementById('app')! });
```

`src/App.svelte` (temporary; replaced in Task 5):

```svelte
<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  let answer = $state('…');
  invoke<string>('execute', { command: 'ping', payload: {} }).then((value) => (answer = String(value)));
</script>

<h1>StockEasy</h1>
<p>{answer}</p>
```

`.gitignore`:

```
node_modules/
dist/
src-tauri/target/
src-tauri/gen/
*.sqlite3
```

- [ ] **Step 2: Install and generate the Tauri project**

```powershell
npm install
npx tauri init --ci --app-name StockEasy --window-title StockEasy --frontend-dist ../dist --dev-url http://127.0.0.1:1420 --before-dev-command "npm run dev" --before-build-command "npm run build"
```

Expected: a `src-tauri/` folder with `icons/`, `Cargo.toml`, `tauri.conf.json`, `src/main.rs`, `src/lib.rs`.

- [ ] **Step 3: Replace the generated backend files**

`src-tauri/Cargo.toml`:

```toml
[package]
name = "stockeasy"
version = "0.1.0"
edition = "2021"

[lib]
name = "stockeasy_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.32", features = ["bundled"] }
argon2 = "0.5"
chrono = { version = "0.4", default-features = false, features = ["clock"] }

# SQLite and password hashing optimised even in debug builds: the tests and `tauri dev` stay fast.
[profile.dev.package.libsqlite3-sys]
opt-level = 3
[profile.dev.package.argon2]
opt-level = 3
[profile.dev.package.blake2]
opt-level = 3
```

`src-tauri/build.rs`:

```rust
fn main() {
    tauri_build::build()
}
```

`src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    stockeasy_lib::run()
}
```

`src-tauri/src/lib.rs` (stub; Task 3 replaces it):

```rust
#[tauri::command]
async fn execute(command: String, _payload: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(serde_json::Value::String(format!("pong: {command}")))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![execute])
        .run(tauri::generate_context!())
        .expect("error while running StockEasy");
}
```

`src-tauri/tauri.conf.json`:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "StockEasy",
  "version": "0.1.0",
  "identifier": "com.stockeasy.app",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://127.0.0.1:1420",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [{ "title": "StockEasy", "width": 1280, "height": 800, "minWidth": 1024, "minHeight": 640 }],
    "security": {
      "csp": "default-src 'self'; connect-src ipc: http://ipc.localhost; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; frame-src 'self' blob: data:"
    }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns", "icons/icon.ico"]
  }
}
```

`src-tauri/capabilities/default.json`:

```json
{ "identifier": "default", "windows": ["main"], "permissions": ["core:default"] }
```

- [ ] **Step 4: Run the app**

Run: `npm run tauri dev`
Expected: a window titled "StockEasy" that shows "pong: ping".

- [ ] **Step 5: Check that the tooling runs**

Run: `npm run check` → `svelte-check found 0 errors`.
Run: `npm run test:rust` → `test result: ok. 0 passed`.
Run: `npm test` → Vitest reports "No test files found" and exits with code 1. That is expected until Task 4.

- [ ] **Step 6: Commit**

```powershell
git add -A
git commit -m "chore: scaffold Tauri 2 + Svelte 5 app"
```

---

## Phase 1 — Backend core

### Task 2: Database, migrations, errors and money arithmetic

**Files:**
- Create: `src-tauri/src/error.rs`, `src-tauri/src/money.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/db/migrations/0001_init.sql`
- Modify: `src-tauri/src/lib.rs` (declare the modules)

**Interfaces:**
- Produces:
  - `error::AppError { code: &'static str, message: String, params: Value }`
  - `error::AppResult<T>`
  - constructors `AppError::{unauthenticated(), denied(&str), not_found(&str), invalid(key), invalid_with(key, Value), conflict(key), conflict_with(key, Value), internal(impl Display)}`
  - `money::{QTY_SCALE = 1000, BP_SCALE = 10_000, div_round(i128, i128) -> i64, line_total(unit_price, qty, discount_bp) -> i64, split_tax(ttc, rate_bp) -> (ht, tax), cost_value(cost, qty) -> i64}`
  - `db::{open(&Path) -> AppResult<Connection>, open_memory() -> AppResult<Connection>, migrate(&mut Connection) -> AppResult<()>}`

- [ ] **Step 1: Write the migration** `src-tauri/src/db/migrations/0001_init.sql`

```sql
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE roles (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  is_admin INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE role_permissions (
  role_id INTEGER NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
  permission TEXT NOT NULL,
  PRIMARY KEY (role_id, permission)
);
CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  username TEXT NOT NULL UNIQUE COLLATE NOCASE,
  display_name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  role_id INTEGER NOT NULL REFERENCES roles(id),
  active INTEGER NOT NULL DEFAULT 1,
  language TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);

CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE);
CREATE TABLE price_levels (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  position INTEGER NOT NULL DEFAULT 0,
  is_default INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE products (
  id INTEGER PRIMARY KEY,
  sku TEXT UNIQUE COLLATE NOCASE,
  name TEXT NOT NULL,
  category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
  unit TEXT NOT NULL DEFAULT 'pc',
  cost INTEGER NOT NULL DEFAULT 0 CHECK (cost >= 0),
  tax_rate INTEGER NOT NULL DEFAULT 0 CHECK (tax_rate >= 0),
  track_stock INTEGER NOT NULL DEFAULT 1,
  stock_qty INTEGER NOT NULL DEFAULT 0,
  min_qty INTEGER NOT NULL DEFAULT 0,
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
CREATE INDEX products_name ON products(name COLLATE NOCASE);
CREATE TABLE product_barcodes (
  code TEXT PRIMARY KEY,
  product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE
);
CREATE INDEX product_barcodes_product ON product_barcodes(product_id);
CREATE TABLE product_prices (
  product_id INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
  level_id INTEGER NOT NULL REFERENCES price_levels(id) ON DELETE CASCADE,
  price INTEGER NOT NULL CHECK (price >= 0),
  PRIMARY KEY (product_id, level_id)
);

CREATE TABLE customers (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  phone TEXT NOT NULL DEFAULT '',
  address TEXT NOT NULL DEFAULT '',
  tax_id TEXT NOT NULL DEFAULT '',
  price_level_id INTEGER REFERENCES price_levels(id) ON DELETE SET NULL,
  active INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);

CREATE TABLE registers (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  active INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE register_sessions (
  id INTEGER PRIMARY KEY,
  register_id INTEGER NOT NULL REFERENCES registers(id),
  opened_by INTEGER NOT NULL REFERENCES users(id),
  opened_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
  opening_float INTEGER NOT NULL DEFAULT 0 CHECK (opening_float >= 0),
  closed_by INTEGER REFERENCES users(id),
  closed_at TEXT,
  expected_cash INTEGER,
  counted_cash INTEGER,
  note TEXT NOT NULL DEFAULT ''
);
-- At most one open session per register.
CREATE UNIQUE INDEX register_sessions_open ON register_sessions(register_id) WHERE closed_at IS NULL;
CREATE TABLE cash_movements (
  id INTEGER PRIMARY KEY,
  session_id INTEGER NOT NULL REFERENCES register_sessions(id),
  kind TEXT NOT NULL CHECK (kind IN ('in', 'out')),
  amount INTEGER NOT NULL CHECK (amount > 0),
  reason TEXT NOT NULL,
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);

CREATE TABLE documents (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('ticket', 'delivery', 'invoice', 'credit', 'receipt')),
  number TEXT UNIQUE,
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'validated', 'cancelled')),
  date TEXT NOT NULL,
  customer_id INTEGER REFERENCES customers(id),
  supplier_name TEXT NOT NULL DEFAULT '',
  price_level_id INTEGER REFERENCES price_levels(id) ON DELETE SET NULL,
  source_id INTEGER REFERENCES documents(id),
  register_session_id INTEGER REFERENCES register_sessions(id),
  user_id INTEGER NOT NULL REFERENCES users(id),
  note TEXT NOT NULL DEFAULT '',
  discount INTEGER NOT NULL DEFAULT 0 CHECK (discount >= 0),
  total_ht INTEGER NOT NULL DEFAULT 0,
  total_tax INTEGER NOT NULL DEFAULT 0,
  total_ttc INTEGER NOT NULL DEFAULT 0,
  paid INTEGER NOT NULL DEFAULT 0,
  change_given INTEGER NOT NULL DEFAULT 0,
  cancel_reason TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
  validated_at TEXT
);
CREATE INDEX documents_kind_date ON documents(kind, date);
CREATE INDEX documents_session ON documents(register_session_id);
CREATE TABLE document_lines (
  id INTEGER PRIMARY KEY,
  document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  product_id INTEGER REFERENCES products(id),
  source_line_id INTEGER REFERENCES document_lines(id), -- the ticket line a credit line refunds
  sku TEXT NOT NULL DEFAULT '',
  label TEXT NOT NULL,
  unit TEXT NOT NULL DEFAULT 'pc',
  qty INTEGER NOT NULL CHECK (qty > 0),
  unit_price INTEGER NOT NULL CHECK (unit_price >= 0),
  discount_bp INTEGER NOT NULL DEFAULT 0 CHECK (discount_bp BETWEEN 0 AND 10000),
  tax_rate INTEGER NOT NULL DEFAULT 0,
  total INTEGER NOT NULL
);
CREATE INDEX document_lines_document ON document_lines(document_id);
CREATE TABLE payments (
  id INTEGER PRIMARY KEY,
  document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  session_id INTEGER REFERENCES register_sessions(id),
  method TEXT NOT NULL CHECK (method IN ('cash', 'card', 'transfer', 'cheque', 'other')),
  amount INTEGER NOT NULL CHECK (amount > 0),
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
CREATE INDEX payments_session ON payments(session_id);

CREATE TABLE stock_movements (
  id INTEGER PRIMARY KEY,
  product_id INTEGER NOT NULL REFERENCES products(id),
  document_id INTEGER REFERENCES documents(id),
  kind TEXT NOT NULL CHECK (kind IN ('sale', 'return', 'receipt', 'adjustment', 'cancel')),
  qty INTEGER NOT NULL,
  reason TEXT NOT NULL DEFAULT '',
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
CREATE INDEX stock_movements_product ON stock_movements(product_id, created_at);

CREATE TABLE sequences (
  kind TEXT NOT NULL,
  year INTEGER NOT NULL,
  last INTEGER NOT NULL,
  PRIMARY KEY (kind, year)
);

CREATE TABLE print_templates (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('ticket', 'delivery', 'invoice', 'credit', 'receipt')),
  name TEXT NOT NULL,
  language TEXT NOT NULL,
  body TEXT NOT NULL,
  is_default INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);

CREATE TABLE activity_log (
  id INTEGER PRIMARY KEY,
  user_id INTEGER REFERENCES users(id),
  action TEXT NOT NULL,
  entity TEXT NOT NULL DEFAULT '',
  entity_id INTEGER,
  detail TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
);
CREATE INDEX activity_log_date ON activity_log(created_at);
```

- [ ] **Step 2: Write `src-tauri/src/error.rs`**

```rust
use serde::Serialize;
use serde_json::Value;

/// Every failure that reaches the frontend. `message` is an i18n key (`errors.…`) for invalid/conflict/not_found,
/// the missing permission for `denied`, and a technical text for `db`/`internal`. `params` fills the i18n text.
#[derive(Debug, Serialize, PartialEq)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub params: Value,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    fn new(code: &'static str, message: impl Into<String>, params: Value) -> Self {
        Self { code, message: message.into(), params }
    }
    pub fn unauthenticated() -> Self { Self::new("unauthenticated", "errors.unauthenticated", Value::Null) }
    pub fn denied(permission: &str) -> Self { Self::new("denied", permission, Value::Null) }
    pub fn not_found(what: &str) -> Self { Self::new("not_found", format!("errors.notFound.{what}"), Value::Null) }
    pub fn invalid(key: impl Into<String>) -> Self { Self::new("invalid", key, Value::Null) }
    pub fn invalid_with(key: impl Into<String>, params: Value) -> Self { Self::new("invalid", key, params) }
    pub fn conflict(key: impl Into<String>) -> Self { Self::new("conflict", key, Value::Null) }
    pub fn conflict_with(key: impl Into<String>, params: Value) -> Self { Self::new("conflict", key, params) }
    pub fn internal(problem: impl std::fmt::Display) -> Self { Self::new("internal", problem.to_string(), Value::Null) }
}

impl From<rusqlite::Error> for AppError {
    fn from(problem: rusqlite::Error) -> Self { Self::new("db", problem.to_string(), Value::Null) }
}

impl From<serde_json::Error> for AppError {
    fn from(problem: serde_json::Error) -> Self {
        Self::new("invalid", "errors.badPayload", serde_json::json!({ "detail": problem.to_string() }))
    }
}
```

- [ ] **Step 3: Write `src-tauri/src/money.rs` with its tests**

```rust
//! Integer money: amounts in minor units, quantities in thousandths, rates in basis points.
//! Rounding is half away from zero everywhere (src/lib/money.ts mirrors it).

pub const QTY_SCALE: i64 = 1000;
pub const BP_SCALE: i64 = 10_000;

/// n / d rounded half away from zero. `d` must be positive.
pub fn div_round(n: i128, d: i128) -> i64 {
    let quotient = n / d;
    let remainder = n % d;
    let adjust = if remainder.abs() * 2 >= d { if n < 0 { -1 } else { 1 } } else { 0 };
    (quotient + adjust) as i64
}

/// Total of a line: unit price × quantity, less the line discount.
pub fn line_total(unit_price: i64, qty: i64, discount_bp: i64) -> i64 {
    div_round(unit_price as i128 * qty as i128 * (BP_SCALE - discount_bp) as i128, (QTY_SCALE * BP_SCALE) as i128)
}

/// A tax-included amount split into (HT, tax) for a rate in basis points.
pub fn split_tax(ttc: i64, rate_bp: i64) -> (i64, i64) {
    let ht = div_round(ttc as i128 * BP_SCALE as i128, (BP_SCALE + rate_bp) as i128);
    (ht, ttc - ht)
}

/// Value of a stock quantity at a unit cost.
pub fn cost_value(cost: i64, qty: i64) -> i64 {
    div_round(cost as i128 * qty as i128, QTY_SCALE as i128)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_half_away_from_zero() {
        assert_eq!(div_round(5, 2), 3);
        assert_eq!(div_round(-5, 2), -3);
        assert_eq!(div_round(4, 3), 1);
        assert_eq!(div_round(-4, 3), -1);
    }

    #[test]
    fn line_totals() {
        assert_eq!(line_total(15_000, 2_000, 0), 30_000); // 150.00 × 2
        assert_eq!(line_total(1_000, 1_500, 1_000), 1_350); // 10.00 × 1.5 − 10 %
        assert_eq!(line_total(333, 1_000, 5_000), 167); // 1.665 → 1.67
        assert_eq!(line_total(999, 250, 0), 250); // 9.99 × 0.250 = 2.4975 → 2.50
    }

    #[test]
    fn tax_split() {
        assert_eq!(split_tax(11_900, 1_900), (10_000, 1_900));
        assert_eq!(split_tax(10_900, 900), (10_000, 900));
        assert_eq!(split_tax(500, 0), (500, 0));
        assert_eq!(split_tax(100, 1_900), (84, 16)); // 84.03 → 84
    }

    #[test]
    fn stock_value() {
        assert_eq!(cost_value(12_000, 2_500), 30_000);
    }
}
```

- [ ] **Step 4: Write `src-tauri/src/db/mod.rs` with its tests**

```rust
use crate::error::AppResult;
use rusqlite::Connection;
use std::path::Path;

/// The migrations, in order. `PRAGMA user_version` holds how many have been applied.
/// Never edit a released migration: add a new file and append it here.
const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_init.sql")];

pub fn open(path: &Path) -> AppResult<Connection> {
    prepare(Connection::open(path)?)
}

pub fn open_memory() -> AppResult<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut conn: Connection) -> AppResult<Connection> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let applied: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_create_the_schema() {
        let conn = open_memory().unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        let tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('users', 'products', 'documents', 'register_sessions')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 4);
    }

    #[test]
    fn migrating_twice_changes_nothing() {
        let mut conn = open_memory().unwrap();
        migrate(&mut conn).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
    }

    #[test]
    fn a_register_has_at_most_one_open_session() {
        let conn = open_memory().unwrap();
        conn.execute_batch(
            "INSERT INTO roles(id, name, is_admin) VALUES (1, 'A', 1);
             INSERT INTO users(id, username, display_name, password_hash, role_id) VALUES (1, 'a', 'A', 'x', 1);
             INSERT INTO registers(id, name) VALUES (1, 'C1');
             INSERT INTO register_sessions(register_id, opened_by) VALUES (1, 1);",
        )
        .unwrap();
        assert!(conn.execute("INSERT INTO register_sessions(register_id, opened_by) VALUES (1, 1)", []).is_err());
        conn.execute("UPDATE register_sessions SET closed_at = datetime('now') WHERE id = 1", []).unwrap();
        conn.execute("INSERT INTO register_sessions(register_id, opened_by) VALUES (1, 1)", []).unwrap();
    }
}
```

- [ ] **Step 5: Declare the modules** at the top of `src-tauri/src/lib.rs`

```rust
pub mod db;
pub mod error;
pub mod money;
```

- [ ] **Step 6: Run the tests**

Run: `npm run test:rust`
Expected: `test result: ok. 7 passed`.

- [ ] **Step 7: Commit**

```powershell
git add -A
git commit -m "feat: database schema, migrations, integer money"
```

### Task 3: Sessions, permissions, the dispatcher, users and roles

**Files:**
- Create: `src-tauri/src/state.rs`, `src-tauri/src/permissions.rs`, `src-tauri/src/dispatch.rs`, `src-tauri/src/test_support.rs`, `src-tauri/src/commands/mod.rs`, `src-tauri/src/commands/activity.rs`, `src-tauri/src/commands/users.rs`
- Modify: `src-tauri/src/lib.rs` (replace it)

**Interfaces:**
- Consumes: `AppError`, `AppResult`, `db::open`, `db::open_memory` (Task 2).
- Produces:
  - `state::{AppState { db: Mutex<Connection>, session: Mutex<Option<Session>> }, Session { user_id, username, display_name, is_admin, role_id, permissions: BTreeSet<String>, language: Option<String> }}`
  - `Session::can(&self, &str) -> bool`
  - `permissions::{PERMISSIONS, CASHIER_DEFAULTS, Need, need(command, &Value) -> Need, check(Option<&Session>, Need) -> AppResult<()>, require(&Session, &str) -> AppResult<()>}`
  - `dispatch::dispatch(&AppState, &str, Value) -> AppResult<Value>`
  - `commands::activity::log(&Connection, Option<i64>, action, entity, Option<i64>, detail) -> AppResult<()>`
  - `test_support::{fresh_state, admin_state, login_as_cashier, call, fail}`
  - IDs after `admin_state()`: admin user 1, admin role 1, cashier role 2, price level 1 "Détail" (default), price level 2 "Gros", register 1 "Caisse 1".

- [ ] **Step 1: Write `src-tauri/src/state.rs`**

```rust
use rusqlite::Connection;
use serde::Serialize;
use std::collections::BTreeSet;
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub is_admin: bool,
    pub role_id: i64,
    pub permissions: BTreeSet<String>,
    pub language: Option<String>,
}

impl Session {
    pub fn can(&self, permission: &str) -> bool {
        self.is_admin || self.permissions.contains(permission)
    }
}

/// The database connection and the logged-in user of this window.
/// Lock order: `dispatch` clones the session and releases it before it takes `db`.
pub struct AppState {
    pub db: Mutex<Connection>,
    pub session: Mutex<Option<Session>>,
}

impl AppState {
    pub fn new(conn: Connection) -> Self {
        Self { db: Mutex::new(conn), session: Mutex::new(None) }
    }
}
```

- [ ] **Step 2: Write `src-tauri/src/permissions.rs`, the single table of who may run what**

```rust
use crate::error::{AppError, AppResult};
use crate::state::Session;
use serde_json::Value;

pub const PERMISSIONS: &[&str] = &[
    "pos.sell", "pos.discount", "pos.price_override", "pos.refund",
    "products.view", "products.edit", "products.delete", "prices.edit",
    "customers.edit",
    "stock.view", "stock.adjust", "stock.receive",
    "documents.view", "documents.create", "documents.validate", "documents.cancel",
    "registers.operate", "registers.manage",
    "journal.view", "journal.activity",
    "templates.edit", "users.manage", "settings.edit",
];

/// The permissions of the cashier role created at setup.
pub const CASHIER_DEFAULTS: &[&str] = &["pos.sell", "registers.operate", "products.view", "stock.view"];

#[derive(Debug, PartialEq)]
pub enum Need {
    Public,
    LoggedIn,
    Perm(&'static str),
    Any(&'static [&'static str]),
}

/// What a command needs before its handler runs. Handlers refine only what depends on stored data
/// (a document's kind, a session's owner). An unknown command needs a login, then fails as not found.
pub fn need(command: &str, payload: &Value) -> Need {
    let receipt = payload.get("kind").and_then(Value::as_str) == Some("receipt");
    match command {
        "setup_status" | "create_first_admin" | "login" | "session" => Need::Public,
        "logout" | "change_own_password" | "set_own_language" | "get_settings" | "list_categories" | "list_price_levels"
        | "search_products" | "lookup_barcode" | "list_customers" | "get_customer" | "list_templates" | "list_registers"
        | "register_current" => Need::LoggedIn,
        "list_users" | "save_user" | "list_roles" | "save_role" | "delete_role" => Need::Perm("users.manage"),
        "save_settings" => Need::Perm("settings.edit"),
        "save_category" | "delete_category" | "save_product" => Need::Perm("products.edit"),
        "get_product" => Need::Any(&["products.view", "pos.sell"]),
        "delete_product" => Need::Perm("products.delete"),
        "save_price_level" | "delete_price_level" => Need::Perm("prices.edit"),
        "save_customer" => Need::Perm("customers.edit"),
        "stock_list" | "stock_movements" => Need::Perm("stock.view"),
        "stock_adjust" => Need::Perm("stock.adjust"),
        "list_documents" => Need::Perm("documents.view"),
        "get_document" => Need::Any(&["documents.view", "pos.refund"]),
        "document_print_data" => Need::Any(&["documents.view", "pos.sell"]),
        "save_document" if receipt => Need::Perm("stock.receive"),
        "save_document" => Need::Perm("documents.create"),
        "delete_draft" | "add_payment" | "convert_document" => Need::Any(&["documents.create", "stock.receive"]),
        "validate_document" => Need::Any(&["documents.validate", "stock.receive"]),
        "cancel_document" => Need::Perm("documents.cancel"),
        "save_register" | "register_sessions" => Need::Perm("registers.manage"),
        "register_open" | "register_close" | "cash_move" => Need::Perm("registers.operate"),
        "register_report" => Need::Any(&["registers.operate", "registers.manage"]),
        "pos_checkout" | "pos_recent_tickets" => Need::Perm("pos.sell"),
        "pos_refund" => Need::Perm("pos.refund"),
        "sales_journal" | "daily_summary" => Need::Perm("journal.view"),
        "activity_log" => Need::Perm("journal.activity"),
        "save_template" | "delete_template" => Need::Perm("templates.edit"),
        _ => Need::LoggedIn,
    }
}

pub fn require(session: &Session, permission: &str) -> AppResult<()> {
    if session.can(permission) { Ok(()) } else { Err(AppError::denied(permission)) }
}

pub fn check(session: Option<&Session>, need: Need) -> AppResult<()> {
    if need == Need::Public {
        return Ok(());
    }
    let session = session.ok_or_else(AppError::unauthenticated)?;
    match need {
        Need::Public | Need::LoggedIn => Ok(()),
        Need::Perm(permission) => require(session, permission),
        Need::Any(list) => {
            if list.iter().any(|permission| session.can(permission)) { Ok(()) } else { Err(AppError::denied(list[0])) }
        }
    }
}
```

- [ ] **Step 3: Write `commands/mod.rs` and `commands/activity.rs`**

`src-tauri/src/commands/mod.rs` (later tasks add their `pub mod` lines):

```rust
pub mod activity;
pub mod users;
```

`src-tauri/src/commands/activity.rs`:

```rust
use crate::error::AppResult;
use rusqlite::{params, Connection};

/// Records an action in the activity log. Call it inside the transaction of the change it describes.
pub fn log(conn: &Connection, user_id: Option<i64>, action: &str, entity: &str, entity_id: Option<i64>, detail: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO activity_log(user_id, action, entity, entity_id, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![user_id, action, entity, entity_id, detail],
    )?;
    Ok(())
}
```

- [ ] **Step 4: Write `src-tauri/src/commands/users.rs`**

```rust
use crate::commands::activity::log;
use crate::error::{AppError, AppResult};
use crate::permissions::{CASHIER_DEFAULTS, PERMISSIONS};
use crate::state::Session;
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub fn hash_password(password: &str) -> AppResult<String> {
    if password.chars().count() < 4 {
        return Err(AppError::invalid("errors.user.passwordTooShort"));
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(password.as_bytes(), &salt).map(|hash| hash.to_string()).map_err(AppError::internal)
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}

fn role_permissions(conn: &Connection, role_id: i64) -> AppResult<BTreeSet<String>> {
    let mut statement = conn.prepare("SELECT permission FROM role_permissions WHERE role_id = ?1")?;
    let rows = statement.query_map([role_id], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn ensure_admin_remains(conn: &Connection) -> AppResult<()> {
    let admins: i64 = conn.query_row(
        "SELECT COUNT(*) FROM users u JOIN roles r ON r.id = u.role_id WHERE r.is_admin = 1 AND u.active = 1",
        [],
        |row| row.get(0),
    )?;
    if admins == 0 { Err(AppError::conflict("errors.user.lastAdmin")) } else { Ok(()) }
}

pub fn setup_status(conn: &Connection) -> AppResult<Value> {
    let users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
    Ok(json!({ "needsAdmin": users == 0 }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FirstAdmin {
    username: String,
    display_name: String,
    password: String,
    language: String,
    admin_role: String,
    cashier_role: String,
    price_levels: Vec<String>,
    register_name: String,
}

/// First run: the administrator, the two default roles, the price levels and the first register, in one
/// transaction. Refused once any user exists. The names arrive already translated from the setup screen.
pub fn create_first_admin(conn: &mut Connection, payload: Value) -> AppResult<Value> {
    let input: FirstAdmin = serde_json::from_value(payload)?;
    let username = input.username.trim();
    if username.is_empty() { return Err(AppError::invalid("errors.user.usernameRequired")); }
    if input.display_name.trim().is_empty() { return Err(AppError::invalid("errors.user.displayNameRequired")); }
    if input.price_levels.iter().all(|name| name.trim().is_empty()) { return Err(AppError::invalid("errors.priceLevel.nameRequired")); }
    if input.register_name.trim().is_empty() { return Err(AppError::invalid("errors.register.nameRequired")); }
    let hash = hash_password(&input.password)?;
    let tx = conn.transaction()?;
    let users: i64 = tx.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
    if users > 0 { return Err(AppError::conflict("errors.setup.alreadyDone")); }
    tx.execute("INSERT INTO roles(name, is_admin) VALUES (?1, 1)", [input.admin_role.trim()])?;
    let admin_role = tx.last_insert_rowid();
    tx.execute("INSERT INTO roles(name, is_admin) VALUES (?1, 0)", [input.cashier_role.trim()])?;
    let cashier_role = tx.last_insert_rowid();
    for permission in CASHIER_DEFAULTS {
        tx.execute("INSERT INTO role_permissions(role_id, permission) VALUES (?1, ?2)", params![cashier_role, permission])?;
    }
    let levels = input.price_levels.iter().map(|name| name.trim()).filter(|name| !name.is_empty());
    for (position, name) in levels.enumerate() {
        tx.execute(
            "INSERT INTO price_levels(name, position, is_default) VALUES (?1, ?2, ?3)",
            params![name, position as i64, position == 0],
        )?;
    }
    tx.execute("INSERT INTO registers(name) VALUES (?1)", [input.register_name.trim()])?;
    tx.execute(
        "INSERT INTO users(username, display_name, password_hash, role_id, language) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![username, input.display_name.trim(), hash, admin_role, input.language],
    )?;
    let id = tx.last_insert_rowid();
    log(&tx, Some(id), "setup", "user", Some(id), username)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

pub fn login(conn: &Connection, payload: Value) -> AppResult<Session> {
    let input: Credentials = serde_json::from_value(payload)?;
    let row = conn
        .query_row(
            "SELECT u.id, u.username, u.display_name, u.password_hash, u.role_id, r.is_admin, u.language
             FROM users u JOIN roles r ON r.id = u.role_id WHERE u.username = ?1 AND u.active = 1",
            [input.username.trim()],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?, row.get::<_, bool>(5)?, row.get::<_, Option<String>>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((user_id, username, display_name, hash, role_id, is_admin, language)) = row else {
        return Err(AppError::invalid("errors.login.failed"));
    };
    if !verify_password(&hash, &input.password) {
        log(conn, Some(user_id), "login.failed", "user", Some(user_id), "")?;
        return Err(AppError::invalid("errors.login.failed"));
    }
    let permissions = role_permissions(conn, role_id)?;
    log(conn, Some(user_id), "login", "user", Some(user_id), "")?;
    Ok(Session { user_id, username, display_name, is_admin, role_id, permissions, language })
}

#[derive(Deserialize)]
struct PasswordChange {
    current: String,
    next: String,
}

pub fn change_own_password(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: PasswordChange = serde_json::from_value(payload)?;
    let hash: String = conn.query_row("SELECT password_hash FROM users WHERE id = ?1", [me.user_id], |row| row.get(0))?;
    if !verify_password(&hash, &input.current) { return Err(AppError::invalid("errors.user.wrongPassword")); }
    conn.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", params![hash_password(&input.next)?, me.user_id])?;
    log(conn, Some(me.user_id), "password.change", "user", Some(me.user_id), "")?;
    Ok(Value::Null)
}

pub fn set_own_language(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let language = payload.get("language").and_then(Value::as_str).ok_or_else(|| AppError::invalid("errors.badPayload"))?;
    conn.execute("UPDATE users SET language = ?1 WHERE id = ?2", params![language, me.user_id])?;
    Ok(Value::Null)
}

pub fn list_users(conn: &Connection) -> AppResult<Value> {
    let mut statement = conn.prepare(
        "SELECT u.id, u.username, u.display_name, u.role_id, r.name, u.active, u.created_at
         FROM users u JOIN roles r ON r.id = u.role_id ORDER BY u.username",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(json!({
            "id": row.get::<_, i64>(0)?, "username": row.get::<_, String>(1)?, "displayName": row.get::<_, String>(2)?,
            "roleId": row.get::<_, i64>(3)?, "roleName": row.get::<_, String>(4)?, "active": row.get::<_, bool>(5)?,
            "createdAt": row.get::<_, String>(6)?
        }))
    })?;
    Ok(Value::Array(rows.collect::<Result<_, _>>()?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserInput {
    id: Option<i64>,
    username: String,
    display_name: String,
    role_id: i64,
    active: bool,
    password: Option<String>,
}

/// Creates or updates a user. A password is required for a new user and optional (a reset) for an existing one.
/// Refused when no active administrator would remain. Permission changes apply at the user's next login.
pub fn save_user(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: UserInput = serde_json::from_value(payload)?;
    let username = input.username.trim();
    if username.is_empty() { return Err(AppError::invalid("errors.user.usernameRequired")); }
    if input.display_name.trim().is_empty() { return Err(AppError::invalid("errors.user.displayNameRequired")); }
    let tx = conn.transaction()?;
    let taken: Option<i64> = tx.query_row("SELECT id FROM users WHERE username = ?1", [username], |row| row.get(0)).optional()?;
    if taken.is_some() && taken != input.id { return Err(AppError::conflict("errors.user.usernameTaken")); }
    let id = match input.id {
        None => {
            let password = input.password.as_deref().ok_or_else(|| AppError::invalid("errors.user.passwordRequired"))?;
            tx.execute(
                "INSERT INTO users(username, display_name, password_hash, role_id, active) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![username, input.display_name.trim(), hash_password(password)?, input.role_id, input.active],
            )?;
            tx.last_insert_rowid()
        }
        Some(id) => {
            let changed = tx.execute(
                "UPDATE users SET username = ?1, display_name = ?2, role_id = ?3, active = ?4 WHERE id = ?5",
                params![username, input.display_name.trim(), input.role_id, input.active, id],
            )?;
            if changed == 0 { return Err(AppError::not_found("user")); }
            if let Some(password) = input.password.as_deref().filter(|password| !password.is_empty()) {
                tx.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", params![hash_password(password)?, id])?;
            }
            id
        }
    };
    ensure_admin_remains(&tx)?;
    log(&tx, Some(me.user_id), if input.id.is_some() { "user.update" } else { "user.create" }, "user", Some(id), username)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

pub fn list_roles(conn: &Connection) -> AppResult<Value> {
    let mut statement = conn.prepare(
        "SELECT r.id, r.name, r.is_admin, (SELECT COUNT(*) FROM users u WHERE u.role_id = r.id) FROM roles r ORDER BY r.is_admin DESC, r.name",
    )?;
    let roles: Vec<(i64, String, bool, i64)> =
        statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut result = Vec::new();
    for (id, name, is_admin, users) in roles {
        let permissions: Vec<String> = role_permissions(conn, id)?.into_iter().collect();
        result.push(json!({ "id": id, "name": name, "isAdmin": is_admin, "userCount": users, "permissions": permissions }));
    }
    Ok(Value::Array(result))
}

#[derive(Deserialize)]
struct RoleInput {
    id: Option<i64>,
    name: String,
    permissions: Vec<String>,
}

pub fn save_role(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: RoleInput = serde_json::from_value(payload)?;
    let name = input.name.trim();
    if name.is_empty() { return Err(AppError::invalid("errors.role.nameRequired")); }
    if let Some(unknown) = input.permissions.iter().find(|permission| !PERMISSIONS.contains(&permission.as_str())) {
        return Err(AppError::invalid_with("errors.role.unknownPermission", json!({ "permission": unknown })));
    }
    let tx = conn.transaction()?;
    let taken: Option<i64> = tx.query_row("SELECT id FROM roles WHERE name = ?1", [name], |row| row.get(0)).optional()?;
    if taken.is_some() && taken != input.id { return Err(AppError::conflict("errors.role.nameTaken")); }
    let id = match input.id {
        None => {
            tx.execute("INSERT INTO roles(name) VALUES (?1)", [name])?;
            tx.last_insert_rowid()
        }
        Some(id) => {
            if tx.execute("UPDATE roles SET name = ?1 WHERE id = ?2", params![name, id])? == 0 {
                return Err(AppError::not_found("role"));
            }
            id
        }
    };
    tx.execute("DELETE FROM role_permissions WHERE role_id = ?1", [id])?;
    for permission in &input.permissions {
        tx.execute("INSERT INTO role_permissions(role_id, permission) VALUES (?1, ?2)", params![id, permission])?;
    }
    log(&tx, Some(me.user_id), "role.save", "role", Some(id), name)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

pub fn delete_role(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = payload.get("id").and_then(Value::as_i64).ok_or_else(|| AppError::invalid("errors.badPayload"))?;
    let tx = conn.transaction()?;
    let (is_admin, users): (bool, i64) = tx
        .query_row(
            "SELECT is_admin, (SELECT COUNT(*) FROM users WHERE role_id = ?1) FROM roles WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("role"))?;
    if is_admin { return Err(AppError::conflict("errors.role.adminRole")); }
    if users > 0 { return Err(AppError::conflict("errors.role.inUse")); }
    tx.execute("DELETE FROM roles WHERE id = ?1", [id])?;
    log(&tx, Some(me.user_id), "role.delete", "role", Some(id), "")?;
    tx.commit()?;
    Ok(Value::Null)
}
```

- [ ] **Step 5: Write `src-tauri/src/dispatch.rs`**

Later tasks add their module to the `use` line and their arms before the final `_` arm.

```rust
use crate::commands::{activity, users};
use crate::error::{AppError, AppResult};
use crate::permissions::{check, need};
use crate::state::{AppState, Session};
use serde_json::Value;

/// The only entry point of the frontend. The permission check runs before any handler.
pub fn dispatch(state: &AppState, command: &str, payload: Value) -> AppResult<Value> {
    let session: Option<Session> = state.session.lock().map_err(AppError::internal)?.clone();
    check(session.as_ref(), need(command, &payload))?;
    let me = || session.as_ref().ok_or_else(AppError::unauthenticated);
    let mut db = state.db.lock().map_err(AppError::internal)?;
    let conn = &mut *db;
    match command {
        "setup_status" => users::setup_status(conn),
        "create_first_admin" => users::create_first_admin(conn, payload),
        "login" => {
            let opened = users::login(conn, payload)?;
            let value = serde_json::to_value(&opened)?;
            *state.session.lock().map_err(AppError::internal)? = Some(opened);
            Ok(value)
        }
        "session" => Ok(serde_json::to_value(&session)?),
        "logout" => {
            let user = me()?.user_id;
            activity::log(conn, Some(user), "logout", "user", Some(user), "")?;
            *state.session.lock().map_err(AppError::internal)? = None;
            Ok(Value::Null)
        }
        "change_own_password" => users::change_own_password(conn, me()?, payload),
        "set_own_language" => users::set_own_language(conn, me()?, payload),
        "list_users" => users::list_users(conn),
        "save_user" => users::save_user(conn, me()?, payload),
        "list_roles" => users::list_roles(conn),
        "save_role" => users::save_role(conn, me()?, payload),
        "delete_role" => users::delete_role(conn, me()?, payload),
        _ => Err(AppError::not_found("command")),
    }
}
```

- [ ] **Step 6: Write `src-tauri/src/test_support.rs`**

```rust
//! Helpers for the backend tests: an in-memory database driven through `dispatch`, as the frontend does.
use crate::dispatch::dispatch;
use crate::error::AppError;
use crate::state::AppState;
use serde_json::{json, Value};

pub fn fresh_state() -> AppState {
    AppState::new(crate::db::open_memory().unwrap())
}

pub fn call(state: &AppState, command: &str, payload: Value) -> Value {
    dispatch(state, command, payload).unwrap_or_else(|problem| panic!("{command} failed: {problem:?}"))
}

pub fn fail(state: &AppState, command: &str, payload: Value) -> AppError {
    dispatch(state, command, payload).expect_err(&format!("{command} should fail"))
}

/// Setup done and the administrator logged in.
/// Roles: 1 admin, 2 cashier. Price levels: 1 Détail (default), 2 Gros. Register: 1 Caisse 1.
pub fn admin_state() -> AppState {
    let state = fresh_state();
    call(&state, "create_first_admin", json!({
        "username": "admin", "displayName": "Admin", "password": "admin-pass", "language": "fr",
        "adminRole": "Administrateur", "cashierRole": "Caissier", "priceLevels": ["Détail", "Gros"], "registerName": "Caisse 1"
    }));
    call(&state, "login", json!({ "username": "admin", "password": "admin-pass" }));
    state
}

pub fn login_as_admin(state: &AppState) {
    call(state, "login", json!({ "username": "admin", "password": "admin-pass" }));
}

/// Creates the user "cash" with the cashier role (once) and logs in as that user.
pub fn login_as_cashier(state: &AppState) {
    login_as_admin(state);
    let exists = call(state, "list_users", json!({})).as_array().unwrap().iter().any(|user| user["username"] == "cash");
    if !exists {
        call(state, "save_user", json!({ "username": "cash", "displayName": "Cashier", "roleId": 2, "active": true, "password": "cash-pass" }));
    }
    call(state, "login", json!({ "username": "cash", "password": "cash-pass" }));
}
```

- [ ] **Step 7: Replace `src-tauri/src/lib.rs`**

```rust
pub mod commands;
pub mod db;
pub mod dispatch;
pub mod error;
pub mod money;
pub mod permissions;
pub mod state;
#[cfg(test)]
pub mod test_support;

use tauri::Manager;

/// The single command of the frontend. Async + spawn_blocking: a blocking sync command can freeze the Windows WebView.
#[tauri::command]
async fn execute(app: tauri::AppHandle, command: String, payload: serde_json::Value) -> Result<serde_json::Value, error::AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<state::AppState>();
        dispatch::dispatch(&state, &command, payload)
    })
    .await
    .map_err(error::AppError::internal)?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            std::fs::create_dir_all(&folder)?;
            let conn = db::open(&folder.join("stockeasy.sqlite3")).map_err(|problem| std::io::Error::other(problem.message))?;
            app.manage(state::AppState::new(conn));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![execute])
        .run(tauri::generate_context!())
        .expect("error while running StockEasy");
}
```

- [ ] **Step 8: Write the tests** at the end of `commands/users.rs`

```rust
#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn setup_then_login_gives_an_admin_session() {
        let state = admin_state();
        let session = call(&state, "session", json!({}));
        assert_eq!(session["username"], "admin");
        assert_eq!(session["isAdmin"], true);
        assert_eq!(call(&state, "setup_status", json!({}))["needsAdmin"], false);
    }

    #[test]
    fn setup_runs_only_once() {
        let state = admin_state();
        let problem = fail(&state, "create_first_admin", json!({ "username": "x", "displayName": "X", "password": "xxxx",
            "language": "fr", "adminRole": "A2", "cashierRole": "C2", "priceLevels": ["P"], "registerName": "R" }));
        assert_eq!(problem.message, "errors.setup.alreadyDone");
    }

    #[test]
    fn a_wrong_password_is_refused() {
        let state = admin_state();
        let problem = fail(&state, "login", json!({ "username": "admin", "password": "nope" }));
        assert_eq!((problem.code, problem.message.as_str()), ("invalid", "errors.login.failed"));
    }

    #[test]
    fn commands_need_a_login() {
        let state = admin_state();
        call(&state, "logout", json!({}));
        assert_eq!(fail(&state, "list_users", json!({})).code, "unauthenticated");
    }

    #[test]
    fn a_cashier_cannot_manage_users() {
        let state = admin_state();
        login_as_cashier(&state);
        let problem = fail(&state, "list_users", json!({}));
        assert_eq!((problem.code, problem.message.as_str()), ("denied", "users.manage"));
    }

    #[test]
    fn the_last_administrator_cannot_be_deactivated() {
        let state = admin_state();
        let problem = fail(&state, "save_user", json!({ "id": 1, "username": "admin", "displayName": "Admin", "roleId": 1, "active": false }));
        assert_eq!(problem.message, "errors.user.lastAdmin");
    }

    #[test]
    fn roles_reject_unknown_permissions_and_cannot_be_deleted_while_used() {
        let state = admin_state();
        assert_eq!(fail(&state, "save_role", json!({ "name": "X", "permissions": ["nope"] })).message, "errors.role.unknownPermission");
        login_as_cashier(&state);
        login_as_admin(&state);
        assert_eq!(fail(&state, "delete_role", json!({ "id": 2 })).message, "errors.role.inUse");
        assert_eq!(fail(&state, "delete_role", json!({ "id": 1 })).message, "errors.role.adminRole");
    }

    #[test]
    fn changing_ones_password_checks_the_current_one() {
        let state = admin_state();
        assert_eq!(fail(&state, "change_own_password", json!({ "current": "bad", "next": "new-pass" })).message, "errors.user.wrongPassword");
        call(&state, "change_own_password", json!({ "current": "admin-pass", "next": "new-pass" }));
        call(&state, "login", json!({ "username": "admin", "password": "new-pass" }));
    }
}
```

- [ ] **Step 9: Run the tests**

Run: `npm run test:rust`
Expected: `test result: ok. 15 passed` (7 from Task 2 and 8 here).

- [ ] **Step 10: Commit**

```powershell
git add -A
git commit -m "feat: dispatcher with permission checks, users and roles"
```


---

## Phase 2 — Frontend foundation

### Task 4: API client, money, i18n, themes, session, router, UI primitives

**Files:**
- Create: `src/lib/api.ts`, `src/lib/errors.ts`, `src/lib/money.ts`, `src/lib/money.test.ts`, `src/lib/i18n.svelte.ts`, `src/lib/themes.svelte.ts`, `src/lib/session.svelte.ts`, `src/lib/router.svelte.ts`, `src/lib/ui/toast.svelte.ts`, `src/lib/ui/Toast.svelte`, `src/lib/ui/Dialog.svelte`, `src/lib/ui/MoneyInput.svelte`, `src/lib/ui/QtyInput.svelte`
- Create: `src/styles/base.css`, `src/styles/components.css`, `src/themes/clair/theme.json`, `src/themes/clair/theme.css`, `src/themes/nuit/theme.json`, `src/themes/nuit/theme.css`
- Create: `src/langs/{fr,en,ar}/language.json`, `src/langs/{fr,en,ar}/{common,errors,auth,nav,permissions}.json`
- Create: `scripts/check-langs.mjs`, `scripts/check-themes.mjs`
- Modify: `package.json` (the `check` script)

**Interfaces:**
- Produces:
  - `execute<T>(command, payload?) → Promise<T>`, `AppError`, `isAppError`, `describe(problem) → string`
  - `money.ts`: `QTY`, `BP`, `lineTotal`, `splitTax`, `formatMoney(minor, currency, locale)`, `formatPlain(minor, decimals)`, `parseAmount(text, decimals) → number | null`, `formatQty(milli, locale)`, `parseQty(text)`, `formatRate(bp, locale)`, `type Currency`
  - `i18n.svelte.ts`: `t(key, params?)`, `translate(lang, key, params?)`, `i18n.code`, `LANGUAGES`, `language(code?)`, `setLanguage(code)`, `restoreLanguage()`, `type Key`
  - `themes.svelte.ts`: `THEMES`, `themeState.id`, `applyTheme(id)`, `restoreTheme()`, `themeName(theme, lang)`
  - `session.svelte.ts`: `auth.session`, `can(permission)`, `canAny(list)`, `login(u, p)`, `logout()`, `refreshSession()`, `type Permission`
  - `router.svelte.ts`: `router.route`, `router.params`, `go(route, params?)`, `type Route`
  - `ui/toast.svelte.ts`: `toast(text, kind?)`, `toastError(problem)`
  - UI components `Dialog`, `MoneyInput`, `QtyInput`, `Toast`
  - The 20 theme tokens listed in `base.css`

- [ ] **Step 1: Write the failing money tests** `src/lib/money.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import { formatPlain, formatQty, lineTotal, parseAmount, parseQty, splitTax } from './money';

describe('money', () => {
  it('computes line totals like the backend', () => {
    expect(lineTotal(15_000, 2_000, 0)).toBe(30_000);
    expect(lineTotal(1_000, 1_500, 1_000)).toBe(1_350);
    expect(lineTotal(333, 1_000, 5_000)).toBe(167);
    expect(lineTotal(999, 250, 0)).toBe(250);
  });
  it('splits tax like the backend', () => {
    expect(splitTax(11_900, 1_900)).toEqual([10_000, 1_900]);
    expect(splitTax(100, 1_900)).toEqual([84, 16]);
  });
  it('parses amounts without floating point', () => {
    expect(parseAmount('12,5', 2)).toBe(1_250);
    expect(parseAmount(' 1 234.567 ', 2)).toBe(123_457);
    expect(parseAmount('-3', 2)).toBe(-300);
    expect(parseAmount('', 2)).toBe(0);
    expect(parseAmount('abc', 2)).toBeNull();
    expect(parseAmount('7', 0)).toBe(7);
    expect(parseQty('0,25')).toBe(250);
  });
  it('formats amounts for inputs and quantities for display', () => {
    expect(formatPlain(123_450, 2)).toBe('1234.50');
    expect(formatPlain(-5, 2)).toBe('-0.05');
    expect(formatPlain(7, 0)).toBe('7');
    expect(formatQty(2_500, 'en')).toBe('2.5');
    expect(formatQty(3_000, 'en')).toBe('3');
  });
});
```

Run: `npm test` → FAIL, "Failed to resolve import ./money".

- [ ] **Step 2: Write `src/lib/money.ts`**

```ts
// Integer money, mirroring src-tauri/src/money.rs: amounts in minor units, quantities in thousandths,
// rates in basis points, rounding half away from zero.
export const QTY = 1000;
export const BP = 10_000;

export type Currency = { code: string; decimals: number };

function divRound(n: bigint, d: bigint): number {
  const quotient = n / d;
  const remainder = n % d;
  const twice = (remainder < 0n ? -remainder : remainder) * 2n;
  if (twice >= d) return Number(n < 0n ? quotient - 1n : quotient + 1n);
  return Number(quotient);
}

export function lineTotal(unitPrice: number, qty: number, discountBp: number): number {
  return divRound(BigInt(unitPrice) * BigInt(qty) * BigInt(BP - discountBp), BigInt(QTY * BP));
}

export function splitTax(ttc: number, rateBp: number): [number, number] {
  const ht = divRound(BigInt(ttc) * BigInt(BP), BigInt(BP + rateBp));
  return [ht, ttc - ht];
}

/** "1234.50": no grouping, for editable fields. */
export function formatPlain(minor: number, decimals: number): string {
  const sign = minor < 0 ? '-' : '';
  const digits = String(Math.abs(minor)).padStart(decimals + 1, '0');
  if (decimals === 0) return sign + digits;
  return `${sign}${digits.slice(0, -decimals)}.${digits.slice(-decimals)}`;
}

/** Text typed by a user → minor units. Accepts "," or "." and spaces; null when it is not a number. */
export function parseAmount(text: string, decimals: number): number | null {
  const clean = text.replace(/\s/g, '').replace(',', '.');
  if (clean === '' || clean === '-') return 0;
  if (!/^-?\d*(\.\d*)?$/.test(clean)) return null;
  const negative = clean.startsWith('-');
  const [whole, fraction = ''] = clean.replace('-', '').split('.');
  const digits = (fraction + '0'.repeat(decimals + 1)).slice(0, decimals + 1);
  let units = BigInt(whole || '0') * 10n ** BigInt(decimals) + BigInt(digits.slice(0, decimals) || '0');
  if (Number(digits[decimals]) >= 5) units += 1n;
  return Number(negative ? -units : units);
}

export function parseQty(text: string): number | null {
  return parseAmount(text, 3);
}

export function formatMoney(minor: number, currency: Currency, locale: string): string {
  const value = new Intl.NumberFormat(locale, { minimumFractionDigits: currency.decimals, maximumFractionDigits: currency.decimals })
    .format(minor / 10 ** currency.decimals);
  return `${value} ${currency.code}`;
}

export function formatQty(milli: number, locale: string): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 3 }).format(milli / QTY);
}

export function formatRate(bp: number, locale: string): string {
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(bp / 100)} %`;
}
```

Run: `npm test` → PASS (4 tests).

- [ ] **Step 3: Write `src/lib/api.ts`**

```ts
import { invoke } from '@tauri-apps/api/core';

export type AppError = { code: string; message: string; params?: Record<string, string | number> };

export function isAppError(value: unknown): value is AppError {
  return typeof value === 'object' && value !== null && 'code' in value && 'message' in value;
}

/** The single backend entry point (src-tauri/src/dispatch.rs). Rejects with an AppError. */
export function execute<T = unknown>(command: string, payload: Record<string, unknown> = {}): Promise<T> {
  return invoke<T>('execute', { command, payload });
}
```

- [ ] **Step 4: Write `src/lib/i18n.svelte.ts`**

```ts
// Languages: one folder per language in src/langs (language.json + one JSON per namespace). French is the
// reference: its files define the keys, typed below, so a wrong key fails svelte-check. A missing key in another
// language shows the French text. {name} is filled from params; { one, other } texts are chosen by params.count.
type Reference = {
  common: typeof import('../langs/fr/common.json');
  errors: typeof import('../langs/fr/errors.json');
  auth: typeof import('../langs/fr/auth.json');
  nav: typeof import('../langs/fr/nav.json');
  permissions: typeof import('../langs/fr/permissions.json');
};
type Namespace = keyof Reference;
type Paths<T> = {
  [K in keyof T & string]: T[K] extends string ? K : T[K] extends { other: string } ? K : `${K}.${Paths<T[K]>}`;
}[keyof T & string];
export type Key = { [N in Namespace]: `${N}.${Paths<Reference[N]>}` }[Namespace];
export type Params = Record<string, string | number>;
export type Language = { code: string; name: string; nativeName: string; dir: 'ltr' | 'rtl'; locale: string };
type Tree = { [key: string]: string | Tree };

export const REFERENCE = 'fr';
const STORAGE = 'stockeasy-language';

const described = import.meta.glob<Language>('../langs/*/language.json', { eager: true, import: 'default' });
export const LANGUAGES: Language[] = Object.values(described).sort((a, b) => a.nativeName.localeCompare(b.nativeName));

const files = import.meta.glob<Tree>(['../langs/*/*.json', '!../langs/*/language.json'], { eager: true, import: 'default' });
const catalog = new Map<string, Record<string, Tree>>();
for (const [path, tree] of Object.entries(files)) {
  const [, code, namespace] = path.match(/langs\/([^/]+)\/([^/]+)\.json$/)!;
  if (!catalog.has(code)) catalog.set(code, {});
  catalog.get(code)![namespace] = tree;
}

export const i18n = $state({ code: REFERENCE });

export function language(code: string = i18n.code): Language {
  return LANGUAGES.find((item) => item.code === code) ?? LANGUAGES.find((item) => item.code === REFERENCE)!;
}

function lookup(code: string, key: string): string | Tree | undefined {
  const [namespace, ...path] = key.split('.');
  let node: string | Tree | undefined = catalog.get(code)?.[namespace];
  for (const part of path) node = typeof node === 'object' ? node[part] : undefined;
  return node;
}

/** Any language, any key (also keys built at run time, such as `permissions.pos.sell`). */
export function translate(code: string, key: string, params: Params = {}): string {
  let found = lookup(code, key) ?? lookup(REFERENCE, key);
  if (found && typeof found === 'object' && 'other' in found) {
    const category = new Intl.PluralRules(language(code).locale).select(Number(params.count ?? 0));
    found = (found[category] ?? found.other) as string;
  }
  if (typeof found !== 'string') return key;
  return found.replace(/\{(\w+)\}/g, (whole, name: string) => (name in params ? String(params[name]) : whole));
}

/** The interface language, with a typed key. Reactive: reading i18n.code re-renders on a language change. */
export function t(key: Key, params?: Params): string {
  return translate(i18n.code, key, params);
}

export function setLanguage(code: string): void {
  const chosen = language(code);
  i18n.code = chosen.code;
  document.documentElement.lang = chosen.code;
  document.documentElement.dir = chosen.dir;
  localStorage.setItem(STORAGE, chosen.code);
}

export function restoreLanguage(): void {
  const saved = localStorage.getItem(STORAGE);
  const browser = navigator.language.slice(0, 2);
  setLanguage(saved ?? (LANGUAGES.some((item) => item.code === browser) ? browser : REFERENCE));
}
```

- [ ] **Step 5: Write `src/lib/errors.ts`**

```ts
import { isAppError } from './api';
import { i18n, t, translate } from './i18n.svelte';

/** A backend or unexpected failure as a sentence in the interface language. */
export function describe(problem: unknown): string {
  if (isAppError(problem)) {
    if (problem.code === 'denied') return t('errors.denied', { permission: translate(i18n.code, `permissions.${problem.message}`) });
    if (problem.message.startsWith('errors.')) return translate(i18n.code, problem.message, problem.params ?? {});
    return t('errors.unexpected', { detail: problem.message });
  }
  return t('errors.unexpected', { detail: String(problem) });
}
```

- [ ] **Step 6: Write the language files**

`src/langs/fr/language.json`:

```json
{ "code": "fr", "name": "French", "nativeName": "Français", "dir": "ltr", "locale": "fr-FR" }
```

`src/langs/en/language.json`:

```json
{ "code": "en", "name": "English", "nativeName": "English", "dir": "ltr", "locale": "en-GB" }
```

`src/langs/ar/language.json`:

```json
{ "code": "ar", "name": "Arabic", "nativeName": "العربية", "dir": "rtl", "locale": "ar-DZ" }
```

`src/langs/fr/common.json`:

```json
{
  "appName": "StockEasy",
  "actions": {
    "save": "Enregistrer", "cancel": "Annuler", "close": "Fermer", "delete": "Supprimer", "edit": "Modifier",
    "add": "Ajouter", "new": "Nouveau", "search": "Rechercher", "print": "Imprimer", "confirm": "Confirmer",
    "back": "Retour", "refresh": "Actualiser", "validate": "Valider", "yes": "Oui", "no": "Non"
  },
  "labels": {
    "name": "Nom", "date": "Date", "from": "Du", "to": "Au", "total": "Total", "quantity": "Quantité", "price": "Prix",
    "status": "Statut", "user": "Utilisateur", "note": "Note", "reason": "Motif", "active": "Actif", "all": "Tous",
    "none": "Aucun", "language": "Langue", "theme": "Thème", "actions": "Actions"
  },
  "states": { "loading": "Chargement…", "empty": "Aucun élément", "saved": "Enregistré", "comingSoon": "Bientôt disponible" },
  "confirmDelete": "Supprimer « {name} » ?",
  "pager": "{from}–{to} sur {total}"
}
```

`src/langs/en/common.json`:

```json
{
  "appName": "StockEasy",
  "actions": {
    "save": "Save", "cancel": "Cancel", "close": "Close", "delete": "Delete", "edit": "Edit",
    "add": "Add", "new": "New", "search": "Search", "print": "Print", "confirm": "Confirm",
    "back": "Back", "refresh": "Refresh", "validate": "Validate", "yes": "Yes", "no": "No"
  },
  "labels": {
    "name": "Name", "date": "Date", "from": "From", "to": "To", "total": "Total", "quantity": "Quantity", "price": "Price",
    "status": "Status", "user": "User", "note": "Note", "reason": "Reason", "active": "Active", "all": "All",
    "none": "None", "language": "Language", "theme": "Theme", "actions": "Actions"
  },
  "states": { "loading": "Loading…", "empty": "Nothing here", "saved": "Saved", "comingSoon": "Coming soon" },
  "confirmDelete": "Delete “{name}”?",
  "pager": "{from}–{to} of {total}"
}
```

`src/langs/ar/common.json`:

```json
{
  "appName": "StockEasy",
  "actions": {
    "save": "حفظ", "cancel": "إلغاء", "close": "إغلاق", "delete": "حذف", "edit": "تعديل",
    "add": "إضافة", "new": "جديد", "search": "بحث", "print": "طباعة", "confirm": "تأكيد",
    "back": "رجوع", "refresh": "تحديث", "validate": "اعتماد", "yes": "نعم", "no": "لا"
  },
  "labels": {
    "name": "الاسم", "date": "التاريخ", "from": "من", "to": "إلى", "total": "المجموع", "quantity": "الكمية", "price": "السعر",
    "status": "الحالة", "user": "المستخدم", "note": "ملاحظة", "reason": "السبب", "active": "نشط", "all": "الكل",
    "none": "لا شيء", "language": "اللغة", "theme": "المظهر", "actions": "إجراءات"
  },
  "states": { "loading": "جارٍ التحميل…", "empty": "لا توجد عناصر", "saved": "تم الحفظ", "comingSoon": "قريبًا" },
  "confirmDelete": "حذف «{name}»؟",
  "pager": "{from}–{to} من {total}"
}
```

`src/langs/fr/errors.json`. This is the complete set of backend error keys; the backend tasks use only these.

```json
{
  "unauthenticated": "Session expirée : reconnectez-vous.",
  "denied": "Action non autorisée ({permission}).",
  "unexpected": "Erreur inattendue : {detail}",
  "badPayload": "Données incorrectes.",
  "notFound": {
    "command": "Commande inconnue.", "user": "Utilisateur introuvable.", "role": "Rôle introuvable.",
    "product": "Article introuvable.", "category": "Famille introuvable.", "priceLevel": "Niveau de prix introuvable.",
    "customer": "Client introuvable.", "document": "Document introuvable.", "register": "Caisse introuvable.",
    "session": "Session de caisse introuvable.", "template": "Modèle introuvable.", "line": "Ligne introuvable."
  },
  "setup": { "alreadyDone": "L'installation a déjà été faite." },
  "login": { "failed": "Nom d'utilisateur ou mot de passe incorrect." },
  "user": {
    "usernameRequired": "Le nom d'utilisateur est obligatoire.", "displayNameRequired": "Le nom affiché est obligatoire.",
    "passwordRequired": "Le mot de passe est obligatoire.", "passwordTooShort": "Le mot de passe doit faire au moins 4 caractères.",
    "usernameTaken": "Ce nom d'utilisateur existe déjà.", "lastAdmin": "Il doit rester au moins un administrateur actif.",
    "wrongPassword": "Mot de passe actuel incorrect."
  },
  "role": {
    "nameRequired": "Le nom du rôle est obligatoire.", "nameTaken": "Ce rôle existe déjà.",
    "unknownPermission": "Droit inconnu : {permission}.", "adminRole": "Le rôle administrateur ne peut pas être supprimé.",
    "inUse": "Ce rôle est attribué à des utilisateurs."
  },
  "settings": { "unknownKey": "Paramètre inconnu : {key}.", "logoTooLarge": "Le logo dépasse 512 Ko." },
  "category": { "nameRequired": "Le nom de la famille est obligatoire.", "nameTaken": "Cette famille existe déjà." },
  "priceLevel": {
    "nameRequired": "Le nom du niveau de prix est obligatoire.", "nameTaken": "Ce niveau de prix existe déjà.",
    "lastOne": "Il faut au moins un niveau de prix.", "isDefault": "Le niveau par défaut ne peut pas être supprimé."
  },
  "product": {
    "nameRequired": "La désignation est obligatoire.", "skuTaken": "Cette référence existe déjà.",
    "barcodeTaken": "Le code-barres {code} appartient déjà à un autre article.", "negativePrice": "Un prix ne peut pas être négatif."
  },
  "customer": { "nameRequired": "Le nom du client est obligatoire." },
  "stock": {
    "insufficient": "Stock insuffisant pour {product}.", "notTracked": "Le stock de cet article n'est pas suivi.",
    "reasonRequired": "Indiquez le motif de la correction."
  },
  "document": {
    "noLines": "Le document n'a aucune ligne.", "badQty": "Une quantité doit être positive.",
    "notDraft": "Seul un brouillon peut être modifié.", "notValidated": "Seul un document validé peut être annulé.",
    "alreadyConverted": "Ce document a déjà été transformé.", "cannotConvert": "Cette transformation n'est pas possible.",
    "dateRequired": "La date est obligatoire.", "supplierRequired": "Le fournisseur est obligatoire.",
    "overpaid": "Le montant dépasse le reste à payer.", "reasonRequired": "Indiquez le motif de l'annulation.",
    "mustValidate": "Validez le document avant de l'encaisser."
  },
  "register": {
    "nameRequired": "Le nom de la caisse est obligatoire.", "nameTaken": "Cette caisse existe déjà.",
    "alreadyOpen": "Cette caisse est déjà ouverte.", "notOpen": "La caisse n'est pas ouverte.",
    "closed": "Cette session de caisse est fermée.", "notYours": "Cette session de caisse appartient à un autre utilisateur.",
    "reasonRequired": "Indiquez le motif du mouvement."
  },
  "pos": {
    "underpaid": "Le montant reçu est inférieur au total.", "emptyCart": "Le panier est vide.",
    "refundTooMuch": "La quantité remboursée dépasse la quantité vendue.", "notATicket": "Ce document n'est pas un ticket."
  },
  "template": { "nameRequired": "Le nom du modèle est obligatoire.", "badBody": "Le modèle est illisible." }
}
```

`src/langs/en/errors.json`:

```json
{
  "unauthenticated": "Your session has expired: please sign in again.",
  "denied": "Not allowed ({permission}).",
  "unexpected": "Unexpected error: {detail}",
  "badPayload": "Invalid data.",
  "notFound": {
    "command": "Unknown command.", "user": "User not found.", "role": "Role not found.",
    "product": "Product not found.", "category": "Category not found.", "priceLevel": "Price level not found.",
    "customer": "Customer not found.", "document": "Document not found.", "register": "Register not found.",
    "session": "Register session not found.", "template": "Template not found.", "line": "Line not found."
  },
  "setup": { "alreadyDone": "Setup has already been done." },
  "login": { "failed": "Wrong user name or password." },
  "user": {
    "usernameRequired": "The user name is required.", "displayNameRequired": "The display name is required.",
    "passwordRequired": "The password is required.", "passwordTooShort": "The password must have at least 4 characters.",
    "usernameTaken": "This user name already exists.", "lastAdmin": "At least one active administrator must remain.",
    "wrongPassword": "The current password is wrong."
  },
  "role": {
    "nameRequired": "The role name is required.", "nameTaken": "This role already exists.",
    "unknownPermission": "Unknown permission: {permission}.", "adminRole": "The administrator role cannot be deleted.",
    "inUse": "This role is assigned to users."
  },
  "settings": { "unknownKey": "Unknown setting: {key}.", "logoTooLarge": "The logo is larger than 512 KB." },
  "category": { "nameRequired": "The category name is required.", "nameTaken": "This category already exists." },
  "priceLevel": {
    "nameRequired": "The price level name is required.", "nameTaken": "This price level already exists.",
    "lastOne": "At least one price level is required.", "isDefault": "The default price level cannot be deleted."
  },
  "product": {
    "nameRequired": "The product name is required.", "skuTaken": "This reference already exists.",
    "barcodeTaken": "Barcode {code} already belongs to another product.", "negativePrice": "A price cannot be negative."
  },
  "customer": { "nameRequired": "The customer name is required." },
  "stock": {
    "insufficient": "Not enough stock for {product}.", "notTracked": "Stock is not tracked for this product.",
    "reasonRequired": "Give the reason for the correction."
  },
  "document": {
    "noLines": "The document has no lines.", "badQty": "A quantity must be positive.",
    "notDraft": "Only a draft can be changed.", "notValidated": "Only a validated document can be cancelled.",
    "alreadyConverted": "This document has already been converted.", "cannotConvert": "This conversion is not possible.",
    "dateRequired": "The date is required.", "supplierRequired": "The supplier is required.",
    "overpaid": "The amount is more than what remains to be paid.", "reasonRequired": "Give the reason for the cancellation.",
    "mustValidate": "Validate the document before taking a payment."
  },
  "register": {
    "nameRequired": "The register name is required.", "nameTaken": "This register already exists.",
    "alreadyOpen": "This register is already open.", "notOpen": "The register is not open.",
    "closed": "This register session is closed.", "notYours": "This register session belongs to another user.",
    "reasonRequired": "Give the reason for this cash movement."
  },
  "pos": {
    "underpaid": "The amount received is less than the total.", "emptyCart": "The cart is empty.",
    "refundTooMuch": "The refunded quantity is more than the quantity sold.", "notATicket": "This document is not a ticket."
  },
  "template": { "nameRequired": "The template name is required.", "badBody": "The template cannot be read." }
}
```

`src/langs/ar/errors.json`:

```json
{
  "unauthenticated": "انتهت الجلسة: يرجى تسجيل الدخول مجددًا.",
  "denied": "عملية غير مسموح بها ({permission}).",
  "unexpected": "خطأ غير متوقع: {detail}",
  "badPayload": "بيانات غير صحيحة.",
  "notFound": {
    "command": "أمر غير معروف.", "user": "المستخدم غير موجود.", "role": "الدور غير موجود.",
    "product": "المنتج غير موجود.", "category": "العائلة غير موجودة.", "priceLevel": "مستوى السعر غير موجود.",
    "customer": "العميل غير موجود.", "document": "الوثيقة غير موجودة.", "register": "الصندوق غير موجود.",
    "session": "جلسة الصندوق غير موجودة.", "template": "القالب غير موجود.", "line": "السطر غير موجود."
  },
  "setup": { "alreadyDone": "تم التثبيت مسبقًا." },
  "login": { "failed": "اسم المستخدم أو كلمة المرور غير صحيحة." },
  "user": {
    "usernameRequired": "اسم المستخدم إلزامي.", "displayNameRequired": "الاسم المعروض إلزامي.",
    "passwordRequired": "كلمة المرور إلزامية.", "passwordTooShort": "يجب أن تتكون كلمة المرور من 4 أحرف على الأقل.",
    "usernameTaken": "اسم المستخدم موجود مسبقًا.", "lastAdmin": "يجب أن يبقى مدير نشط واحد على الأقل.",
    "wrongPassword": "كلمة المرور الحالية غير صحيحة."
  },
  "role": {
    "nameRequired": "اسم الدور إلزامي.", "nameTaken": "هذا الدور موجود مسبقًا.",
    "unknownPermission": "صلاحية غير معروفة: {permission}.", "adminRole": "لا يمكن حذف دور المدير.",
    "inUse": "هذا الدور مسند إلى مستخدمين."
  },
  "settings": { "unknownKey": "إعداد غير معروف: {key}.", "logoTooLarge": "حجم الشعار يتجاوز 512 كيلوبايت." },
  "category": { "nameRequired": "اسم العائلة إلزامي.", "nameTaken": "هذه العائلة موجودة مسبقًا." },
  "priceLevel": {
    "nameRequired": "اسم مستوى السعر إلزامي.", "nameTaken": "مستوى السعر هذا موجود مسبقًا.",
    "lastOne": "يجب وجود مستوى سعر واحد على الأقل.", "isDefault": "لا يمكن حذف المستوى الافتراضي."
  },
  "product": {
    "nameRequired": "اسم المنتج إلزامي.", "skuTaken": "هذا المرجع موجود مسبقًا.",
    "barcodeTaken": "الرمز الشريطي {code} مرتبط بمنتج آخر.", "negativePrice": "لا يمكن أن يكون السعر سالبًا."
  },
  "customer": { "nameRequired": "اسم العميل إلزامي." },
  "stock": {
    "insufficient": "المخزون غير كافٍ لـ {product}.", "notTracked": "مخزون هذا المنتج غير متابع.",
    "reasonRequired": "اذكر سبب التصحيح."
  },
  "document": {
    "noLines": "الوثيقة لا تحتوي على أي سطر.", "badQty": "يجب أن تكون الكمية موجبة.",
    "notDraft": "يمكن تعديل المسودة فقط.", "notValidated": "يمكن إلغاء الوثيقة المعتمدة فقط.",
    "alreadyConverted": "تم تحويل هذه الوثيقة مسبقًا.", "cannotConvert": "هذا التحويل غير ممكن.",
    "dateRequired": "التاريخ إلزامي.", "supplierRequired": "المورد إلزامي.",
    "overpaid": "المبلغ يتجاوز المتبقي للدفع.", "reasonRequired": "اذكر سبب الإلغاء.",
    "mustValidate": "اعتمد الوثيقة قبل تحصيلها."
  },
  "register": {
    "nameRequired": "اسم الصندوق إلزامي.", "nameTaken": "هذا الصندوق موجود مسبقًا.",
    "alreadyOpen": "هذا الصندوق مفتوح مسبقًا.", "notOpen": "الصندوق غير مفتوح.",
    "closed": "جلسة الصندوق هذه مغلقة.", "notYours": "جلسة الصندوق هذه تخص مستخدمًا آخر.",
    "reasonRequired": "اذكر سبب حركة النقد."
  },
  "pos": {
    "underpaid": "المبلغ المستلم أقل من المجموع.", "emptyCart": "السلة فارغة.",
    "refundTooMuch": "الكمية المستردة تتجاوز الكمية المباعة.", "notATicket": "هذه الوثيقة ليست تذكرة."
  },
  "template": { "nameRequired": "اسم القالب إلزامي.", "badBody": "تعذرت قراءة القالب." }
}
```

`src/langs/fr/auth.json`:

```json
{
  "setup": {
    "title": "Bienvenue dans StockEasy",
    "intro": "Créez le compte administrateur. Il aura tous les droits.",
    "username": "Nom d'utilisateur", "displayName": "Nom affiché", "password": "Mot de passe", "confirm": "Confirmer le mot de passe",
    "mismatch": "Les mots de passe ne correspondent pas.", "submit": "Commencer",
    "defaults": { "adminRole": "Administrateur", "cashierRole": "Caissier", "retail": "Détail", "wholesale": "Gros", "register": "Caisse 1" }
  },
  "login": { "title": "Connexion", "username": "Nom d'utilisateur", "password": "Mot de passe", "submit": "Se connecter" },
  "password": {
    "title": "Changer mon mot de passe", "current": "Mot de passe actuel", "next": "Nouveau mot de passe",
    "confirm": "Confirmer", "done": "Mot de passe changé."
  },
  "preferences": { "title": "Préférences", "themes": "Thèmes" }
}
```

`src/langs/en/auth.json`:

```json
{
  "setup": {
    "title": "Welcome to StockEasy",
    "intro": "Create the administrator account. It has every permission.",
    "username": "User name", "displayName": "Display name", "password": "Password", "confirm": "Confirm password",
    "mismatch": "The passwords do not match.", "submit": "Get started",
    "defaults": { "adminRole": "Administrator", "cashierRole": "Cashier", "retail": "Retail", "wholesale": "Wholesale", "register": "Register 1" }
  },
  "login": { "title": "Sign in", "username": "User name", "password": "Password", "submit": "Sign in" },
  "password": {
    "title": "Change my password", "current": "Current password", "next": "New password",
    "confirm": "Confirm", "done": "Password changed."
  },
  "preferences": { "title": "Preferences", "themes": "Themes" }
}
```

`src/langs/ar/auth.json`:

```json
{
  "setup": {
    "title": "مرحبًا بك في StockEasy",
    "intro": "أنشئ حساب المدير. سيملك جميع الصلاحيات.",
    "username": "اسم المستخدم", "displayName": "الاسم المعروض", "password": "كلمة المرور", "confirm": "تأكيد كلمة المرور",
    "mismatch": "كلمتا المرور غير متطابقتين.", "submit": "ابدأ",
    "defaults": { "adminRole": "مدير", "cashierRole": "أمين الصندوق", "retail": "تجزئة", "wholesale": "جملة", "register": "الصندوق 1" }
  },
  "login": { "title": "تسجيل الدخول", "username": "اسم المستخدم", "password": "كلمة المرور", "submit": "دخول" },
  "password": {
    "title": "تغيير كلمة المرور", "current": "كلمة المرور الحالية", "next": "كلمة المرور الجديدة",
    "confirm": "تأكيد", "done": "تم تغيير كلمة المرور."
  },
  "preferences": { "title": "التفضيلات", "themes": "المظاهر" }
}
```

`src/langs/fr/nav.json`:

```json
{
  "pos": "Vente comptoir", "registers": "Caisses", "products": "Articles", "customers": "Clients", "stock": "Stock",
  "documents": "Bons & factures", "journal": "Journal", "templates": "Modèles d'impression", "users": "Utilisateurs",
  "settings": "Paramètres", "preferences": "Préférences", "logout": "Déconnexion", "signedInAs": "Connecté : {name}"
}
```

`src/langs/en/nav.json`:

```json
{
  "pos": "Counter sale", "registers": "Registers", "products": "Products", "customers": "Customers", "stock": "Stock",
  "documents": "Delivery notes & invoices", "journal": "Journal", "templates": "Print templates", "users": "Users",
  "settings": "Settings", "preferences": "Preferences", "logout": "Sign out", "signedInAs": "Signed in: {name}"
}
```

`src/langs/ar/nav.json`:

```json
{
  "pos": "البيع المباشر", "registers": "الصناديق", "products": "المنتجات", "customers": "العملاء", "stock": "المخزون",
  "documents": "الوصولات والفواتير", "journal": "السجل", "templates": "قوالب الطباعة", "users": "المستخدمون",
  "settings": "الإعدادات", "preferences": "التفضيلات", "logout": "تسجيل الخروج", "signedInAs": "متصل: {name}"
}
```

`src/langs/fr/permissions.json`:

```json
{
  "groups": { "pos": "Vente comptoir", "products": "Articles et prix", "customers": "Clients", "stock": "Stock", "documents": "Documents", "registers": "Caisses", "journal": "Journal", "admin": "Administration" },
  "pos": { "sell": "Vendre au comptoir", "discount": "Accorder des remises", "price_override": "Modifier un prix de vente", "refund": "Rembourser un ticket" },
  "products": { "view": "Consulter les articles", "edit": "Créer et modifier les articles", "delete": "Supprimer les articles" },
  "prices": { "edit": "Modifier les prix et niveaux de prix" },
  "customers": { "edit": "Créer et modifier les clients" },
  "stock": { "view": "Consulter le stock", "adjust": "Corriger le stock", "receive": "Bons de réception" },
  "documents": { "view": "Consulter les documents", "create": "Créer des documents", "validate": "Valider les documents", "cancel": "Annuler les documents" },
  "registers": { "operate": "Ouvrir, fermer et mouvementer une caisse", "manage": "Gérer les caisses et toutes les sessions" },
  "journal": { "view": "Journal des ventes", "activity": "Journal d'activité" },
  "templates": { "edit": "Modifier les modèles d'impression" },
  "users": { "manage": "Gérer les utilisateurs et rôles" },
  "settings": { "edit": "Modifier les paramètres" }
}
```

`src/langs/en/permissions.json`:

```json
{
  "groups": { "pos": "Counter sale", "products": "Products and prices", "customers": "Customers", "stock": "Stock", "documents": "Documents", "registers": "Registers", "journal": "Journal", "admin": "Administration" },
  "pos": { "sell": "Sell at the counter", "discount": "Give discounts", "price_override": "Change a selling price", "refund": "Refund a ticket" },
  "products": { "view": "View products", "edit": "Create and edit products", "delete": "Delete products" },
  "prices": { "edit": "Edit prices and price levels" },
  "customers": { "edit": "Create and edit customers" },
  "stock": { "view": "View stock", "adjust": "Correct stock", "receive": "Goods receipts" },
  "documents": { "view": "View documents", "create": "Create documents", "validate": "Validate documents", "cancel": "Cancel documents" },
  "registers": { "operate": "Open, close and move cash in a register", "manage": "Manage registers and every session" },
  "journal": { "view": "Sales journal", "activity": "Activity log" },
  "templates": { "edit": "Edit print templates" },
  "users": { "manage": "Manage users and roles" },
  "settings": { "edit": "Edit settings" }
}
```

`src/langs/ar/permissions.json`:

```json
{
  "groups": { "pos": "البيع المباشر", "products": "المنتجات والأسعار", "customers": "العملاء", "stock": "المخزون", "documents": "الوثائق", "registers": "الصناديق", "journal": "السجل", "admin": "الإدارة" },
  "pos": { "sell": "البيع المباشر", "discount": "منح التخفيضات", "price_override": "تعديل سعر البيع", "refund": "استرداد تذكرة" },
  "products": { "view": "عرض المنتجات", "edit": "إنشاء المنتجات وتعديلها", "delete": "حذف المنتجات" },
  "prices": { "edit": "تعديل الأسعار ومستوياتها" },
  "customers": { "edit": "إنشاء العملاء وتعديلهم" },
  "stock": { "view": "عرض المخزون", "adjust": "تصحيح المخزون", "receive": "وصولات الاستلام" },
  "documents": { "view": "عرض الوثائق", "create": "إنشاء الوثائق", "validate": "اعتماد الوثائق", "cancel": "إلغاء الوثائق" },
  "registers": { "operate": "فتح الصندوق وإغلاقه وحركات النقد", "manage": "إدارة الصناديق وجميع الجلسات" },
  "journal": { "view": "سجل المبيعات", "activity": "سجل النشاط" },
  "templates": { "edit": "تعديل قوالب الطباعة" },
  "users": { "manage": "إدارة المستخدمين والأدوار" },
  "settings": { "edit": "تعديل الإعدادات" }
}
```

- [ ] **Step 7: Write `scripts/check-langs.mjs`**

```js
// Every language must have every key of the reference language (fr). Extra keys only warn.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const root = 'src/langs';
const reference = 'fr';
const keys = (tree, prefix = '') =>
  Object.entries(tree).flatMap(([key, value]) =>
    typeof value === 'string' || 'other' in value ? [prefix + key] : keys(value, `${prefix}${key}.`));
const read = (path) => JSON.parse(readFileSync(path, 'utf8'));

let failed = false;
const namespaces = readdirSync(join(root, reference)).filter((file) => file.endsWith('.json') && file !== 'language.json');
for (const code of readdirSync(root)) {
  if (code === reference) continue;
  if (!existsSync(join(root, code, 'language.json'))) { console.error(`${code}: language.json missing`); failed = true; }
  for (const file of namespaces) {
    const path = join(root, code, file);
    if (!existsSync(path)) { console.error(`${code}/${file}: missing`); failed = true; continue; }
    const wanted = new Set(keys(read(join(root, reference, file))));
    const present = new Set(keys(read(path)));
    for (const key of wanted) if (!present.has(key)) { console.error(`${code}/${file}: missing ${key}`); failed = true; }
    for (const key of present) if (!wanted.has(key)) console.warn(`${code}/${file}: unused ${key}`);
  }
}
if (failed) process.exit(1);
console.log('langs: ok');
```

- [ ] **Step 8: Write the token contract and the two themes**

`src/styles/base.css`. The `:root` block below is the token contract: a theme must set every one of these 20 tokens.

```css
:root {
  --bg: #f4f5f7;
  --surface: #ffffff;
  --surface-2: #eef0f3;
  --border: #d5d9e0;
  --text: #1d2430;
  --text-muted: #5f6b7a;
  --primary: #1f6feb;
  --primary-text: #ffffff;
  --accent: #f59e0b;
  --success: #15803d;
  --warning: #b45309;
  --danger: #c62828;
  --focus: #93c5fd;
  --nav-bg: #1d2430;
  --nav-text: #e6e9ee;
  --nav-active: #1f6feb;
  --radius: 8px;
  --shadow: 0 1px 3px rgb(0 0 0 / 0.12);
  --font: 'Segoe UI', system-ui, sans-serif;
  --font-size: 15px;
}

*, *::before, *::after { box-sizing: border-box; }
html, body { margin: 0; height: 100%; }
body { background: var(--bg); color: var(--text); font: var(--font-size) / 1.45 var(--font); }
#app { height: 100%; }
h1, h2, h3 { margin: 0 0 0.5em; line-height: 1.2; }
:focus-visible { outline: 3px solid var(--focus); outline-offset: 1px; }
.num { font-variant-numeric: tabular-nums; text-align: end; }
.muted { color: var(--text-muted); }
```

`src/styles/components.css` (tokens only):

```css
.btn { display: inline-flex; align-items: center; gap: 0.4em; padding: 0.45em 0.9em; border: 1px solid var(--border);
  border-radius: var(--radius); background: var(--surface); color: var(--text); font: inherit; cursor: pointer; min-height: 38px; }
.btn:hover { background: var(--surface-2); }
.btn:disabled { opacity: 0.5; cursor: default; }
.btn-primary { background: var(--primary); border-color: var(--primary); color: var(--primary-text); }
.btn-primary:hover { background: var(--primary); filter: brightness(1.08); }
.btn-danger { color: var(--danger); border-color: var(--danger); }
.btn-big { min-height: 56px; font-size: 1.15em; }
.input, select.input, textarea.input { width: 100%; padding: 0.45em 0.6em; border: 1px solid var(--border); border-radius: var(--radius);
  background: var(--surface); color: var(--text); font: inherit; min-height: 38px; }
.field { display: grid; gap: 0.25em; margin-bottom: 0.75em; }
.field > span { font-size: 0.9em; color: var(--text-muted); }
.form-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 0 1em; }
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); padding: 1em; }
.toolbar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5em; margin-bottom: 0.75em; }
.toolbar .grow { flex: 1; }
.table { width: 100%; border-collapse: collapse; background: var(--surface); }
.table th, .table td { padding: 0.45em 0.6em; border-bottom: 1px solid var(--border); text-align: start; }
.table th { background: var(--surface-2); font-weight: 600; position: sticky; top: 0; }
.table tr.selected td { background: var(--surface-2); }
.table tbody tr:hover td { background: var(--surface-2); cursor: pointer; }
.badge { display: inline-block; padding: 0.1em 0.5em; border-radius: 999px; font-size: 0.8em; border: 1px solid currentColor; }
.badge.success { color: var(--success); }
.badge.warning { color: var(--warning); }
.badge.danger { color: var(--danger); }
.error-text { color: var(--danger); }
.screen { padding: 1em 1.25em; height: 100%; overflow: auto; }
```

`src/themes/clair/theme.json`:

```json
{ "id": "clair", "name": { "fr": "Clair", "en": "Light", "ar": "فاتح" }, "mode": "light", "swatch": ["#f4f5f7", "#1d2430", "#1f6feb", "#f59e0b"] }
```

`src/themes/clair/theme.css`:

```css
:root[data-theme='clair'] {
  --bg: #f4f5f7; --surface: #ffffff; --surface-2: #eef0f3; --border: #d5d9e0;
  --text: #1d2430; --text-muted: #5f6b7a; --primary: #1f6feb; --primary-text: #ffffff; --accent: #f59e0b;
  --success: #15803d; --warning: #b45309; --danger: #c62828; --focus: #93c5fd;
  --nav-bg: #1d2430; --nav-text: #e6e9ee; --nav-active: #1f6feb;
  --radius: 8px; --shadow: 0 1px 3px rgb(0 0 0 / 0.12); --font: 'Segoe UI', system-ui, sans-serif; --font-size: 15px;
}
```

`src/themes/nuit/theme.json`:

```json
{ "id": "nuit", "name": { "fr": "Nuit", "en": "Night", "ar": "ليلي" }, "mode": "dark", "swatch": ["#12161c", "#e6e9ee", "#4c8dff", "#fbbf24"] }
```

`src/themes/nuit/theme.css`:

```css
:root[data-theme='nuit'] {
  --bg: #12161c; --surface: #1a2028; --surface-2: #232b35; --border: #333d4a;
  --text: #e6e9ee; --text-muted: #9aa5b4; --primary: #4c8dff; --primary-text: #0b1220; --accent: #fbbf24;
  --success: #4ade80; --warning: #fbbf24; --danger: #f87171; --focus: #2563eb;
  --nav-bg: #0b0f14; --nav-text: #cfd6df; --nav-active: #4c8dff;
  --radius: 8px; --shadow: 0 1px 3px rgb(0 0 0 / 0.5); --font: 'Segoe UI', system-ui, sans-serif; --font-size: 15px;
}
```

- [ ] **Step 9: Write `src/lib/themes.svelte.ts`**

```ts
// Themes: one folder per theme in src/themes (theme.json + theme.css that sets every token of styles/base.css on
// :root[data-theme='<id>']). Dropping a folder in is enough: both files are discovered here.
export type ThemeMeta = { id: string; name: Record<string, string>; mode: 'light' | 'dark'; swatch: string[] };

const metas = import.meta.glob<ThemeMeta>('../themes/*/theme.json', { eager: true, import: 'default' });
import.meta.glob('../themes/*/theme.css', { eager: true });

export const THEMES: ThemeMeta[] = Object.values(metas).sort((a, b) => a.id.localeCompare(b.id));
const STORAGE = 'stockeasy-theme';

export const themeState = $state({ id: 'clair' });

export function themeName(theme: ThemeMeta, code: string): string {
  return theme.name[code] ?? theme.name.fr ?? theme.id;
}

export function applyTheme(id: string): void {
  const theme = THEMES.find((item) => item.id === id) ?? THEMES[0];
  document.documentElement.dataset.theme = theme.id;
  document.documentElement.style.colorScheme = theme.mode;
  themeState.id = theme.id;
  localStorage.setItem(STORAGE, theme.id);
}

export function restoreTheme(): void {
  const dark = globalThis.matchMedia?.('(prefers-color-scheme: dark)').matches;
  applyTheme(localStorage.getItem(STORAGE) ?? (dark ? 'nuit' : 'clair'));
}
```

- [ ] **Step 10: Write `scripts/check-themes.mjs`**

```js
// 1. Every theme sets every token of the :root block of src/styles/base.css and names itself in French.
// 2. No hex colour in components: <style> blocks of src/screens and src/lib, and src/styles/components.css.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

let failed = false;
const tokensOf = (css) => new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map((match) => match[1]));
const base = readFileSync('src/styles/base.css', 'utf8');
const contract = tokensOf(base.slice(base.indexOf(':root'), base.indexOf('}') + 1));

for (const id of readdirSync('src/themes')) {
  const folder = join('src/themes', id);
  for (const file of ['theme.json', 'theme.css']) {
    if (!existsSync(join(folder, file))) { console.error(`theme ${id}: ${file} missing`); failed = true; }
  }
  if (failed) continue;
  const meta = JSON.parse(readFileSync(join(folder, 'theme.json'), 'utf8'));
  if (meta.id !== id) { console.error(`theme ${id}: theme.json id is "${meta.id}"`); failed = true; }
  if (!meta.name?.fr) { console.error(`theme ${id}: name.fr missing`); failed = true; }
  const css = readFileSync(join(folder, 'theme.css'), 'utf8');
  if (!css.includes(`[data-theme='${id}']`)) { console.error(`theme ${id}: selector :root[data-theme='${id}'] missing`); failed = true; }
  const defined = tokensOf(css);
  for (const token of contract) if (!defined.has(token)) { console.error(`theme ${id}: ${token} missing`); failed = true; }
}

const hex = /#[0-9a-fA-F]{3,8}\b/;
const walk = (folder) => readdirSync(folder, { withFileTypes: true }).flatMap((entry) =>
  entry.isDirectory() ? walk(join(folder, entry.name)) : [join(folder, entry.name)]);
const styleOf = (path) => {
  const text = readFileSync(path, 'utf8');
  if (path.endsWith('.css')) return text;
  return [...text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((match) => match[1]).join('\n');
};
const checked = [...walk('src/screens'), ...walk('src/lib')].filter((path) => path.endsWith('.svelte'));
checked.push('src/styles/components.css');
for (const path of checked) {
  const found = styleOf(path).match(hex);
  if (found) { console.error(`${path}: hex colour ${found[0]}; use a theme token`); failed = true; }
}
if (failed) process.exit(1);
console.log(`themes: ok (${contract.size} tokens)`);
```

`src/screens` does not exist yet. Create it with a `.gitkeep` so the walk works: `New-Item -ItemType Directory src/screens; New-Item src/screens/.gitkeep`.

Change the `check` script in `package.json`:

```json
"check": "svelte-check --tsconfig ./tsconfig.json && node scripts/check-langs.mjs && node scripts/check-themes.mjs",
```

- [ ] **Step 11: Write `src/lib/session.svelte.ts` and `src/lib/router.svelte.ts`**

`src/lib/session.svelte.ts`:

```ts
import { execute } from './api';
import { setLanguage } from './i18n.svelte';

export type Permission =
  | 'pos.sell' | 'pos.discount' | 'pos.price_override' | 'pos.refund'
  | 'products.view' | 'products.edit' | 'products.delete' | 'prices.edit'
  | 'customers.edit'
  | 'stock.view' | 'stock.adjust' | 'stock.receive'
  | 'documents.view' | 'documents.create' | 'documents.validate' | 'documents.cancel'
  | 'registers.operate' | 'registers.manage'
  | 'journal.view' | 'journal.activity'
  | 'templates.edit' | 'users.manage' | 'settings.edit';

/** The same list as src-tauri/src/permissions.rs PERMISSIONS, grouped for the role editor. */
export const PERMISSION_GROUPS: { group: 'pos' | 'products' | 'customers' | 'stock' | 'documents' | 'registers' | 'journal' | 'admin'; permissions: Permission[] }[] = [
  { group: 'pos', permissions: ['pos.sell', 'pos.discount', 'pos.price_override', 'pos.refund'] },
  { group: 'registers', permissions: ['registers.operate', 'registers.manage'] },
  { group: 'products', permissions: ['products.view', 'products.edit', 'products.delete', 'prices.edit'] },
  { group: 'customers', permissions: ['customers.edit'] },
  { group: 'stock', permissions: ['stock.view', 'stock.adjust', 'stock.receive'] },
  { group: 'documents', permissions: ['documents.view', 'documents.create', 'documents.validate', 'documents.cancel'] },
  { group: 'journal', permissions: ['journal.view', 'journal.activity'] },
  { group: 'admin', permissions: ['templates.edit', 'users.manage', 'settings.edit'] },
];

export type Session = {
  userId: number; username: string; displayName: string; isAdmin: boolean; roleId: number;
  permissions: Permission[]; language: string | null;
};

export const auth = $state<{ session: Session | null }>({ session: null });

/** For hiding what the backend forbids anyway. Never the only check. */
export function can(permission: Permission): boolean {
  const session = auth.session;
  return !!session && (session.isAdmin || session.permissions.includes(permission));
}

export function canAny(permissions: Permission[]): boolean {
  return permissions.some(can);
}

export async function refreshSession(): Promise<void> {
  auth.session = await execute<Session | null>('session');
}

export async function login(username: string, password: string): Promise<void> {
  const session = await execute<Session>('login', { username, password });
  if (session.language) setLanguage(session.language);
  auth.session = session;
}

export async function logout(): Promise<void> {
  await execute('logout');
  auth.session = null;
}
```

`src/lib/router.svelte.ts`:

```ts
export type Route =
  | 'pos' | 'registers' | 'products' | 'customers' | 'stock' | 'documents'
  | 'journal' | 'templates' | 'users' | 'settings' | 'preferences';

export const router = $state<{ route: Route; params: Record<string, unknown> }>({ route: 'preferences', params: {} });

export function go(route: Route, params: Record<string, unknown> = {}): void {
  router.route = route;
  router.params = params;
}
```

- [ ] **Step 12: Write the UI primitives**

`src/lib/ui/toast.svelte.ts`:

```ts
import { describe } from '../errors';

export type Toast = { id: number; kind: 'info' | 'success' | 'error'; text: string };
export const toasts = $state<Toast[]>([]);
let next = 1;

export function toast(text: string, kind: Toast['kind'] = 'info'): void {
  const id = next++;
  toasts.push({ id, kind, text });
  setTimeout(() => {
    const index = toasts.findIndex((item) => item.id === id);
    if (index >= 0) toasts.splice(index, 1);
  }, kind === 'error' ? 6000 : 3000);
}

export function toastError(problem: unknown): void {
  toast(describe(problem), 'error');
}
```

`src/lib/ui/Toast.svelte`:

```svelte
<script lang="ts">
  import { toasts } from './toast.svelte';
</script>

<div class="toasts" role="status" aria-live="polite">
  {#each toasts as item (item.id)}
    <div class="toast {item.kind}">{item.text}</div>
  {/each}
</div>

<style>
  .toasts { position: fixed; inset-block-end: 1em; inset-inline-end: 1em; display: grid; gap: 0.5em; z-index: 1000; }
  .toast { background: var(--surface); color: var(--text); border: 1px solid var(--border); border-inline-start: 4px solid var(--primary);
    border-radius: var(--radius); box-shadow: var(--shadow); padding: 0.6em 1em; max-width: 420px; }
  .toast.success { border-inline-start-color: var(--success); }
  .toast.error { border-inline-start-color: var(--danger); }
</style>
```

`src/lib/ui/Dialog.svelte`:

```svelte
<script lang="ts">
  import type { Snippet } from 'svelte';

  let { open = $bindable(false), title, children, footer, wide = false, onclose }: {
    open?: boolean; title: string; children: Snippet; footer?: Snippet; wide?: boolean; onclose?: () => void;
  } = $props();
  let element: HTMLDialogElement;

  $effect(() => {
    if (open && !element.open) element.showModal();
    else if (!open && element.open) element.close();
  });
</script>

<dialog bind:this={element} class:wide onclose={() => { open = false; onclose?.(); }}>
  <header><h2>{title}</h2></header>
  <div class="body">{@render children()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
</dialog>

<style>
  dialog { border: 1px solid var(--border); border-radius: var(--radius); background: var(--surface); color: var(--text);
    box-shadow: var(--shadow); padding: 0; width: min(520px, 92vw); }
  dialog.wide { width: min(960px, 96vw); }
  dialog::backdrop { background: rgb(0 0 0 / 0.4); }
  header { padding: 1em 1.25em 0; }
  .body { padding: 0.5em 1.25em 1em; max-height: 70vh; overflow: auto; }
  footer { display: flex; justify-content: flex-end; gap: 0.5em; padding: 0.75em 1.25em; border-top: 1px solid var(--border); }
</style>
```

`src/lib/ui/MoneyInput.svelte`:

```svelte
<script lang="ts">
  import { formatPlain, parseAmount } from '../money';

  let { value = $bindable(0), decimals = 2, disabled = false, autofocus = false, id }: {
    value?: number; decimals?: number; disabled?: boolean; autofocus?: boolean; id?: string;
  } = $props();
  let text = $state('');
  let editing = false;

  $effect(() => {
    const current = formatPlain(value, decimals);
    if (!editing) text = current;
  });

  function commit(): void {
    const parsed = parseAmount(text, decimals);
    if (parsed !== null) value = parsed;
    text = formatPlain(value, decimals);
  }
</script>

<!-- svelte-ignore a11y_autofocus -->
<input class="input num" inputmode="decimal" {id} {disabled} {autofocus} bind:value={text}
  onfocus={(event) => { editing = true; event.currentTarget.select(); }}
  onblur={() => { editing = false; commit(); }}
  onkeydown={(event) => { if (event.key === 'Enter') commit(); }} />
```

`src/lib/ui/QtyInput.svelte`:

```svelte
<script lang="ts">
  import MoneyInput from './MoneyInput.svelte';

  /** A quantity in thousandths, typed as a decimal number with up to 3 decimals. */
  let { value = $bindable(1000), disabled = false, autofocus = false, id }: {
    value?: number; disabled?: boolean; autofocus?: boolean; id?: string;
  } = $props();
</script>

<MoneyInput bind:value decimals={3} {disabled} {autofocus} {id} />
```

- [ ] **Step 13: Run the checks**

Run: `npm test` → PASS.
Run: `npm run check` → `svelte-check found 0 errors`, `langs: ok`, `themes: ok (20 tokens)`.

- [ ] **Step 14: Commit**

```powershell
git add -A
git commit -m "feat: frontend foundation (api, money, i18n, themes, session, ui)"
```

### Task 5: Setup, login, the shell and preferences

**Files:**
- Create: `src/screens/Setup.svelte`, `src/screens/Login.svelte`, `src/screens/Shell.svelte`, `src/screens/Preferences.svelte`
- Modify: `src/App.svelte` (replace it)

**Interfaces:**
- Consumes: everything Task 4 produces; the commands `setup_status`, `create_first_admin`, `login`, `session`, `logout`, `change_own_password` and `set_own_language` (Task 3).
- Produces: `Shell.svelte` exports nothing. Later tasks register their screen in the `SCREENS` map of `Shell.svelte`:

```ts
const SCREENS: Partial<Record<Route, Component>> = { preferences: Preferences };
```

- [ ] **Step 1: Replace `src/App.svelte`**

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import './styles/base.css';
  import './styles/components.css';
  import { execute } from './lib/api';
  import { t, restoreLanguage } from './lib/i18n.svelte';
  import { restoreTheme } from './lib/themes.svelte';
  import { auth, refreshSession } from './lib/session.svelte';
  import Toast from './lib/ui/Toast.svelte';
  import Setup from './screens/Setup.svelte';
  import Login from './screens/Login.svelte';
  import Shell from './screens/Shell.svelte';

  restoreLanguage();
  restoreTheme();
  let phase = $state<'loading' | 'setup' | 'ready'>('loading');

  onMount(async () => {
    const status = await execute<{ needsAdmin: boolean }>('setup_status');
    if (status.needsAdmin) { phase = 'setup'; return; }
    await refreshSession();
    phase = 'ready';
  });
</script>

{#if phase === 'loading'}
  <p class="screen muted">{t('common.states.loading')}</p>
{:else if phase === 'setup'}
  <Setup ondone={() => (phase = 'ready')} />
{:else if !auth.session}
  <Login />
{:else}
  <Shell />
{/if}
<Toast />
```

- [ ] **Step 2: Write `src/screens/Setup.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../lib/api';
  import { describe } from '../lib/errors';
  import { i18n, LANGUAGES, setLanguage, t } from '../lib/i18n.svelte';
  import { login } from '../lib/session.svelte';

  let { ondone }: { ondone: () => void } = $props();
  let username = $state('admin');
  let displayName = $state('');
  let password = $state('');
  let confirm = $state('');
  let problem = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    problem = '';
    if (password !== confirm) { problem = t('auth.setup.mismatch'); return; }
    busy = true;
    try {
      await execute('create_first_admin', {
        username, displayName, password, language: i18n.code,
        adminRole: t('auth.setup.defaults.adminRole'), cashierRole: t('auth.setup.defaults.cashierRole'),
        priceLevels: [t('auth.setup.defaults.retail'), t('auth.setup.defaults.wholesale')],
        registerName: t('auth.setup.defaults.register'),
      });
      await login(username, password);
      ondone();
    } catch (failure) {
      problem = describe(failure);
    } finally {
      busy = false;
    }
  }
</script>

<main class="center">
  <form class="card" onsubmit={submit}>
    <h1>{t('auth.setup.title')}</h1>
    <p class="muted">{t('auth.setup.intro')}</p>
    <label class="field"><span>{t('common.labels.language')}</span>
      <select class="input" value={i18n.code} onchange={(event) => setLanguage(event.currentTarget.value)}>
        {#each LANGUAGES as item (item.code)}<option value={item.code}>{item.nativeName}</option>{/each}
      </select>
    </label>
    <label class="field"><span>{t('auth.setup.username')}</span><input class="input" bind:value={username} required /></label>
    <label class="field"><span>{t('auth.setup.displayName')}</span><input class="input" bind:value={displayName} required /></label>
    <label class="field"><span>{t('auth.setup.password')}</span><input class="input" type="password" bind:value={password} required minlength="4" /></label>
    <label class="field"><span>{t('auth.setup.confirm')}</span><input class="input" type="password" bind:value={confirm} required /></label>
    {#if problem}<p class="error-text">{problem}</p>{/if}
    <button class="btn btn-primary btn-big" disabled={busy}>{t('auth.setup.submit')}</button>
  </form>
</main>

<style>
  .center { min-height: 100%; display: grid; place-items: center; padding: 2em; }
  form { width: min(440px, 100%); }
  button { width: 100%; justify-content: center; }
</style>
```

- [ ] **Step 3: Write `src/screens/Login.svelte`**

```svelte
<script lang="ts">
  import { describe } from '../lib/errors';
  import { i18n, LANGUAGES, setLanguage, t } from '../lib/i18n.svelte';
  import { login } from '../lib/session.svelte';

  let username = $state(localStorage.getItem('stockeasy-last-user') ?? '');
  let password = $state('');
  let problem = $state('');
  let busy = $state(false);

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    busy = true;
    problem = '';
    try {
      await login(username, password);
      localStorage.setItem('stockeasy-last-user', username);
    } catch (failure) {
      problem = describe(failure);
      password = '';
    } finally {
      busy = false;
    }
  }
</script>

<main class="center">
  <form class="card" onsubmit={submit}>
    <h1>{t('common.appName')}</h1>
    <h2 class="muted">{t('auth.login.title')}</h2>
    <!-- svelte-ignore a11y_autofocus -->
    <label class="field"><span>{t('auth.login.username')}</span><input class="input" bind:value={username} required autofocus={!username} /></label>
    <!-- svelte-ignore a11y_autofocus -->
    <label class="field"><span>{t('auth.login.password')}</span><input class="input" type="password" bind:value={password} autofocus={!!username} /></label>
    {#if problem}<p class="error-text">{problem}</p>{/if}
    <button class="btn btn-primary btn-big" disabled={busy}>{t('auth.login.submit')}</button>
    <select class="input language" value={i18n.code} onchange={(event) => setLanguage(event.currentTarget.value)} aria-label={t('common.labels.language')}>
      {#each LANGUAGES as item (item.code)}<option value={item.code}>{item.nativeName}</option>{/each}
    </select>
  </form>
</main>

<style>
  .center { min-height: 100%; display: grid; place-items: center; padding: 2em; }
  form { width: min(380px, 100%); }
  button { width: 100%; justify-content: center; margin-bottom: 1em; }
</style>
```

- [ ] **Step 4: Write `src/screens/Shell.svelte`**

```svelte
<script lang="ts">
  import type { Component } from 'svelte';
  import { BookOpen, Boxes, FileText, LayoutTemplate, LogOut, Package, Settings, ShieldCheck, ShoppingCart, UserCog, Users, Wallet } from 'lucide-svelte';
  import { t, type Key } from '../lib/i18n.svelte';
  import { go, router, type Route } from '../lib/router.svelte';
  import { auth, canAny, logout, type Permission } from '../lib/session.svelte';
  import Preferences from './Preferences.svelte';

  type Item = { route: Route; icon: typeof ShoppingCart; need: Permission[] };
  const NAV: Item[] = [
    { route: 'pos', icon: ShoppingCart, need: ['pos.sell'] },
    { route: 'registers', icon: Wallet, need: ['registers.operate', 'registers.manage'] },
    { route: 'products', icon: Package, need: ['products.view'] },
    { route: 'customers', icon: Users, need: ['customers.edit', 'documents.create', 'pos.sell'] },
    { route: 'stock', icon: Boxes, need: ['stock.view'] },
    { route: 'documents', icon: FileText, need: ['documents.view'] },
    { route: 'journal', icon: BookOpen, need: ['journal.view', 'journal.activity'] },
    { route: 'templates', icon: LayoutTemplate, need: ['templates.edit'] },
    { route: 'users', icon: ShieldCheck, need: ['users.manage'] },
    { route: 'settings', icon: Settings, need: ['settings.edit'] },
  ];
  // Each screen task adds its entry here.
  const SCREENS: Partial<Record<Route, Component>> = { preferences: Preferences };

  const allowed = $derived(NAV.filter((item) => canAny(item.need)));
  const Screen = $derived(SCREENS[router.route]);

  $effect(() => {
    if (router.route !== 'preferences' && !allowed.some((item) => item.route === router.route)) go(allowed[0]?.route ?? 'preferences');
  });
</script>

<div class="shell">
  <nav>
    <div class="brand">{t('common.appName')}</div>
    {#each allowed as item (item.route)}
      <button class:active={router.route === item.route} onclick={() => go(item.route)}>
        <item.icon size={20} /><span>{t(`nav.${item.route}` as Key)}</span>
      </button>
    {/each}
    <div class="spacer"></div>
    <button class:active={router.route === 'preferences'} onclick={() => go('preferences')}>
      <UserCog size={20} /><span>{auth.session?.displayName}</span>
    </button>
    <button onclick={logout}><LogOut size={20} /><span>{t('nav.logout')}</span></button>
  </nav>
  <main>
    {#if Screen}
      <Screen />
    {:else}
      <p class="screen muted">{t('common.states.comingSoon')}</p>
    {/if}
  </main>
</div>

<style>
  .shell { display: grid; grid-template-columns: 220px 1fr; height: 100%; }
  nav { background: var(--nav-bg); color: var(--nav-text); display: flex; flex-direction: column; padding: 0.75em 0.5em; gap: 2px; }
  .brand { font-weight: 700; font-size: 1.2em; padding: 0.25em 0.75em 0.75em; }
  nav button { display: flex; align-items: center; gap: 0.75em; padding: 0.6em 0.75em; border: 0; border-radius: var(--radius);
    background: transparent; color: inherit; font: inherit; cursor: pointer; text-align: start; }
  nav button:hover { background: var(--surface-2); color: var(--text); }
  nav button.active { background: var(--nav-active); color: var(--primary-text); }
  .spacer { flex: 1; }
  main { overflow: hidden; }
</style>
```

- [ ] **Step 5: Write `src/screens/Preferences.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../lib/api';
  import { i18n, LANGUAGES, setLanguage, t } from '../lib/i18n.svelte';
  import { applyTheme, THEMES, themeName, themeState } from '../lib/themes.svelte';
  import { toast, toastError } from '../lib/ui/toast.svelte';

  let current = $state('');
  let next = $state('');
  let confirm = $state('');

  async function chooseLanguage(code: string): Promise<void> {
    setLanguage(code);
    try { await execute('set_own_language', { language: code }); } catch (failure) { toastError(failure); }
  }

  async function changePassword(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (next !== confirm) { toast(t('auth.setup.mismatch'), 'error'); return; }
    try {
      await execute('change_own_password', { current, next });
      current = next = confirm = '';
      toast(t('auth.password.done'), 'success');
    } catch (failure) { toastError(failure); }
  }
</script>

<section class="screen">
  <h1>{t('auth.preferences.title')}</h1>
  <div class="grid">
    <div class="card">
      <label class="field"><span>{t('common.labels.language')}</span>
        <select class="input" value={i18n.code} onchange={(event) => chooseLanguage(event.currentTarget.value)}>
          {#each LANGUAGES as item (item.code)}<option value={item.code}>{item.nativeName}</option>{/each}
        </select>
      </label>
      <h3>{t('auth.preferences.themes')}</h3>
      <div class="themes">
        {#each THEMES as theme (theme.id)}
          <button class="theme" class:chosen={themeState.id === theme.id} onclick={() => applyTheme(theme.id)}>
            <span class="swatch">{#each theme.swatch as colour}<i style:background={colour}></i>{/each}</span>
            {themeName(theme, i18n.code)}
          </button>
        {/each}
      </div>
    </div>
    <form class="card" onsubmit={changePassword}>
      <h3>{t('auth.password.title')}</h3>
      <label class="field"><span>{t('auth.password.current')}</span><input class="input" type="password" bind:value={current} required /></label>
      <label class="field"><span>{t('auth.password.next')}</span><input class="input" type="password" bind:value={next} required minlength="4" /></label>
      <label class="field"><span>{t('auth.password.confirm')}</span><input class="input" type="password" bind:value={confirm} required /></label>
      <button class="btn btn-primary">{t('common.actions.save')}</button>
    </form>
  </div>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 1em; align-items: start; }
  .themes { display: flex; flex-wrap: wrap; gap: 0.5em; }
  .theme { display: grid; gap: 0.4em; padding: 0.5em; border: 2px solid var(--border); border-radius: var(--radius);
    background: var(--surface); color: var(--text); font: inherit; cursor: pointer; }
  .theme.chosen { border-color: var(--primary); }
  .swatch { display: flex; }
  .swatch i { width: 24px; height: 24px; }
</style>
```

The swatch colours are theme **data** passed through `style:background`, not hex values in a `<style>` block, so `check-themes` accepts them.

- [ ] **Step 6: Check and try it**

Run: `npm run check` → 0 errors, langs ok, themes ok.

Run `npm run tauri dev` and check:
1. On the first run the setup form appears. Switching the language to العربية turns the page right-to-left.
2. Submitting with different passwords shows "Les mots de passe ne correspondent pas."
3. Submitting a valid form opens the shell with every navigation item, because the admin has every permission.
4. Preferences: changing the theme to "Nuit" restyles the whole app, and the choice survives a restart. Changing the password works, and a wrong current password shows the translated error.
5. Logging out shows the login form, and a wrong password shows "Nom d'utilisateur ou mot de passe incorrect."

- [ ] **Step 7: Commit**

```powershell
git add -A
git commit -m "feat: setup, login, shell and preferences"
```


---

## Phase 3 — Settings, catalog, customers

### Task 6: Settings (backend, store and screen)

**Files:**
- Create: `src-tauri/src/commands/settings.rs`, `src/lib/settings.svelte.ts`, `src/screens/Settings.svelte`, `src/langs/{fr,en,ar}/settings.json`
- Modify: `src-tauri/src/commands/mod.rs`, `src-tauri/src/dispatch.rs`, `src/lib/i18n.svelte.ts` (add `settings` to `Reference`), `src/screens/Shell.svelte` (load settings, register the screen)

**Interfaces:**
- Produces (Rust):
  - `commands::{id_of(&Value, field) -> AppResult<i64>, text_of(&Value, field) -> String, page(&Value) -> (limit, offset), today() -> String}`
  - `settings::{DEFAULTS, get(&Connection, key) -> AppResult<String>, get_settings, save_settings}`
- Produces (TS): `settings.values`, `loadSettings()`, `setting(key)`, `currency()`, `money(minor)`, `qty(milli)`, `rate(bp)`
- Setting keys (final list): `company.name`, `company.address`, `company.phone`, `company.email`, `company.taxId`, `company.rc`, `company.logo`, `currency.code`, `currency.decimals`, `currency.majorName`, `currency.minorName`, `stock.allowNegative`, `pos.autoPrint`, `registers.blindClose`, `documents.language`, `numbering.ticket.prefix`, `numbering.delivery.prefix`, `numbering.invoice.prefix`, `numbering.credit.prefix`, `numbering.receipt.prefix`

- [ ] **Step 1: Add the shared payload helpers** to `src-tauri/src/commands/mod.rs`

```rust
pub mod activity;
pub mod settings;
pub mod users;

use crate::error::{AppError, AppResult};
use serde_json::Value;

pub fn id_of(payload: &Value, field: &str) -> AppResult<i64> {
    payload.get(field).and_then(Value::as_i64).ok_or_else(|| AppError::invalid("errors.badPayload"))
}

pub fn text_of(payload: &Value, field: &str) -> String {
    payload.get(field).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// `limit` (1–500, default 50) and `offset` (default 0) of a list request.
pub fn page(payload: &Value) -> (i64, i64) {
    let limit = payload.get("limit").and_then(Value::as_i64).unwrap_or(50).clamp(1, 500);
    let offset = payload.get("offset").and_then(Value::as_i64).unwrap_or(0).max(0);
    (limit, offset)
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
```

- [ ] **Step 2: Write the failing tests and `src-tauri/src/commands/settings.rs`**

```rust
use crate::commands::activity::log;
use crate::error::{AppError, AppResult};
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};

/// Every setting and its default. A key outside this list is refused.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("company.name", ""), ("company.address", ""), ("company.phone", ""), ("company.email", ""),
    ("company.taxId", ""), ("company.rc", ""), ("company.logo", ""),
    ("currency.code", "DA"), ("currency.decimals", "2"), ("currency.majorName", "dinars"), ("currency.minorName", "centimes"),
    ("stock.allowNegative", "1"), ("pos.autoPrint", "1"), ("registers.blindClose", "1"), ("documents.language", "fr"),
    ("numbering.ticket.prefix", "TK"), ("numbering.delivery.prefix", "BL"), ("numbering.invoice.prefix", "FA"),
    ("numbering.credit.prefix", "AV"), ("numbering.receipt.prefix", "BR"),
];

const LOGO_LIMIT: usize = 700_000; // a data URL of about 512 KB

fn default_of(key: &str) -> AppResult<&'static str> {
    DEFAULTS.iter().find(|(name, _)| *name == key).map(|(_, value)| *value)
        .ok_or_else(|| AppError::invalid_with("errors.settings.unknownKey", json!({ "key": key })))
}

pub fn get(conn: &Connection, key: &str) -> AppResult<String> {
    let default = default_of(key)?;
    let stored: Option<String> = conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0)).optional()?;
    Ok(stored.unwrap_or_else(|| default.to_string()))
}

pub fn get_settings(conn: &Connection) -> AppResult<Value> {
    let mut values = Map::new();
    for (key, default) in DEFAULTS {
        values.insert(key.to_string(), json!(default));
    }
    let mut statement = conn.prepare("SELECT key, value FROM settings")?;
    for row in statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))? {
        let (key, value) = row?;
        if values.contains_key(&key) { values.insert(key, json!(value)); }
    }
    Ok(Value::Object(values))
}

pub fn save_settings(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let values = payload.get("values").and_then(Value::as_object).ok_or_else(|| AppError::invalid("errors.badPayload"))?;
    let tx = conn.transaction()?;
    for (key, value) in values {
        default_of(key)?;
        let text = value.as_str().ok_or_else(|| AppError::invalid("errors.badPayload"))?;
        if key == "company.logo" && text.len() > LOGO_LIMIT { return Err(AppError::invalid("errors.settings.logoTooLarge")); }
        if key == "currency.decimals" && !matches!(text, "0" | "1" | "2" | "3") { return Err(AppError::invalid("errors.badPayload")); }
        tx.execute("INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, text])?;
    }
    let keys: Vec<&str> = values.keys().map(String::as_str).collect();
    log(&tx, Some(me.user_id), "settings.save", "settings", None, &keys.join(","))?;
    tx.commit()?;
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn defaults_then_saved_values() {
        let state = admin_state();
        assert_eq!(call(&state, "get_settings", json!({}))["currency.code"], "DA");
        call(&state, "save_settings", json!({ "values": { "company.name": "Boutique Alpha", "currency.code": "DZD" } }));
        let values = call(&state, "get_settings", json!({}));
        assert_eq!((values["company.name"].as_str(), values["currency.code"].as_str()), (Some("Boutique Alpha"), Some("DZD")));
    }

    #[test]
    fn unknown_keys_and_bad_decimals_are_refused() {
        let state = admin_state();
        assert_eq!(fail(&state, "save_settings", json!({ "values": { "nope": "1" } })).message, "errors.settings.unknownKey");
        assert_eq!(fail(&state, "save_settings", json!({ "values": { "currency.decimals": "7" } })).message, "errors.badPayload");
    }

    #[test]
    fn a_cashier_reads_but_cannot_save() {
        let state = admin_state();
        login_as_cashier(&state);
        call(&state, "get_settings", json!({}));
        assert_eq!(fail(&state, "save_settings", json!({ "values": {} })).message, "settings.edit");
    }
}
```

- [ ] **Step 3: Add the arms to `dispatch.rs`**

Change the `use` line to `use crate::commands::{activity, settings, users};` and add, before the `_` arm:

```rust
        "get_settings" => settings::get_settings(conn),
        "save_settings" => settings::save_settings(conn, me()?, payload),
```

Run: `npm run test:rust` → PASS, 18 tests.

- [ ] **Step 4: Write `src/lib/settings.svelte.ts`**

```ts
import { execute } from './api';
import { language } from './i18n.svelte';
import { formatMoney, formatQty, formatRate, type Currency } from './money';

export const settings = $state<{ values: Record<string, string> }>({ values: {} });

export async function loadSettings(): Promise<void> {
  settings.values = await execute<Record<string, string>>('get_settings');
}

export function setting(key: string): string {
  return settings.values[key] ?? '';
}

export function currency(): Currency {
  return { code: settings.values['currency.code'] ?? 'DA', decimals: Number(settings.values['currency.decimals'] ?? 2) };
}

export const money = (minor: number): string => formatMoney(minor, currency(), language().locale);
export const qty = (milli: number): string => formatQty(milli, language().locale);
export const rate = (bp: number): string => formatRate(bp, language().locale);
```

- [ ] **Step 5: Write the `settings` language files**

`src/langs/fr/settings.json`:

```json
{
  "title": "Paramètres",
  "sections": { "company": "Société", "currency": "Monnaie", "numbering": "Numérotation", "sales": "Ventes et stock" },
  "company": { "name": "Raison sociale", "address": "Adresse", "phone": "Téléphone", "email": "E-mail", "taxId": "NIF", "rc": "RC", "logo": "Logo", "removeLogo": "Retirer le logo" },
  "currency": { "code": "Symbole", "decimals": "Décimales", "majorName": "Unité (en lettres)", "minorName": "Sous-unité (en lettres)" },
  "numbering": { "ticket": "Tickets", "delivery": "Bons de livraison", "invoice": "Factures", "credit": "Avoirs", "receipt": "Bons de réception", "example": "Exemple : {example}" },
  "sales": { "allowNegative": "Autoriser le stock négatif", "autoPrint": "Imprimer le ticket après chaque vente", "blindClose": "Clôture de caisse à l'aveugle", "documentsLanguage": "Langue des documents imprimés" }
}
```

`src/langs/en/settings.json`:

```json
{
  "title": "Settings",
  "sections": { "company": "Company", "currency": "Currency", "numbering": "Numbering", "sales": "Sales and stock" },
  "company": { "name": "Company name", "address": "Address", "phone": "Phone", "email": "E-mail", "taxId": "Tax ID", "rc": "Trade register", "logo": "Logo", "removeLogo": "Remove the logo" },
  "currency": { "code": "Symbol", "decimals": "Decimals", "majorName": "Unit (in words)", "minorName": "Sub-unit (in words)" },
  "numbering": { "ticket": "Tickets", "delivery": "Delivery notes", "invoice": "Invoices", "credit": "Credit notes", "receipt": "Goods receipts", "example": "Example: {example}" },
  "sales": { "allowNegative": "Allow negative stock", "autoPrint": "Print the ticket after each sale", "blindClose": "Blind register closing", "documentsLanguage": "Language of printed documents" }
}
```

`src/langs/ar/settings.json`:

```json
{
  "title": "الإعدادات",
  "sections": { "company": "الشركة", "currency": "العملة", "numbering": "الترقيم", "sales": "المبيعات والمخزون" },
  "company": { "name": "اسم الشركة", "address": "العنوان", "phone": "الهاتف", "email": "البريد الإلكتروني", "taxId": "الرقم الجبائي", "rc": "السجل التجاري", "logo": "الشعار", "removeLogo": "إزالة الشعار" },
  "currency": { "code": "الرمز", "decimals": "الأرقام العشرية", "majorName": "الوحدة (كتابةً)", "minorName": "الوحدة الفرعية (كتابةً)" },
  "numbering": { "ticket": "التذاكر", "delivery": "وصولات التسليم", "invoice": "الفواتير", "credit": "الإشعارات الدائنة", "receipt": "وصولات الاستلام", "example": "مثال: {example}" },
  "sales": { "allowNegative": "السماح بمخزون سالب", "autoPrint": "طباعة التذكرة بعد كل بيع", "blindClose": "إغلاق الصندوق دون عرض المبلغ المتوقع", "documentsLanguage": "لغة الوثائق المطبوعة" }
}
```

Add `settings: typeof import('../langs/fr/settings.json');` to `Reference` in `src/lib/i18n.svelte.ts`.

- [ ] **Step 6: Write `src/screens/Settings.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../lib/api';
  import { LANGUAGES, t, type Key } from '../lib/i18n.svelte';
  import { loadSettings, settings } from '../lib/settings.svelte';
  import { toast, toastError } from '../lib/ui/toast.svelte';

  let draft = $state<Record<string, string>>({ ...settings.values });
  const company = ['name', 'address', 'phone', 'email', 'taxId', 'rc'] as const;
  const kinds = ['ticket', 'delivery', 'invoice', 'credit', 'receipt'] as const;
  const year = new Date().getFullYear();

  function flag(key: string): boolean { return draft[key] === '1'; }
  function setFlag(key: string, on: boolean): void { draft[key] = on ? '1' : '0'; }

  async function pickLogo(event: Event): Promise<void> {
    const file = (event.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    draft['company.logo'] = await new Promise<string>((resolve) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.readAsDataURL(file);
    });
  }

  async function save(): Promise<void> {
    const changed = Object.fromEntries(Object.entries(draft).filter(([key, value]) => settings.values[key] !== value));
    try {
      await execute('save_settings', { values: changed });
      await loadSettings();
      toast(t('common.states.saved'), 'success');
    } catch (failure) { toastError(failure); }
  }
</script>

<section class="screen">
  <div class="toolbar"><h1 class="grow">{t('settings.title')}</h1><button class="btn btn-primary" onclick={save}>{t('common.actions.save')}</button></div>
  <div class="sections">
    <div class="card">
      <h3>{t('settings.sections.company')}</h3>
      {#each company as field}
        <label class="field"><span>{t(`settings.company.${field}` as Key)}</span><input class="input" bind:value={draft[`company.${field}`]} /></label>
      {/each}
      <div class="field"><span>{t('settings.company.logo')}</span>
        {#if draft['company.logo']}<img src={draft['company.logo']} alt="" class="logo" />
          <button class="btn" onclick={() => (draft['company.logo'] = '')}>{t('settings.company.removeLogo')}</button>{/if}
        <input type="file" accept="image/png,image/jpeg,image/svg+xml" onchange={pickLogo} />
      </div>
    </div>
    <div class="card">
      <h3>{t('settings.sections.currency')}</h3>
      <label class="field"><span>{t('settings.currency.code')}</span><input class="input" bind:value={draft['currency.code']} /></label>
      <label class="field"><span>{t('settings.currency.decimals')}</span>
        <select class="input" bind:value={draft['currency.decimals']}>{#each ['0', '1', '2', '3'] as value}<option>{value}</option>{/each}</select></label>
      <label class="field"><span>{t('settings.currency.majorName')}</span><input class="input" bind:value={draft['currency.majorName']} /></label>
      <label class="field"><span>{t('settings.currency.minorName')}</span><input class="input" bind:value={draft['currency.minorName']} /></label>
      <h3>{t('settings.sections.numbering')}</h3>
      {#each kinds as kind}
        <label class="field"><span>{t(`settings.numbering.${kind}` as Key)} — {t('settings.numbering.example', { example: `${draft[`numbering.${kind}.prefix`]}${year}-00001` })}</span>
          <input class="input" bind:value={draft[`numbering.${kind}.prefix`]} /></label>
      {/each}
    </div>
    <div class="card">
      <h3>{t('settings.sections.sales')}</h3>
      {#each ['stock.allowNegative', 'pos.autoPrint', 'registers.blindClose'] as key}
        <label class="check"><input type="checkbox" checked={flag(key)} onchange={(event) => setFlag(key, event.currentTarget.checked)} />
          {t(({ 'stock.allowNegative': 'settings.sales.allowNegative', 'pos.autoPrint': 'settings.sales.autoPrint', 'registers.blindClose': 'settings.sales.blindClose' } as Record<string, Key>)[key])}</label>
      {/each}
      <label class="field"><span>{t('settings.sales.documentsLanguage')}</span>
        <select class="input" bind:value={draft['documents.language']}>{#each LANGUAGES as item (item.code)}<option value={item.code}>{item.nativeName}</option>{/each}</select></label>
    </div>
  </div>
</section>

<style>
  .sections { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: 1em; align-items: start; }
  .logo { max-height: 80px; max-width: 200px; display: block; margin-bottom: 0.5em; }
  .check { display: flex; gap: 0.5em; align-items: center; margin-bottom: 0.75em; }
</style>
```

- [ ] **Step 7: Load settings in the shell and register the screen**

In `src/screens/Shell.svelte`, add to the `<script>`:

```ts
  import { onMount } from 'svelte';
  import { loadSettings } from '../lib/settings.svelte';
  import { toastError } from '../lib/ui/toast.svelte';
  import SettingsScreen from './Settings.svelte';
  onMount(() => { loadSettings().catch(toastError); });
```

and change the map to `const SCREENS: Partial<Record<Route, Component>> = { preferences: Preferences, settings: SettingsScreen };`.

- [ ] **Step 8: Check and try it**

Run: `npm run check` → 0 errors.
In `npm run tauri dev`: change the company name and the invoice prefix, then save. A toast "Enregistré" appears, and the values survive a restart. A logo over 512 KB shows the translated error.

- [ ] **Step 9: Commit**

```powershell
git add -A
git commit -m "feat: settings"
```

### Task 7: Catalog backend (categories, price levels, products, barcodes, prices)

**Files:**
- Create: `src-tauri/src/commands/catalog.rs`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod catalog;`), `src-tauri/src/dispatch.rs`, `src-tauri/src/test_support.rs`

**Interfaces:**
- Consumes: `id_of`, `text_of`, `page` (Task 6), `require` (Task 3).
- Produces:
  - `catalog::{default_level(&Connection) -> AppResult<i64>, price_for(&Connection, product_id, level_id) -> AppResult<i64>, product_row(&Connection, id) -> AppResult<Value>}`
  - The commands listed under "Command API" for categories, price levels and products.
  - `ProductRow` JSON: `{ id, sku, name, categoryId, categoryName, unit, cost, taxRate, trackStock, stockQty, minQty, active, prices: { "<levelId>": price }, barcodes: string[] }`
  - Test helpers `create_product(state, sku, name, retail, wholesale, tax_rate) -> i64` (barcode `BC-<sku>`, cost = retail / 2) and `login_with_permissions(state, username, &[...])`.

- [ ] **Step 1: Write `src-tauri/src/commands/catalog.rs`**

```rust
use crate::commands::activity::log;
use crate::commands::{id_of, page, text_of};
use crate::error::{AppError, AppResult};
use crate::permissions::require;
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

// ---------- categories ----------

pub fn list_categories(conn: &Connection) -> AppResult<Value> {
    let mut statement = conn.prepare(
        "SELECT c.id, c.name, (SELECT COUNT(*) FROM products p WHERE p.category_id = c.id) FROM categories c ORDER BY c.name",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(json!({ "id": row.get::<_, i64>(0)?, "name": row.get::<_, String>(1)?, "productCount": row.get::<_, i64>(2)? }))
    })?;
    Ok(Value::Array(rows.collect::<Result<_, _>>()?))
}

pub fn save_category(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let name = text_of(&payload, "name");
    if name.is_empty() { return Err(AppError::invalid("errors.category.nameRequired")); }
    let wanted = payload.get("id").and_then(Value::as_i64);
    let taken: Option<i64> = conn.query_row("SELECT id FROM categories WHERE name = ?1", [&name], |row| row.get(0)).optional()?;
    if taken.is_some() && taken != wanted { return Err(AppError::conflict("errors.category.nameTaken")); }
    let id = match wanted {
        Some(id) => {
            if conn.execute("UPDATE categories SET name = ?1 WHERE id = ?2", params![name, id])? == 0 { return Err(AppError::not_found("category")); }
            id
        }
        None => {
            conn.execute("INSERT INTO categories(name) VALUES (?1)", [&name])?;
            conn.last_insert_rowid()
        }
    };
    log(conn, Some(me.user_id), "category.save", "category", Some(id), &name)?;
    Ok(json!({ "id": id }))
}

pub fn delete_category(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    if conn.execute("DELETE FROM categories WHERE id = ?1", [id])? == 0 { return Err(AppError::not_found("category")); }
    log(conn, Some(me.user_id), "category.delete", "category", Some(id), "")?;
    Ok(Value::Null)
}

// ---------- price levels ----------

pub fn list_price_levels(conn: &Connection) -> AppResult<Value> {
    let mut statement = conn.prepare("SELECT id, name, position, is_default FROM price_levels ORDER BY position, id")?;
    let rows = statement.query_map([], |row| {
        Ok(json!({ "id": row.get::<_, i64>(0)?, "name": row.get::<_, String>(1)?, "position": row.get::<_, i64>(2)?, "isDefault": row.get::<_, bool>(3)? }))
    })?;
    Ok(Value::Array(rows.collect::<Result<_, _>>()?))
}

pub fn default_level(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("SELECT id FROM price_levels ORDER BY is_default DESC, position, id LIMIT 1", [], |row| row.get(0))?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LevelInput {
    id: Option<i64>,
    name: String,
    position: i64,
    is_default: bool,
}

pub fn save_price_level(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: LevelInput = serde_json::from_value(payload)?;
    let name = input.name.trim();
    if name.is_empty() { return Err(AppError::invalid("errors.priceLevel.nameRequired")); }
    let tx = conn.transaction()?;
    let taken: Option<i64> = tx.query_row("SELECT id FROM price_levels WHERE name = ?1", [name], |row| row.get(0)).optional()?;
    if taken.is_some() && taken != input.id { return Err(AppError::conflict("errors.priceLevel.nameTaken")); }
    let id = match input.id {
        Some(id) => {
            if tx.execute("UPDATE price_levels SET name = ?1, position = ?2 WHERE id = ?3", params![name, input.position, id])? == 0 {
                return Err(AppError::not_found("priceLevel"));
            }
            id
        }
        None => {
            tx.execute("INSERT INTO price_levels(name, position) VALUES (?1, ?2)", params![name, input.position])?;
            tx.last_insert_rowid()
        }
    };
    if input.is_default {
        tx.execute("UPDATE price_levels SET is_default = (id = ?1)", [id])?;
    }
    log(&tx, Some(me.user_id), "priceLevel.save", "priceLevel", Some(id), name)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

pub fn delete_price_level(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let tx = conn.transaction()?;
    let (is_default, count): (bool, i64) = tx
        .query_row("SELECT is_default, (SELECT COUNT(*) FROM price_levels) FROM price_levels WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::not_found("priceLevel"))?;
    if count <= 1 { return Err(AppError::conflict("errors.priceLevel.lastOne")); }
    if is_default { return Err(AppError::conflict("errors.priceLevel.isDefault")); }
    tx.execute("DELETE FROM price_levels WHERE id = ?1", [id])?;
    log(&tx, Some(me.user_id), "priceLevel.delete", "priceLevel", Some(id), "")?;
    tx.commit()?;
    Ok(Value::Null)
}

/// The selling price of a product for a price level; the default level's price when that level has none; else 0.
pub fn price_for(conn: &Connection, product_id: i64, level_id: i64) -> AppResult<i64> {
    let read = |level: i64| -> AppResult<Option<i64>> {
        Ok(conn
            .query_row("SELECT price FROM product_prices WHERE product_id = ?1 AND level_id = ?2", params![product_id, level], |row| row.get(0))
            .optional()?)
    };
    if let Some(price) = read(level_id)? { return Ok(price); }
    Ok(read(default_level(conn)?)?.unwrap_or(0))
}

// ---------- products ----------

pub fn product_row(conn: &Connection, id: i64) -> AppResult<Value> {
    let mut value = conn
        .query_row(
            "SELECT p.id, p.sku, p.name, p.category_id, c.name, p.unit, p.cost, p.tax_rate, p.track_stock, p.stock_qty, p.min_qty, p.active
             FROM products p LEFT JOIN categories c ON c.id = p.category_id WHERE p.id = ?1",
            [id],
            |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?, "sku": row.get::<_, Option<String>>(1)?.unwrap_or_default(), "name": row.get::<_, String>(2)?,
                    "categoryId": row.get::<_, Option<i64>>(3)?, "categoryName": row.get::<_, Option<String>>(4)?, "unit": row.get::<_, String>(5)?,
                    "cost": row.get::<_, i64>(6)?, "taxRate": row.get::<_, i64>(7)?, "trackStock": row.get::<_, bool>(8)?,
                    "stockQty": row.get::<_, i64>(9)?, "minQty": row.get::<_, i64>(10)?, "active": row.get::<_, bool>(11)?
                }))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("product"))?;
    let mut prices = Map::new();
    let mut statement = conn.prepare("SELECT level_id, price FROM product_prices WHERE product_id = ?1")?;
    for row in statement.query_map([id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))? {
        let (level, price) = row?;
        prices.insert(level.to_string(), json!(price));
    }
    let mut statement = conn.prepare("SELECT code FROM product_barcodes WHERE product_id = ?1 ORDER BY code")?;
    let barcodes: Vec<String> = statement.query_map([id], |row| row.get(0))?.collect::<Result<_, _>>()?;
    value["prices"] = Value::Object(prices);
    value["barcodes"] = json!(barcodes);
    Ok(value)
}

pub fn search_products(conn: &Connection, payload: Value) -> AppResult<Value> {
    let query = text_of(&payload, "query");
    let category = payload.get("categoryId").and_then(Value::as_i64);
    let inactive = payload.get("includeInactive").and_then(Value::as_bool).unwrap_or(false);
    let (limit, offset) = page(&payload);
    const FILTER: &str = "FROM products p WHERE (?1 = '' OR p.name LIKE '%' || ?1 || '%' OR p.sku = ?1
        OR EXISTS (SELECT 1 FROM product_barcodes b WHERE b.product_id = p.id AND b.code = ?1))
        AND (?2 IS NULL OR p.category_id = ?2) AND (?3 OR p.active = 1)";
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) {FILTER}"), params![query, category, inactive], |row| row.get(0))?;
    let mut statement = conn.prepare(&format!("SELECT p.id {FILTER} ORDER BY p.name COLLATE NOCASE LIMIT ?4 OFFSET ?5"))?;
    let ids: Vec<i64> = statement.query_map(params![query, category, inactive, limit, offset], |row| row.get(0))?.collect::<Result<_, _>>()?;
    let rows = ids.into_iter().map(|id| product_row(conn, id)).collect::<AppResult<Vec<_>>>()?;
    Ok(json!({ "rows": rows, "total": total }))
}

/// An active product by exact barcode or reference, or null. The POS scanner path.
pub fn lookup_barcode(conn: &Connection, payload: Value) -> AppResult<Value> {
    let code = text_of(&payload, "code");
    let id: Option<i64> = conn
        .query_row(
            "SELECT p.id FROM products p WHERE p.active = 1 AND (p.sku = ?1
               OR EXISTS (SELECT 1 FROM product_barcodes b WHERE b.product_id = p.id AND b.code = ?1)) LIMIT 1",
            [&code],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => product_row(conn, id),
        None => Ok(Value::Null),
    }
}

pub fn get_product(conn: &Connection, payload: Value) -> AppResult<Value> {
    product_row(conn, id_of(&payload, "id")?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProductInput {
    id: Option<i64>,
    #[serde(default)]
    sku: String,
    name: String,
    category_id: Option<i64>,
    unit: String,
    cost: i64,
    tax_rate: i64,
    track_stock: bool,
    min_qty: i64,
    active: bool,
    barcodes: Vec<String>,
    prices: BTreeMap<i64, i64>,
}

/// Creates or updates a product with its barcodes and prices. Changing any price needs `prices.edit`.
/// Stock is never set here: it only moves through stock movements (Task 10).
pub fn save_product(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: ProductInput = serde_json::from_value(payload)?;
    let name = input.name.trim();
    if name.is_empty() { return Err(AppError::invalid("errors.product.nameRequired")); }
    if input.cost < 0 || input.prices.values().any(|price| *price < 0) { return Err(AppError::invalid("errors.product.negativePrice")); }
    let sku = Some(input.sku.trim()).filter(|sku| !sku.is_empty());
    let unit = if input.unit.trim().is_empty() { "pc" } else { input.unit.trim() };
    let mut barcodes: Vec<String> = input.barcodes.iter().map(|code| code.trim().to_string()).filter(|code| !code.is_empty()).collect();
    barcodes.sort();
    barcodes.dedup();
    let tx = conn.transaction()?;
    if let Some(sku) = sku {
        let taken: Option<i64> = tx.query_row("SELECT id FROM products WHERE sku = ?1", [sku], |row| row.get(0)).optional()?;
        if taken.is_some() && taken != input.id { return Err(AppError::conflict("errors.product.skuTaken")); }
    }
    for code in &barcodes {
        let owner: Option<i64> = tx.query_row("SELECT product_id FROM product_barcodes WHERE code = ?1", [code], |row| row.get(0)).optional()?;
        if owner.is_some() && owner != input.id {
            return Err(AppError::conflict_with("errors.product.barcodeTaken", json!({ "code": code })));
        }
    }
    let current: BTreeMap<i64, i64> = match input.id {
        Some(id) => {
            let mut statement = tx.prepare("SELECT level_id, price FROM product_prices WHERE product_id = ?1")?;
            let stored: BTreeMap<i64, i64> = statement.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?;
            stored
        }
        None => BTreeMap::new(),
    };
    let prices_changed = current != input.prices;
    if prices_changed { require(me, "prices.edit")?; }
    let id = match input.id {
        None => {
            tx.execute(
                "INSERT INTO products(sku, name, category_id, unit, cost, tax_rate, track_stock, min_qty, active) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![sku, name, input.category_id, unit, input.cost, input.tax_rate, input.track_stock, input.min_qty, input.active],
            )?;
            tx.last_insert_rowid()
        }
        Some(id) => {
            let changed = tx.execute(
                "UPDATE products SET sku = ?1, name = ?2, category_id = ?3, unit = ?4, cost = ?5, tax_rate = ?6, track_stock = ?7,
                 min_qty = ?8, active = ?9, updated_at = datetime('now', 'localtime') WHERE id = ?10",
                params![sku, name, input.category_id, unit, input.cost, input.tax_rate, input.track_stock, input.min_qty, input.active, id],
            )?;
            if changed == 0 { return Err(AppError::not_found("product")); }
            id
        }
    };
    tx.execute("DELETE FROM product_barcodes WHERE product_id = ?1", [id])?;
    for code in &barcodes {
        tx.execute("INSERT INTO product_barcodes(code, product_id) VALUES (?1, ?2)", params![code, id])?;
    }
    if prices_changed {
        tx.execute("DELETE FROM product_prices WHERE product_id = ?1", [id])?;
        for (level, price) in &input.prices {
            tx.execute("INSERT INTO product_prices(product_id, level_id, price) VALUES (?1, ?2, ?3)", params![id, level, price])?;
        }
    }
    log(&tx, Some(me.user_id), if input.id.is_some() { "product.update" } else { "product.create" }, "product", Some(id), name)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

/// Deletes a product never used in a document or a stock movement; otherwise archives it (active = 0).
pub fn delete_product(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let tx = conn.transaction()?;
    let used: i64 = tx.query_row(
        "SELECT (SELECT COUNT(*) FROM document_lines WHERE product_id = ?1) + (SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    let (sql, result) = if used > 0 {
        ("UPDATE products SET active = 0 WHERE id = ?1", json!({ "archived": true }))
    } else {
        ("DELETE FROM products WHERE id = ?1", json!({ "deleted": true }))
    };
    if tx.execute(sql, [id])? == 0 { return Err(AppError::not_found("product")); }
    log(&tx, Some(me.user_id), "product.delete", "product", Some(id), if used > 0 { "archived" } else { "deleted" })?;
    tx.commit()?;
    Ok(result)
}
```

- [ ] **Step 2: Add the test helpers** to `src-tauri/src/test_support.rs`

```rust
/// A product with the barcode "BC-<sku>", a retail price (level 1), a wholesale price (level 2) and cost = retail / 2.
pub fn create_product(state: &AppState, sku: &str, name: &str, retail: i64, wholesale: i64, tax_rate: i64) -> i64 {
    call(state, "save_product", json!({
        "sku": sku, "name": name, "categoryId": null, "unit": "pc", "cost": retail / 2, "taxRate": tax_rate,
        "trackStock": true, "minQty": 0, "active": true, "barcodes": [format!("BC-{sku}")], "prices": { "1": retail, "2": wholesale }
    }))["id"].as_i64().unwrap()
}

/// A new role with exactly these permissions, a user `username` with it, logged in.
pub fn login_with_permissions(state: &AppState, username: &str, permissions: &[&str]) {
    login_as_admin(state);
    let role = call(state, "save_role", json!({ "name": format!("role-{username}"), "permissions": permissions }))["id"].as_i64().unwrap();
    call(state, "save_user", json!({ "username": username, "displayName": username, "roleId": role, "active": true, "password": "pass-1234" }));
    call(state, "login", json!({ "username": username, "password": "pass-1234" }));
}
```

- [ ] **Step 3: Write the tests** at the end of `catalog.rs`

```rust
#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn a_product_keeps_its_prices_and_barcodes() {
        let state = admin_state();
        let id = create_product(&state, "A1", "Café 250 g", 15_000, 12_000, 1_900);
        let product = call(&state, "get_product", json!({ "id": id }));
        assert_eq!(product["prices"], json!({ "1": 15_000, "2": 12_000 }));
        assert_eq!(product["barcodes"], json!(["BC-A1"]));
        assert_eq!(product["taxRate"], 1_900);
    }

    #[test]
    fn a_barcode_belongs_to_one_product() {
        let state = admin_state();
        create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        let problem = fail(&state, "save_product", json!({ "sku": "B1", "name": "Thé", "categoryId": null, "unit": "pc", "cost": 0,
            "taxRate": 0, "trackStock": true, "minQty": 0, "active": true, "barcodes": ["BC-A1"], "prices": {} }));
        assert_eq!((problem.message.as_str(), problem.params["code"].as_str()), ("errors.product.barcodeTaken", Some("BC-A1")));
    }

    #[test]
    fn search_by_name_reference_or_barcode() {
        let state = admin_state();
        create_product(&state, "A1", "Café moulu", 15_000, 12_000, 0);
        create_product(&state, "B2", "Thé vert", 9_000, 8_000, 0);
        assert_eq!(call(&state, "search_products", json!({ "query": "caf" }))["total"], 1);
        assert_eq!(call(&state, "search_products", json!({ "query": "B2" }))["rows"][0]["name"], "Thé vert");
        assert_eq!(call(&state, "search_products", json!({ "query": "BC-A1" }))["rows"][0]["sku"], "A1");
        assert_eq!(call(&state, "search_products", json!({ "query": "" }))["total"], 2);
        assert_eq!(call(&state, "lookup_barcode", json!({ "code": "BC-B2" }))["sku"], "B2");
        assert!(call(&state, "lookup_barcode", json!({ "code": "nothing" })).is_null());
    }

    #[test]
    fn a_missing_level_price_falls_back_to_the_default_level() {
        let state = admin_state();
        let id = call(&state, "save_product", json!({ "sku": "C", "name": "C", "categoryId": null, "unit": "pc", "cost": 0, "taxRate": 0,
            "trackStock": true, "minQty": 0, "active": true, "barcodes": [], "prices": { "1": 500 } }))["id"].as_i64().unwrap();
        let conn = state.db.lock().unwrap();
        assert_eq!(super::price_for(&conn, id, 2).unwrap(), 500);
    }

    #[test]
    fn changing_prices_needs_prices_edit() {
        let state = admin_state();
        let id = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        login_with_permissions(&state, "editor", &["products.view", "products.edit"]);
        let base = json!({ "id": id, "sku": "A1", "name": "Café arabica", "categoryId": null, "unit": "pc", "cost": 7_500, "taxRate": 0,
            "trackStock": true, "minQty": 0, "active": true, "barcodes": ["BC-A1"], "prices": { "1": 15_000, "2": 12_000 } });
        call(&state, "save_product", base.clone());
        let mut repriced = base;
        repriced["prices"]["1"] = json!(16_000);
        assert_eq!(fail(&state, "save_product", repriced).message, "prices.edit");
    }

    #[test]
    fn price_level_rules() {
        let state = admin_state();
        call(&state, "save_price_level", json!({ "id": 2, "name": "Gros", "position": 1, "isDefault": true }));
        let levels = call(&state, "list_price_levels", json!({}));
        assert_eq!((levels[0]["isDefault"].as_bool(), levels[1]["isDefault"].as_bool()), (Some(false), Some(true)));
        assert_eq!(fail(&state, "delete_price_level", json!({ "id": 2 })).message, "errors.priceLevel.isDefault");
        call(&state, "delete_price_level", json!({ "id": 1 }));
        assert_eq!(fail(&state, "delete_price_level", json!({ "id": 2 })).message, "errors.priceLevel.lastOne");
    }

    #[test]
    fn an_unused_product_is_deleted() {
        let state = admin_state();
        let id = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        assert_eq!(call(&state, "delete_product", json!({ "id": id }))["deleted"], true);
    }
}
```

- [ ] **Step 4: Add the arms** to `dispatch.rs` (add `catalog` to the `use` line)

```rust
        "list_categories" => catalog::list_categories(conn),
        "save_category" => catalog::save_category(conn, me()?, payload),
        "delete_category" => catalog::delete_category(conn, me()?, payload),
        "list_price_levels" => catalog::list_price_levels(conn),
        "save_price_level" => catalog::save_price_level(conn, me()?, payload),
        "delete_price_level" => catalog::delete_price_level(conn, me()?, payload),
        "search_products" => catalog::search_products(conn, payload),
        "lookup_barcode" => catalog::lookup_barcode(conn, payload),
        "get_product" => catalog::get_product(conn, payload),
        "save_product" => catalog::save_product(conn, me()?, payload),
        "delete_product" => catalog::delete_product(conn, me()?, payload),
```

- [ ] **Step 5: Run the tests**

Run: `npm run test:rust` → PASS, 25 tests.

- [ ] **Step 6: Commit**

```powershell
git add -A
git commit -m "feat: catalog backend with price levels and barcodes"
```

### Task 8: Catalog screens

**Files:**
- Create: `src/lib/catalog.ts`, `src/screens/Products.svelte`, `src/screens/ProductEditor.svelte`, `src/screens/Categories.svelte`, `src/screens/PriceLevels.svelte`, `src/langs/{fr,en,ar}/products.json`
- Modify: `src/lib/i18n.svelte.ts` (add `products`), `src/screens/Shell.svelte` (`products: Products`)

**Interfaces:**
- Consumes: the catalog commands (Task 7), `money`, `qty`, `rate` (Task 6), `Dialog`, `MoneyInput`, `QtyInput`, `can`.
- Produces (`src/lib/catalog.ts`; Tasks 16 and 18 reuse these types):

```ts
export type PriceLevel = { id: number; name: string; position: number; isDefault: boolean };
export type Category = { id: number; name: string; productCount: number };
export type Product = {
  id: number; sku: string; name: string; categoryId: number | null; categoryName: string | null; unit: string;
  cost: number; taxRate: number; trackStock: boolean; stockQty: number; minQty: number; active: boolean;
  prices: Record<string, number>; barcodes: string[];
};
export function priceOf(product: Product, levelId: number, levels: PriceLevel[]): number {
  const direct = product.prices[String(levelId)];
  if (direct !== undefined) return direct;
  const fallback = levels.find((level) => level.isDefault) ?? levels[0];
  return fallback ? product.prices[String(fallback.id)] ?? 0 : 0;
}
```

`priceOf` mirrors `catalog::price_for`; the backend stays the authority at checkout.

- [ ] **Step 1: Write `src/lib/catalog.ts`** with exactly the code above.

- [ ] **Step 2: Write the `products` language files**

`src/langs/fr/products.json`:

```json
{
  "title": "Articles",
  "search": "Rechercher : nom, référence ou code-barres",
  "allCategories": "Toutes les familles",
  "showInactive": "Afficher les archivés",
  "lowStock": "Stock bas",
  "columns": { "sku": "Réf.", "name": "Désignation", "category": "Famille", "stock": "Stock" },
  "editor": {
    "new": "Nouvel article", "edit": "Modifier l'article", "sku": "Référence", "name": "Désignation", "category": "Famille",
    "unit": "Unité", "cost": "Prix d'achat", "taxRate": "TVA (%)", "trackStock": "Suivre le stock", "minQty": "Stock minimum",
    "active": "Actif", "barcodes": "Codes-barres", "addBarcode": "Ajouter", "prices": "Prix de vente TTC", "initialStock": "Stock initial"
  },
  "deleted": "Article supprimé.",
  "archived": "Article archivé : il figure dans des documents.",
  "categories": { "title": "Familles", "new": "Nouvelle famille", "count": { "one": "{count} article", "other": "{count} articles" } },
  "levels": { "title": "Niveaux de prix", "new": "Nouveau niveau", "default": "Par défaut", "position": "Ordre" },
  "units": { "pc": "pièce", "kg": "kg", "l": "litre", "m": "mètre", "box": "carton" }
}
```

`src/langs/en/products.json`:

```json
{
  "title": "Products",
  "search": "Search: name, reference or barcode",
  "allCategories": "All categories",
  "showInactive": "Show archived",
  "lowStock": "Low stock",
  "columns": { "sku": "Ref.", "name": "Name", "category": "Category", "stock": "Stock" },
  "editor": {
    "new": "New product", "edit": "Edit product", "sku": "Reference", "name": "Name", "category": "Category",
    "unit": "Unit", "cost": "Cost price", "taxRate": "VAT (%)", "trackStock": "Track stock", "minQty": "Minimum stock",
    "active": "Active", "barcodes": "Barcodes", "addBarcode": "Add", "prices": "Selling prices (tax incl.)", "initialStock": "Initial stock"
  },
  "deleted": "Product deleted.",
  "archived": "Product archived: it appears in documents.",
  "categories": { "title": "Categories", "new": "New category", "count": { "one": "{count} product", "other": "{count} products" } },
  "levels": { "title": "Price levels", "new": "New level", "default": "Default", "position": "Order" },
  "units": { "pc": "piece", "kg": "kg", "l": "litre", "m": "metre", "box": "box" }
}
```

`src/langs/ar/products.json`:

```json
{
  "title": "المنتجات",
  "search": "بحث: الاسم أو المرجع أو الرمز الشريطي",
  "allCategories": "كل العائلات",
  "showInactive": "إظهار المؤرشفة",
  "lowStock": "مخزون منخفض",
  "columns": { "sku": "المرجع", "name": "التسمية", "category": "العائلة", "stock": "المخزون" },
  "editor": {
    "new": "منتج جديد", "edit": "تعديل المنتج", "sku": "المرجع", "name": "التسمية", "category": "العائلة",
    "unit": "الوحدة", "cost": "سعر الشراء", "taxRate": "الرسم على القيمة المضافة (%)", "trackStock": "متابعة المخزون", "minQty": "الحد الأدنى للمخزون",
    "active": "نشط", "barcodes": "الرموز الشريطية", "addBarcode": "إضافة", "prices": "أسعار البيع بالرسوم", "initialStock": "المخزون الأولي"
  },
  "deleted": "تم حذف المنتج.",
  "archived": "تمت أرشفة المنتج: يظهر في وثائق.",
  "categories": { "title": "العائلات", "new": "عائلة جديدة", "count": { "one": "منتج واحد", "other": "{count} منتجات" } },
  "levels": { "title": "مستويات الأسعار", "new": "مستوى جديد", "default": "افتراضي", "position": "الترتيب" },
  "units": { "pc": "قطعة", "kg": "كغ", "l": "لتر", "m": "متر", "box": "كرتونة" }
}
```

Add `products: typeof import('../langs/fr/products.json');` to `Reference`.

- [ ] **Step 3: Write `src/screens/ProductEditor.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../lib/api';
  import type { Category, PriceLevel, Product } from '../lib/catalog';
  import { t, type Key } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import { toastError } from '../lib/ui/toast.svelte';
  import { currency } from '../lib/settings.svelte';

  let { open = $bindable(false), product, categories, levels, onsaved }: {
    open?: boolean; product: Product | null; categories: Category[]; levels: PriceLevel[]; onsaved: () => void;
  } = $props();

  const blank = (): Product => ({ id: 0, sku: '', name: '', categoryId: null, categoryName: null, unit: 'pc', cost: 0, taxRate: 0,
    trackStock: true, stockQty: 0, minQty: 0, active: true, prices: {}, barcodes: [] });
  let draft = $state<Product>(blank());
  let initialStock = $state(0);
  let newBarcode = $state('');
  const editPrices = can('prices.edit');
  const units = ['pc', 'kg', 'l', 'm', 'box'] as const;

  $effect(() => {
    if (open) { draft = $state.snapshot(product) ?? blank(); initialStock = 0; newBarcode = ''; }
  });

  function addBarcode(): void {
    const code = newBarcode.trim();
    if (code && !draft.barcodes.includes(code)) draft.barcodes.push(code);
    newBarcode = '';
  }

  async function save(): Promise<void> {
    try {
      const { id, categoryName, stockQty, ...fields } = $state.snapshot(draft);
      const saved = await execute<{ id: number }>('save_product', { ...fields, id: id || null });
      if (!id && initialStock !== 0 && can('stock.adjust')) {
        await execute('stock_adjust', { productId: saved.id, countedQty: initialStock, reason: t('products.editor.initialStock') });
      }
      open = false;
      onsaved();
    } catch (failure) { toastError(failure); }
  }
</script>

<Dialog bind:open wide title={draft.id ? t('products.editor.edit') : t('products.editor.new')}>
  <div class="form-grid">
    <label class="field"><span>{t('products.editor.name')}</span><input class="input" bind:value={draft.name} /></label>
    <label class="field"><span>{t('products.editor.sku')}</span><input class="input" bind:value={draft.sku} /></label>
    <label class="field"><span>{t('products.editor.category')}</span>
      <select class="input" bind:value={draft.categoryId}>
        <option value={null}>{t('common.labels.none')}</option>
        {#each categories as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
      </select></label>
    <label class="field"><span>{t('products.editor.unit')}</span>
      <select class="input" bind:value={draft.unit}>{#each units as unit}<option value={unit}>{t(`products.units.${unit}` as Key)}</option>{/each}</select></label>
    <label class="field"><span>{t('products.editor.cost')}</span><MoneyInput bind:value={draft.cost} decimals={currency().decimals} /></label>
    <label class="field"><span>{t('products.editor.taxRate')}</span><MoneyInput bind:value={draft.taxRate} decimals={2} /></label>
    <label class="field"><span>{t('products.editor.minQty')}</span><QtyInput bind:value={draft.minQty} /></label>
    {#if !draft.id && can('stock.adjust')}
      <label class="field"><span>{t('products.editor.initialStock')}</span><QtyInput bind:value={initialStock} /></label>
    {/if}
  </div>
  <label class="check"><input type="checkbox" bind:checked={draft.trackStock} /> {t('products.editor.trackStock')}</label>
  <label class="check"><input type="checkbox" bind:checked={draft.active} /> {t('products.editor.active')}</label>

  <h3>{t('products.editor.prices')}</h3>
  <div class="form-grid">
    {#each levels as level (level.id)}
      <label class="field"><span>{level.name}</span>
        <MoneyInput decimals={currency().decimals} disabled={!editPrices}
          bind:value={() => draft.prices[String(level.id)] ?? 0, (value) => (draft.prices[String(level.id)] = value)} /></label>
    {/each}
  </div>

  <h3>{t('products.editor.barcodes')}</h3>
  <div class="toolbar">
    <input class="input grow" bind:value={newBarcode} onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); addBarcode(); } }} />
    <button class="btn" onclick={addBarcode}>{t('products.editor.addBarcode')}</button>
  </div>
  <div class="chips">
    {#each draft.barcodes as code (code)}
      <button class="badge" onclick={() => (draft.barcodes = draft.barcodes.filter((item) => item !== code))}>{code} ✕</button>
    {/each}
  </div>

  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
    <button class="btn btn-primary" onclick={save}>{t('common.actions.save')}</button>
  {/snippet}
</Dialog>

<style>
  .check { display: flex; gap: 0.5em; align-items: center; margin-bottom: 0.5em; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.4em; }
  .chips .badge { background: transparent; color: var(--text); cursor: pointer; font: inherit; }
</style>
```

The price fields use a function binding (`bind:value={getter, setter}`, Svelte 5.9+), so a level without a price shows 0 and is created on the first edit.

- [ ] **Step 4: Write `src/screens/Categories.svelte` and `src/screens/PriceLevels.svelte`**

`Categories.svelte` is a dialog (`open` bindable, `onchanged` callback) with:
- A table of `list_categories` with the columns name and `t('products.categories.count', { count })`, and in each row an edit button and a delete button.
- Edit puts the name into an inline text field. Enter, or the save button, calls `save_category { id, name }`.
- A text field and a `t('products.categories.new')` button call `save_category { name }`.
- Delete asks `confirm(t('common.confirmDelete', { name }))`, then calls `delete_category { id }`.
- Every success reloads the list and calls `onchanged()`. Failures go to `toastError`.

`PriceLevels.svelte` is the same dialog shape for `list_price_levels`:
- The columns are name, position (a number input) and a "default" radio button.
- The save button of a row calls `save_price_level { id, name, position, isDefault }`; the "new" field creates `{ name, position: levels.length, isDefault: false }`.
- Delete calls `delete_price_level`, whose errors (`lastOne`, `isDefault`) appear as toasts.
- The whole dialog is visible only when `can('prices.edit')`.

- [ ] **Step 5: Write `src/screens/Products.svelte`**

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { execute } from '../lib/api';
  import type { Category, PriceLevel, Product } from '../lib/catalog';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { money, qty } from '../lib/settings.svelte';
  import { toast, toastError } from '../lib/ui/toast.svelte';
  import Categories from './Categories.svelte';
  import PriceLevels from './PriceLevels.svelte';
  import ProductEditor from './ProductEditor.svelte';

  let rows = $state<Product[]>([]);
  let total = $state(0);
  let query = $state('');
  let categoryId = $state<number | null>(null);
  let includeInactive = $state(false);
  let offset = $state(0);
  let categories = $state<Category[]>([]);
  let levels = $state<PriceLevel[]>([]);
  let editing = $state<Product | null>(null);
  let editorOpen = $state(false);
  let categoriesOpen = $state(false);
  let levelsOpen = $state(false);
  const LIMIT = 50;

  async function loadReferences(): Promise<void> {
    [categories, levels] = await Promise.all([execute<Category[]>('list_categories'), execute<PriceLevel[]>('list_price_levels')]);
  }

  async function load(): Promise<void> {
    try {
      const result = await execute<{ rows: Product[]; total: number }>('search_products', { query, categoryId, includeInactive, limit: LIMIT, offset });
      rows = result.rows;
      total = result.total;
    } catch (failure) { toastError(failure); }
  }

  let timer: ReturnType<typeof setTimeout>;
  function search(): void { clearTimeout(timer); timer = setTimeout(() => { offset = 0; load(); }, 250); }

  async function remove(product: Product): Promise<void> {
    if (!confirm(t('common.confirmDelete', { name: product.name }))) return;
    try {
      const result = await execute<{ deleted?: boolean; archived?: boolean }>('delete_product', { id: product.id });
      toast(result.archived ? t('products.archived') : t('products.deleted'), 'success');
      load();
    } catch (failure) { toastError(failure); }
  }

  onMount(() => { loadReferences().then(load).catch(toastError); });
</script>

<section class="screen">
  <div class="toolbar">
    <h1 class="grow">{t('products.title')}</h1>
    {#if can('products.edit')}<button class="btn" onclick={() => (categoriesOpen = true)}>{t('products.categories.title')}</button>{/if}
    {#if can('prices.edit')}<button class="btn" onclick={() => (levelsOpen = true)}>{t('products.levels.title')}</button>{/if}
    {#if can('products.edit')}<button class="btn btn-primary" onclick={() => { editing = null; editorOpen = true; }}>{t('products.editor.new')}</button>{/if}
  </div>
  <div class="toolbar">
    <input class="input grow" placeholder={t('products.search')} bind:value={query} oninput={search} />
    <select class="input narrow" bind:value={categoryId} onchange={() => { offset = 0; load(); }}>
      <option value={null}>{t('products.allCategories')}</option>
      {#each categories as category (category.id)}<option value={category.id}>{category.name}</option>{/each}
    </select>
    <label><input type="checkbox" bind:checked={includeInactive} onchange={load} /> {t('products.showInactive')}</label>
  </div>
  <table class="table">
    <thead><tr>
      <th>{t('products.columns.sku')}</th><th>{t('products.columns.name')}</th><th>{t('products.columns.category')}</th>
      <th class="num">{t('products.columns.stock')}</th>
      {#each levels as level (level.id)}<th class="num">{level.name}</th>{/each}
      <th></th>
    </tr></thead>
    <tbody>
      {#each rows as product (product.id)}
        <tr ondblclick={() => { if (can('products.edit')) { editing = product; editorOpen = true; } }} class:muted={!product.active}>
          <td>{product.sku}</td><td>{product.name}</td><td>{product.categoryName ?? ''}</td>
          <td class="num">{qty(product.stockQty)} {#if product.trackStock && product.stockQty <= product.minQty}<span class="badge warning">{t('products.lowStock')}</span>{/if}</td>
          {#each levels as level (level.id)}<td class="num">{money(product.prices[String(level.id)] ?? 0)}</td>{/each}
          <td>{#if can('products.delete')}<button class="btn btn-danger" onclick={() => remove(product)}>{t('common.actions.delete')}</button>{/if}</td>
        </tr>
      {:else}
        <tr><td colspan={5 + levels.length} class="muted">{t('common.states.empty')}</td></tr>
      {/each}
    </tbody>
  </table>
  <div class="toolbar">
    <span class="grow muted">{t('common.pager', { from: total ? offset + 1 : 0, to: Math.min(offset + LIMIT, total), total })}</span>
    <button class="btn" disabled={offset === 0} onclick={() => { offset -= LIMIT; load(); }}>‹</button>
    <button class="btn" disabled={offset + LIMIT >= total} onclick={() => { offset += LIMIT; load(); }}>›</button>
  </div>
</section>

<ProductEditor bind:open={editorOpen} product={editing} {categories} {levels} onsaved={load} />
<Categories bind:open={categoriesOpen} onchanged={loadReferences} />
<PriceLevels bind:open={levelsOpen} onchanged={() => loadReferences().then(load)} />

<style>
  .narrow { width: auto; }
</style>
```

Register it in `Shell.svelte`: `import Products from './Products.svelte';` and add `products: Products` to `SCREENS`.

- [ ] **Step 6: Check and try it**

Run: `npm run check` → 0 errors.

In `npm run tauri dev`:
1. Create a category "Boissons", then a product with two barcodes, a retail and a wholesale price, and 19 % VAT. It appears in the list with both prices.
2. Search finds it by part of its name, by its reference and by a barcode.
3. Creating another product with an existing barcode shows "Le code-barres … appartient déjà à un autre article."
4. Making "Gros" the default level works. Deleting the default level is refused.
5. Log in as a user whose role has `products.view` only: there is no "New" button, no delete button, and double-clicking does nothing.

- [ ] **Step 7: Commit**

```powershell
git add -A
git commit -m "feat: product, category and price level screens"
```

### Task 9: Customers

**Files:**
- Create: `src-tauri/src/commands/customers.rs`, `src/screens/Customers.svelte`, `src/screens/CustomerEditor.svelte`, `src/lib/ui/CustomerPicker.svelte`, `src/langs/{fr,en,ar}/customers.json`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod customers;`), `dispatch.rs`, `src/lib/i18n.svelte.ts` (`customers`), `Shell.svelte` (`customers: Customers`)

**Interfaces:**
- Produces (Rust): `customers::{list_customers, save_customer, customer_row(&Connection, id) -> AppResult<Value>}`. `Customer` JSON: `{ id, name, phone, address, taxId, priceLevelId, priceLevelName, active }`.
- Produces (TS):
  - `type Customer` (same fields) exported from `src/lib/catalog.ts`
  - `CustomerPicker.svelte` with props `value: Customer | null` (bindable), `placeholder?: string` and `onchange?: (customer: Customer | null) => void`

- [ ] **Step 1: Write `src-tauri/src/commands/customers.rs` with its tests**

```rust
use crate::commands::activity::log;
use crate::commands::{id_of, page, text_of};
use crate::error::{AppError, AppResult};
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Deserialize;
use serde_json::{json, Value};

const COLUMNS: &str = "c.id, c.name, c.phone, c.address, c.tax_id, c.price_level_id, l.name, c.active
    FROM customers c LEFT JOIN price_levels l ON l.id = c.price_level_id";

fn to_json(row: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, i64>(0)?, "name": row.get::<_, String>(1)?, "phone": row.get::<_, String>(2)?,
        "address": row.get::<_, String>(3)?, "taxId": row.get::<_, String>(4)?, "priceLevelId": row.get::<_, Option<i64>>(5)?,
        "priceLevelName": row.get::<_, Option<String>>(6)?, "active": row.get::<_, bool>(7)?
    }))
}

pub fn customer_row(conn: &Connection, id: i64) -> AppResult<Value> {
    conn.query_row(&format!("SELECT {COLUMNS} WHERE c.id = ?1"), [id], to_json).optional()?.ok_or_else(|| AppError::not_found("customer"))
}

pub fn list_customers(conn: &Connection, payload: Value) -> AppResult<Value> {
    let query = text_of(&payload, "query");
    let inactive = payload.get("includeInactive").and_then(Value::as_bool).unwrap_or(false);
    let (limit, offset) = page(&payload);
    const FILTER: &str = "(?1 = '' OR c.name LIKE '%' || ?1 || '%' OR c.phone LIKE '%' || ?1 || '%') AND (?2 OR c.active = 1)";
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM customers c WHERE {FILTER}"), params![query, inactive], |row| row.get(0))?;
    let mut statement = conn.prepare(&format!("SELECT {COLUMNS} WHERE {FILTER} ORDER BY c.name COLLATE NOCASE LIMIT ?3 OFFSET ?4"))?;
    let rows: Vec<Value> = statement.query_map(params![query, inactive, limit, offset], to_json)?.collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "total": total }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomerInput {
    id: Option<i64>,
    name: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    address: String,
    #[serde(default)]
    tax_id: String,
    price_level_id: Option<i64>,
    active: bool,
}

pub fn save_customer(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: CustomerInput = serde_json::from_value(payload)?;
    let name = input.name.trim();
    if name.is_empty() { return Err(AppError::invalid("errors.customer.nameRequired")); }
    let id = match input.id {
        Some(id) => {
            let changed = conn.execute(
                "UPDATE customers SET name = ?1, phone = ?2, address = ?3, tax_id = ?4, price_level_id = ?5, active = ?6 WHERE id = ?7",
                params![name, input.phone.trim(), input.address.trim(), input.tax_id.trim(), input.price_level_id, input.active, id],
            )?;
            if changed == 0 { return Err(AppError::not_found("customer")); }
            id
        }
        None => {
            conn.execute(
                "INSERT INTO customers(name, phone, address, tax_id, price_level_id, active) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![name, input.phone.trim(), input.address.trim(), input.tax_id.trim(), input.price_level_id, input.active],
            )?;
            conn.last_insert_rowid()
        }
    };
    log(conn, Some(me.user_id), "customer.save", "customer", Some(id), name)?;
    Ok(json!({ "id": id }))
}

pub fn get_customer(conn: &Connection, payload: Value) -> AppResult<Value> {
    customer_row(conn, id_of(&payload, "id")?)
}

#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn customers_are_saved_and_found_by_name_or_phone() {
        let state = admin_state();
        call(&state, "save_customer", json!({ "name": "Épicerie Nour", "phone": "0555 12 34 56", "priceLevelId": 2, "active": true }));
        call(&state, "save_customer", json!({ "name": "Café Atlas", "phone": "0661", "priceLevelId": null, "active": true }));
        assert_eq!(call(&state, "list_customers", json!({ "query": "nour" }))["rows"][0]["priceLevelName"], "Gros");
        assert_eq!(call(&state, "list_customers", json!({ "query": "0661" }))["total"], 1);
        assert_eq!(fail(&state, "save_customer", json!({ "name": " ", "active": true, "priceLevelId": null })).message, "errors.customer.nameRequired");
    }
}
```

- [ ] **Step 2: Add the arms to `dispatch.rs`** (add `customers` to the `use` line)

```rust
        "list_customers" => customers::list_customers(conn, payload),
        "get_customer" => customers::get_customer(conn, payload),
        "save_customer" => customers::save_customer(conn, me()?, payload),
```

Run: `npm run test:rust` → PASS, 26 tests.

- [ ] **Step 3: Add the `Customer` type** to `src/lib/catalog.ts`

```ts
export type Customer = {
  id: number; name: string; phone: string; address: string; taxId: string;
  priceLevelId: number | null; priceLevelName: string | null; active: boolean;
};
```

- [ ] **Step 4: Write the `customers` language files**

`src/langs/fr/customers.json`:

```json
{
  "title": "Clients", "new": "Nouveau client", "edit": "Modifier le client", "search": "Rechercher : nom ou téléphone",
  "fields": { "name": "Nom", "phone": "Téléphone", "address": "Adresse", "taxId": "NIF", "priceLevel": "Niveau de prix", "active": "Actif" },
  "defaultLevel": "Niveau par défaut", "walkIn": "Client comptoir", "pick": "Choisir un client"
}
```

`src/langs/en/customers.json`:

```json
{
  "title": "Customers", "new": "New customer", "edit": "Edit customer", "search": "Search: name or phone",
  "fields": { "name": "Name", "phone": "Phone", "address": "Address", "taxId": "Tax ID", "priceLevel": "Price level", "active": "Active" },
  "defaultLevel": "Default level", "walkIn": "Walk-in customer", "pick": "Choose a customer"
}
```

`src/langs/ar/customers.json`:

```json
{
  "title": "العملاء", "new": "عميل جديد", "edit": "تعديل العميل", "search": "بحث: الاسم أو الهاتف",
  "fields": { "name": "الاسم", "phone": "الهاتف", "address": "العنوان", "taxId": "الرقم الجبائي", "priceLevel": "مستوى السعر", "active": "نشط" },
  "defaultLevel": "المستوى الافتراضي", "walkIn": "عميل عابر", "pick": "اختيار عميل"
}
```

Add `customers: typeof import('../langs/fr/customers.json');` to `Reference`.

- [ ] **Step 5: Write `src/lib/ui/CustomerPicker.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../api';
  import type { Customer } from '../catalog';
  import { t } from '../i18n.svelte';

  let { value = $bindable(null), placeholder, onchange }: {
    value?: Customer | null; placeholder?: string; onchange?: (customer: Customer | null) => void;
  } = $props();
  let query = $state('');
  let results = $state<Customer[]>([]);
  let showing = $state(false);
  let timer: ReturnType<typeof setTimeout>;

  function search(): void {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      results = (await execute<{ rows: Customer[] }>('list_customers', { query, limit: 8 })).rows;
      showing = true;
    }, 200);
  }

  function choose(customer: Customer | null): void {
    value = customer;
    query = '';
    showing = false;
    onchange?.(customer);
  }
</script>

<div class="picker">
  {#if value}
    <span class="chosen">{value.name}{#if value.priceLevelName} · {value.priceLevelName}{/if}</span>
    <button class="btn" onclick={() => choose(null)} aria-label={t('common.actions.delete')}>✕</button>
  {:else}
    <input class="input" placeholder={placeholder ?? t('customers.pick')} bind:value={query} oninput={search}
      onfocus={search} onblur={() => setTimeout(() => (showing = false), 150)} />
    {#if showing && results.length}
      <ul class="results">
        {#each results as customer (customer.id)}
          <li><button onmousedown={() => choose(customer)}>{customer.name} <span class="muted">{customer.phone}</span></button></li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .picker { position: relative; display: flex; gap: 0.4em; align-items: center; }
  .chosen { flex: 1; padding: 0.45em 0.6em; border: 1px solid var(--border); border-radius: var(--radius); background: var(--surface-2); }
  .results { position: absolute; inset-inline: 0; top: 100%; z-index: 20; margin: 2px 0 0; padding: 0; list-style: none;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); }
  .results button { width: 100%; text-align: start; padding: 0.5em 0.75em; border: 0; background: transparent; color: var(--text); font: inherit; cursor: pointer; }
  .results button:hover { background: var(--surface-2); }
</style>
```

- [ ] **Step 6: Write `src/screens/CustomerEditor.svelte` and `src/screens/Customers.svelte`**

`CustomerEditor.svelte` is a `Dialog` (`open` bindable, props `customer: Customer | null`, `levels: PriceLevel[]`, `onsaved`). It has fields for name, phone, address and tax ID, a price level `<select>` whose first option is `null` labelled `t('customers.defaultLevel')`, and an "active" checkbox. Save calls `save_customer` with `id: customer?.id ?? null`.

`Customers.svelte` follows the list pattern of `Products.svelte`:
- The toolbar has the title, a search field (debounced 250 ms → `list_customers { query, limit: 50, offset }`), and a "New" button shown when `can('customers.edit')`.
- The table columns are name, phone, tax ID and price level. Double-clicking a row opens the editor when `can('customers.edit')`.
- A pager like the one in Products.

Register `customers: Customers` in `Shell.svelte`.

- [ ] **Step 7: Check and try it**

Run: `npm run check` → 0 errors.
In the app: create two customers, one on the "Gros" level. Search by phone finds the right one. A user without `customers.edit` sees the list but cannot open the editor.

- [ ] **Step 8: Commit**

```powershell
git add -A
git commit -m "feat: customers"
```


---

## Phase 4 — Stock

### Task 10: Stock ledger, adjustments and document numbering (backend)

**Files:**
- Create: `src-tauri/src/commands/stock.rs`, `src-tauri/src/numbering.rs`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod stock;`), `src-tauri/src/lib.rs` (`pub mod numbering;`), `dispatch.rs`, `test_support.rs`

**Interfaces:**
- Consumes: `settings::get` (Task 6), `money::cost_value`, `money::div_round` (Task 2).
- Produces:
  - `stock::apply_movement(&Connection, product_id, qty, kind, document_id: Option<i64>, reason, user_id) -> AppResult<()>`. It skips products that don't track stock, and refuses to go below zero when `stock.allowNegative` is `0`.
  - `stock::{stock_list, stock_movements, stock_adjust}`
  - `numbering::next_number(&Connection, kind, date "YYYY-MM-DD") -> AppResult<String>`
  - Test helpers `assert_stock_consistent(state)` and `set_stock(state, product_id, qty)`

- [ ] **Step 1: Write `src-tauri/src/numbering.rs` with its tests**

```rust
use crate::commands::settings;
use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection};

/// The next number of a kind for the year of `date`: "{prefix}{year}-{seq:05}". Call it inside the transaction
/// that validates the document, so a rolled-back validation does not use a number.
pub fn next_number(conn: &Connection, kind: &str, date: &str) -> AppResult<String> {
    let year: i64 = date.get(0..4).and_then(|year| year.parse().ok()).ok_or_else(|| AppError::invalid("errors.document.dateRequired"))?;
    conn.execute(
        "INSERT INTO sequences(kind, year, last) VALUES (?1, ?2, 1) ON CONFLICT(kind, year) DO UPDATE SET last = last + 1",
        params![kind, year],
    )?;
    let last: i64 = conn.query_row("SELECT last FROM sequences WHERE kind = ?1 AND year = ?2", params![kind, year], |row| row.get(0))?;
    let prefix = settings::get(conn, &format!("numbering.{kind}.prefix"))?;
    Ok(format!("{prefix}{year}-{last:05}"))
}

#[cfg(test)]
mod tests {
    use super::next_number;

    #[test]
    fn numbers_follow_kind_and_year() {
        let conn = crate::db::open_memory().unwrap();
        assert_eq!(next_number(&conn, "invoice", "2026-03-01").unwrap(), "FA2026-00001");
        assert_eq!(next_number(&conn, "invoice", "2026-12-31").unwrap(), "FA2026-00002");
        assert_eq!(next_number(&conn, "delivery", "2026-03-01").unwrap(), "BL2026-00001");
        assert_eq!(next_number(&conn, "invoice", "2027-01-01").unwrap(), "FA2027-00001");
        conn.execute("INSERT INTO settings(key, value) VALUES ('numbering.invoice.prefix', 'F-')", []).unwrap();
        assert_eq!(next_number(&conn, "invoice", "2027-01-02").unwrap(), "F-2027-00002");
    }
}
```

- [ ] **Step 2: Write `src-tauri/src/commands/stock.rs`**

```rust
use crate::commands::activity::log;
use crate::commands::{id_of, page, settings, text_of};
use crate::error::{AppError, AppResult};
use crate::money::{cost_value, div_round};
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// Moves the stock of a product by `qty` thousandths (signed) and records the movement.
/// Products that do not track stock are skipped. Call it inside the transaction of the change that causes it.
pub fn apply_movement(conn: &Connection, product_id: i64, qty: i64, kind: &str, document_id: Option<i64>, reason: &str, user_id: i64) -> AppResult<()> {
    let row: Option<(bool, i64, String)> = conn
        .query_row("SELECT track_stock, stock_qty, name FROM products WHERE id = ?1", [product_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()?;
    let Some((tracked, current, name)) = row else { return Err(AppError::not_found("product")) };
    if !tracked || qty == 0 {
        return Ok(());
    }
    if qty < 0 && current + qty < 0 && settings::get(conn, "stock.allowNegative")? != "1" {
        return Err(AppError::conflict_with("errors.stock.insufficient", json!({ "product": name })));
    }
    conn.execute(
        "INSERT INTO stock_movements(product_id, document_id, kind, qty, reason, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![product_id, document_id, kind, qty, reason, user_id],
    )?;
    conn.execute("UPDATE products SET stock_qty = stock_qty + ?1, updated_at = datetime('now', 'localtime') WHERE id = ?2", params![qty, product_id])?;
    Ok(())
}

/// Sets a product's stock to a counted quantity by recording the difference as an adjustment.
pub fn stock_adjust(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let product_id = id_of(&payload, "productId")?;
    let counted = payload.get("countedQty").and_then(Value::as_i64).ok_or_else(|| AppError::invalid("errors.badPayload"))?;
    let reason = text_of(&payload, "reason");
    if reason.is_empty() { return Err(AppError::invalid("errors.stock.reasonRequired")); }
    if counted < 0 { return Err(AppError::invalid("errors.document.badQty")); }
    let tx = conn.transaction()?;
    let (tracked, current): (bool, i64) = tx
        .query_row("SELECT track_stock, stock_qty FROM products WHERE id = ?1", [product_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::not_found("product"))?;
    if !tracked { return Err(AppError::conflict("errors.stock.notTracked")); }
    let delta = counted - current;
    apply_movement(&tx, product_id, delta, "adjustment", None, &reason, me.user_id)?;
    log(&tx, Some(me.user_id), "stock.adjust", "product", Some(product_id), &format!("{current} -> {counted}: {reason}"))?;
    tx.commit()?;
    Ok(json!({ "delta": delta }))
}

pub fn stock_list(conn: &Connection, payload: Value) -> AppResult<Value> {
    let query = text_of(&payload, "query");
    let low_only = payload.get("lowOnly").and_then(Value::as_bool).unwrap_or(false);
    let (limit, offset) = page(&payload);
    const FILTER: &str = "FROM products p LEFT JOIN categories c ON c.id = p.category_id
        WHERE p.active = 1 AND p.track_stock = 1 AND (?1 = '' OR p.name LIKE '%' || ?1 || '%' OR p.sku = ?1)
        AND (NOT ?2 OR p.stock_qty <= p.min_qty)";
    let (total, raw_value): (i64, i64) = conn.query_row(
        &format!("SELECT COUNT(*), COALESCE(SUM(p.cost * p.stock_qty), 0) {FILTER}"),
        params![query, low_only],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let mut statement = conn.prepare(&format!(
        "SELECT p.id, p.sku, p.name, c.name, p.unit, p.stock_qty, p.min_qty, p.cost {FILTER} ORDER BY p.name COLLATE NOCASE LIMIT ?3 OFFSET ?4"
    ))?;
    let rows: Vec<Value> = statement
        .query_map(params![query, low_only, limit, offset], |row| {
            let (stock, cost): (i64, i64) = (row.get(5)?, row.get(7)?);
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "sku": row.get::<_, Option<String>>(1)?.unwrap_or_default(), "name": row.get::<_, String>(2)?,
                "categoryName": row.get::<_, Option<String>>(3)?, "unit": row.get::<_, String>(4)?, "stockQty": stock,
                "minQty": row.get::<_, i64>(6)?, "cost": cost, "value": cost_value(cost, stock)
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "total": total, "value": div_round(raw_value as i128, 1000) }))
}

pub fn stock_movements(conn: &Connection, payload: Value) -> AppResult<Value> {
    let product = payload.get("productId").and_then(Value::as_i64);
    let from = text_of(&payload, "from");
    let to = text_of(&payload, "to");
    let (limit, offset) = page(&payload);
    const FILTER: &str = "FROM stock_movements m JOIN products p ON p.id = m.product_id JOIN users u ON u.id = m.user_id
        LEFT JOIN documents d ON d.id = m.document_id
        WHERE (?1 IS NULL OR m.product_id = ?1) AND (?2 = '' OR date(m.created_at) >= ?2) AND (?3 = '' OR date(m.created_at) <= ?3)";
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) {FILTER}"), params![product, from, to], |row| row.get(0))?;
    let mut statement = conn.prepare(&format!(
        "SELECT m.id, m.created_at, m.product_id, p.name, m.kind, m.qty, m.reason, u.display_name, m.document_id, d.number
         {FILTER} ORDER BY m.id DESC LIMIT ?4 OFFSET ?5"
    ))?;
    let rows: Vec<Value> = statement
        .query_map(params![product, from, to, limit, offset], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "createdAt": row.get::<_, String>(1)?, "productId": row.get::<_, i64>(2)?,
                "productName": row.get::<_, String>(3)?, "kind": row.get::<_, String>(4)?, "qty": row.get::<_, i64>(5)?,
                "reason": row.get::<_, String>(6)?, "userName": row.get::<_, String>(7)?, "documentId": row.get::<_, Option<i64>>(8)?,
                "documentNumber": row.get::<_, Option<String>>(9)?
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "total": total }))
}

#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn an_adjustment_sets_the_counted_quantity() {
        let state = admin_state();
        let id = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        assert_eq!(call(&state, "stock_adjust", json!({ "productId": id, "countedQty": 5_000, "reason": "inventaire" }))["delta"], 5_000);
        assert_eq!(call(&state, "stock_adjust", json!({ "productId": id, "countedQty": 3_000, "reason": "casse" }))["delta"], -2_000);
        assert_eq!(call(&state, "get_product", json!({ "id": id }))["stockQty"], 3_000);
        let movements = call(&state, "stock_movements", json!({ "productId": id }));
        assert_eq!((movements["total"].as_i64(), movements["rows"][0]["qty"].as_i64()), (Some(2), Some(-2_000)));
        assert_eq!(fail(&state, "stock_adjust", json!({ "productId": id, "countedQty": 1, "reason": " " })).message, "errors.stock.reasonRequired");
        assert_stock_consistent(&state);
    }

    #[test]
    fn negative_stock_is_refused_when_not_allowed() {
        let state = admin_state();
        let id = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        call(&state, "save_settings", json!({ "values": { "stock.allowNegative": "0" } }));
        let conn = state.db.lock().unwrap();
        let problem = super::apply_movement(&conn, id, -1_000, "sale", None, "", 1).unwrap_err();
        assert_eq!((problem.message.as_str(), problem.params["product"].as_str()), ("errors.stock.insufficient", Some("Café")));
    }

    #[test]
    fn the_stock_list_values_stock_at_cost_and_filters_low_stock() {
        let state = admin_state();
        let a = create_product(&state, "A1", "Café", 15_000, 12_000, 0); // cost 7 500
        create_product(&state, "B1", "Thé", 9_000, 8_000, 0);
        set_stock(&state, a, 2_000);
        let list = call(&state, "stock_list", json!({}));
        assert_eq!((list["total"].as_i64(), list["value"].as_i64()), (Some(2), Some(15_000)));
        assert_eq!(call(&state, "stock_list", json!({ "lowOnly": true }))["total"], 1);
    }

    #[test]
    fn a_product_with_movements_is_archived_not_deleted() {
        let state = admin_state();
        let id = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        set_stock(&state, id, 1_000);
        assert_eq!(call(&state, "delete_product", json!({ "id": id }))["archived"], true);
    }
}
```

- [ ] **Step 3: Add the test helpers** to `test_support.rs`

```rust
pub fn set_stock(state: &AppState, product_id: i64, qty: i64) {
    call(state, "stock_adjust", json!({ "productId": product_id, "countedQty": qty, "reason": "test" }));
}

/// The ledger invariant: every tracked product's cached stock equals the sum of its movements.
pub fn assert_stock_consistent(state: &AppState) {
    let conn = state.db.lock().unwrap();
    let broken: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM products p WHERE p.track_stock = 1
             AND p.stock_qty != COALESCE((SELECT SUM(m.qty) FROM stock_movements m WHERE m.product_id = p.id), 0)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(broken, 0, "products.stock_qty differs from the sum of stock_movements");
}
```

- [ ] **Step 4: Register the modules and the arms**

`lib.rs`: add `pub mod numbering;`. `commands/mod.rs`: add `pub mod stock;`. In `dispatch.rs`, add `stock` to the `use` line and these arms:

```rust
        "stock_list" => stock::stock_list(conn, payload),
        "stock_movements" => stock::stock_movements(conn, payload),
        "stock_adjust" => stock::stock_adjust(conn, me()?, payload),
```

- [ ] **Step 5: Run the tests**

Run: `npm run test:rust` → PASS, 31 tests.

- [ ] **Step 6: Commit**

```powershell
git add -A
git commit -m "feat: stock ledger, adjustments, document numbering"
```

### Task 11: Stock screens

**Files:**
- Create: `src/screens/Stock.svelte`, `src/screens/StockAdjustDialog.svelte`, `src/screens/StockMovements.svelte`, `src/langs/{fr,en,ar}/stock.json`
- Modify: `src/lib/i18n.svelte.ts` (`stock`), `Shell.svelte` (`stock: Stock`)

**Interfaces:**
- Consumes: `stock_list`, `stock_movements`, `stock_adjust`; `money`, `qty`; `Dialog`, `QtyInput`.
- Produces: `StockRow` and `StockMovement` types, local to these screens.

- [ ] **Step 1: Write the `stock` language files**

`src/langs/fr/stock.json`:

```json
{
  "title": "Stock", "search": "Rechercher un article", "lowOnly": "Seulement le stock bas", "value": "Valeur du stock : {value}",
  "columns": { "product": "Article", "stock": "Stock", "min": "Minimum", "cost": "Prix d'achat", "value": "Valeur" },
  "adjust": { "action": "Corriger", "title": "Corriger le stock de {product}", "current": "Stock actuel : {qty}", "counted": "Quantité comptée", "reason": "Motif", "done": "Stock corrigé ({delta})." },
  "movements": { "action": "Mouvements", "title": "Mouvements de stock", "allProducts": "Tous les articles", "document": "Document",
    "kinds": { "sale": "Vente", "return": "Retour", "receipt": "Réception", "adjustment": "Correction", "cancel": "Annulation" } }
}
```

`src/langs/en/stock.json`:

```json
{
  "title": "Stock", "search": "Search a product", "lowOnly": "Low stock only", "value": "Stock value: {value}",
  "columns": { "product": "Product", "stock": "Stock", "min": "Minimum", "cost": "Cost price", "value": "Value" },
  "adjust": { "action": "Correct", "title": "Correct the stock of {product}", "current": "Current stock: {qty}", "counted": "Counted quantity", "reason": "Reason", "done": "Stock corrected ({delta})." },
  "movements": { "action": "Movements", "title": "Stock movements", "allProducts": "All products", "document": "Document",
    "kinds": { "sale": "Sale", "return": "Return", "receipt": "Receipt", "adjustment": "Correction", "cancel": "Cancellation" } }
}
```

`src/langs/ar/stock.json`:

```json
{
  "title": "المخزون", "search": "البحث عن منتج", "lowOnly": "المخزون المنخفض فقط", "value": "قيمة المخزون: {value}",
  "columns": { "product": "المنتج", "stock": "المخزون", "min": "الحد الأدنى", "cost": "سعر الشراء", "value": "القيمة" },
  "adjust": { "action": "تصحيح", "title": "تصحيح مخزون {product}", "current": "المخزون الحالي: {qty}", "counted": "الكمية المعدودة", "reason": "السبب", "done": "تم تصحيح المخزون ({delta})." },
  "movements": { "action": "الحركات", "title": "حركات المخزون", "allProducts": "كل المنتجات", "document": "الوثيقة",
    "kinds": { "sale": "بيع", "return": "إرجاع", "receipt": "استلام", "adjustment": "تصحيح", "cancel": "إلغاء" } }
}
```

Add `stock: typeof import('../langs/fr/stock.json');` to `Reference`.

- [ ] **Step 2: Write the three components**

`StockAdjustDialog.svelte`:
- Props: `open` (bindable), `product: { id: number; name: string; stockQty: number } | null`, `ondone: () => void`.
- Shows `t('stock.adjust.current', { qty: qty(product.stockQty) })`.
- A `QtyInput` for the counted quantity starts at the current stock. A required reason field.
- Confirm calls `stock_adjust { productId, countedQty, reason }`, toasts `t('stock.adjust.done', { delta: qty(result.delta) })`, closes and calls `ondone`.

`StockMovements.svelte`:
- A wide `Dialog` with props `open` (bindable) and `productId: number | null`.
- Date fields "from" and "to" (`<input type="date">`), then a table: date and time, product, kind as `t(\`stock.movements.kinds.${kind}\`)`, quantity signed and coloured (`.num`, positive in `var(--success)`, negative in `var(--danger)`), reason, user and document number.
- Paged by 50 like Products.

`Stock.svelte`:
- The toolbar has the title, a search field (debounced), a "low only" checkbox and a "Mouvements" button.
- The table columns are reference, product, stock, minimum, cost price and value. A row at or under its minimum has a `badge warning`.
- When `can('stock.adjust')` each row has a "Corriger" button that opens `StockAdjustDialog`. The "Mouvements" action of a row opens `StockMovements` for that product.
- The footer shows `t('stock.value', { value: money(result.value) })` and the pager.

- [ ] **Step 3: Register and try it**

Add `stock: Stock` to `SCREENS` in `Shell.svelte`. Run: `npm run check` → 0 errors.
In the app: correct a product from 0 to 12, then to 10. The movements list shows +12 and −2, the reason and the user. "Seulement le stock bas" lists products at or below their minimum. The stock value equals Σ cost × quantity.

- [ ] **Step 4: Commit**

```powershell
git add -A
git commit -m "feat: stock screens"
```

---

## Phase 5 — Registers, documents and POS (backend)

### Task 12: Cash registers (caisses)

**Files:**
- Create: `src-tauri/src/commands/registers.rs`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod registers;`), `dispatch.rs`, `test_support.rs`

**Interfaces:**
- Consumes: `settings::get`, `permissions::require`, `id_of`, `text_of`, `page`.
- Produces:
  - `registers::require_open(&Connection, session_id) -> AppResult<i64>` returns the register id. The errors are `not_found("session")` and `conflict("errors.register.closed")`.
  - `registers::expected_cash(&Connection, session_id) -> AppResult<i64>`
  - `RegisterReport` JSON:

```json
{ "session": { "id", "registerId", "registerName", "openedByName", "openedAt", "closedByName", "closedAt", "open",
               "openingFloat", "countedCash", "expectedCash", "difference", "note" },
  "tickets": { "count", "total", "tax" }, "credits": { "count", "total" }, "cancelled",
  "byMethod": [{ "method", "amount" }], "cashIn", "cashOut",
  "movements": [{ "kind", "amount", "reason", "userName", "createdAt" }] }
```

`expectedCash` and `difference` are `null` while the session is open, when blind closing is on and the caller lacks `registers.manage`.
  - Test helper `open_register(state, float) -> i64`, which returns the session id of register 1.

- [ ] **Step 1: Write `src-tauri/src/commands/registers.rs`**

```rust
use crate::commands::activity::log;
use crate::commands::{id_of, page, settings, text_of};
use crate::error::{AppError, AppResult};
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

fn open_session_of(conn: &Connection, register_id: i64) -> AppResult<Value> {
    Ok(conn
        .query_row(
            "SELECT s.id, s.opened_by, u.display_name, s.opened_at, s.opening_float FROM register_sessions s
             JOIN users u ON u.id = s.opened_by WHERE s.register_id = ?1 AND s.closed_at IS NULL",
            [register_id],
            |row| {
                Ok(json!({ "id": row.get::<_, i64>(0)?, "openedBy": row.get::<_, i64>(1)?, "openedByName": row.get::<_, String>(2)?,
                           "openedAt": row.get::<_, String>(3)?, "openingFloat": row.get::<_, i64>(4)? }))
            },
        )
        .optional()?
        .unwrap_or(Value::Null))
}

pub fn list_registers(conn: &Connection) -> AppResult<Value> {
    let mut statement = conn.prepare("SELECT id, name, active FROM registers ORDER BY name")?;
    let registers: Vec<(i64, String, bool)> = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?.collect::<Result<_, _>>()?;
    let mut rows = Vec::new();
    for (id, name, active) in registers {
        rows.push(json!({ "id": id, "name": name, "active": active, "session": open_session_of(conn, id)? }));
    }
    Ok(Value::Array(rows))
}

pub fn save_register(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let name = text_of(&payload, "name");
    if name.is_empty() { return Err(AppError::invalid("errors.register.nameRequired")); }
    let active = payload.get("active").and_then(Value::as_bool).unwrap_or(true);
    let wanted = payload.get("id").and_then(Value::as_i64);
    let taken: Option<i64> = conn.query_row("SELECT id FROM registers WHERE name = ?1", [&name], |row| row.get(0)).optional()?;
    if taken.is_some() && taken != wanted { return Err(AppError::conflict("errors.register.nameTaken")); }
    let id = match wanted {
        Some(id) => {
            if conn.execute("UPDATE registers SET name = ?1, active = ?2 WHERE id = ?3", params![name, active, id])? == 0 {
                return Err(AppError::not_found("register"));
            }
            id
        }
        None => {
            conn.execute("INSERT INTO registers(name, active) VALUES (?1, ?2)", params![name, active])?;
            conn.last_insert_rowid()
        }
    };
    log(conn, Some(me.user_id), "register.save", "register", Some(id), &name)?;
    Ok(json!({ "id": id }))
}

pub fn register_open(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let register_id = id_of(&payload, "registerId")?;
    let float = payload.get("openingFloat").and_then(Value::as_i64).unwrap_or(0);
    if float < 0 { return Err(AppError::invalid("errors.badPayload")); }
    let tx = conn.transaction()?;
    let active: bool = tx
        .query_row("SELECT active FROM registers WHERE id = ?1", [register_id], |row| row.get(0))
        .optional()?
        .ok_or_else(|| AppError::not_found("register"))?;
    if !active { return Err(AppError::not_found("register")); }
    if !open_session_of(&tx, register_id)?.is_null() { return Err(AppError::conflict("errors.register.alreadyOpen")); }
    tx.execute("INSERT INTO register_sessions(register_id, opened_by, opening_float) VALUES (?1, ?2, ?3)", params![register_id, me.user_id, float])?;
    let session = tx.last_insert_rowid();
    log(&tx, Some(me.user_id), "register.open", "registerSession", Some(session), &float.to_string())?;
    tx.commit()?;
    Ok(json!({ "sessionId": session }))
}

pub fn register_current(conn: &Connection, payload: Value) -> AppResult<Value> {
    open_session_of(conn, id_of(&payload, "registerId")?)
}

/// The register id of an open session; the POS, cash movements, closing and payments call it first.
pub fn require_open(conn: &Connection, session_id: i64) -> AppResult<i64> {
    let (register, closed): (i64, Option<String>) = conn
        .query_row("SELECT register_id, closed_at FROM register_sessions WHERE id = ?1", [session_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::not_found("session"))?;
    if closed.is_some() { return Err(AppError::conflict("errors.register.closed")); }
    Ok(register)
}

pub fn cash_move(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let session = id_of(&payload, "sessionId")?;
    let kind = text_of(&payload, "kind");
    let amount = payload.get("amount").and_then(Value::as_i64).unwrap_or(0);
    let reason = text_of(&payload, "reason");
    if !matches!(kind.as_str(), "in" | "out") || amount <= 0 { return Err(AppError::invalid("errors.badPayload")); }
    if reason.is_empty() { return Err(AppError::invalid("errors.register.reasonRequired")); }
    require_open(conn, session)?;
    conn.execute(
        "INSERT INTO cash_movements(session_id, kind, amount, reason, user_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![session, kind, amount, reason, me.user_id],
    )?;
    let id = conn.last_insert_rowid();
    log(conn, Some(me.user_id), &format!("register.cash.{kind}"), "registerSession", Some(session), &format!("{amount}: {reason}"))?;
    Ok(json!({ "id": id }))
}

/// Opening float + cash received − cash refunded (credits) + cash in − cash out, over documents not cancelled.
pub fn expected_cash(conn: &Connection, session_id: i64) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT s.opening_float
           + COALESCE((SELECT SUM(CASE WHEN d.kind = 'credit' THEN -p.amount ELSE p.amount END) FROM payments p
                       JOIN documents d ON d.id = p.document_id
                       WHERE p.session_id = s.id AND p.method = 'cash' AND d.status != 'cancelled'), 0)
           + COALESCE((SELECT SUM(CASE WHEN m.kind = 'in' THEN m.amount ELSE -m.amount END) FROM cash_movements m WHERE m.session_id = s.id), 0)
         FROM register_sessions s WHERE s.id = ?1",
        [session_id],
        |row| row.get(0),
    )?)
}

pub fn register_close(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let session = id_of(&payload, "sessionId")?;
    let counted = payload.get("countedCash").and_then(Value::as_i64).ok_or_else(|| AppError::invalid("errors.badPayload"))?;
    if counted < 0 { return Err(AppError::invalid("errors.badPayload")); }
    let note = text_of(&payload, "note");
    let tx = conn.transaction()?;
    require_open(&tx, session)?;
    let expected = expected_cash(&tx, session)?;
    tx.execute(
        "UPDATE register_sessions SET closed_by = ?1, closed_at = datetime('now', 'localtime'), expected_cash = ?2, counted_cash = ?3, note = ?4 WHERE id = ?5",
        params![me.user_id, expected, counted, note, session],
    )?;
    log(&tx, Some(me.user_id), "register.close", "registerSession", Some(session), &format!("expected {expected}, counted {counted}"))?;
    tx.commit()?;
    Ok(json!({ "expected": expected, "counted": counted, "difference": counted - expected }))
}

pub fn register_sessions(conn: &Connection, payload: Value) -> AppResult<Value> {
    let register = payload.get("registerId").and_then(Value::as_i64);
    let from = text_of(&payload, "from");
    let to = text_of(&payload, "to");
    let (limit, offset) = page(&payload);
    const FILTER: &str = "FROM register_sessions s JOIN registers r ON r.id = s.register_id JOIN users o ON o.id = s.opened_by
        LEFT JOIN users c ON c.id = s.closed_by
        WHERE (?1 IS NULL OR s.register_id = ?1) AND (?2 = '' OR date(s.opened_at) >= ?2) AND (?3 = '' OR date(s.opened_at) <= ?3)";
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) {FILTER}"), params![register, from, to], |row| row.get(0))?;
    let mut statement = conn.prepare(&format!(
        "SELECT s.id, r.name, o.display_name, s.opened_at, c.display_name, s.closed_at, s.opening_float, s.expected_cash, s.counted_cash
         {FILTER} ORDER BY s.id DESC LIMIT ?4 OFFSET ?5"
    ))?;
    let rows: Vec<Value> = statement
        .query_map(params![register, from, to, limit, offset], |row| {
            let (expected, counted): (Option<i64>, Option<i64>) = (row.get(7)?, row.get(8)?);
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "registerName": row.get::<_, String>(1)?, "openedByName": row.get::<_, String>(2)?,
                "openedAt": row.get::<_, String>(3)?, "closedByName": row.get::<_, Option<String>>(4)?, "closedAt": row.get::<_, Option<String>>(5)?,
                "openingFloat": row.get::<_, i64>(6)?, "expectedCash": expected, "countedCash": counted,
                "difference": counted.zip(expected).map(|(counted, expected)| counted - expected)
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "total": total }))
}

pub fn register_report(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let session = id_of(&payload, "sessionId")?;
    let header = conn
        .query_row(
            "SELECT s.id, s.register_id, r.name, s.opened_by, o.display_name, s.opened_at, c.display_name, s.closed_at,
                    s.opening_float, s.counted_cash, s.expected_cash, s.note
             FROM register_sessions s JOIN registers r ON r.id = s.register_id JOIN users o ON o.id = s.opened_by
             LEFT JOIN users c ON c.id = s.closed_by WHERE s.id = ?1",
            [session],
            |row| {
                Ok((row.get::<_, i64>(3)?, row.get::<_, Option<String>>(7)?, row.get::<_, Option<i64>>(9)?, row.get::<_, Option<i64>>(10)?, json!({
                    "id": row.get::<_, i64>(0)?, "registerId": row.get::<_, i64>(1)?, "registerName": row.get::<_, String>(2)?,
                    "openedByName": row.get::<_, String>(4)?, "openedAt": row.get::<_, String>(5)?, "closedByName": row.get::<_, Option<String>>(6)?,
                    "closedAt": row.get::<_, Option<String>>(7)?, "openingFloat": row.get::<_, i64>(8)?, "note": row.get::<_, String>(11)?
                })))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("session"))?;
    let (opened_by, closed_at, counted, stored_expected, mut summary) = header;
    if opened_by != me.user_id && !me.can("registers.manage") { return Err(AppError::conflict("errors.register.notYours")); }
    let open = closed_at.is_none();
    let blind = open && settings::get(conn, "registers.blindClose")? == "1" && !me.can("registers.manage");
    let expected = if open { expected_cash(conn, session)? } else { stored_expected.unwrap_or(0) };
    summary["open"] = json!(open);
    summary["countedCash"] = json!(counted);
    summary["expectedCash"] = if blind { Value::Null } else { json!(expected) };
    summary["difference"] = json!(counted.map(|counted| counted - expected));

    let totals = |kind: &str| -> AppResult<(i64, i64, i64)> {
        Ok(conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(total_ttc), 0), COALESCE(SUM(total_tax), 0) FROM documents
             WHERE register_session_id = ?1 AND kind = ?2 AND status = 'validated'",
            params![session, kind],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?)
    };
    let (ticket_count, ticket_total, ticket_tax) = totals("ticket")?;
    let (credit_count, credit_total, _) = totals("credit")?;
    let cancelled: i64 = conn.query_row(
        "SELECT COUNT(*) FROM documents WHERE register_session_id = ?1 AND status = 'cancelled'",
        [session],
        |row| row.get(0),
    )?;
    let mut statement = conn.prepare(
        "SELECT p.method, SUM(CASE WHEN d.kind = 'credit' THEN -p.amount ELSE p.amount END) FROM payments p
         JOIN documents d ON d.id = p.document_id WHERE p.session_id = ?1 AND d.status != 'cancelled' GROUP BY p.method ORDER BY p.method",
    )?;
    let by_method: Vec<Value> = statement
        .query_map([session], |row| Ok(json!({ "method": row.get::<_, String>(0)?, "amount": row.get::<_, i64>(1)? })))?
        .collect::<Result<_, _>>()?;
    let mut statement = conn.prepare(
        "SELECT m.kind, m.amount, m.reason, u.display_name, m.created_at FROM cash_movements m JOIN users u ON u.id = m.user_id
         WHERE m.session_id = ?1 ORDER BY m.id",
    )?;
    let movements: Vec<Value> = statement
        .query_map([session], |row| {
            Ok(json!({ "kind": row.get::<_, String>(0)?, "amount": row.get::<_, i64>(1)?, "reason": row.get::<_, String>(2)?,
                       "userName": row.get::<_, String>(3)?, "createdAt": row.get::<_, String>(4)? }))
        })?
        .collect::<Result<_, _>>()?;
    let sum = |kind: &str| movements.iter().filter(|m| m["kind"] == kind).map(|m| m["amount"].as_i64().unwrap_or(0)).sum::<i64>();
    Ok(json!({
        "session": summary,
        "tickets": { "count": ticket_count, "total": ticket_total, "tax": ticket_tax },
        "credits": { "count": credit_count, "total": credit_total },
        "cancelled": cancelled, "byMethod": by_method, "cashIn": sum("in"), "cashOut": sum("out"), "movements": movements
    }))
}

#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn a_register_opens_once_and_closes_with_a_variance() {
        let state = admin_state();
        let session = open_register(&state, 10_000);
        assert_eq!(fail(&state, "register_open", json!({ "registerId": 1, "openingFloat": 0 })).message, "errors.register.alreadyOpen");
        call(&state, "cash_move", json!({ "sessionId": session, "kind": "in", "amount": 5_000, "reason": "monnaie" }));
        call(&state, "cash_move", json!({ "sessionId": session, "kind": "out", "amount": 2_000, "reason": "achat fournitures" }));
        assert_eq!(fail(&state, "cash_move", json!({ "sessionId": session, "kind": "out", "amount": 1, "reason": "" })).message, "errors.register.reasonRequired");
        let closed = call(&state, "register_close", json!({ "sessionId": session, "countedCash": 12_500, "note": "" }));
        assert_eq!((closed["expected"].as_i64(), closed["difference"].as_i64()), (Some(13_000), Some(-500)));
        assert_eq!(fail(&state, "cash_move", json!({ "sessionId": session, "kind": "in", "amount": 1, "reason": "x" })).message, "errors.register.closed");
        assert!(call(&state, "register_current", json!({ "registerId": 1 })).is_null());
    }

    #[test]
    fn a_cashier_sees_only_the_report_of_own_sessions_and_blind() {
        let state = admin_state();
        let admins = open_register(&state, 0);
        login_as_cashier(&state);
        assert_eq!(fail(&state, "register_report", json!({ "sessionId": admins })).message, "errors.register.notYours");
        login_as_admin(&state);
        call(&state, "register_close", json!({ "sessionId": admins, "countedCash": 0, "note": "" }));
        login_as_cashier(&state);
        let own = call(&state, "register_open", json!({ "registerId": 1, "openingFloat": 3_000 }))["sessionId"].as_i64().unwrap();
        let report = call(&state, "register_report", json!({ "sessionId": own }));
        assert!(report["session"]["expectedCash"].is_null());
        assert_eq!(report["session"]["openingFloat"], 3_000);
    }

    #[test]
    fn opening_needs_registers_operate() {
        let state = admin_state();
        login_with_permissions(&state, "seller", &["pos.sell"]);
        assert_eq!(fail(&state, "register_open", json!({ "registerId": 1, "openingFloat": 0 })).message, "registers.operate");
    }
}
```

- [ ] **Step 2: Add the test helper** to `test_support.rs`

```rust
/// Opens register 1 with a float and returns the session id.
pub fn open_register(state: &AppState, float: i64) -> i64 {
    call(state, "register_open", json!({ "registerId": 1, "openingFloat": float }))["sessionId"].as_i64().unwrap()
}
```

- [ ] **Step 3: Add the arms** to `dispatch.rs` (add `registers` to the `use` line)

```rust
        "list_registers" => registers::list_registers(conn),
        "save_register" => registers::save_register(conn, me()?, payload),
        "register_open" => registers::register_open(conn, me()?, payload),
        "register_current" => registers::register_current(conn, payload),
        "cash_move" => registers::cash_move(conn, me()?, payload),
        "register_close" => registers::register_close(conn, me()?, payload),
        "register_sessions" => registers::register_sessions(conn, payload),
        "register_report" => registers::register_report(conn, me()?, payload),
```

- [ ] **Step 4: Run the tests**

Run: `npm run test:rust` → PASS, 34 tests.

- [ ] **Step 5: Commit**

```powershell
git add -A
git commit -m "feat: cash registers with sessions, cash movements and Z report"
```

### Task 13: Documents (bons de livraison, factures, avoirs, bons de réception)

**Files:**
- Create: `src-tauri/src/commands/documents.rs`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod documents;`), `dispatch.rs`

**Interfaces:**
- Consumes: `stock::apply_movement`, `numbering::next_number`, `registers::require_open`, `customers::customer_row`, `settings::get`, `money::{line_total, split_tax, div_round}`.
- Produces (used by the POS, Task 14):

```rust
pub struct LineInput { product_id: Option<i64>, source_line_id: Option<i64>, sku: String, label: String, unit: String,
                       qty: i64, unit_price: i64, discount_bp: i64, tax_rate: i64 }   // all pub, Deserialize camelCase
pub struct DocumentInput { id: Option<i64>, kind: String, date: String, customer_id: Option<i64>, supplier_name: String,
                           price_level_id: Option<i64>, note: String, discount: i64, lines: Vec<LineInput>, source_id: Option<i64> }
pub struct Totals { ht: i64, tax: i64, ttc: i64, by_rate: Vec<(i64, i64, i64)> }
pub fn compute_totals(lines: &[(i64, i64)], discount: i64) -> Totals          // (line total, rate)
pub fn write_draft(conn: &Connection, me: &Session, input: &DocumentInput) -> AppResult<i64>
pub fn validate_in(conn: &Connection, me: &Session, id: i64) -> AppResult<String>
```

  - `Document` JSON (`get_document`): `{ id, kind, number, status, date, customerId, customer, supplierName, priceLevelId, sourceId, sourceNumber, registerSessionId, userName, note, discount, totalHt, totalTax, totalTtc, paid, changeGiven, cancelReason, createdAt, validatedAt, lines: [{ id, productId, sourceLineId, sku, label, unit, qty, unitPrice, discountBp, taxRate, total }], payments: [{ id, method, amount, createdAt, userName }], byRate: [{ rate, ht, tax }] }`
  - `DocumentRow` JSON (`list_documents`): `{ id, kind, number, status, date, customerName, supplierName, userName, totalTtc, paid }`
  - `PrintData` JSON (`document_print_data`) is defined in Task 15; this task produces exactly that shape.

- [ ] **Step 1: Write `src-tauri/src/commands/documents.rs`**

```rust
use crate::commands::activity::log;
use crate::commands::customers::customer_row;
use crate::commands::{id_of, page, registers, settings, stock, text_of, today};
use crate::error::{AppError, AppResult};
use crate::money::{div_round, line_total, split_tax};
use crate::numbering::next_number;
use crate::permissions::require;
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const EDITABLE_KINDS: &[&str] = &["delivery", "invoice", "credit", "receipt"];
const CONVERSIONS: &[(&str, &str)] = &[("delivery", "invoice"), ("ticket", "invoice"), ("ticket", "credit"), ("invoice", "credit")];
const METHODS: &[&str] = &["cash", "card", "transfer", "cheque", "other"];

fn default_unit() -> String { "pc".into() }

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LineInput {
    pub product_id: Option<i64>,
    #[serde(default)]
    pub source_line_id: Option<i64>,
    #[serde(default)]
    pub sku: String,
    pub label: String,
    #[serde(default = "default_unit")]
    pub unit: String,
    pub qty: i64,
    pub unit_price: i64,
    #[serde(default)]
    pub discount_bp: i64,
    #[serde(default)]
    pub tax_rate: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInput {
    pub id: Option<i64>,
    pub kind: String,
    pub date: String,
    pub customer_id: Option<i64>,
    #[serde(default)]
    pub supplier_name: String,
    pub price_level_id: Option<i64>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub discount: i64,
    pub lines: Vec<LineInput>,
    #[serde(default)]
    pub source_id: Option<i64>,
}

pub struct Totals {
    pub ht: i64,
    pub tax: i64,
    pub ttc: i64,
    pub by_rate: Vec<(i64, i64, i64)>,
}

/// Totals of (line total TTC, tax rate) pairs less a document discount. The discount is shared between the tax
/// rates in proportion to their amounts; the last rate takes the rounding remainder, so the parts add up to TTC.
pub fn compute_totals(lines: &[(i64, i64)], discount: i64) -> Totals {
    let gross: i64 = lines.iter().map(|(total, _)| total).sum();
    let discount = discount.clamp(0, gross.max(0));
    let ttc = gross - discount;
    let mut groups: BTreeMap<i64, i64> = BTreeMap::new();
    for (total, rate) in lines {
        *groups.entry(*rate).or_default() += total;
    }
    let count = groups.len();
    let mut allocated = 0;
    let mut by_rate = Vec::new();
    for (index, (rate, amount)) in groups.into_iter().enumerate() {
        let share = if index + 1 == count { ttc - allocated } else if gross == 0 { 0 } else { amount - div_round(discount as i128 * amount as i128, gross as i128) };
        allocated += share;
        let (ht, tax) = split_tax(share, rate);
        by_rate.push((rate, ht, tax));
    }
    Totals { ht: by_rate.iter().map(|part| part.1).sum(), tax: by_rate.iter().map(|part| part.2).sum(), ttc, by_rate }
}

#[derive(Clone, Copy)]
enum Action {
    Edit,
    Validate,
}

/// Receipts belong to the storekeeper (`stock.receive`); the other kinds to `documents.create` / `documents.validate`.
fn require_for(me: &Session, kind: &str, action: Action) -> AppResult<()> {
    let permission = match (kind, action) {
        ("receipt", _) => "stock.receive",
        (_, Action::Edit) => "documents.create",
        (_, Action::Validate) => "documents.validate",
    };
    require(me, permission)
}

/// (sign, movement kind) of a document's lines when it is validated. An invoice made from a delivery or a ticket
/// does not move stock again.
fn stock_effect(kind: &str, source_kind: Option<&str>) -> (i64, &'static str) {
    match kind {
        "ticket" | "delivery" => (-1, "sale"),
        "invoice" if matches!(source_kind, Some("delivery") | Some("ticket")) => (0, "sale"),
        "invoice" => (-1, "sale"),
        "credit" => (1, "return"),
        "receipt" => (1, "receipt"),
        _ => (0, "sale"),
    }
}

/// Inserts a draft, or replaces an existing draft's header and lines, and stores its totals.
pub fn write_draft(conn: &Connection, me: &Session, input: &DocumentInput) -> AppResult<i64> {
    if input.date.len() != 10 { return Err(AppError::invalid("errors.document.dateRequired")); }
    if input.kind == "receipt" && input.supplier_name.trim().is_empty() { return Err(AppError::invalid("errors.document.supplierRequired")); }
    if input.lines.iter().any(|line| line.qty <= 0) { return Err(AppError::invalid("errors.document.badQty")); }
    if input.discount < 0 || input.lines.iter().any(|line| line.unit_price < 0 || !(0..=10_000).contains(&line.discount_bp) || line.label.trim().is_empty()) {
        return Err(AppError::invalid("errors.badPayload"));
    }
    let parts: Vec<(i64, i64)> = input.lines.iter().map(|line| (line_total(line.unit_price, line.qty, line.discount_bp), line.tax_rate)).collect();
    let totals = compute_totals(&parts, input.discount);
    let id = match input.id {
        Some(id) => {
            let stored: Option<(String, String)> =
                conn.query_row("SELECT status, kind FROM documents WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
            let (status, kind) = stored.ok_or_else(|| AppError::not_found("document"))?;
            if kind != input.kind { return Err(AppError::invalid("errors.badPayload")); }
            if status != "draft" { return Err(AppError::conflict("errors.document.notDraft")); }
            conn.execute(
                "UPDATE documents SET date = ?1, customer_id = ?2, supplier_name = ?3, price_level_id = ?4, note = ?5, discount = ?6,
                 total_ht = ?7, total_tax = ?8, total_ttc = ?9 WHERE id = ?10",
                params![input.date, input.customer_id, input.supplier_name.trim(), input.price_level_id, input.note, input.discount,
                        totals.ht, totals.tax, totals.ttc, id],
            )?;
            conn.execute("DELETE FROM document_lines WHERE document_id = ?1", [id])?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO documents(kind, date, customer_id, supplier_name, price_level_id, source_id, user_id, note, discount, total_ht, total_tax, total_ttc)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![input.kind, input.date, input.customer_id, input.supplier_name.trim(), input.price_level_id, input.source_id, me.user_id,
                        input.note, input.discount, totals.ht, totals.tax, totals.ttc],
            )?;
            conn.last_insert_rowid()
        }
    };
    for (position, (line, (total, _))) in input.lines.iter().zip(&parts).enumerate() {
        conn.execute(
            "INSERT INTO document_lines(document_id, position, product_id, source_line_id, sku, label, unit, qty, unit_price, discount_bp, tax_rate, total)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, position as i64, line.product_id, line.source_line_id, line.sku, line.label.trim(), line.unit, line.qty,
                    line.unit_price, line.discount_bp, line.tax_rate, total],
        )?;
    }
    Ok(id)
}

/// Moves the stock of a draft, gives it its number and marks it validated. The caller checks status and permission.
pub fn validate_in(conn: &Connection, me: &Session, id: i64) -> AppResult<String> {
    let (kind, date, source_kind): (String, String, Option<String>) = conn.query_row(
        "SELECT d.kind, d.date, s.kind FROM documents d LEFT JOIN documents s ON s.id = d.source_id WHERE d.id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let mut statement = conn.prepare("SELECT product_id, qty, unit_price FROM document_lines WHERE document_id = ?1 ORDER BY position")?;
    let lines: Vec<(Option<i64>, i64, i64)> = statement.query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?.collect::<Result<_, _>>()?;
    if lines.is_empty() { return Err(AppError::invalid("errors.document.noLines")); }
    let (sign, movement) = stock_effect(&kind, source_kind.as_deref());
    for (product, qty, unit_price) in &lines {
        let Some(product) = product else { continue };
        if sign != 0 { stock::apply_movement(conn, *product, sign * qty, movement, Some(id), "", me.user_id)?; }
        if kind == "receipt" { conn.execute("UPDATE products SET cost = ?1 WHERE id = ?2", params![unit_price, product])?; }
    }
    let number = next_number(conn, &kind, &date)?;
    conn.execute(
        "UPDATE documents SET number = ?1, status = 'validated', validated_at = datetime('now', 'localtime') WHERE id = ?2",
        params![number, id],
    )?;
    Ok(number)
}

fn kind_and_status(conn: &Connection, id: i64) -> AppResult<(String, String)> {
    conn.query_row("SELECT kind, status FROM documents WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::not_found("document"))
}

pub fn save_document(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: DocumentInput = serde_json::from_value(payload)?;
    if !EDITABLE_KINDS.contains(&input.kind.as_str()) { return Err(AppError::invalid("errors.badPayload")); }
    require_for(me, &input.kind, Action::Edit)?;
    let tx = conn.transaction()?;
    let id = write_draft(&tx, me, &input)?;
    log(&tx, Some(me.user_id), "document.save", "document", Some(id), &input.kind)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

pub fn delete_draft(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let tx = conn.transaction()?;
    let (kind, status) = kind_and_status(&tx, id)?;
    require_for(me, &kind, Action::Edit)?;
    if status != "draft" { return Err(AppError::conflict("errors.document.notDraft")); }
    tx.execute("DELETE FROM documents WHERE id = ?1", [id])?;
    log(&tx, Some(me.user_id), "document.deleteDraft", "document", Some(id), &kind)?;
    tx.commit()?;
    Ok(Value::Null)
}

pub fn validate_document(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let tx = conn.transaction()?;
    let (kind, status) = kind_and_status(&tx, id)?;
    if kind == "ticket" { return Err(AppError::invalid("errors.badPayload")); }
    require_for(me, &kind, Action::Validate)?;
    if status != "draft" { return Err(AppError::conflict("errors.document.notDraft")); }
    let number = validate_in(&tx, me, id)?;
    log(&tx, Some(me.user_id), "document.validate", "document", Some(id), &number)?;
    tx.commit()?;
    Ok(json!({ "number": number }))
}

/// Cancels a validated document: its stock movements are reversed; its payments no longer count.
/// A document of a closed register session cannot be cancelled (its Z report is final).
pub fn cancel_document(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let reason = text_of(&payload, "reason");
    if reason.is_empty() { return Err(AppError::invalid("errors.document.reasonRequired")); }
    let tx = conn.transaction()?;
    let (_, status) = kind_and_status(&tx, id)?;
    if status != "validated" { return Err(AppError::conflict("errors.document.notValidated")); }
    let session: Option<i64> = tx.query_row("SELECT register_session_id FROM documents WHERE id = ?1", [id], |row| row.get(0))?;
    if let Some(session) = session { registers::require_open(&tx, session)?; }
    let mut statement = tx.prepare("SELECT product_id, qty FROM stock_movements WHERE document_id = ?1 AND kind != 'cancel'")?;
    let moved: Vec<(i64, i64)> = statement.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?;
    drop(statement);
    for (product, qty) in moved {
        stock::apply_movement(&tx, product, -qty, "cancel", Some(id), &reason, me.user_id)?;
    }
    tx.execute("UPDATE documents SET status = 'cancelled', cancel_reason = ?1 WHERE id = ?2", params![reason, id])?;
    log(&tx, Some(me.user_id), "document.cancel", "document", Some(id), &reason)?;
    tx.commit()?;
    Ok(Value::Null)
}

/// A new draft of kind `to` from a validated document: same customer, level, discount and lines (each line
/// remembers its source line). Each source gives at most one non-cancelled document of each target kind.
pub fn convert_document(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let to = text_of(&payload, "to");
    let tx = conn.transaction()?;
    let (kind, status, customer_id, level, discount): (String, String, Option<i64>, Option<i64>, i64) = tx
        .query_row("SELECT kind, status, customer_id, price_level_id, discount FROM documents WHERE id = ?1", [id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })
        .optional()?
        .ok_or_else(|| AppError::not_found("document"))?;
    if status != "validated" || !CONVERSIONS.contains(&(kind.as_str(), to.as_str())) {
        return Err(AppError::invalid("errors.document.cannotConvert"));
    }
    require_for(me, &to, Action::Edit)?;
    let existing: i64 = tx.query_row(
        "SELECT COUNT(*) FROM documents WHERE source_id = ?1 AND kind = ?2 AND status != 'cancelled'",
        params![id, to],
        |row| row.get(0),
    )?;
    if existing > 0 { return Err(AppError::conflict("errors.document.alreadyConverted")); }
    let mut statement = tx.prepare(
        "SELECT id, product_id, sku, label, unit, qty, unit_price, discount_bp, tax_rate FROM document_lines WHERE document_id = ?1 ORDER BY position",
    )?;
    let lines: Vec<LineInput> = statement
        .query_map([id], |row| {
            Ok(LineInput {
                source_line_id: Some(row.get(0)?), product_id: row.get(1)?, sku: row.get(2)?, label: row.get(3)?, unit: row.get(4)?,
                qty: row.get(5)?, unit_price: row.get(6)?, discount_bp: row.get(7)?, tax_rate: row.get(8)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    drop(statement);
    let input = DocumentInput {
        id: None, kind: to.clone(), date: today(), customer_id, supplier_name: String::new(), price_level_id: level,
        note: String::new(), discount, lines, source_id: Some(id),
    };
    let new_id = write_draft(&tx, me, &input)?;
    log(&tx, Some(me.user_id), "document.convert", "document", Some(new_id), &format!("{kind} -> {to}"))?;
    tx.commit()?;
    Ok(json!({ "id": new_id }))
}

pub fn add_payment(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "documentId")?;
    let method = text_of(&payload, "method");
    let amount = payload.get("amount").and_then(Value::as_i64).unwrap_or(0);
    let session = payload.get("sessionId").and_then(Value::as_i64);
    if !METHODS.contains(&method.as_str()) || amount <= 0 { return Err(AppError::invalid("errors.badPayload")); }
    let tx = conn.transaction()?;
    let (kind, status, ttc, paid): (String, String, i64, i64) = tx
        .query_row("SELECT kind, status, total_ttc, paid FROM documents WHERE id = ?1", [id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .optional()?
        .ok_or_else(|| AppError::not_found("document"))?;
    require_for(me, &kind, Action::Edit)?;
    if status != "validated" { return Err(AppError::conflict("errors.document.mustValidate")); }
    if amount > ttc - paid { return Err(AppError::conflict("errors.document.overpaid")); }
    if let Some(session) = session { registers::require_open(&tx, session)?; }
    tx.execute(
        "INSERT INTO payments(document_id, session_id, method, amount, user_id) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, session, method, amount, me.user_id],
    )?;
    tx.execute("UPDATE documents SET paid = paid + ?1 WHERE id = ?2", params![amount, id])?;
    log(&tx, Some(me.user_id), "document.payment", "document", Some(id), &format!("{method} {amount}"))?;
    tx.commit()?;
    Ok(json!({ "paid": paid + amount }))
}

pub fn list_documents(conn: &Connection, payload: Value) -> AppResult<Value> {
    let kind = text_of(&payload, "kind");
    let status = text_of(&payload, "status");
    let from = text_of(&payload, "from");
    let to = text_of(&payload, "to");
    let customer = payload.get("customerId").and_then(Value::as_i64);
    let query = text_of(&payload, "query");
    let (limit, offset) = page(&payload);
    const FILTER: &str = "FROM documents d LEFT JOIN customers c ON c.id = d.customer_id JOIN users u ON u.id = d.user_id
        WHERE (?1 = '' OR d.kind = ?1) AND (?2 = '' OR d.status = ?2) AND (?3 = '' OR d.date >= ?3) AND (?4 = '' OR d.date <= ?4)
        AND (?5 IS NULL OR d.customer_id = ?5)
        AND (?6 = '' OR d.number LIKE '%' || ?6 || '%' OR c.name LIKE '%' || ?6 || '%' OR d.supplier_name LIKE '%' || ?6 || '%')";
    let filters = params![kind, status, from, to, customer, query];
    let (total, sum): (i64, i64) = conn.query_row(
        &format!("SELECT COUNT(*), COALESCE(SUM(CASE WHEN d.status = 'validated' THEN d.total_ttc ELSE 0 END), 0) {FILTER}"),
        filters,
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let mut statement = conn.prepare(&format!(
        "SELECT d.id, d.kind, d.number, d.status, d.date, c.name, d.supplier_name, u.display_name, d.total_ttc, d.paid
         {FILTER} ORDER BY d.date DESC, d.id DESC LIMIT ?7 OFFSET ?8"
    ))?;
    let rows: Vec<Value> = statement
        .query_map(params![kind, status, from, to, customer, query, limit, offset], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "kind": row.get::<_, String>(1)?, "number": row.get::<_, Option<String>>(2)?,
                "status": row.get::<_, String>(3)?, "date": row.get::<_, String>(4)?, "customerName": row.get::<_, Option<String>>(5)?,
                "supplierName": row.get::<_, String>(6)?, "userName": row.get::<_, String>(7)?, "totalTtc": row.get::<_, i64>(8)?,
                "paid": row.get::<_, i64>(9)?
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "total": total, "sumTtc": sum }))
}

fn lines_of(conn: &Connection, id: i64) -> AppResult<Vec<Value>> {
    let mut statement = conn.prepare(
        "SELECT id, product_id, source_line_id, sku, label, unit, qty, unit_price, discount_bp, tax_rate, total
         FROM document_lines WHERE document_id = ?1 ORDER BY position",
    )?;
    let rows = statement.query_map([id], |row| {
        Ok(json!({
            "id": row.get::<_, i64>(0)?, "productId": row.get::<_, Option<i64>>(1)?, "sourceLineId": row.get::<_, Option<i64>>(2)?,
            "sku": row.get::<_, String>(3)?, "label": row.get::<_, String>(4)?, "unit": row.get::<_, String>(5)?, "qty": row.get::<_, i64>(6)?,
            "unitPrice": row.get::<_, i64>(7)?, "discountBp": row.get::<_, i64>(8)?, "taxRate": row.get::<_, i64>(9)?, "total": row.get::<_, i64>(10)?
        }))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn by_rate_of(conn: &Connection, id: i64, discount: i64) -> AppResult<Vec<Value>> {
    let mut statement = conn.prepare("SELECT total, tax_rate FROM document_lines WHERE document_id = ?1")?;
    let parts: Vec<(i64, i64)> = statement.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(compute_totals(&parts, discount).by_rate.into_iter().map(|(rate, ht, tax)| json!({ "rate": rate, "ht": ht, "tax": tax })).collect())
}

pub fn get_document(conn: &Connection, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    let mut document = conn
        .query_row(
            "SELECT d.id, d.kind, d.number, d.status, d.date, d.customer_id, d.supplier_name, d.price_level_id, d.source_id, s.number,
                    d.register_session_id, u.display_name, d.note, d.discount, d.total_ht, d.total_tax, d.total_ttc, d.paid, d.change_given,
                    d.cancel_reason, d.created_at, d.validated_at
             FROM documents d JOIN users u ON u.id = d.user_id LEFT JOIN documents s ON s.id = d.source_id WHERE d.id = ?1",
            [id],
            |row| {
                Ok(json!({
                    "id": row.get::<_, i64>(0)?, "kind": row.get::<_, String>(1)?, "number": row.get::<_, Option<String>>(2)?,
                    "status": row.get::<_, String>(3)?, "date": row.get::<_, String>(4)?, "customerId": row.get::<_, Option<i64>>(5)?,
                    "supplierName": row.get::<_, String>(6)?, "priceLevelId": row.get::<_, Option<i64>>(7)?, "sourceId": row.get::<_, Option<i64>>(8)?,
                    "sourceNumber": row.get::<_, Option<String>>(9)?, "registerSessionId": row.get::<_, Option<i64>>(10)?,
                    "userName": row.get::<_, String>(11)?, "note": row.get::<_, String>(12)?, "discount": row.get::<_, i64>(13)?,
                    "totalHt": row.get::<_, i64>(14)?, "totalTax": row.get::<_, i64>(15)?, "totalTtc": row.get::<_, i64>(16)?,
                    "paid": row.get::<_, i64>(17)?, "changeGiven": row.get::<_, i64>(18)?, "cancelReason": row.get::<_, String>(19)?,
                    "createdAt": row.get::<_, String>(20)?, "validatedAt": row.get::<_, Option<String>>(21)?
                }))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("document"))?;
    document["customer"] = match document["customerId"].as_i64() { Some(customer) => customer_row(conn, customer)?, None => Value::Null };
    document["lines"] = json!(lines_of(conn, id)?);
    document["byRate"] = json!(by_rate_of(conn, id, document["discount"].as_i64().unwrap_or(0))?);
    let mut statement = conn.prepare(
        "SELECT p.id, p.method, p.amount, p.created_at, u.display_name FROM payments p JOIN users u ON u.id = p.user_id WHERE p.document_id = ?1 ORDER BY p.id",
    )?;
    let payments: Vec<Value> = statement
        .query_map([id], |row| {
            Ok(json!({ "id": row.get::<_, i64>(0)?, "method": row.get::<_, String>(1)?, "amount": row.get::<_, i64>(2)?,
                       "createdAt": row.get::<_, String>(3)?, "userName": row.get::<_, String>(4)? }))
        })?
        .collect::<Result<_, _>>()?;
    document["payments"] = json!(payments);
    Ok(document)
}

/// Everything a print template needs (Task 15 `PrintData`), with the company settings.
pub fn document_print_data(conn: &Connection, payload: Value) -> AppResult<Value> {
    let document = get_document(conn, payload)?;
    let get = |key: &str| settings::get(conn, key);
    let customer = &document["customer"];
    Ok(json!({
        "company": { "name": get("company.name")?, "address": get("company.address")?, "phone": get("company.phone")?,
                     "email": get("company.email")?, "taxId": get("company.taxId")?, "rc": get("company.rc")?, "logo": get("company.logo")? },
        "document": { "kind": document["kind"], "number": document["number"].as_str().unwrap_or(""), "date": document["date"],
                      "user": document["userName"], "note": document["note"], "sourceNumber": document["sourceNumber"],
                      "supplier": document["supplierName"], "status": document["status"] },
        "customer": if customer.is_null() { Value::Null } else {
            json!({ "name": customer["name"], "address": customer["address"], "phone": customer["phone"], "taxId": customer["taxId"] }) },
        "lines": document["lines"].as_array().unwrap_or(&Vec::new()).iter().map(|line| json!({
            "sku": line["sku"], "label": line["label"], "qty": line["qty"], "unit": line["unit"], "unitPrice": line["unitPrice"],
            "discountBp": line["discountBp"], "taxRate": line["taxRate"], "total": line["total"] })).collect::<Vec<_>>(),
        "totals": { "ht": document["totalHt"], "tax": document["totalTax"], "ttc": document["totalTtc"], "discount": document["discount"],
                    "paid": document["paid"], "change": document["changeGiven"], "byRate": document["byRate"] },
        "payments": document["payments"].as_array().unwrap_or(&Vec::new()).iter()
            .map(|payment| json!({ "method": payment["method"], "amount": payment["amount"] })).collect::<Vec<_>>(),
        "currency": { "code": get("currency.code")?, "decimals": get("currency.decimals")?.parse::<i64>().unwrap_or(2),
                      "majorName": get("currency.majorName")?, "minorName": get("currency.minorName")? },
        "language": get("documents.language")?
    }))
}

#[cfg(test)]
mod tests {
    use super::compute_totals;
    use crate::test_support::*;
    use serde_json::{json, Value};

    fn year() -> String { chrono::Local::now().format("%Y").to_string() }

    fn line(product: i64, qty: i64, price: i64, rate: i64) -> Value {
        json!({ "productId": product, "label": format!("P{product}"), "qty": qty, "unitPrice": price, "taxRate": rate })
    }

    fn draft(state: &crate::state::AppState, kind: &str, lines: Vec<Value>, discount: i64) -> i64 {
        let supplier = if kind == "receipt" { "Fournisseur A" } else { "" };
        call(state, "save_document", json!({ "kind": kind, "date": crate::commands::today(), "customerId": null, "supplierName": supplier,
            "priceLevelId": null, "discount": discount, "lines": lines }))["id"].as_i64().unwrap()
    }

    #[test]
    fn totals_share_the_discount_between_tax_rates() {
        let plain = compute_totals(&[(11_900, 1_900), (10_900, 900)], 0);
        assert_eq!((plain.ht, plain.tax, plain.ttc), (20_000, 2_800, 22_800));
        let discounted = compute_totals(&[(11_900, 1_900), (10_900, 900)], 2_280);
        assert_eq!((discounted.ht, discounted.tax, discounted.ttc), (18_000, 2_520, 20_520));
        assert_eq!(discounted.by_rate, vec![(900, 9_000, 810), (1_900, 9_000, 1_710)]);
    }

    #[test]
    fn a_delivery_moves_stock_once_even_when_invoiced() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 1_900);
        set_stock(&state, product, 10_000);
        let delivery = draft(&state, "delivery", vec![line(product, 3_000, 15_000, 1_900)], 0);
        let number = call(&state, "validate_document", json!({ "id": delivery }))["number"].as_str().unwrap().to_string();
        assert_eq!(number, format!("BL{}-00001", year()));
        assert_eq!(call(&state, "get_product", json!({ "id": product }))["stockQty"], 7_000);
        let invoice = call(&state, "convert_document", json!({ "id": delivery, "to": "invoice" }))["id"].as_i64().unwrap();
        call(&state, "validate_document", json!({ "id": invoice }));
        assert_eq!(call(&state, "get_product", json!({ "id": product }))["stockQty"], 7_000);
        assert_eq!(call(&state, "get_document", json!({ "id": invoice }))["sourceNumber"], number.as_str());
        assert_eq!(fail(&state, "convert_document", json!({ "id": delivery, "to": "invoice" })).message, "errors.document.alreadyConverted");
        assert_stock_consistent(&state);
    }

    #[test]
    fn cancelling_reverses_stock_and_needs_a_reason() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        set_stock(&state, product, 5_000);
        let delivery = draft(&state, "delivery", vec![line(product, 2_000, 15_000, 0)], 0);
        call(&state, "validate_document", json!({ "id": delivery }));
        assert_eq!(fail(&state, "cancel_document", json!({ "id": delivery, "reason": "" })).message, "errors.document.reasonRequired");
        call(&state, "cancel_document", json!({ "id": delivery, "reason": "erreur de saisie" }));
        assert_eq!(call(&state, "get_product", json!({ "id": product }))["stockQty"], 5_000);
        assert_eq!(call(&state, "get_document", json!({ "id": delivery }))["status"], "cancelled");
        assert_stock_consistent(&state);
    }

    #[test]
    fn a_storekeeper_receives_goods_but_cannot_sell() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        login_with_permissions(&state, "store", &["stock.receive", "products.view"]);
        let receipt = draft(&state, "receipt", vec![line(product, 4_000, 6_000, 0)], 0);
        call(&state, "validate_document", json!({ "id": receipt }));
        let stored = call(&state, "get_product", json!({ "id": product }));
        assert_eq!((stored["stockQty"].as_i64(), stored["cost"].as_i64()), (Some(4_000), Some(6_000)));
        let problem = fail(&state, "save_document", json!({ "kind": "delivery", "date": crate::commands::today(), "customerId": null,
            "priceLevelId": null, "lines": [line(product, 1_000, 15_000, 0)] }));
        assert_eq!(problem.message, "documents.create");
    }

    #[test]
    fn a_validated_document_is_frozen() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        let invoice = draft(&state, "invoice", vec![line(product, 1_000, 15_000, 0)], 0);
        call(&state, "validate_document", json!({ "id": invoice }));
        let problem = fail(&state, "save_document", json!({ "id": invoice, "kind": "invoice", "date": crate::commands::today(),
            "customerId": null, "priceLevelId": null, "lines": [line(product, 2_000, 15_000, 0)] }));
        assert_eq!(problem.message, "errors.document.notDraft");
    }

    #[test]
    fn invoice_totals_and_payments() {
        let state = admin_state();
        let a = create_product(&state, "A1", "A", 11_900, 11_900, 1_900);
        let b = create_product(&state, "B1", "B", 10_900, 10_900, 900);
        let invoice = draft(&state, "invoice", vec![line(a, 1_000, 11_900, 1_900), line(b, 1_000, 10_900, 900)], 2_280);
        call(&state, "validate_document", json!({ "id": invoice }));
        let stored = call(&state, "get_document", json!({ "id": invoice }));
        assert_eq!((stored["totalHt"].as_i64(), stored["totalTax"].as_i64(), stored["totalTtc"].as_i64()), (Some(18_000), Some(2_520), Some(20_520)));
        assert_eq!(fail(&state, "add_payment", json!({ "documentId": invoice, "method": "cash", "amount": 30_000 })).message, "errors.document.overpaid");
        assert_eq!(call(&state, "add_payment", json!({ "documentId": invoice, "method": "transfer", "amount": 10_000 }))["paid"], 10_000);
        let print = call(&state, "document_print_data", json!({ "id": invoice }));
        assert_eq!((print["totals"]["ttc"].as_i64(), print["lines"].as_array().map(Vec::len)), (Some(20_520), Some(2)));
    }

    #[test]
    fn a_failed_validation_changes_nothing() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        call(&state, "save_settings", json!({ "values": { "stock.allowNegative": "0" } }));
        let delivery = draft(&state, "delivery", vec![line(product, 1_000, 15_000, 0)], 0);
        assert_eq!(fail(&state, "validate_document", json!({ "id": delivery })).message, "errors.stock.insufficient");
        let stored = call(&state, "get_document", json!({ "id": delivery }));
        assert_eq!((stored["status"].as_str(), stored["number"].is_null()), (Some("draft"), true));
        assert_stock_consistent(&state);
    }
}
```

- [ ] **Step 2: Add the arms** to `dispatch.rs` (add `documents` to the `use` line)

```rust
        "list_documents" => documents::list_documents(conn, payload),
        "get_document" => documents::get_document(conn, payload),
        "save_document" => documents::save_document(conn, me()?, payload),
        "delete_draft" => documents::delete_draft(conn, me()?, payload),
        "validate_document" => documents::validate_document(conn, me()?, payload),
        "cancel_document" => documents::cancel_document(conn, me()?, payload),
        "convert_document" => documents::convert_document(conn, me()?, payload),
        "add_payment" => documents::add_payment(conn, me()?, payload),
        "document_print_data" => documents::document_print_data(conn, payload),
```

- [ ] **Step 3: Run the tests**

Run: `npm run test:rust` → PASS, 41 tests.

- [ ] **Step 4: Commit**

```powershell
git add -A
git commit -m "feat: documents with numbering, conversion, cancellation and payments"
```

### Task 14: POS checkout, refunds and recent tickets (backend)

**Files:**
- Create: `src-tauri/src/commands/pos.rs`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod pos;`), `dispatch.rs`

**Interfaces:**
- Consumes: `documents::{write_draft, validate_in, DocumentInput, LineInput}`, `catalog::{price_for, default_level, product_row}`, `registers::require_open`, `require`.
- Produces: `pos_checkout`, `pos_refund`, `pos_recent_tickets`.
  - `CheckoutInput`: `{ sessionId, customerId?, priceLevelId?, discount, lines: [{ productId, qty, unitPrice?, discountBp }], payments: [{ method, amount }] }`. A line without `unitPrice` sells at the level price.
  - Payment rule: the non-cash payments are taken as given; cash covers the rest. Change = cash given − cash needed. The cash payment row records only the cash kept.

- [ ] **Step 1: Write `src-tauri/src/commands/pos.rs`**

```rust
use crate::commands::activity::log;
use crate::commands::catalog::{default_level, price_for, product_row};
use crate::commands::documents::{validate_in, write_draft, DocumentInput, LineInput};
use crate::commands::{registers, today};
use crate::error::{AppError, AppResult};
use crate::money::div_round;
use crate::permissions::require;
use crate::state::Session;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

const METHODS: &[&str] = &["cash", "card", "transfer", "cheque", "other"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutLine {
    product_id: i64,
    qty: i64,
    unit_price: Option<i64>,
    #[serde(default)]
    discount_bp: i64,
}

#[derive(Deserialize)]
struct Payment {
    method: String,
    amount: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutInput {
    session_id: i64,
    customer_id: Option<i64>,
    price_level_id: Option<i64>,
    #[serde(default)]
    discount: i64,
    lines: Vec<CheckoutLine>,
    payments: Vec<Payment>,
}

/// The level of a sale: the one chosen, else the customer's, else the default.
fn level_for(conn: &Connection, chosen: Option<i64>, customer: Option<i64>) -> AppResult<i64> {
    if let Some(level) = chosen { return Ok(level); }
    if let Some(customer) = customer {
        let level: Option<i64> = conn
            .query_row("SELECT price_level_id FROM customers WHERE id = ?1", [customer], |row| row.get(0))
            .optional()?
            .ok_or_else(|| AppError::not_found("customer"))?;
        if let Some(level) = level { return Ok(level); }
    }
    default_level(conn)
}

/// One ticket: priced on the backend, validated (stock moved, numbered) and paid, in one transaction.
pub fn pos_checkout(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: CheckoutInput = serde_json::from_value(payload)?;
    if input.lines.is_empty() { return Err(AppError::invalid("errors.pos.emptyCart")); }
    if input.discount > 0 || input.lines.iter().any(|line| line.discount_bp > 0) { require(me, "pos.discount")?; }
    if input.payments.iter().any(|payment| !METHODS.contains(&payment.method.as_str()) || payment.amount <= 0) {
        return Err(AppError::invalid("errors.badPayload"));
    }
    let tx = conn.transaction()?;
    registers::require_open(&tx, input.session_id)?;
    let level = level_for(&tx, input.price_level_id, input.customer_id)?;
    let mut lines = Vec::new();
    for line in &input.lines {
        let product = product_row(&tx, line.product_id)?;
        let listed = price_for(&tx, line.product_id, level)?;
        let unit_price = match line.unit_price {
            Some(price) if price != listed => { require(me, "pos.price_override")?; price }
            _ => listed,
        };
        lines.push(LineInput {
            product_id: Some(line.product_id), source_line_id: None,
            sku: product["sku"].as_str().unwrap_or("").to_string(), label: product["name"].as_str().unwrap_or("").to_string(),
            unit: product["unit"].as_str().unwrap_or("pc").to_string(), qty: line.qty, unit_price,
            discount_bp: line.discount_bp, tax_rate: product["taxRate"].as_i64().unwrap_or(0),
        });
    }
    let document = DocumentInput {
        id: None, kind: "ticket".into(), date: today(), customer_id: input.customer_id, supplier_name: String::new(),
        price_level_id: Some(level), note: String::new(), discount: input.discount, lines, source_id: None,
    };
    let id = write_draft(&tx, me, &document)?;
    tx.execute("UPDATE documents SET register_session_id = ?1 WHERE id = ?2", params![input.session_id, id])?;
    let number = validate_in(&tx, me, id)?;
    let ttc: i64 = tx.query_row("SELECT total_ttc FROM documents WHERE id = ?1", [id], |row| row.get(0))?;
    let non_cash: i64 = input.payments.iter().filter(|payment| payment.method != "cash").map(|payment| payment.amount).sum();
    let cash_given: i64 = input.payments.iter().filter(|payment| payment.method == "cash").map(|payment| payment.amount).sum();
    if non_cash > ttc { return Err(AppError::invalid("errors.document.overpaid")); }
    if non_cash + cash_given < ttc { return Err(AppError::invalid("errors.pos.underpaid")); }
    let cash_kept = ttc - non_cash;
    let change = cash_given - cash_kept;
    let insert = |method: &str, amount: i64| -> AppResult<()> {
        tx.execute(
            "INSERT INTO payments(document_id, session_id, method, amount, user_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, input.session_id, method, amount, me.user_id],
        )?;
        Ok(())
    };
    for payment in input.payments.iter().filter(|payment| payment.method != "cash") { insert(&payment.method, payment.amount)?; }
    if cash_kept > 0 { insert("cash", cash_kept)?; }
    tx.execute("UPDATE documents SET paid = ?1, change_given = ?2 WHERE id = ?3", params![ttc, change, id])?;
    log(&tx, Some(me.user_id), "pos.sale", "document", Some(id), &number)?;
    tx.commit()?;
    Ok(json!({ "id": id, "number": number, "change": change }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefundLine {
    line_id: i64,
    qty: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefundInput {
    session_id: i64,
    ticket_id: i64,
    lines: Vec<RefundLine>,
    method: String,
}

/// A validated credit note for part of a ticket, paid back from the register. A ticket line can never be refunded
/// beyond the quantity sold (all credits of the ticket that are not cancelled count). A ticket discount is
/// shared in proportion.
pub fn pos_refund(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let input: RefundInput = serde_json::from_value(payload)?;
    if !METHODS.contains(&input.method.as_str()) || input.lines.is_empty() || input.lines.iter().any(|line| line.qty <= 0) {
        return Err(AppError::invalid("errors.badPayload"));
    }
    let tx = conn.transaction()?;
    registers::require_open(&tx, input.session_id)?;
    let (kind, status, customer, level, discount, gross): (String, String, Option<i64>, Option<i64>, i64, i64) = tx
        .query_row(
            "SELECT d.kind, d.status, d.customer_id, d.price_level_id, d.discount, (SELECT COALESCE(SUM(total), 0) FROM document_lines WHERE document_id = d.id)
             FROM documents d WHERE d.id = ?1",
            [input.ticket_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("document"))?;
    if kind != "ticket" { return Err(AppError::invalid("errors.pos.notATicket")); }
    if status != "validated" { return Err(AppError::conflict("errors.document.notValidated")); }
    let mut lines = Vec::new();
    for wanted in &input.lines {
        let (product, sku, label, unit, sold, unit_price, discount_bp, tax_rate): (Option<i64>, String, String, String, i64, i64, i64, i64) = tx
            .query_row(
                "SELECT product_id, sku, label, unit, qty, unit_price, discount_bp, tax_rate FROM document_lines WHERE id = ?1 AND document_id = ?2",
                params![wanted.line_id, input.ticket_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::not_found("line"))?;
        let refunded: i64 = tx.query_row(
            "SELECT COALESCE(SUM(l.qty), 0) FROM document_lines l JOIN documents c ON c.id = l.document_id
             WHERE l.source_line_id = ?1 AND c.kind = 'credit' AND c.status != 'cancelled'",
            [wanted.line_id],
            |row| row.get(0),
        )?;
        if wanted.qty > sold - refunded { return Err(AppError::invalid("errors.pos.refundTooMuch")); }
        lines.push(LineInput { product_id: product, source_line_id: Some(wanted.line_id), sku, label, unit, qty: wanted.qty, unit_price, discount_bp, tax_rate });
    }
    let credit_gross: i64 = lines.iter().map(|line| crate::money::line_total(line.unit_price, line.qty, line.discount_bp)).sum();
    let credit_discount = if gross > 0 { div_round(discount as i128 * credit_gross as i128, gross as i128) } else { 0 };
    let document = DocumentInput {
        id: None, kind: "credit".into(), date: today(), customer_id: customer, supplier_name: String::new(), price_level_id: level,
        note: String::new(), discount: credit_discount, lines, source_id: Some(input.ticket_id),
    };
    let id = write_draft(&tx, me, &document)?;
    tx.execute("UPDATE documents SET register_session_id = ?1 WHERE id = ?2", params![input.session_id, id])?;
    let number = validate_in(&tx, me, id)?;
    let ttc: i64 = tx.query_row("SELECT total_ttc FROM documents WHERE id = ?1", [id], |row| row.get(0))?;
    if ttc > 0 {
        tx.execute(
            "INSERT INTO payments(document_id, session_id, method, amount, user_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, input.session_id, input.method, ttc, me.user_id],
        )?;
        tx.execute("UPDATE documents SET paid = ?1 WHERE id = ?2", params![ttc, id])?;
    }
    log(&tx, Some(me.user_id), "pos.refund", "document", Some(id), &number)?;
    tx.commit()?;
    Ok(json!({ "id": id, "number": number }))
}

pub fn pos_recent_tickets(conn: &Connection, payload: Value) -> AppResult<Value> {
    let limit = payload.get("limit").and_then(Value::as_i64).unwrap_or(20).clamp(1, 100);
    let mut statement = conn.prepare(
        "SELECT d.id, d.number, d.status, d.date, d.created_at, c.name, u.display_name, d.total_ttc FROM documents d
         LEFT JOIN customers c ON c.id = d.customer_id JOIN users u ON u.id = d.user_id
         WHERE d.kind = 'ticket' AND d.status != 'draft' ORDER BY d.id DESC LIMIT ?1",
    )?;
    let rows: Vec<Value> = statement
        .query_map([limit], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "number": row.get::<_, Option<String>>(1)?, "status": row.get::<_, String>(2)?,
                "date": row.get::<_, String>(3)?, "createdAt": row.get::<_, String>(4)?, "customerName": row.get::<_, Option<String>>(5)?,
                "userName": row.get::<_, String>(6)?, "totalTtc": row.get::<_, i64>(7)?
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Value::Array(rows))
}

#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::{json, Value};

    fn sell(state: &crate::state::AppState, session: i64, product: i64, qty: i64, payments: Value) -> Value {
        call(state, "pos_checkout", json!({ "sessionId": session, "customerId": null, "priceLevelId": null,
            "lines": [{ "productId": product, "qty": qty }], "payments": payments }))
    }

    #[test]
    fn a_sale_uses_the_level_price_moves_stock_and_gives_change() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 1_900);
        set_stock(&state, product, 10_000);
        let session = open_register(&state, 0);
        let sale = sell(&state, session, product, 2_000, json!([{ "method": "cash", "amount": 40_000 }]));
        assert_eq!(sale["change"], 10_000);
        assert!(sale["number"].as_str().unwrap().starts_with("TK"));
        assert_eq!(call(&state, "get_product", json!({ "id": product }))["stockQty"], 8_000);
        let closed = call(&state, "register_close", json!({ "sessionId": session, "countedCash": 30_000, "note": "" }));
        assert_eq!((closed["expected"].as_i64(), closed["difference"].as_i64()), (Some(30_000), Some(0)));
        assert_stock_consistent(&state);
    }

    #[test]
    fn a_customer_on_the_wholesale_level_pays_the_wholesale_price() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        let customer = call(&state, "save_customer", json!({ "name": "Nour", "priceLevelId": 2, "active": true }))["id"].as_i64().unwrap();
        let session = open_register(&state, 0);
        let sale = call(&state, "pos_checkout", json!({ "sessionId": session, "customerId": customer, "priceLevelId": null,
            "lines": [{ "productId": product, "qty": 1_000 }], "payments": [{ "method": "cash", "amount": 12_000 }] }));
        assert_eq!(call(&state, "get_document", json!({ "id": sale["id"] }))["totalTtc"], 12_000);
    }

    #[test]
    fn a_cashier_cannot_change_prices_or_give_discounts() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        let session = open_register(&state, 0);
        login_as_cashier(&state);
        let base = json!({ "sessionId": session, "customerId": null, "priceLevelId": null, "payments": [{ "method": "cash", "amount": 15_000 }] });
        let mut overridden = base.clone();
        overridden["lines"] = json!([{ "productId": product, "qty": 1_000, "unitPrice": 100 }]);
        assert_eq!(fail(&state, "pos_checkout", overridden).message, "pos.price_override");
        let mut discounted = base;
        discounted["lines"] = json!([{ "productId": product, "qty": 1_000, "discountBp": 1_000 }]);
        assert_eq!(fail(&state, "pos_checkout", discounted).message, "pos.discount");
    }

    #[test]
    fn mixed_payments_and_underpayment() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        let session = open_register(&state, 0);
        assert_eq!(fail(&state, "pos_checkout", json!({ "sessionId": session, "customerId": null, "priceLevelId": null,
            "lines": [{ "productId": product, "qty": 1_000 }], "payments": [{ "method": "cash", "amount": 1_000 }] })).message, "errors.pos.underpaid");
        let sale = sell(&state, session, product, 2_000, json!([{ "method": "card", "amount": 10_000 }, { "method": "cash", "amount": 25_000 }]));
        assert_eq!(sale["change"], 5_000);
        let payments = call(&state, "get_document", json!({ "id": sale["id"] }))["payments"].clone();
        assert_eq!((payments[0]["method"].as_str(), payments[0]["amount"].as_i64()), (Some("card"), Some(10_000)));
        assert_eq!((payments[1]["method"].as_str(), payments[1]["amount"].as_i64()), (Some("cash"), Some(20_000)));
    }

    #[test]
    fn selling_needs_an_open_session() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        let session = open_register(&state, 0);
        call(&state, "register_close", json!({ "sessionId": session, "countedCash": 0, "note": "" }));
        let problem = fail(&state, "pos_checkout", json!({ "sessionId": session, "customerId": null, "priceLevelId": null,
            "lines": [{ "productId": product, "qty": 1_000 }], "payments": [{ "method": "cash", "amount": 15_000 }] }));
        assert_eq!(problem.message, "errors.register.closed");
    }

    #[test]
    fn refunds_return_stock_and_cash_but_never_more_than_sold() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 15_000, 12_000, 0);
        set_stock(&state, product, 10_000);
        let session = open_register(&state, 0);
        let sale = sell(&state, session, product, 2_000, json!([{ "method": "cash", "amount": 30_000 }]));
        let line = call(&state, "get_document", json!({ "id": sale["id"] }))["lines"][0]["id"].as_i64().unwrap();
        let refund = json!({ "sessionId": session, "ticketId": sale["id"], "lines": [{ "lineId": line, "qty": 1_000 }], "method": "cash" });
        call(&state, "pos_refund", refund.clone());
        assert_eq!(call(&state, "get_product", json!({ "id": product }))["stockQty"], 9_000);
        let mut too_much = refund;
        too_much["lines"][0]["qty"] = json!(2_000);
        assert_eq!(fail(&state, "pos_refund", too_much).message, "errors.pos.refundTooMuch");
        let closed = call(&state, "register_close", json!({ "sessionId": session, "countedCash": 15_000, "note": "" }));
        assert_eq!(closed["expected"], 15_000);
        assert_stock_consistent(&state);
    }
}
```

- [ ] **Step 2: Add the arms** to `dispatch.rs` (add `pos` to the `use` line)

```rust
        "pos_checkout" => pos::pos_checkout(conn, me()?, payload),
        "pos_refund" => pos::pos_refund(conn, me()?, payload),
        "pos_recent_tickets" => pos::pos_recent_tickets(conn, payload),
```

- [ ] **Step 3: Run the tests**

Run: `npm run test:rust` → PASS, 47 tests.

- [ ] **Step 4: Commit**

```powershell
git add -A
git commit -m "feat: POS checkout and refunds on register sessions"
```


---

## Phase 6 — Printing and the back-office screens

### Task 15: Print engine (templates, rendering, amount in words, Z report) and the templates backend

**Files:**
- Create: `src-tauri/src/commands/templates.rs`
- Create: `src/lib/print/types.ts`, `src/lib/print/words.ts`, `src/lib/print/words.test.ts`, `src/lib/print/fields.ts`, `src/lib/print/render.ts`, `src/lib/print/render.test.ts`, `src/lib/print/defaults.ts`, `src/lib/print/sample.ts`, `src/lib/print/zreport.ts`, `src/lib/print/zreport.test.ts`, `src/lib/print/print.ts`, `src/langs/{fr,en,ar}/print.json`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod templates;`), `dispatch.rs`, `src/lib/i18n.svelte.ts` (`print`)

**Interfaces:**
- Consumes: `document_print_data` (Task 13), `register_report` (Task 12), `formatMoney`, `formatQty`, `formatRate` (Task 4), `translate`, `language` (Task 4), `setting`, `currency` (Task 6).
- Produces:
  - Backend: `list_templates { kind? } → TemplateRow[]`, `save_template`, `delete_template`. The body is stored as JSON text and returned parsed.
  - `src/lib/print/types.ts`: `DocKind`, `PrintData`, `Paper`, `Align`, `Column`, `InfoField`, `Block`, `Template`, `TemplateRow`, `RegisterReport`.
  - `renderDocument(template, data) → string` (a whole HTML page), `renderZReport(report, context) → string`.
  - `DEFAULT_TEMPLATES: Record<DocKind, Template>`, `sampleData(kind, language) → PrintData`.
  - `FIELDS`, `fillText(text, data, formatters)`.
  - `amountInWords(minor, currency, language)`.
  - `printDocument(id)`, `printZReport(sessionId)`, `printHtml(html)`, `templateFor(kind, language)`.

Print labels are in the **document language** (`documents.language` setting, sent as `PrintData.language`). They are not in the interface language: a cashier using Arabic can still print French invoices.

- [ ] **Step 1: Write the failing backend test and `src-tauri/src/commands/templates.rs`**

```rust
use crate::commands::activity::log;
use crate::commands::{id_of, text_of};
use crate::error::{AppError, AppResult};
use crate::state::Session;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

const KINDS: &[&str] = &["ticket", "delivery", "invoice", "credit", "receipt"];

pub fn list_templates(conn: &Connection, payload: Value) -> AppResult<Value> {
    let kind = text_of(&payload, "kind");
    let mut statement = conn.prepare(
        "SELECT id, kind, name, language, body, is_default, updated_at FROM print_templates
         WHERE (?1 = '' OR kind = ?1) ORDER BY kind, language, name COLLATE NOCASE",
    )?;
    let rows: Vec<Value> = statement
        .query_map([&kind], |row| {
            let body: String = row.get(4)?;
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "kind": row.get::<_, String>(1)?, "name": row.get::<_, String>(2)?,
                "language": row.get::<_, String>(3)?, "body": serde_json::from_str::<Value>(&body).unwrap_or(Value::Null),
                "isDefault": row.get::<_, bool>(5)?, "updatedAt": row.get::<_, String>(6)?
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Value::Array(rows))
}

/// One default per kind and language: saving a default clears the others.
pub fn save_template(conn: &mut Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let kind = text_of(&payload, "kind");
    let name = text_of(&payload, "name");
    let language = text_of(&payload, "language");
    let is_default = payload.get("isDefault").and_then(Value::as_bool).unwrap_or(false);
    let body = payload.get("body").cloned().unwrap_or(Value::Null);
    if !KINDS.contains(&kind.as_str()) || language.is_empty() { return Err(AppError::invalid("errors.badPayload")); }
    if name.is_empty() { return Err(AppError::invalid("errors.template.nameRequired")); }
    if !body.get("blocks").is_some_and(Value::is_array) { return Err(AppError::invalid("errors.template.badBody")); }
    let text = serde_json::to_string(&body)?;
    let tx = conn.transaction()?;
    if is_default {
        tx.execute("UPDATE print_templates SET is_default = 0 WHERE kind = ?1 AND language = ?2", params![kind, language])?;
    }
    let id = match payload.get("id").and_then(Value::as_i64) {
        Some(id) => {
            let changed = tx.execute(
                "UPDATE print_templates SET kind = ?1, name = ?2, language = ?3, body = ?4, is_default = ?5,
                 updated_at = datetime('now', 'localtime') WHERE id = ?6",
                params![kind, name, language, text, is_default, id],
            )?;
            if changed == 0 { return Err(AppError::not_found("template")); }
            id
        }
        None => {
            tx.execute(
                "INSERT INTO print_templates(kind, name, language, body, is_default) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![kind, name, language, text, is_default],
            )?;
            tx.last_insert_rowid()
        }
    };
    log(&tx, Some(me.user_id), "template.save", "template", Some(id), &name)?;
    tx.commit()?;
    Ok(json!({ "id": id }))
}

pub fn delete_template(conn: &Connection, me: &Session, payload: Value) -> AppResult<Value> {
    let id = id_of(&payload, "id")?;
    if conn.execute("DELETE FROM print_templates WHERE id = ?1", [id])? == 0 { return Err(AppError::not_found("template")); }
    log(conn, Some(me.user_id), "template.delete", "template", Some(id), "")?;
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use crate::test_support::*;
    use serde_json::json;

    fn body() -> serde_json::Value {
        json!({ "version": 1, "paper": "A4", "margins": 12, "fontSize": 10, "blocks": [{ "type": "separator" }] })
    }

    #[test]
    fn one_default_per_kind_and_language() {
        let state = admin_state();
        let first = call(&state, "save_template", json!({ "kind": "invoice", "name": "A", "language": "fr", "body": body(), "isDefault": true }))["id"].clone();
        call(&state, "save_template", json!({ "kind": "invoice", "name": "B", "language": "fr", "body": body(), "isDefault": true }));
        call(&state, "save_template", json!({ "kind": "invoice", "name": "C", "language": "en", "body": body(), "isDefault": true }));
        let rows = call(&state, "list_templates", json!({ "kind": "invoice" }));
        let defaults: Vec<&str> = rows.as_array().unwrap().iter().filter(|row| row["isDefault"] == true).map(|row| row["name"].as_str().unwrap()).collect();
        assert_eq!(defaults, vec!["C", "B"]);
        assert_eq!(rows.as_array().unwrap().iter().find(|row| row["id"] == first).unwrap()["body"]["paper"], "A4");
        assert_eq!(call(&state, "list_templates", json!({ "kind": "ticket" })).as_array().unwrap().len(), 0);
    }

    #[test]
    fn a_template_needs_a_name_and_blocks_and_the_permission() {
        let state = admin_state();
        assert_eq!(fail(&state, "save_template", json!({ "kind": "ticket", "name": "", "language": "fr", "body": body() })).message, "errors.template.nameRequired");
        assert_eq!(fail(&state, "save_template", json!({ "kind": "ticket", "name": "T", "language": "fr", "body": { "paper": "A4" } })).message, "errors.template.badBody");
        login_as_cashier(&state);
        assert_eq!(fail(&state, "save_template", json!({ "kind": "ticket", "name": "T", "language": "fr", "body": body() })).message, "templates.edit");
        assert_eq!(call(&state, "list_templates", json!({})).as_array().unwrap().len(), 0);
    }
}
```

The rows come back ordered by `kind, language, name`, so "en" (C) comes before "fr" (B).

- [ ] **Step 2: Register the module and the arms**

`commands/mod.rs`: add `pub mod templates;`. In `dispatch.rs`, add `templates` to the `use` line and:

```rust
        "list_templates" => templates::list_templates(conn, payload),
        "save_template" => templates::save_template(conn, me()?, payload),
        "delete_template" => templates::delete_template(conn, me()?, payload),
```

Run: `npm run test:rust` → PASS, 49 tests.

- [ ] **Step 3: Write `src/lib/print/types.ts`**

```ts
export type DocKind = 'ticket' | 'delivery' | 'invoice' | 'credit' | 'receipt';
export const DOC_KINDS: DocKind[] = ['ticket', 'delivery', 'invoice', 'credit', 'receipt'];

/** What `document_print_data` returns. Amounts in minor units, quantities in thousandths, rates in basis points. */
export type PrintData = {
  company: { name: string; address: string; phone: string; email: string; taxId: string; rc: string; logo: string };
  document: {
    kind: DocKind; number: string; date: string; user: string; note: string;
    sourceNumber: string | null; supplier: string; status: 'draft' | 'validated' | 'cancelled';
  };
  customer: { name: string; address: string; phone: string; taxId: string } | null;
  lines: { sku: string; label: string; qty: number; unit: string; unitPrice: number; discountBp: number; taxRate: number; total: number }[];
  totals: { ht: number; tax: number; ttc: number; discount: number; paid: number; change: number; byRate: { rate: number; ht: number; tax: number }[] };
  payments: { method: string; amount: number }[];
  currency: { code: string; decimals: number; majorName: string; minorName: string };
  language: string;
};

export type Paper = 'A4' | 'A5' | 'ticket80' | 'ticket58';
export type Align = 'start' | 'center' | 'end';
export type Column = 'sku' | 'label' | 'qty' | 'unit' | 'unitPrice' | 'discount' | 'taxRate' | 'total';
export type InfoField = 'number' | 'date' | 'user' | 'source';

/** One printed block. `text` of title/text blocks may hold placeholders such as {document.number} (see fields.ts). */
export type Block =
  | { type: 'header'; showLogo: boolean; showAddress: boolean; showContacts: boolean; showTaxIds: boolean; align: Align }
  | { type: 'title'; text: string; align: Align; size: number }
  | { type: 'info'; fields: InfoField[] }
  | { type: 'customer'; showAddress: boolean; showTaxId: boolean }
  | { type: 'lines'; columns: Column[] }
  | { type: 'totals'; showHt: boolean; showTaxDetail: boolean; showPaid: boolean }
  | { type: 'amountInWords' }
  | { type: 'payments' }
  | { type: 'text'; text: string; align: Align; size: number }
  | { type: 'separator' }
  | { type: 'signature'; left: string; right: string }
  | { type: 'spacer'; height: number };
export type BlockType = Block['type'];

/** margins in millimetres, fontSize in points. */
export type Template = { version: 1; paper: Paper; margins: number; fontSize: number; blocks: Block[] };

export type TemplateRow = { id: number; kind: DocKind; name: string; language: string; body: Template; isDefault: boolean; updatedAt: string };

/** What `register_report` returns. expectedCash and difference are null while a blind session is open. */
export type RegisterReport = {
  session: {
    id: number; registerId: number; registerName: string; openedByName: string; openedAt: string;
    closedByName: string | null; closedAt: string | null; open: boolean; openingFloat: number;
    countedCash: number | null; expectedCash: number | null; difference: number | null; note: string;
  };
  tickets: { count: number; total: number; tax: number };
  credits: { count: number; total: number };
  cancelled: number;
  byMethod: { method: string; amount: number }[];
  cashIn: number;
  cashOut: number;
  movements: { kind: 'in' | 'out'; amount: number; reason: string; userName: string; createdAt: string }[];
};
```

- [ ] **Step 4: Write the failing tests for amounts in words** in `src/lib/print/words.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import { amountInWords, englishNumber, frenchNumber } from './words';

const dinar = { decimals: 2, majorName: 'dinars', minorName: 'centimes' };

describe('frenchNumber', () => {
  it.each([
    [0, 'zéro'], [1, 'un'], [16, 'seize'], [17, 'dix-sept'], [21, 'vingt et un'], [22, 'vingt-deux'], [70, 'soixante-dix'],
    [71, 'soixante et onze'], [77, 'soixante-dix-sept'], [80, 'quatre-vingts'], [81, 'quatre-vingt-un'], [91, 'quatre-vingt-onze'],
    [99, 'quatre-vingt-dix-neuf'], [100, 'cent'], [101, 'cent un'], [200, 'deux cents'], [201, 'deux cent un'], [1000, 'mille'],
    [1001, 'mille un'], [2000, 'deux mille'], [80_000, 'quatre-vingt mille'], [180_000, 'cent quatre-vingt mille'],
    [200_000, 'deux cent mille'], [1_000_000, 'un million'], [2_000_000, 'deux millions'], [200_000_000, 'deux cents millions'],
    [1_234_567, 'un million deux cent trente-quatre mille cinq cent soixante-sept'],
  ])('%i → %s', (value, words) => expect(frenchNumber(value)).toBe(words));
});

describe('englishNumber', () => {
  it.each([
    [0, 'zero'], [13, 'thirteen'], [21, 'twenty-one'], [100, 'one hundred'], [101, 'one hundred one'],
    [1234, 'one thousand two hundred thirty-four'], [2_000_000, 'two million'],
  ])('%i → %s', (value, words) => expect(englishNumber(value)).toBe(words));
});

describe('amountInWords', () => {
  it('says the major and the minor units', () => {
    expect(amountInWords(123_456, dinar, 'fr')).toBe('Mille deux cent trente-quatre dinars et cinquante-six centimes');
    expect(amountInWords(123_456, dinar, 'en')).toBe('One thousand two hundred thirty-four dinars and fifty-six centimes');
    expect(amountInWords(50_000, dinar, 'fr')).toBe('Cinq cents dinars');
  });

  it('falls back to French for languages it cannot spell', () => {
    expect(amountInWords(100, dinar, 'ar')).toBe('Un dinars');
  });
});
```

Run: `npm test -- words` → FAIL, "Failed to resolve import ./words".

- [ ] **Step 5: Write `src/lib/print/words.ts`**

```ts
// Amounts in words for invoices ("Arrêté la présente facture à la somme de …"). French (traditional spelling,
// hyphens below one hundred) and English. Other document languages use French, as Algerian invoices often do.

const UNITS_FR = ['zéro', 'un', 'deux', 'trois', 'quatre', 'cinq', 'six', 'sept', 'huit', 'neuf', 'dix', 'onze', 'douze',
  'treize', 'quatorze', 'quinze', 'seize', 'dix-sept', 'dix-huit', 'dix-neuf'];
const TENS_FR = ['', '', 'vingt', 'trente', 'quarante', 'cinquante', 'soixante', 'soixante', 'quatre-vingt', 'quatre-vingt'];

function frenchBelow100(n: number): string {
  if (n < 20) return UNITS_FR[n];
  const ten = Math.floor(n / 10);
  const unit = n % 10;
  if (ten === 7 || ten === 9) return ten === 7 && unit === 1 ? 'soixante et onze' : `${TENS_FR[ten]}-${UNITS_FR[10 + unit]}`;
  if (unit === 0) return ten === 8 ? 'quatre-vingts' : TENS_FR[ten];
  if (unit === 1 && ten !== 8) return `${TENS_FR[ten]} et un`;
  return `${TENS_FR[ten]}-${UNITS_FR[unit]}`;
}

/** `plural`: false before "mille", where "cents" and "quatre-vingts" lose their s. */
function frenchBelow1000(n: number, plural: boolean): string {
  const hundred = Math.floor(n / 100);
  const rest = n % 100;
  const words: string[] = [];
  if (hundred === 1) words.push('cent');
  else if (hundred > 1) words.push(`${UNITS_FR[hundred]} cent${rest === 0 && plural ? 's' : ''}`);
  if (rest > 0) words.push(rest === 80 && !plural ? 'quatre-vingt' : frenchBelow100(rest));
  return words.join(' ');
}

export function frenchNumber(n: number): string {
  if (n === 0) return UNITS_FR[0];
  const billions = Math.floor(n / 1e9);
  const millions = Math.floor(n / 1e6) % 1000;
  const thousands = Math.floor(n / 1000) % 1000;
  const rest = n % 1000;
  const words: string[] = [];
  if (billions) words.push(`${frenchBelow1000(billions, true)} milliard${billions > 1 ? 's' : ''}`);
  if (millions) words.push(`${frenchBelow1000(millions, true)} million${millions > 1 ? 's' : ''}`);
  if (thousands) words.push(thousands === 1 ? 'mille' : `${frenchBelow1000(thousands, false)} mille`);
  if (rest) words.push(frenchBelow1000(rest, true));
  return words.join(' ');
}

const UNITS_EN = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve',
  'thirteen', 'fourteen', 'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen'];
const TENS_EN = ['', '', 'twenty', 'thirty', 'forty', 'fifty', 'sixty', 'seventy', 'eighty', 'ninety'];

function englishBelow1000(n: number): string {
  const hundred = Math.floor(n / 100);
  const rest = n % 100;
  const words: string[] = [];
  if (hundred) words.push(`${UNITS_EN[hundred]} hundred`);
  if (rest >= 20) words.push(rest % 10 ? `${TENS_EN[Math.floor(rest / 10)]}-${UNITS_EN[rest % 10]}` : TENS_EN[rest / 10]);
  else if (rest > 0) words.push(UNITS_EN[rest]);
  return words.join(' ');
}

export function englishNumber(n: number): string {
  if (n === 0) return UNITS_EN[0];
  const scales: [number, string][] = [[1e9, 'billion'], [1e6, 'million'], [1e3, 'thousand'], [1, '']];
  const words: string[] = [];
  for (const [size, name] of scales) {
    const part = Math.floor(n / size) % 1000;
    if (part) words.push(name ? `${englishBelow1000(part)} ${name}` : englishBelow1000(part));
  }
  return words.join(' ');
}

export function amountInWords(minor: number, currency: { decimals: number; majorName: string; minorName: string }, language: string): string {
  const factor = 10 ** currency.decimals;
  const major = Math.floor(Math.abs(minor) / factor);
  const cents = Math.abs(minor) % factor;
  const english = language === 'en';
  const say = english ? englishNumber : frenchNumber;
  let text = `${say(major)} ${currency.majorName}`;
  if (cents > 0) text += ` ${english ? 'and' : 'et'} ${say(cents)} ${currency.minorName}`;
  return text.charAt(0).toUpperCase() + text.slice(1);
}
```

Run: `npm test -- words` → PASS.

- [ ] **Step 6: Write the `print` language files**

`src/langs/fr/print.json`:

```json
{
  "kinds": { "ticket": "Ticket", "delivery": "Bon de livraison", "invoice": "Facture", "credit": "Avoir", "receipt": "Bon de réception" },
  "fields": {
    "number": "N°", "date": "Date", "user": "Vendeur", "source": "Réf. d'origine", "customer": "Client", "supplier": "Fournisseur",
    "phone": "Tél.", "taxId": "NIF", "rc": "RC"
  },
  "columns": {
    "sku": "Réf.", "label": "Désignation", "qty": "Qté", "unit": "Unité", "unitPrice": "P.U. TTC", "discount": "Remise",
    "taxRate": "TVA", "total": "Montant TTC"
  },
  "totals": {
    "discount": "Remise", "ht": "Total HT", "tax": "TVA {rate}", "taxTotal": "Total TVA", "ttc": "Total TTC",
    "paid": "Payé", "change": "Rendu", "due": "Reste à payer"
  },
  "methods": { "cash": "Espèces", "card": "Carte", "transfer": "Virement", "cheque": "Chèque", "other": "Autre" },
  "words": "Arrêté le présent document à la somme de : {amount}.",
  "signature": { "left": "Le client", "right": "Cachet et signature" },
  "thanks": "Merci de votre visite !",
  "cancelled": "ANNULÉ",
  "z": {
    "titleZ": "Rapport Z", "titleX": "Rapport X (caisse ouverte)", "register": "Caisse", "opened": "Ouverture", "closed": "Fermeture",
    "float": "Fond de caisse", "tickets": "Ventes ({count})", "credits": "Avoirs ({count})", "taxCollected": "Dont TVA",
    "cancelled": "Documents annulés", "byMethod": "Par mode de paiement", "cashIn": "Entrées de caisse", "cashOut": "Sorties de caisse",
    "expected": "Espèces attendues", "counted": "Espèces comptées", "difference": "Écart", "movements": "Mouvements de caisse", "note": "Note"
  }
}
```

`src/langs/en/print.json`:

```json
{
  "kinds": { "ticket": "Receipt", "delivery": "Delivery note", "invoice": "Invoice", "credit": "Credit note", "receipt": "Goods received note" },
  "fields": {
    "number": "No.", "date": "Date", "user": "Served by", "source": "Origin", "customer": "Customer", "supplier": "Supplier",
    "phone": "Tel.", "taxId": "Tax ID", "rc": "Trade reg."
  },
  "columns": {
    "sku": "Ref.", "label": "Description", "qty": "Qty", "unit": "Unit", "unitPrice": "Unit price", "discount": "Discount",
    "taxRate": "VAT", "total": "Amount"
  },
  "totals": {
    "discount": "Discount", "ht": "Total excl. tax", "tax": "VAT {rate}", "taxTotal": "Total VAT", "ttc": "Total incl. tax",
    "paid": "Paid", "change": "Change", "due": "Balance due"
  },
  "methods": { "cash": "Cash", "card": "Card", "transfer": "Transfer", "cheque": "Cheque", "other": "Other" },
  "words": "This document is closed at the sum of: {amount}.",
  "signature": { "left": "Customer", "right": "Stamp and signature" },
  "thanks": "Thank you for your visit!",
  "cancelled": "CANCELLED",
  "z": {
    "titleZ": "Z report", "titleX": "X report (register open)", "register": "Register", "opened": "Opened", "closed": "Closed",
    "float": "Opening float", "tickets": "Sales ({count})", "credits": "Refunds ({count})", "taxCollected": "Of which VAT",
    "cancelled": "Cancelled documents", "byMethod": "By payment method", "cashIn": "Cash in", "cashOut": "Cash out",
    "expected": "Expected cash", "counted": "Counted cash", "difference": "Difference", "movements": "Cash movements", "note": "Note"
  }
}
```

`src/langs/ar/print.json`:

```json
{
  "kinds": { "ticket": "وصل", "delivery": "وصل تسليم", "invoice": "فاتورة", "credit": "فاتورة إرجاع", "receipt": "وصل استلام" },
  "fields": {
    "number": "رقم", "date": "التاريخ", "user": "البائع", "source": "المرجع الأصلي", "customer": "العميل", "supplier": "المورد",
    "phone": "الهاتف", "taxId": "الرقم الجبائي", "rc": "السجل التجاري"
  },
  "columns": {
    "sku": "المرجع", "label": "التعيين", "qty": "الكمية", "unit": "الوحدة", "unitPrice": "سعر الوحدة", "discount": "التخفيض",
    "taxRate": "الرسم", "total": "المبلغ"
  },
  "totals": {
    "discount": "التخفيض", "ht": "المجموع دون رسم", "tax": "الرسم {rate}", "taxTotal": "مجموع الرسم", "ttc": "المجموع بالرسم",
    "paid": "المدفوع", "change": "الباقي", "due": "المتبقي للدفع"
  },
  "methods": { "cash": "نقدا", "card": "بطاقة", "transfer": "تحويل", "cheque": "صك", "other": "أخرى" },
  "words": "أوقفت هذه الوثيقة على مبلغ: {amount}.",
  "signature": { "left": "العميل", "right": "الختم والتوقيع" },
  "thanks": "شكرا لزيارتكم!",
  "cancelled": "ملغاة",
  "z": {
    "titleZ": "تقرير Z", "titleX": "تقرير X (الصندوق مفتوح)", "register": "الصندوق", "opened": "الفتح", "closed": "الغلق",
    "float": "رصيد الافتتاح", "tickets": "المبيعات ({count})", "credits": "الإرجاعات ({count})", "taxCollected": "منها الرسم",
    "cancelled": "الوثائق الملغاة", "byMethod": "حسب طريقة الدفع", "cashIn": "مداخيل الصندوق", "cashOut": "مخارج الصندوق",
    "expected": "النقد المتوقع", "counted": "النقد المعدود", "difference": "الفرق", "movements": "حركات الصندوق", "note": "ملاحظة"
  }
}
```

Add `print: typeof import('../langs/fr/print.json');` to `Reference`.

- [ ] **Step 7: Write `src/lib/print/fields.ts`**

```ts
import type { PrintData } from './types';

export type Formatters = {
  money: (minor: number) => string;
  qty: (milli: number) => string;
  rate: (bp: number) => string;
  date: (isoDate: string) => string;
  /** A `print.*` text in the document language. */
  label: (key: string, params?: Record<string, string | number>) => string;
};

/** The placeholders a title or text block may use, as {key}. The template editor lists them. */
export const FIELDS: { key: string; value: (data: PrintData, format: Formatters) => string }[] = [
  { key: 'company.name', value: (data) => data.company.name },
  { key: 'company.address', value: (data) => data.company.address },
  { key: 'company.phone', value: (data) => data.company.phone },
  { key: 'company.email', value: (data) => data.company.email },
  { key: 'company.taxId', value: (data) => data.company.taxId },
  { key: 'company.rc', value: (data) => data.company.rc },
  { key: 'document.title', value: (data, format) => format.label(`kinds.${data.document.kind}`) },
  { key: 'document.number', value: (data) => data.document.number },
  { key: 'document.date', value: (data, format) => format.date(data.document.date) },
  { key: 'document.user', value: (data) => data.document.user },
  { key: 'document.source', value: (data) => data.document.sourceNumber ?? '' },
  { key: 'document.note', value: (data) => data.document.note },
  { key: 'customer.name', value: (data) => data.customer?.name ?? '' },
  { key: 'customer.address', value: (data) => data.customer?.address ?? '' },
  { key: 'customer.phone', value: (data) => data.customer?.phone ?? '' },
  { key: 'customer.taxId', value: (data) => data.customer?.taxId ?? '' },
  { key: 'totals.ht', value: (data, format) => format.money(data.totals.ht) },
  { key: 'totals.tax', value: (data, format) => format.money(data.totals.tax) },
  { key: 'totals.ttc', value: (data, format) => format.money(data.totals.ttc) },
  { key: 'thanks', value: (_data, format) => format.label('thanks') },
];

/** Replaces each known {key}; unknown ones stay as typed, so a typo is visible on the preview. */
export function fillText(text: string, data: PrintData, format: Formatters): string {
  return text.replace(/\{([\w.]+)\}/g, (whole, key: string) => FIELDS.find((field) => field.key === key)?.value(data, format) ?? whole);
}
```

- [ ] **Step 8: Write `src/lib/print/defaults.ts` and `src/lib/print/sample.ts`**

`defaults.ts`:

```ts
import type { Block, Column, DocKind, Template } from './types';

const HEADER: Block = { type: 'header', showLogo: true, showAddress: true, showContacts: true, showTaxIds: true, align: 'start' };

function a4(columns: Column[], options: { words: boolean; paid: boolean }): Template {
  const blocks: Block[] = [
    HEADER,
    { type: 'title', text: '{document.title} {document.number}', align: 'end', size: 16 },
    { type: 'info', fields: ['date', 'user', 'source'] },
    { type: 'customer', showAddress: true, showTaxId: true },
    { type: 'lines', columns },
    { type: 'totals', showHt: true, showTaxDetail: true, showPaid: options.paid },
  ];
  if (options.words) blocks.push({ type: 'amountInWords' });
  blocks.push({ type: 'spacer', height: 8 }, { type: 'signature', left: '', right: '' });
  return { version: 1, paper: 'A4', margins: 12, fontSize: 10, blocks };
}

const FULL: Column[] = ['sku', 'label', 'qty', 'unitPrice', 'discount', 'taxRate', 'total'];
const SHORT: Column[] = ['sku', 'label', 'qty', 'unit', 'unitPrice', 'total'];

/** Used when no template of the kind exists, and as the starting point of a new template. */
export const DEFAULT_TEMPLATES: Record<DocKind, Template> = {
  ticket: {
    version: 1, paper: 'ticket80', margins: 2, fontSize: 9,
    blocks: [
      { type: 'header', showLogo: true, showAddress: true, showContacts: true, showTaxIds: false, align: 'center' },
      { type: 'separator' },
      { type: 'info', fields: ['number', 'date', 'user'] },
      { type: 'customer', showAddress: false, showTaxId: false },
      { type: 'lines', columns: ['label', 'qty', 'total'] },
      { type: 'separator' },
      { type: 'totals', showHt: false, showTaxDetail: false, showPaid: true },
      { type: 'payments' },
      { type: 'text', text: '{thanks}', align: 'center', size: 9 },
    ],
  },
  delivery: a4(SHORT, { words: false, paid: false }),
  invoice: a4(FULL, { words: true, paid: true }),
  credit: a4(FULL, { words: true, paid: true }),
  receipt: a4(SHORT, { words: false, paid: false }),
};

export function copyOf(template: Template): Template {
  return JSON.parse(JSON.stringify(template)) as Template;
}
```

`sample.ts`:

```ts
import type { DocKind, PrintData } from './types';

const PREFIX: Record<DocKind, string> = { ticket: 'TK', delivery: 'BL', invoice: 'FA', credit: 'AV', receipt: 'BR' };

/** Made-up data for the template preview and the tests. Totals: 1 299,00 = 1 100,00 HT + 199,00 VAT. */
export function sampleData(kind: DocKind, language: string): PrintData {
  return {
    company: {
      name: 'Boutique Exemple', address: '12 rue des Oliviers, Alger', phone: '0555 12 34 56', email: 'contact@exemple.dz',
      taxId: '000016001234567', rc: '16/00-1234567B21', logo: '',
    },
    document: {
      kind, number: `${PREFIX[kind]}2026-00042`, date: '2026-03-14', user: 'Amina', note: '',
      sourceNumber: kind === 'invoice' ? 'BL2026-00040' : null, supplier: kind === 'receipt' ? 'Fournisseur Exemple' : '', status: 'validated',
    },
    customer: kind === 'receipt' ? null : { name: 'Client Exemple', address: '3 avenue de la Gare, Blida', phone: '0661 00 00 00', taxId: '000009008765432' },
    lines: [
      { sku: 'CAF-250', label: 'Café moulu 250 g', qty: 2000, unit: 'pc', unitPrice: 59_500, discountBp: 0, taxRate: 1900, total: 119_000 },
      { sku: 'SUC-1K', label: 'Sucre 1 kg', qty: 1000, unit: 'kg', unitPrice: 10_900, discountBp: 0, taxRate: 900, total: 10_900 },
    ],
    totals: {
      ht: 110_000, tax: 19_900, ttc: 129_900, discount: 0, paid: kind === 'ticket' ? 129_900 : 100_000, change: kind === 'ticket' ? 100 : 0,
      byRate: [{ rate: 900, ht: 10_000, tax: 900 }, { rate: 1900, ht: 100_000, tax: 19_000 }],
    },
    payments: [{ method: 'cash', amount: kind === 'ticket' ? 129_900 : 100_000 }],
    currency: { code: 'DA', decimals: 2, majorName: 'dinars', minorName: 'centimes' },
    language,
  };
}
```

- [ ] **Step 9: Write the failing render tests** in `src/lib/print/render.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import { language } from '../i18n.svelte';
import { formatMoney } from '../money';
import { copyOf, DEFAULT_TEMPLATES } from './defaults';
import { renderDocument } from './render';
import { sampleData } from './sample';

describe('renderDocument', () => {
  it('prints an invoice with its title, customer, lines, totals and amount in words', () => {
    const html = renderDocument(DEFAULT_TEMPLATES.invoice, sampleData('invoice', 'fr'));
    expect(html).toContain('Facture FA2026-00042');
    expect(html).toContain('Client Exemple');
    expect(html).toContain('Café moulu 250 g');
    expect(html).toContain('Total TTC');
    expect(html).toContain('BL2026-00040');
    expect(html).toContain(formatMoney(129_900, { code: 'DA', decimals: 2 }, language('fr').locale));
    expect(html).toContain('Mille deux cent quatre-vingt-dix-neuf dinars');
  });

  it('prints in the document language, right to left for Arabic', () => {
    expect(renderDocument(DEFAULT_TEMPLATES.invoice, sampleData('invoice', 'en'))).toContain('Total incl. tax');
    expect(renderDocument(DEFAULT_TEMPLATES.invoice, sampleData('invoice', 'ar'))).toContain('dir="rtl"');
  });

  it('escapes what users typed', () => {
    const data = sampleData('delivery', 'fr');
    data.lines[0].label = '<img src=x onerror=alert(1)>';
    const html = renderDocument(DEFAULT_TEMPLATES.delivery, data);
    expect(html).not.toContain('<img src=x');
    expect(html).toContain('&lt;img src=x onerror=alert(1)&gt;');
  });

  it('sizes the page for the paper', () => {
    const html = renderDocument(DEFAULT_TEMPLATES.ticket, sampleData('ticket', 'fr'));
    expect(html).toContain('size: 80mm auto');
    expect(html).toContain('width: 72mm');
  });

  it('marks cancelled documents and keeps unknown placeholders', () => {
    const data = sampleData('invoice', 'fr');
    data.document.status = 'cancelled';
    const template = copyOf(DEFAULT_TEMPLATES.invoice);
    template.blocks.push({ type: 'text', text: 'Code {nope}', align: 'start', size: 9 });
    const html = renderDocument(template, data);
    expect(html).toContain('ANNULÉ');
    expect(html).toContain('Code {nope}');
  });

  it('shows the supplier on a goods received note', () => {
    expect(renderDocument(DEFAULT_TEMPLATES.receipt, sampleData('receipt', 'fr'))).toContain('Fournisseur Exemple');
  });
});
```

Run: `npm test -- render` → FAIL, "Failed to resolve import ./render".

- [ ] **Step 10: Write `src/lib/print/render.ts`**

```ts
import { language, translate } from '../i18n.svelte';
import { formatMoney, formatQty, formatRate } from '../money';
import { fillText, type Formatters } from './fields';
import type { Align, Block, Column, PrintData, Template } from './types';
import { amountInWords } from './words';

const PAPER: Record<Template['paper'], { size: string; width: string }> = {
  A4: { size: 'A4', width: 'auto' },
  A5: { size: 'A5', width: 'auto' },
  ticket80: { size: '80mm auto', width: '72mm' },
  ticket58: { size: '58mm auto', width: '48mm' },
};
const NUMERIC: Column[] = ['qty', 'unitPrice', 'discount', 'taxRate', 'total'];

export function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (char) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[char]!);
}

export function formattersFor(data: PrintData): Formatters {
  const locale = language(data.language).locale;
  const currency = { code: data.currency.code, decimals: data.currency.decimals };
  return {
    money: (minor) => formatMoney(minor, currency, locale),
    qty: (milli) => formatQty(milli, locale),
    rate: (bp) => formatRate(bp, locale),
    date: (iso) => (iso ? new Intl.DateTimeFormat(locale).format(new Date(`${iso.slice(0, 10)}T00:00:00`)) : ''),
    label: (key, params) => translate(data.language, `print.${key}`, params),
  };
}

const align = (value: Align) => `align-${value}`;
const row = (label: string, value: string, strong = false) =>
  `<tr${strong ? ' class="strong"' : ''}><th>${escapeHtml(label)}</th><td class="num">${escapeHtml(value)}</td></tr>`;

function cell(column: Column, line: PrintData['lines'][number], f: Formatters): string {
  switch (column) {
    case 'sku': return line.sku;
    case 'label': return line.label;
    case 'qty': return f.qty(line.qty);
    case 'unit': return line.unit;
    case 'unitPrice': return f.money(line.unitPrice);
    case 'discount': return line.discountBp ? f.rate(line.discountBp) : '';
    case 'taxRate': return f.rate(line.taxRate);
    case 'total': return f.money(line.total);
  }
}

function renderBlock(block: Block, data: PrintData, f: Formatters): string {
  switch (block.type) {
    case 'header': {
      const company = data.company;
      const parts: string[] = [];
      if (block.showLogo && company.logo) parts.push(`<img class="logo" src="${escapeHtml(company.logo)}" alt="">`);
      parts.push(`<div class="company">${escapeHtml(company.name)}</div>`);
      if (block.showAddress && company.address) parts.push(`<div>${escapeHtml(company.address)}</div>`);
      const contacts = [company.phone && `${f.label('fields.phone')} ${company.phone}`, company.email].filter(Boolean).join(' · ');
      if (block.showContacts && contacts) parts.push(`<div>${escapeHtml(contacts)}</div>`);
      const ids = [company.taxId && `${f.label('fields.taxId')} ${company.taxId}`, company.rc && `${f.label('fields.rc')} ${company.rc}`]
        .filter(Boolean).join(' · ');
      if (block.showTaxIds && ids) parts.push(`<div>${escapeHtml(ids)}</div>`);
      return `<header class="block ${align(block.align)}">${parts.join('')}</header>`;
    }
    case 'title':
      return `<h1 class="block ${align(block.align)}" style="font-size: ${block.size}pt">${escapeHtml(fillText(block.text, data, f))}</h1>`;
    case 'info': {
      const values: Record<string, string> = {
        number: data.document.number, date: f.date(data.document.date), user: data.document.user, source: data.document.sourceNumber ?? '',
      };
      const rows = block.fields.filter((field) => values[field]).map((field) => row(f.label(`fields.${field}`), values[field]));
      return rows.length ? `<table class="block info">${rows.join('')}</table>` : '';
    }
    case 'customer': {
      if (data.document.kind === 'receipt') {
        return data.document.supplier
          ? `<section class="block party"><div class="caption">${escapeHtml(f.label('fields.supplier'))}</div><div class="name">${escapeHtml(data.document.supplier)}</div></section>`
          : '';
      }
      const customer = data.customer;
      if (!customer) return '';
      const lines = [`<div class="name">${escapeHtml(customer.name)}</div>`];
      if (block.showAddress && customer.address) lines.push(`<div>${escapeHtml(customer.address)}</div>`);
      if (block.showAddress && customer.phone) lines.push(`<div>${escapeHtml(`${f.label('fields.phone')} ${customer.phone}`)}</div>`);
      if (block.showTaxId && customer.taxId) lines.push(`<div>${escapeHtml(`${f.label('fields.taxId')} ${customer.taxId}`)}</div>`);
      return `<section class="block party"><div class="caption">${escapeHtml(f.label('fields.customer'))}</div>${lines.join('')}</section>`;
    }
    case 'lines': {
      const head = block.columns.map((column) => `<th class="${NUMERIC.includes(column) ? 'num' : ''}">${escapeHtml(f.label(`columns.${column}`))}</th>`).join('');
      const body = data.lines
        .map((line) => `<tr>${block.columns.map((column) => `<td class="${NUMERIC.includes(column) ? 'num' : ''}">${escapeHtml(cell(column, line, f))}</td>`).join('')}</tr>`)
        .join('');
      return `<table class="block lines"><thead><tr>${head}</tr></thead><tbody>${body}</tbody></table>`;
    }
    case 'totals': {
      const totals = data.totals;
      const rows: string[] = [];
      if (totals.discount > 0) rows.push(row(f.label('totals.discount'), f.money(-totals.discount)));
      if (block.showHt) rows.push(row(f.label('totals.ht'), f.money(totals.ht)));
      if (block.showTaxDetail) {
        for (const part of totals.byRate) {
          if (part.tax) rows.push(row(f.label('totals.tax', { rate: f.rate(part.rate) }), f.money(part.tax)));
        }
      } else if (block.showHt) {
        rows.push(row(f.label('totals.taxTotal'), f.money(totals.tax)));
      }
      rows.push(row(f.label('totals.ttc'), f.money(totals.ttc), true));
      if (block.showPaid && totals.paid > 0) {
        rows.push(row(f.label('totals.paid'), f.money(totals.paid)));
        if (totals.change > 0) rows.push(row(f.label('totals.change'), f.money(totals.change)));
        if (totals.ttc > totals.paid) rows.push(row(f.label('totals.due'), f.money(totals.ttc - totals.paid), true));
      }
      return `<table class="block totals">${rows.join('')}</table>`;
    }
    case 'amountInWords':
      return `<p class="block words">${escapeHtml(f.label('words', { amount: amountInWords(data.totals.ttc, data.currency, data.language) }))}</p>`;
    case 'payments': {
      if (!data.payments.length) return '';
      const rows = data.payments.map((payment) => row(f.label(`methods.${payment.method}`), f.money(payment.amount)));
      return `<table class="block totals">${rows.join('')}</table>`;
    }
    case 'text': {
      const text = escapeHtml(fillText(block.text, data, f)).replace(/\n/g, '<br>');
      return `<p class="block ${align(block.align)}" style="font-size: ${block.size}pt">${text}</p>`;
    }
    case 'separator':
      return '<hr class="block">';
    case 'signature':
      return `<div class="block signature"><div>${escapeHtml(block.left || f.label('signature.left'))}</div><div>${escapeHtml(block.right || f.label('signature.right'))}</div></div>`;
    case 'spacer':
      return `<div style="height: ${block.height}mm"></div>`;
  }
}

function css(template: Template): string {
  const paper = PAPER[template.paper];
  return `@page { size: ${paper.size}; margin: ${template.margins}mm; }
* { box-sizing: border-box; }
body { margin: 0; width: ${paper.width}; font-family: 'Segoe UI', Arial, sans-serif; font-size: ${template.fontSize}pt; color: black; position: relative; }
.block { margin: 0 0 0.6em; }
.align-start { text-align: start; } .align-center { text-align: center; } .align-end { text-align: end; }
.logo { max-height: 22mm; max-width: 60mm; display: block; margin-block-end: 0.3em; }
.align-center .logo { margin-inline: auto; }
.company { font-weight: 700; font-size: 1.3em; }
h1 { margin: 0 0 0.6em; }
table { border-collapse: collapse; width: 100%; }
th { text-align: start; font-weight: 600; }
.num { text-align: end; white-space: nowrap; }
.info { width: auto; } .info th { padding-inline-end: 1em; font-weight: 400; }
.party { border: 1px solid black; padding: 0.4em 0.6em; width: 60%; margin-inline-start: auto; }
.party .caption { font-size: 0.85em; } .party .name { font-weight: 700; }
.lines th, .lines td { border-bottom: 1px solid black; padding: 0.25em 0.3em; vertical-align: top; }
.totals { width: auto; min-width: 50%; margin-inline-start: auto; } .totals th, .totals td { padding: 0.15em 0.3em; }
.totals .strong { font-weight: 700; font-size: 1.1em; }
.words { font-style: italic; }
.signature { display: flex; justify-content: space-between; } .signature div { width: 40%; border-top: 1px solid black; padding-top: 0.3em; text-align: center; }
hr { border: 0; border-top: 1px dashed black; }
.watermark { position: absolute; inset: 30% 0 auto; text-align: center; font-size: 48pt; font-weight: 700; opacity: 0.15; transform: rotate(-20deg); }`;
}

/** A complete HTML page for one document. Pure: the template editor preview and the tests use it as is. */
export function renderDocument(template: Template, data: PrintData): string {
  const f = formattersFor(data);
  const watermark = data.document.status === 'cancelled' ? `<div class="watermark">${escapeHtml(f.label('cancelled'))}</div>` : '';
  const body = template.blocks.map((block) => renderBlock(block, data, f)).join('\n');
  const dir = language(data.language).dir;
  return `<!DOCTYPE html><html lang="${escapeHtml(data.language)}" dir="${dir}"><head><meta charset="utf-8"><title>${escapeHtml(data.document.number)}</title><style>${css(template)}</style></head><body>${watermark}${body}</body></html>`;
}
```

Run: `npm test -- render` → PASS.

- [ ] **Step 11: Write the failing Z report test** in `src/lib/print/zreport.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import { language } from '../i18n.svelte';
import { formatMoney } from '../money';
import type { RegisterReport } from './types';
import { renderZReport } from './zreport';

const currency = { code: 'DA', decimals: 2 };

function report(open: boolean): RegisterReport {
  return {
    session: {
      id: 7, registerId: 1, registerName: 'Caisse 1', openedByName: 'Amina', openedAt: '2026-03-14 08:00:00',
      closedByName: open ? null : 'Amina', closedAt: open ? null : '2026-03-14 19:00:00', open, openingFloat: 10_000,
      countedCash: open ? null : 29_500, expectedCash: open ? null : 30_000, difference: open ? null : -500, note: '',
    },
    tickets: { count: 3, total: 25_000, tax: 3_000 }, credits: { count: 0, total: 0 }, cancelled: 0,
    byMethod: [{ method: 'cash', amount: 25_000 }], cashIn: 0, cashOut: 5_000,
    movements: [{ kind: 'out', amount: 5_000, reason: 'Fournitures', userName: 'Amina', createdAt: '2026-03-14 12:00:00' }],
  };
}

describe('renderZReport', () => {
  it('summarises a closed session with its difference', () => {
    const html = renderZReport(report(false), { company: 'Boutique', currency, language: 'fr' });
    expect(html).toContain('Rapport Z');
    expect(html).toContain('Caisse 1');
    expect(html).toContain('Fournitures');
    expect(html).toContain(formatMoney(-500, currency, language('fr').locale));
  });

  it('is an X report without the expected cash while a blind session is open', () => {
    const html = renderZReport(report(true), { company: 'Boutique', currency, language: 'fr' });
    expect(html).toContain('Rapport X');
    expect(html).not.toContain('Espèces attendues');
  });
});
```

Run: `npm test -- zreport` → FAIL, "Failed to resolve import ./zreport".

- [ ] **Step 12: Write `src/lib/print/zreport.ts`**

```ts
import { language, translate } from '../i18n.svelte';
import { formatMoney, type Currency } from '../money';
import { escapeHtml } from './render';
import type { RegisterReport } from './types';

export type ZContext = { company: string; currency: Currency; language: string };

/** A register session summary for an 80 mm printer: X report while open, Z report once closed. */
export function renderZReport(report: RegisterReport, context: ZContext): string {
  const locale = language(context.language).locale;
  const label = (key: string, params?: Record<string, string | number>) => translate(context.language, `print.z.${key}`, params);
  const money = (minor: number) => formatMoney(minor, context.currency, locale);
  const row = (text: string, amount: number | null, strong = false) =>
    amount === null ? '' : `<tr${strong ? ' class="strong"' : ''}><th>${escapeHtml(text)}</th><td>${escapeHtml(money(amount))}</td></tr>`;
  const session = report.session;
  const title = session.open ? label('titleX') : label('titleZ');
  const method = (key: string) => translate(context.language, `print.methods.${key}`);
  const movements = report.movements
    .map((move) => row(`${move.createdAt.slice(11, 16)} ${move.reason}`, move.kind === 'in' ? move.amount : -move.amount))
    .join('');
  return `<!DOCTYPE html><html lang="${escapeHtml(context.language)}" dir="${language(context.language).dir}"><head><meta charset="utf-8">
<title>${escapeHtml(title)}</title><style>
@page { size: 80mm auto; margin: 2mm; } body { margin: 0; width: 72mm; font-family: 'Segoe UI', Arial, sans-serif; font-size: 9pt; color: black; }
h1 { font-size: 12pt; text-align: center; margin: 0 0 0.3em; } h2 { font-size: 9pt; margin: 0.8em 0 0.2em; border-bottom: 1px dashed black; }
p { margin: 0; text-align: center; } table { width: 100%; border-collapse: collapse; } th { text-align: start; font-weight: 400; }
td { text-align: end; white-space: nowrap; } .strong { font-weight: 700; }
</style></head><body>
<p>${escapeHtml(context.company)}</p><h1>${escapeHtml(title)}</h1>
<table>
<tr><th>${escapeHtml(label('register'))}</th><td>${escapeHtml(session.registerName)}</td></tr>
<tr><th>${escapeHtml(label('opened'))}</th><td>${escapeHtml(`${session.openedAt.slice(0, 16)} ${session.openedByName}`)}</td></tr>
${session.closedAt ? `<tr><th>${escapeHtml(label('closed'))}</th><td>${escapeHtml(`${session.closedAt.slice(0, 16)} ${session.closedByName ?? ''}`)}</td></tr>` : ''}
</table>
<table>
${row(label('float'), session.openingFloat)}
${row(label('tickets', { count: report.tickets.count }), report.tickets.total)}
${row(label('taxCollected'), report.tickets.tax)}
${row(label('credits', { count: report.credits.count }), -report.credits.total)}
${report.cancelled ? `<tr><th>${escapeHtml(label('cancelled'))}</th><td>${report.cancelled}</td></tr>` : ''}
${row(label('cashIn'), report.cashIn)}
${row(label('cashOut'), -report.cashOut)}
</table>
<h2>${escapeHtml(label('byMethod'))}</h2><table>${report.byMethod.map((part) => row(method(part.method), part.amount)).join('')}</table>
${movements ? `<h2>${escapeHtml(label('movements'))}</h2><table>${movements}</table>` : ''}
<h2></h2><table>
${row(label('expected'), session.expectedCash, true)}
${row(label('counted'), session.countedCash, true)}
${row(label('difference'), session.difference, true)}
</table>
${session.note ? `<p>${escapeHtml(`${label('note')} : ${session.note}`)}</p>` : ''}
</body></html>`;
}
```

Run: `npm test -- zreport` → PASS.

- [ ] **Step 13: Write `src/lib/print/print.ts`**

```ts
import { execute } from '../api';
import { currency, setting } from '../settings.svelte';
import { copyOf, DEFAULT_TEMPLATES } from './defaults';
import { renderDocument } from './render';
import type { DocKind, PrintData, RegisterReport, Template, TemplateRow } from './types';
import { renderZReport } from './zreport';

/** The template used to print a kind in a language: that language's default, any default, any of that language, the built-in. */
export async function templateFor(kind: DocKind, language: string): Promise<Template> {
  const rows = await execute<TemplateRow[]>('list_templates', { kind });
  const chosen = rows.find((row) => row.isDefault && row.language === language)
    ?? rows.find((row) => row.isDefault)
    ?? rows.find((row) => row.language === language);
  return chosen?.body ?? copyOf(DEFAULT_TEMPLATES[kind]);
}

/** Prints a whole HTML page through a hidden iframe, then removes it. The system print dialog picks the printer. */
export function printHtml(html: string): void {
  const frame = document.createElement('iframe');
  frame.setAttribute('aria-hidden', 'true');
  frame.style.cssText = 'position: fixed; inset-inline-end: 0; bottom: 0; width: 0; height: 0; border: 0;';
  frame.onload = () => {
    const view = frame.contentWindow;
    if (!view) return;
    view.addEventListener('afterprint', () => frame.remove(), { once: true });
    view.focus();
    view.print();
  };
  frame.srcdoc = html;
  document.body.appendChild(frame);
}

export async function printDocument(id: number): Promise<void> {
  const data = await execute<PrintData>('document_print_data', { id });
  printHtml(renderDocument(await templateFor(data.document.kind, data.language), data));
}

export async function printZReport(sessionId: number): Promise<void> {
  const report = await execute<RegisterReport>('register_report', { sessionId });
  printHtml(renderZReport(report, { company: setting('company.name'), currency: currency(), language: setting('documents.language') }));
}
```

- [ ] **Step 14: Run every check**

Run: `npm test` → PASS (money, words, render and zreport files).
Run: `npm run check` → 0 errors, langs ok, themes ok.

- [ ] **Step 15: Commit**

```powershell
git add -A
git commit -m "feat: print engine with JSON templates, amounts in words and Z report"
```

### Task 16: Documents screens (list, draft editor, validated view, payments)

**Files:**
- Create: `src/lib/register.svelte.ts` (a two-line stub; Task 17 replaces it), `src/lib/documents.ts`, `src/lib/documents.test.ts`, `src/screens/documents/Documents.svelte`, `src/screens/documents/DocumentEditor.svelte`, `src/screens/documents/DocumentView.svelte`, `src/screens/documents/AddPaymentDialog.svelte`, `src/screens/documents/CancelDialog.svelte`, `src/langs/{fr,en,ar}/documents.json`
- Modify: `src/lib/money.ts` (export `divRound`), `src/lib/i18n.svelte.ts` (`documents`), `Shell.svelte` (`documents: Documents`)

**Interfaces:**
- Consumes: the document commands (Task 13), `search_products`, `lookup_barcode`, `list_price_levels` (Task 7), `Product`, `PriceLevel`, `priceOf`, `Customer` (Tasks 8–9), `CustomerPicker`, `printDocument` (Task 15), `register` (Task 17 adds it; until then the payment dialog sends no session).
- Produces (`src/lib/documents.ts`; Task 18 reuses `computeTotals`, `METHODS`, `PaymentMethod`, `Doc`, `DocLine`):

```ts
export type DocStatus = 'draft' | 'validated' | 'cancelled';
export type PaymentMethod = 'cash' | 'card' | 'transfer' | 'cheque' | 'other';
export type DocLine = { id?: number; productId: number | null; sourceLineId: number | null; sku: string; label: string; unit: string;
                        qty: number; unitPrice: number; discountBp: number; taxRate: number; total: number };
export type Draft = { id: number | null; kind: DocKind; date: string; customer: Customer | null; supplierName: string;
                      priceLevelId: number | null; note: string; discount: number; lines: DocLine[] };
export function computeTotals(parts: [number, number][], discount: number): Totals
export function documentTotals(lines: DocLine[], discount: number): Totals
export function conversionsFor(kind: DocKind): DocKind[]
export function lineFromProduct(product: Product, kind: DocKind, levelId: number | null, levels: PriceLevel[]): DocLine
export function emptyDraft(kind: DocKind, today: string): Draft
export function draftFrom(document: Doc): Draft
export function toInput(draft: Draft): Record<string, unknown>
```

- [ ] **Step 1: Export `divRound` from `src/lib/money.ts`**

Change `function divRound(n: bigint, d: bigint): number` to `export function divRound(n: bigint, d: bigint): number`. Nothing else changes.

- [ ] **Step 2: Write the failing tests** in `src/lib/documents.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import type { PriceLevel, Product } from './catalog';
import { computeTotals, conversionsFor, draftFrom, emptyDraft, lineFromProduct, toInput, type Doc } from './documents';

const levels: PriceLevel[] = [
  { id: 1, name: 'Détail', position: 1, isDefault: true },
  { id: 2, name: 'Gros', position: 2, isDefault: false },
];
const coffee: Product = {
  id: 5, sku: 'CAF', name: 'Café', categoryId: null, categoryName: null, unit: 'pc', cost: 7_500, taxRate: 1900,
  trackStock: true, stockQty: 3_000, minQty: 0, active: true, prices: { '1': 15_000, '2': 12_000 }, barcodes: [],
};

describe('computeTotals', () => {
  it('matches the backend, including a discount shared between tax rates', () => {
    expect(computeTotals([[11_900, 1_900], [10_900, 900]], 0)).toMatchObject({ ht: 20_000, tax: 2_800, ttc: 22_800 });
    const discounted = computeTotals([[11_900, 1_900], [10_900, 900]], 2_280);
    expect(discounted).toMatchObject({ ht: 18_000, tax: 2_520, ttc: 20_520 });
    expect(discounted.byRate).toEqual([{ rate: 900, ht: 9_000, tax: 810 }, { rate: 1_900, ht: 9_000, tax: 1_710 }]);
  });

  it('never lets the discount exceed the total', () => {
    expect(computeTotals([[1_000, 0]], 5_000).ttc).toBe(0);
  });
});

describe('documents', () => {
  it('lists the conversions of a kind', () => {
    expect(conversionsFor('ticket')).toEqual(['invoice', 'credit']);
    expect(conversionsFor('delivery')).toEqual(['invoice']);
    expect(conversionsFor('receipt')).toEqual([]);
  });

  it('prices a new line at the level, or at cost on a receipt', () => {
    expect(lineFromProduct(coffee, 'invoice', 2, levels)).toMatchObject({ productId: 5, qty: 1_000, unitPrice: 12_000, taxRate: 1_900, total: 12_000 });
    expect(lineFromProduct(coffee, 'invoice', null, levels).unitPrice).toBe(15_000);
    expect(lineFromProduct(coffee, 'receipt', 2, levels).unitPrice).toBe(7_500);
  });

  it('turns a draft into the save_document payload and back', () => {
    const draft = emptyDraft('delivery', '2026-03-14');
    draft.lines.push(lineFromProduct(coffee, 'delivery', 1, levels));
    const input = toInput(draft);
    expect(input).toMatchObject({ id: null, kind: 'delivery', date: '2026-03-14', customerId: null, discount: 0 });
    expect((input.lines as unknown[])[0]).toEqual({
      productId: 5, sourceLineId: null, sku: 'CAF', label: 'Café', unit: 'pc', qty: 1_000, unitPrice: 15_000, discountBp: 0, taxRate: 1_900,
    });
    const stored = { ...input, id: 9, customer: null, status: 'draft', lines: draft.lines } as unknown as Doc;
    expect(draftFrom(stored)).toMatchObject({ id: 9, kind: 'delivery', lines: [{ productId: 5 }] });
  });
});
```

Run: `npm test -- documents` → FAIL, "Failed to resolve import ./documents".

- [ ] **Step 3: Write `src/lib/documents.ts`**

```ts
import { priceOf, type Customer, type PriceLevel, type Product } from './catalog';
import { divRound, lineTotal, splitTax } from './money';
import type { DocKind } from './print/types';

export type DocStatus = 'draft' | 'validated' | 'cancelled';
export type PaymentMethod = 'cash' | 'card' | 'transfer' | 'cheque' | 'other';
export const METHODS: PaymentMethod[] = ['cash', 'card', 'transfer', 'cheque', 'other'];
/** The kinds made on the documents screen; tickets come from the POS. */
export const EDITABLE_KINDS: DocKind[] = ['delivery', 'invoice', 'credit', 'receipt'];
/** Mirrors CONVERSIONS in src-tauri/src/commands/documents.rs. */
export const CONVERSIONS: [DocKind, DocKind][] = [['delivery', 'invoice'], ['ticket', 'invoice'], ['ticket', 'credit'], ['invoice', 'credit']];

export type DocLine = {
  id?: number; productId: number | null; sourceLineId: number | null; sku: string; label: string; unit: string;
  qty: number; unitPrice: number; discountBp: number; taxRate: number; total: number;
};
export type RateTotal = { rate: number; ht: number; tax: number };
export type Totals = { ht: number; tax: number; ttc: number; byRate: RateTotal[] };
export type DocumentRow = {
  id: number; kind: DocKind; number: string | null; status: DocStatus; date: string; customerName: string | null;
  supplierName: string; userName: string; totalTtc: number; paid: number;
};
export type Doc = {
  id: number; kind: DocKind; number: string | null; status: DocStatus; date: string; customerId: number | null; customer: Customer | null;
  supplierName: string; priceLevelId: number | null; sourceId: number | null; sourceNumber: string | null; registerSessionId: number | null;
  userName: string; note: string; discount: number; totalHt: number; totalTax: number; totalTtc: number; paid: number; changeGiven: number;
  cancelReason: string; createdAt: string; validatedAt: string | null; lines: DocLine[];
  payments: { id: number; method: PaymentMethod; amount: number; createdAt: string; userName: string }[]; byRate: RateTotal[];
};
export type Draft = {
  id: number | null; kind: DocKind; date: string; customer: Customer | null; supplierName: string;
  priceLevelId: number | null; note: string; discount: number; lines: DocLine[];
};

/** Mirrors documents::compute_totals: the discount is shared between rates in proportion, the last rate takes the remainder. */
export function computeTotals(parts: [number, number][], discount: number): Totals {
  const gross = parts.reduce((sum, [total]) => sum + total, 0);
  const cut = Math.min(Math.max(discount, 0), Math.max(gross, 0));
  const ttc = gross - cut;
  const groups = new Map<number, number>();
  for (const [total, rate] of parts) groups.set(rate, (groups.get(rate) ?? 0) + total);
  const rates = [...groups.keys()].sort((a, b) => a - b);
  let allocated = 0;
  const byRate = rates.map((rate, index) => {
    const amount = groups.get(rate)!;
    const share = index === rates.length - 1 ? ttc - allocated : gross === 0 ? 0 : amount - divRound(BigInt(cut) * BigInt(amount), BigInt(gross));
    allocated += share;
    const [ht, tax] = splitTax(share, rate);
    return { rate, ht, tax };
  });
  return { ht: byRate.reduce((sum, part) => sum + part.ht, 0), tax: byRate.reduce((sum, part) => sum + part.tax, 0), ttc, byRate };
}

export function withTotal(line: DocLine): DocLine {
  return { ...line, total: lineTotal(line.unitPrice, line.qty, line.discountBp) };
}

export function documentTotals(lines: DocLine[], discount: number): Totals {
  return computeTotals(lines.map((line) => [lineTotal(line.unitPrice, line.qty, line.discountBp), line.taxRate]), discount);
}

export function conversionsFor(kind: DocKind): DocKind[] {
  return CONVERSIONS.filter(([from]) => from === kind).map(([, to]) => to);
}

/** A new line for one unit of a product: the level price (the default level when none), or the cost on a receipt. */
export function lineFromProduct(product: Product, kind: DocKind, levelId: number | null, levels: PriceLevel[]): DocLine {
  const fallback = levels.find((level) => level.isDefault)?.id ?? levels[0]?.id ?? 0;
  const unitPrice = kind === 'receipt' ? product.cost : priceOf(product, levelId ?? fallback, levels);
  return withTotal({
    productId: product.id, sourceLineId: null, sku: product.sku, label: product.name, unit: product.unit,
    qty: 1000, unitPrice, discountBp: 0, taxRate: product.taxRate, total: 0,
  });
}

export function emptyDraft(kind: DocKind, today: string): Draft {
  return { id: null, kind, date: today, customer: null, supplierName: '', priceLevelId: null, note: '', discount: 0, lines: [] };
}

export function draftFrom(document: Doc): Draft {
  return {
    id: document.id, kind: document.kind, date: document.date, customer: document.customer, supplierName: document.supplierName,
    priceLevelId: document.priceLevelId, note: document.note, discount: document.discount, lines: document.lines.map((line) => ({ ...line })),
  };
}

/** The save_document payload. */
export function toInput(draft: Draft): Record<string, unknown> {
  return {
    id: draft.id, kind: draft.kind, date: draft.date, customerId: draft.customer?.id ?? null, supplierName: draft.supplierName,
    priceLevelId: draft.priceLevelId, note: draft.note, discount: draft.discount,
    lines: draft.lines.map(({ productId, sourceLineId, sku, label, unit, qty, unitPrice, discountBp, taxRate }) =>
      ({ productId, sourceLineId, sku, label, unit, qty, unitPrice, discountBp, taxRate })),
  };
}

export function todayIso(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}
```

Run: `npm test -- documents` → PASS.

- [ ] **Step 4: Write the `documents` language files**

`src/langs/fr/documents.json`:

```json
{
  "title": "Bons & factures",
  "kinds": { "ticket": "Ticket", "delivery": "Bon de livraison", "invoice": "Facture", "credit": "Avoir", "receipt": "Bon de réception" },
  "tabs": { "all": "Tous", "ticket": "Tickets", "delivery": "Livraisons", "invoice": "Factures", "credit": "Avoirs", "receipt": "Réceptions" },
  "statuses": { "draft": "Brouillon", "validated": "Validé", "cancelled": "Annulé" },
  "new": "Nouveau", "search": "Numéro, client ou fournisseur", "sum": "Total validé : {total}",
  "columns": { "number": "Numéro", "date": "Date", "kind": "Type", "party": "Client / fournisseur", "total": "Total TTC", "paid": "Payé", "status": "Statut" },
  "editor": {
    "title": "{kind} — brouillon", "customer": "Client", "supplier": "Fournisseur", "level": "Niveau de prix", "date": "Date", "note": "Note",
    "addProduct": "Code-barres, référence ou désignation…", "noProduct": "Aucun article pour « {query} ».", "discount": "Remise globale",
    "saveDraft": "Enregistrer", "validate": "Valider", "deleteDraft": "Supprimer le brouillon",
    "confirmValidate": "Valider ce document ? Il ne pourra plus être modifié et le stock sera mis à jour.",
    "confirmDelete": "Supprimer ce brouillon ?", "saved": "Brouillon enregistré.", "validated": "{kind} {number} validé.", "empty": "Ajoutez au moins une ligne."
  },
  "lines": { "sku": "Réf.", "label": "Désignation", "qty": "Qté", "unitPrice": "P.U. TTC", "discount": "Remise %", "taxRate": "TVA", "total": "Total" },
  "totals": { "ht": "Total HT", "tax": "TVA {rate}", "discount": "Remise", "ttc": "Total TTC", "paid": "Payé", "due": "Reste à payer" },
  "view": {
    "source": "Créé depuis {number}", "by": "Par {name}", "convert": "Créer : {kind}", "cancel": "Annuler le document", "cancelReason": "Motif de l'annulation",
    "cancelled": "Document annulé.", "cancelledBecause": "Annulé : {reason}", "payment": "Ajouter un paiement", "payments": "Paiements",
    "print": "Imprimer", "converted": "{kind} créé en brouillon."
  },
  "payment": { "title": "Paiement — {number}", "method": "Mode de paiement", "amount": "Montant", "added": "Paiement enregistré." },
  "methods": { "cash": "Espèces", "card": "Carte", "transfer": "Virement", "cheque": "Chèque", "other": "Autre" }
}
```

`src/langs/en/documents.json`:

```json
{
  "title": "Notes & invoices",
  "kinds": { "ticket": "Receipt", "delivery": "Delivery note", "invoice": "Invoice", "credit": "Credit note", "receipt": "Goods received note" },
  "tabs": { "all": "All", "ticket": "Receipts", "delivery": "Deliveries", "invoice": "Invoices", "credit": "Credit notes", "receipt": "Goods received" },
  "statuses": { "draft": "Draft", "validated": "Validated", "cancelled": "Cancelled" },
  "new": "New", "search": "Number, customer or supplier", "sum": "Validated total: {total}",
  "columns": { "number": "Number", "date": "Date", "kind": "Type", "party": "Customer / supplier", "total": "Total", "paid": "Paid", "status": "Status" },
  "editor": {
    "title": "{kind} — draft", "customer": "Customer", "supplier": "Supplier", "level": "Price level", "date": "Date", "note": "Note",
    "addProduct": "Barcode, reference or name…", "noProduct": "No product for \"{query}\".", "discount": "Document discount",
    "saveDraft": "Save", "validate": "Validate", "deleteDraft": "Delete draft",
    "confirmValidate": "Validate this document? It can no longer be changed and stock will be updated.",
    "confirmDelete": "Delete this draft?", "saved": "Draft saved.", "validated": "{kind} {number} validated.", "empty": "Add at least one line."
  },
  "lines": { "sku": "Ref.", "label": "Description", "qty": "Qty", "unitPrice": "Unit price", "discount": "Discount %", "taxRate": "VAT", "total": "Total" },
  "totals": { "ht": "Total excl. tax", "tax": "VAT {rate}", "discount": "Discount", "ttc": "Total incl. tax", "paid": "Paid", "due": "Balance due" },
  "view": {
    "source": "Made from {number}", "by": "By {name}", "convert": "Create: {kind}", "cancel": "Cancel document", "cancelReason": "Reason for cancelling",
    "cancelled": "Document cancelled.", "cancelledBecause": "Cancelled: {reason}", "payment": "Add a payment", "payments": "Payments",
    "print": "Print", "converted": "{kind} created as a draft."
  },
  "payment": { "title": "Payment — {number}", "method": "Payment method", "amount": "Amount", "added": "Payment recorded." },
  "methods": { "cash": "Cash", "card": "Card", "transfer": "Transfer", "cheque": "Cheque", "other": "Other" }
}
```

`src/langs/ar/documents.json`:

```json
{
  "title": "الوصولات والفواتير",
  "kinds": { "ticket": "وصل", "delivery": "وصل تسليم", "invoice": "فاتورة", "credit": "فاتورة إرجاع", "receipt": "وصل استلام" },
  "tabs": { "all": "الكل", "ticket": "الوصولات", "delivery": "التسليمات", "invoice": "الفواتير", "credit": "الإرجاعات", "receipt": "الاستلامات" },
  "statuses": { "draft": "مسودة", "validated": "مصادق", "cancelled": "ملغى" },
  "new": "جديد", "search": "الرقم أو العميل أو المورد", "sum": "المجموع المصادق: {total}",
  "columns": { "number": "الرقم", "date": "التاريخ", "kind": "النوع", "party": "العميل / المورد", "total": "المجموع", "paid": "المدفوع", "status": "الحالة" },
  "editor": {
    "title": "{kind} — مسودة", "customer": "العميل", "supplier": "المورد", "level": "مستوى السعر", "date": "التاريخ", "note": "ملاحظة",
    "addProduct": "الرمز الشريطي أو المرجع أو الاسم…", "noProduct": "لا يوجد منتج لـ «{query}».", "discount": "تخفيض إجمالي",
    "saveDraft": "حفظ", "validate": "مصادقة", "deleteDraft": "حذف المسودة",
    "confirmValidate": "المصادقة على هذه الوثيقة؟ لن يمكن تعديلها وسيُحدَّث المخزون.",
    "confirmDelete": "حذف هذه المسودة؟", "saved": "تم حفظ المسودة.", "validated": "تمت المصادقة على {kind} {number}.", "empty": "أضف سطرا واحدا على الأقل."
  },
  "lines": { "sku": "المرجع", "label": "التعيين", "qty": "الكمية", "unitPrice": "سعر الوحدة", "discount": "التخفيض %", "taxRate": "الرسم", "total": "المجموع" },
  "totals": { "ht": "المجموع دون رسم", "tax": "الرسم {rate}", "discount": "التخفيض", "ttc": "المجموع بالرسم", "paid": "المدفوع", "due": "المتبقي" },
  "view": {
    "source": "منشأ من {number}", "by": "بواسطة {name}", "convert": "إنشاء: {kind}", "cancel": "إلغاء الوثيقة", "cancelReason": "سبب الإلغاء",
    "cancelled": "تم إلغاء الوثيقة.", "cancelledBecause": "ملغاة: {reason}", "payment": "إضافة دفعة", "payments": "الدفعات",
    "print": "طباعة", "converted": "تم إنشاء {kind} كمسودة."
  },
  "payment": { "title": "دفعة — {number}", "method": "طريقة الدفع", "amount": "المبلغ", "added": "تم تسجيل الدفعة." },
  "methods": { "cash": "نقدا", "card": "بطاقة", "transfer": "تحويل", "cheque": "صك", "other": "أخرى" }
}
```

Add `documents: typeof import('../langs/fr/documents.json');` to `Reference`.

- [ ] **Step 5: Write `src/screens/documents/DocumentEditor.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import type { PriceLevel, Product } from '../../lib/catalog';
  import { documentTotals, lineFromProduct, toInput, withTotal, type Draft } from '../../lib/documents';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { currency, money, rate } from '../../lib/settings.svelte';
  import CustomerPicker from '../../lib/ui/CustomerPicker.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import QtyInput from '../../lib/ui/QtyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  let { draft = $bindable(), levels, onclose, onvalidated }: {
    draft: Draft; levels: PriceLevel[]; onclose: () => void; onvalidated: (id: number) => void;
  } = $props();
  let query = $state('');
  let results = $state<Product[]>([]);
  let busy = $state(false);
  const totals = $derived(documentTotals(draft.lines, draft.discount));
  const receipt = $derived(draft.kind === 'receipt');
  const canValidate = $derived(receipt ? can('stock.receive') : can('documents.validate'));
  const decimals = $derived(currency().decimals);

  async function add(): Promise<void> {
    const text = query.trim();
    if (!text) return;
    const found = await execute<Product | null>('lookup_barcode', { code: text });
    if (found) return pick(found);
    results = (await execute<{ rows: Product[] }>('search_products', { query: text, limit: 10 })).rows;
    if (results.length === 1) pick(results[0]);
    else if (!results.length) toast(t('documents.editor.noProduct', { query: text }));
  }

  function pick(product: Product): void {
    const same = draft.lines.find((line) => line.productId === product.id);
    if (same) Object.assign(same, withTotal({ ...same, qty: same.qty + 1000 }));
    else draft.lines.push(lineFromProduct(product, draft.kind, draft.priceLevelId ?? draft.customer?.priceLevelId ?? null, levels));
    query = '';
    results = [];
  }

  function changed(index: number): void {
    draft.lines[index] = withTotal(draft.lines[index]);
  }

  async function save(): Promise<number | null> {
    if (!draft.lines.length) { toast(t('documents.editor.empty'), 'error'); return null; }
    busy = true;
    try {
      const { id } = await execute<{ id: number }>('save_document', toInput(draft));
      draft.id = id;
      return id;
    } catch (problem) {
      toastError(problem);
      return null;
    } finally {
      busy = false;
    }
  }

  async function saveOnly(): Promise<void> {
    if (await save()) toast(t('documents.editor.saved'), 'success');
  }

  async function validate(): Promise<void> {
    if (!confirm(t('documents.editor.confirmValidate'))) return;
    const id = await save();
    if (!id) return;
    try {
      const { number } = await execute<{ number: string }>('validate_document', { id });
      toast(t('documents.editor.validated', { kind: t(`documents.kinds.${draft.kind}`), number }), 'success');
      onvalidated(id);
    } catch (problem) {
      toastError(problem);
    }
  }

  async function remove(): Promise<void> {
    if (draft.id === null) return onclose();
    if (!confirm(t('documents.editor.confirmDelete'))) return;
    try {
      await execute('delete_draft', { id: draft.id });
      onclose();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<section class="screen editor">
  <header class="toolbar">
    <button class="btn" onclick={onclose}>{t('common.actions.back')}</button>
    <h1>{t('documents.editor.title', { kind: t(`documents.kinds.${draft.kind}`) })}</h1>
    <span class="grow"></span>
    <button class="btn btn-danger" onclick={remove} disabled={busy}>{t('documents.editor.deleteDraft')}</button>
    <button class="btn" onclick={saveOnly} disabled={busy}>{t('documents.editor.saveDraft')}</button>
    {#if canValidate}<button class="btn btn-primary" onclick={validate} disabled={busy}>{t('documents.editor.validate')}</button>{/if}
  </header>

  <div class="header-fields">
    <label>{t('documents.editor.date')} <input class="input" type="date" bind:value={draft.date} /></label>
    {#if receipt}
      <label>{t('documents.editor.supplier')} <input class="input" bind:value={draft.supplierName} /></label>
    {:else}
      <label>{t('documents.editor.customer')} <CustomerPicker bind:value={draft.customer} /></label>
      <label>{t('documents.editor.level')}
        <select class="input" bind:value={draft.priceLevelId}>
          <option value={null}>{t('customers.defaultLevel')}</option>
          {#each levels as level (level.id)}<option value={level.id}>{level.name}</option>{/each}
        </select>
      </label>
    {/if}
    <label class="wide">{t('documents.editor.note')} <input class="input" bind:value={draft.note} /></label>
  </div>

  <div class="add">
    <input class="input" placeholder={t('documents.editor.addProduct')} bind:value={query}
      onkeydown={(event) => { if (event.key === 'Enter') add(); }} />
    {#if results.length > 1}
      <ul class="results">
        {#each results as product (product.id)}
          <li><button onclick={() => pick(product)}>{product.name} <span class="muted">{product.sku}</span></button></li>
        {/each}
      </ul>
    {/if}
  </div>

  <table class="table">
    <thead>
      <tr>
        <th>{t('documents.lines.sku')}</th><th>{t('documents.lines.label')}</th><th class="num">{t('documents.lines.qty')}</th>
        <th class="num">{t('documents.lines.unitPrice')}</th><th class="num">{t('documents.lines.discount')}</th>
        <th class="num">{t('documents.lines.taxRate')}</th><th class="num">{t('documents.lines.total')}</th><th></th>
      </tr>
    </thead>
    <tbody>
      {#each draft.lines as line, index (index)}
        <tr>
          <td>{line.sku}</td>
          <td><input class="input" bind:value={line.label} /></td>
          <td class="num"><QtyInput bind:value={() => line.qty, (value) => { line.qty = value; changed(index); }} /></td>
          <td class="num"><MoneyInput {decimals} bind:value={() => line.unitPrice, (value) => { line.unitPrice = value; changed(index); }} /></td>
          <td class="num"><MoneyInput decimals={2} bind:value={() => line.discountBp, (value) => { line.discountBp = Math.min(Math.max(value, 0), 10_000); changed(index); }} /></td>
          <td class="num">{rate(line.taxRate)}</td>
          <td class="num">{money(line.total)}</td>
          <td><button class="btn" aria-label={t('common.actions.delete')} onclick={() => draft.lines.splice(index, 1)}>✕</button></td>
        </tr>
      {/each}
    </tbody>
  </table>

  <footer class="totals">
    <label>{t('documents.editor.discount')} <MoneyInput {decimals} bind:value={draft.discount} /></label>
    <dl>
      <dt>{t('documents.totals.ht')}</dt><dd class="num">{money(totals.ht)}</dd>
      {#each totals.byRate as part (part.rate)}
        {#if part.tax}<dt>{t('documents.totals.tax', { rate: rate(part.rate) })}</dt><dd class="num">{money(part.tax)}</dd>{/if}
      {/each}
      <dt class="strong">{t('documents.totals.ttc')}</dt><dd class="num strong">{money(totals.ttc)}</dd>
    </dl>
  </footer>
</section>

<style>
  .editor { display: grid; gap: 1em; }
  .header-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75em; }
  .header-fields label { display: grid; gap: 0.25em; }
  .header-fields .wide { grid-column: 1 / -1; }
  .add { position: relative; max-width: 520px; }
  .results { position: absolute; inset-inline: 0; top: 100%; z-index: 20; margin: 2px 0 0; padding: 0; list-style: none;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); }
  .results button { width: 100%; text-align: start; padding: 0.5em 0.75em; border: 0; background: transparent; color: var(--text); font: inherit; cursor: pointer; }
  .results button:hover { background: var(--surface-2); }
  .totals { display: flex; justify-content: space-between; align-items: start; gap: 2em; }
  dl { display: grid; grid-template-columns: auto auto; gap: 0.3em 1.5em; margin: 0; }
  dd { margin: 0; }
  .strong { font-weight: 700; font-size: 1.15em; }
</style>
```

The discount field holds basis points. `MoneyInput decimals={2}` types "10" as 1 000 bp = 10 %, so the field reads as a percentage.

- [ ] **Step 6: Write `src/screens/documents/AddPaymentDialog.svelte` and `src/screens/documents/CancelDialog.svelte`**

`AddPaymentDialog.svelte`:

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { METHODS, type Doc, type PaymentMethod } from '../../lib/documents';
  import { t } from '../../lib/i18n.svelte';
  import { currency } from '../../lib/settings.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  let { open = $bindable(false), document, sessionId = null, ondone }: {
    open?: boolean; document: Doc; sessionId?: number | null; ondone: () => void;
  } = $props();
  let method = $state<PaymentMethod>('cash');
  let amount = $state(0);

  $effect(() => {
    if (open) amount = document.totalTtc - document.paid;
  });

  async function submit(): Promise<void> {
    try {
      await execute('add_payment', { documentId: document.id, method, amount, sessionId: method === 'cash' ? sessionId : null });
      toast(t('documents.payment.added'), 'success');
      open = false;
      ondone();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<Dialog bind:open title={t('documents.payment.title', { number: document.number ?? '' })}>
  <label>{t('documents.payment.method')}
    <select class="input" bind:value={method}>
      {#each METHODS as item (item)}<option value={item}>{t(`documents.methods.${item}`)}</option>{/each}
    </select>
  </label>
  <label>{t('documents.payment.amount')} <MoneyInput bind:value={amount} decimals={currency().decimals} autofocus /></label>
  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
    <button class="btn btn-primary" onclick={submit} disabled={amount <= 0}>{t('common.actions.confirm')}</button>
  {/snippet}
</Dialog>
```

A cash payment goes into this workstation's open register session (`sessionId`), so it counts in that session's expected cash. Other methods never touch the drawer.

`CancelDialog.svelte`: a `Dialog` with props `open` (bindable), `documentId: number`, `ondone: () => void`. It holds a required `textarea` for `t('documents.view.cancelReason')`. Confirm is disabled while the reason is blank. Confirm calls `cancel_document { id: documentId, reason }`, toasts `t('documents.view.cancelled')`, closes and calls `ondone`.

- [ ] **Step 7: Write `src/screens/documents/DocumentView.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { conversionsFor, type Doc } from '../../lib/documents';
  import { t } from '../../lib/i18n.svelte';
  import { printDocument } from '../../lib/print/print';
  import type { DocKind } from '../../lib/print/types';
  import { register } from '../../lib/register.svelte';
  import { can } from '../../lib/session.svelte';
  import { money, qty, rate } from '../../lib/settings.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';
  import AddPaymentDialog from './AddPaymentDialog.svelte';
  import CancelDialog from './CancelDialog.svelte';

  let { id, onclose, onopen }: { id: number; onclose: () => void; onopen: (id: number) => void } = $props();
  let document = $state<Doc | null>(null);
  let paying = $state(false);
  let cancelling = $state(false);

  async function load(): Promise<void> {
    document = await execute<Doc>('get_document', { id });
  }
  $effect(() => { id; load().catch(toastError); });

  async function convert(to: DocKind): Promise<void> {
    try {
      const created = await execute<{ id: number }>('convert_document', { id, to });
      toast(t('documents.view.converted', { kind: t(`documents.kinds.${to}`) }), 'success');
      onopen(created.id);
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

{#if document}
  <section class="screen view">
    <header class="toolbar">
      <button class="btn" onclick={onclose}>{t('common.actions.back')}</button>
      <h1>{t(`documents.kinds.${document.kind}`)} {document.number}</h1>
      <span class="badge {document.status}">{t(`documents.statuses.${document.status}`)}</span>
      <span class="grow"></span>
      <button class="btn" onclick={() => printDocument(id).catch(toastError)}>{t('documents.view.print')}</button>
      {#if document.status === 'validated'}
        {#if can('documents.create')}
          {#each conversionsFor(document.kind) as to (to)}
            <button class="btn" onclick={() => convert(to)}>{t('documents.view.convert', { kind: t(`documents.kinds.${to}`) })}</button>
          {/each}
          {#if document.kind !== 'receipt' && document.paid < document.totalTtc}
            <button class="btn" onclick={() => (paying = true)}>{t('documents.view.payment')}</button>
          {/if}
        {/if}
        {#if can('documents.cancel')}<button class="btn btn-danger" onclick={() => (cancelling = true)}>{t('documents.view.cancel')}</button>{/if}
      {/if}
    </header>

    <p class="muted">
      {document.date} · {t('documents.view.by', { name: document.userName })}
      {#if document.sourceNumber} · {t('documents.view.source', { number: document.sourceNumber })}{/if}
      {#if document.customer} · {document.customer.name}{/if}
      {#if document.supplierName} · {document.supplierName}{/if}
    </p>
    {#if document.status === 'cancelled'}<p class="badge danger">{t('documents.view.cancelledBecause', { reason: document.cancelReason })}</p>{/if}

    <table class="table">
      <thead>
        <tr>
          <th>{t('documents.lines.sku')}</th><th>{t('documents.lines.label')}</th><th class="num">{t('documents.lines.qty')}</th>
          <th class="num">{t('documents.lines.unitPrice')}</th><th class="num">{t('documents.lines.discount')}</th>
          <th class="num">{t('documents.lines.taxRate')}</th><th class="num">{t('documents.lines.total')}</th>
        </tr>
      </thead>
      <tbody>
        {#each document.lines as line (line.id)}
          <tr>
            <td>{line.sku}</td><td>{line.label}</td><td class="num">{qty(line.qty)}</td><td class="num">{money(line.unitPrice)}</td>
            <td class="num">{line.discountBp ? rate(line.discountBp) : ''}</td><td class="num">{rate(line.taxRate)}</td><td class="num">{money(line.total)}</td>
          </tr>
        {/each}
      </tbody>
    </table>

    <div class="bottom">
      <div>
        <h2>{t('documents.view.payments')}</h2>
        <ul>
          {#each document.payments as payment (payment.id)}
            <li>{payment.createdAt.slice(0, 16)} · {t(`documents.methods.${payment.method}`)} · {money(payment.amount)} · {payment.userName}</li>
          {/each}
        </ul>
      </div>
      <dl>
        {#if document.discount}<dt>{t('documents.totals.discount')}</dt><dd class="num">{money(-document.discount)}</dd>{/if}
        <dt>{t('documents.totals.ht')}</dt><dd class="num">{money(document.totalHt)}</dd>
        {#each document.byRate as part (part.rate)}
          {#if part.tax}<dt>{t('documents.totals.tax', { rate: rate(part.rate) })}</dt><dd class="num">{money(part.tax)}</dd>{/if}
        {/each}
        <dt class="strong">{t('documents.totals.ttc')}</dt><dd class="num strong">{money(document.totalTtc)}</dd>
        <dt>{t('documents.totals.paid')}</dt><dd class="num">{money(document.paid)}</dd>
        {#if document.totalTtc > document.paid}<dt>{t('documents.totals.due')}</dt><dd class="num">{money(document.totalTtc - document.paid)}</dd>{/if}
      </dl>
    </div>
  </section>

  <AddPaymentDialog bind:open={paying} {document} sessionId={register.session?.id ?? null} ondone={load} />
  <CancelDialog bind:open={cancelling} documentId={id} ondone={load} />
{/if}

<style>
  .view { display: grid; gap: 1em; }
  .bottom { display: flex; justify-content: space-between; gap: 2em; align-items: start; }
  dl { display: grid; grid-template-columns: auto auto; gap: 0.3em 1.5em; margin: 0; }
  dd { margin: 0; }
  .strong { font-weight: 700; font-size: 1.15em; }
</style>
```

`DocumentView` imports `register` from `src/lib/register.svelte.ts`, which Task 17 creates. To keep this task compiling, create that file now with only its state. Task 17 Step 1 replaces it with the full module:

```ts
// src/lib/register.svelte.ts — the full module comes in Task 17.
export type OpenSession = { id: number; openedBy: number; openedByName: string; openedAt: string; openingFloat: number };
export const register = $state<{ id: number | null; name: string; session: OpenSession | null }>({ id: null, name: '', session: null });
```

- [ ] **Step 8: Write `src/screens/documents/Documents.svelte`**

The screen keeps its own sub-view instead of using the router: `mode: 'list' | 'edit' | 'view'`, the `draft: Draft` being edited and the `viewId: number`.

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import type { PriceLevel } from '../../lib/catalog';
  import { draftFrom, EDITABLE_KINDS, emptyDraft, todayIso, type Doc, type DocStatus, type DocumentRow, type Draft } from '../../lib/documents';
  import { t } from '../../lib/i18n.svelte';
  import type { DocKind } from '../../lib/print/types';
  import { can } from '../../lib/session.svelte';
  import { money } from '../../lib/settings.svelte';
  import { toastError } from '../../lib/ui/toast.svelte';
  import DocumentEditor from './DocumentEditor.svelte';
  import DocumentView from './DocumentView.svelte';

  const PAGE = 50;
  const TABS: ('all' | DocKind)[] = ['all', 'ticket', 'delivery', 'invoice', 'credit', 'receipt'];
  const STATUSES: DocStatus[] = ['draft', 'validated', 'cancelled'];
  let mode = $state<'list' | 'edit' | 'view'>('list');
  let draft = $state<Draft>(emptyDraft('invoice', todayIso()));
  let viewId = $state(0);
  let levels = $state<PriceLevel[]>([]);
  let tab = $state<'all' | DocKind>('all');
  let status = $state<'' | DocStatus>('');
  let from = $state('');
  let to = $state('');
  let query = $state('');
  let offset = $state(0);
  let result = $state<{ rows: DocumentRow[]; total: number; sumTtc: number }>({ rows: [], total: 0, sumTtc: 0 });
  const creatable = $derived(EDITABLE_KINDS.filter((kind) => (kind === 'receipt' ? can('stock.receive') : can('documents.create'))));

  async function load(): Promise<void> {
    result = await execute('list_documents', { kind: tab === 'all' ? '' : tab, status, from, to, query, limit: PAGE, offset });
  }
  $effect(() => { tab; status; from; to; offset; load().catch(toastError); });
  $effect(() => { execute<PriceLevel[]>('list_price_levels').then((rows) => (levels = rows)).catch(toastError); });

  let timer: ReturnType<typeof setTimeout>;
  function searchLater(): void {
    clearTimeout(timer);
    timer = setTimeout(() => { offset = 0; load().catch(toastError); }, 250);
  }

  async function open(id: number): Promise<void> {
    const document = await execute<Doc>('get_document', { id });
    if (document.status === 'draft') { draft = draftFrom(document); mode = 'edit'; }
    else { viewId = id; mode = 'view'; }
  }

  function create(kind: DocKind): void {
    draft = emptyDraft(kind, todayIso());
    mode = 'edit';
  }

  function back(): void {
    mode = 'list';
    load().catch(toastError);
  }
</script>

{#if mode === 'edit'}
  <DocumentEditor bind:draft {levels} onclose={back} onvalidated={(id) => { viewId = id; mode = 'view'; }} />
{:else if mode === 'view'}
  <DocumentView id={viewId} onclose={back} onopen={(id) => open(id).catch(toastError)} />
{:else}
  <section class="screen list">
    <header class="toolbar">
      <h1>{t('documents.title')}</h1>
      <span class="grow"></span>
      {#each creatable as kind (kind)}
        <button class="btn" onclick={() => create(kind)}>{t('documents.new')} : {t(`documents.kinds.${kind}`)}</button>
      {/each}
    </header>
    <nav class="tabs">
      {#each TABS as item (item)}
        <button class="tab" class:active={tab === item} onclick={() => { tab = item; offset = 0; }}>{t(`documents.tabs.${item}`)}</button>
      {/each}
    </nav>
    <div class="filters">
      <input class="input" placeholder={t('documents.search')} bind:value={query} oninput={searchLater} />
      <select class="input" bind:value={status}>
        <option value="">{t('common.labels.all')}</option>
        {#each STATUSES as item (item)}<option value={item}>{t(`documents.statuses.${item}`)}</option>{/each}
      </select>
      <label>{t('common.labels.from')} <input class="input" type="date" bind:value={from} /></label>
      <label>{t('common.labels.to')} <input class="input" type="date" bind:value={to} /></label>
    </div>
    <table class="table">
      <thead>
        <tr>
          <th>{t('documents.columns.number')}</th><th>{t('documents.columns.date')}</th><th>{t('documents.columns.kind')}</th>
          <th>{t('documents.columns.party')}</th><th class="num">{t('documents.columns.total')}</th>
          <th class="num">{t('documents.columns.paid')}</th><th>{t('documents.columns.status')}</th>
        </tr>
      </thead>
      <tbody>
        {#each result.rows as row (row.id)}
          <tr class="clickable" onclick={() => open(row.id).catch(toastError)}>
            <td>{row.number ?? '—'}</td><td>{row.date}</td><td>{t(`documents.kinds.${row.kind}`)}</td>
            <td>{row.customerName ?? row.supplierName}</td><td class="num">{money(row.totalTtc)}</td><td class="num">{money(row.paid)}</td>
            <td><span class="badge {row.status}">{t(`documents.statuses.${row.status}`)}</span></td>
          </tr>
        {:else}
          <tr><td colspan="7" class="muted">{t('common.states.empty')}</td></tr>
        {/each}
      </tbody>
    </table>
    <footer class="toolbar">
      <span>{t('documents.sum', { total: money(result.sumTtc) })}</span>
      <span class="grow"></span>
      <span>{t('common.pager', { from: result.total ? offset + 1 : 0, to: Math.min(offset + PAGE, result.total), total: result.total })}</span>
      <button class="btn" disabled={offset === 0} onclick={() => (offset = Math.max(0, offset - PAGE))}>‹</button>
      <button class="btn" disabled={offset + PAGE >= result.total} onclick={() => (offset += PAGE)}>›</button>
    </footer>
  </section>
{/if}

<style>
  .list { display: grid; gap: 0.75em; }
  .tabs { display: flex; gap: 0.25em; border-bottom: 1px solid var(--border); }
  .tab { border: 0; background: transparent; color: var(--text-muted); padding: 0.5em 0.9em; font: inherit; cursor: pointer; border-bottom: 2px solid transparent; }
  .tab.active { color: var(--text); border-bottom-color: var(--primary); }
  .filters { display: flex; flex-wrap: wrap; gap: 0.5em; align-items: center; }
  .clickable { cursor: pointer; }
</style>
```

The `.badge.draft`, `.badge.validated` and `.badge.cancelled` colours go in `src/styles/components.css` next to the other badges:

```css
.badge.draft { color: var(--text-muted); }
.badge.validated { color: var(--success); }
.badge.cancelled { color: var(--danger); }
```

- [ ] **Step 9: Register and try it**

Add `documents: Documents` to `SCREENS` in `Shell.svelte` (import from `./documents/Documents.svelte`). Run: `npm test` → PASS. Run: `npm run check` → 0 errors, langs ok, themes ok.

In the app:
- Create a delivery note for a customer on the "Gros" level. The lines take the wholesale price. Save it, reopen it, change a quantity, then validate. The stock goes down and the number is `BL<year>-00001`.
- "Créer : Facture" opens a draft invoice with the same lines. Validate it; the stock does not change again. Print it: the system print dialog shows the A4 invoice with the amount in words.
- Add a partial cash payment; "Reste à payer" goes down. Cancel the delivery note with a reason. Its stock comes back and the list shows "Annulé".
- Log in as a user with only `stock.receive`: only "Nouveau : Bon de réception" is offered. Validating a receipt sets the products' cost.

- [ ] **Step 10: Commit**

```powershell
git add -A
git commit -m "feat: documents screens with drafts, validation, conversion, payments and printing"
```


### Task 17: Cash register screens (workstation register, open, cash in/out, close, X/Z reports, history)

**Files:**
- Create: `src/lib/register.svelte.ts` (replaces the stub from Task 16), `src/screens/registers/Registers.svelte`, `src/screens/registers/CloseDialog.svelte`, `src/screens/registers/CashMoveDialog.svelte`, `src/screens/registers/ReportDialog.svelte`, `src/screens/registers/RegisterEditor.svelte`, `src/langs/{fr,en,ar}/registers.json`
- Modify: `src/lib/i18n.svelte.ts` (`registers`), `Shell.svelte` (`registers: Registers`, and load the register on start)

**Interfaces:**
- Consumes: the register commands (Task 12), `printZReport` and `RegisterReport` (Task 15), `setting` (Task 6), `can`.
- Produces (`src/lib/register.svelte.ts`; the POS in Task 18 and `DocumentView` in Task 16 use it):

```ts
export type OpenSession = { id: number; openedBy: number; openedByName: string; openedAt: string; openingFloat: number };
export type RegisterInfo = { id: number; name: string; active: boolean; session: OpenSession | null };
export const register: { id: number | null; name: string; session: OpenSession | null };   // $state
export function loadRegister(): Promise<RegisterInfo[]>
export function chooseRegister(choice: RegisterInfo): void
export function refreshRegister(): Promise<void>
export function openRegister(openingFloat: number): Promise<void>
export function cashMove(kind: 'in' | 'out', amount: number, reason: string): Promise<void>
export function closeRegister(countedCash: number, note: string): Promise<{ sessionId: number; expected: number; counted: number; difference: number }>
```

Each workstation chooses its register once; the choice is saved in `localStorage` under `stockeasy-register`. A shop with one active register never has to choose.

- [ ] **Step 1: Write `src/lib/register.svelte.ts`**

```ts
import { execute } from './api';

export type OpenSession = { id: number; openedBy: number; openedByName: string; openedAt: string; openingFloat: number };
export type RegisterInfo = { id: number; name: string; active: boolean; session: OpenSession | null };

const STORAGE = 'stockeasy-register';

/** This workstation's register and its open session (null when the register is closed). */
export const register = $state<{ id: number | null; name: string; session: OpenSession | null }>({ id: null, name: '', session: null });

/** Reads every register and picks this workstation's: the saved one, or the only active one. */
export async function loadRegister(): Promise<RegisterInfo[]> {
  const registers = await execute<RegisterInfo[]>('list_registers');
  const active = registers.filter((item) => item.active);
  const saved = Number(localStorage.getItem(STORAGE));
  const chosen = active.find((item) => item.id === saved) ?? (active.length === 1 ? active[0] : undefined);
  register.id = chosen?.id ?? null;
  register.name = chosen?.name ?? '';
  register.session = chosen?.session ?? null;
  return registers;
}

export function chooseRegister(choice: RegisterInfo): void {
  localStorage.setItem(STORAGE, String(choice.id));
  register.id = choice.id;
  register.name = choice.name;
  register.session = choice.session;
}

export async function refreshRegister(): Promise<void> {
  register.session = register.id === null ? null : await execute<OpenSession | null>('register_current', { registerId: register.id });
}

export async function openRegister(openingFloat: number): Promise<void> {
  await execute('register_open', { registerId: register.id, openingFloat });
  await refreshRegister();
}

export async function cashMove(kind: 'in' | 'out', amount: number, reason: string): Promise<void> {
  await execute('cash_move', { sessionId: register.session?.id, kind, amount, reason });
}

export async function closeRegister(countedCash: number, note: string): Promise<{ sessionId: number; expected: number; counted: number; difference: number }> {
  const sessionId = register.session!.id;
  const result = await execute<{ expected: number; counted: number; difference: number }>('register_close', { sessionId, countedCash, note });
  register.session = null;
  return { sessionId, ...result };
}
```

In `Shell.svelte`, call `loadRegister().catch(toastError)` in `onMount`, right after the settings are loaded.

- [ ] **Step 2: Write the `registers` language files**

`src/langs/fr/registers.json`:

```json
{
  "title": "Caisses",
  "workstation": { "title": "Caisse de ce poste", "choose": "Choisir la caisse de ce poste", "none": "Aucune caisse active : un responsable doit en créer une." },
  "state": { "closed": "Fermée", "open": "Ouverte par {name} le {date}", "float": "Fond de caisse : {amount}" },
  "open": { "float": "Fond de caisse", "action": "Ouvrir la caisse", "done": "Caisse ouverte." },
  "move": { "in": "Entrée d'espèces", "out": "Sortie d'espèces", "amount": "Montant", "reason": "Motif", "done": "Mouvement enregistré." },
  "close": {
    "action": "Fermer la caisse", "title": "Fermeture de {register}", "counted": "Espèces comptées dans le tiroir", "expected": "Espèces attendues : {amount}",
    "blind": "Comptez le tiroir : le montant attendu s'affichera après la fermeture.", "note": "Note",
    "result": "Attendu {expected} · compté {counted} · écart {difference}", "printZ": "Imprimer le rapport Z", "done": "Caisse fermée."
  },
  "report": {
    "x": "Rapport X", "title": "Session n° {id} — {register}", "print": "Imprimer", "tickets": "Ventes", "credits": "Avoirs",
    "tax": "Dont TVA", "cancelled": "Documents annulés", "byMethod": "Par mode de paiement", "cashIn": "Entrées", "cashOut": "Sorties",
    "float": "Fond de caisse", "expected": "Espèces attendues", "counted": "Espèces comptées", "difference": "Écart", "hidden": "Masqué jusqu'à la fermeture"
  },
  "manage": {
    "title": "Toutes les caisses", "new": "Nouvelle caisse", "edit": "Modifier la caisse", "name": "Nom", "active": "Active", "inactive": "Inactive",
    "history": "Historique des sessions", "register": "Caisse", "opened": "Ouverture", "closed": "Fermeture", "openNow": "En cours"
  }
}
```

`src/langs/en/registers.json`:

```json
{
  "title": "Registers",
  "workstation": { "title": "This workstation's register", "choose": "Choose this workstation's register", "none": "No active register: a manager must create one." },
  "state": { "closed": "Closed", "open": "Opened by {name} on {date}", "float": "Opening float: {amount}" },
  "open": { "float": "Opening float", "action": "Open the register", "done": "Register opened." },
  "move": { "in": "Cash in", "out": "Cash out", "amount": "Amount", "reason": "Reason", "done": "Movement recorded." },
  "close": {
    "action": "Close the register", "title": "Closing {register}", "counted": "Cash counted in the drawer", "expected": "Expected cash: {amount}",
    "blind": "Count the drawer: the expected amount appears after closing.", "note": "Note",
    "result": "Expected {expected} · counted {counted} · difference {difference}", "printZ": "Print the Z report", "done": "Register closed."
  },
  "report": {
    "x": "X report", "title": "Session #{id} — {register}", "print": "Print", "tickets": "Sales", "credits": "Refunds",
    "tax": "Of which VAT", "cancelled": "Cancelled documents", "byMethod": "By payment method", "cashIn": "Cash in", "cashOut": "Cash out",
    "float": "Opening float", "expected": "Expected cash", "counted": "Counted cash", "difference": "Difference", "hidden": "Hidden until closing"
  },
  "manage": {
    "title": "All registers", "new": "New register", "edit": "Edit register", "name": "Name", "active": "Active", "inactive": "Inactive",
    "history": "Session history", "register": "Register", "opened": "Opened", "closed": "Closed", "openNow": "Open"
  }
}
```

`src/langs/ar/registers.json`:

```json
{
  "title": "الصناديق",
  "workstation": { "title": "صندوق هذا الجهاز", "choose": "اختر صندوق هذا الجهاز", "none": "لا يوجد صندوق نشط: على المسؤول إنشاء صندوق." },
  "state": { "closed": "مغلق", "open": "فتحه {name} في {date}", "float": "رصيد الافتتاح: {amount}" },
  "open": { "float": "رصيد الافتتاح", "action": "فتح الصندوق", "done": "تم فتح الصندوق." },
  "move": { "in": "إدخال نقد", "out": "إخراج نقد", "amount": "المبلغ", "reason": "السبب", "done": "تم تسجيل الحركة." },
  "close": {
    "action": "غلق الصندوق", "title": "غلق {register}", "counted": "النقد المعدود في الدرج", "expected": "النقد المتوقع: {amount}",
    "blind": "عُدّ الدرج: يظهر المبلغ المتوقع بعد الغلق.", "note": "ملاحظة",
    "result": "المتوقع {expected} · المعدود {counted} · الفرق {difference}", "printZ": "طباعة تقرير Z", "done": "تم غلق الصندوق."
  },
  "report": {
    "x": "تقرير X", "title": "الجلسة رقم {id} — {register}", "print": "طباعة", "tickets": "المبيعات", "credits": "الإرجاعات",
    "tax": "منها الرسم", "cancelled": "الوثائق الملغاة", "byMethod": "حسب طريقة الدفع", "cashIn": "المداخيل", "cashOut": "المخارج",
    "float": "رصيد الافتتاح", "expected": "النقد المتوقع", "counted": "النقد المعدود", "difference": "الفرق", "hidden": "مخفي حتى الغلق"
  },
  "manage": {
    "title": "كل الصناديق", "new": "صندوق جديد", "edit": "تعديل الصندوق", "name": "الاسم", "active": "نشط", "inactive": "غير نشط",
    "history": "سجل الجلسات", "register": "الصندوق", "opened": "الفتح", "closed": "الغلق", "openNow": "مفتوح"
  }
}
```

Add `registers: typeof import('../langs/fr/registers.json');` to `Reference`.

- [ ] **Step 3: Write `src/screens/registers/CloseDialog.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { t } from '../../lib/i18n.svelte';
  import { printZReport } from '../../lib/print/print';
  import type { RegisterReport } from '../../lib/print/types';
  import { closeRegister, register } from '../../lib/register.svelte';
  import { currency, money } from '../../lib/settings.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  let { open = $bindable(false), ondone }: { open?: boolean; ondone: () => void } = $props();
  let counted = $state(0);
  let note = $state('');
  let expected = $state<number | null>(null);
  let result = $state<{ sessionId: number; expected: number; counted: number; difference: number } | null>(null);

  $effect(() => {
    if (!open || !register.session) return;
    counted = 0;
    note = '';
    result = null;
    execute<RegisterReport>('register_report', { sessionId: register.session.id })
      .then((report) => (expected = report.session.expectedCash))
      .catch(toastError);
  });

  async function submit(): Promise<void> {
    try {
      result = await closeRegister(counted, note);
      toast(t('registers.close.done'), 'success');
      ondone();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<Dialog bind:open title={t('registers.close.title', { register: register.name })}>
  {#if result}
    <p class="result" class:short={result.difference < 0} class:over={result.difference > 0}>
      {t('registers.close.result', { expected: money(result.expected), counted: money(result.counted), difference: money(result.difference) })}
    </p>
  {:else}
    <p class="muted">{expected === null ? t('registers.close.blind') : t('registers.close.expected', { amount: money(expected) })}</p>
    <label class="field"><span>{t('registers.close.counted')}</span><MoneyInput bind:value={counted} decimals={currency().decimals} autofocus /></label>
    <label class="field"><span>{t('registers.close.note')}</span><textarea class="input" bind:value={note}></textarea></label>
  {/if}
  {#snippet footer()}
    {#if result}
      <button class="btn" onclick={() => printZReport(result!.sessionId).catch(toastError)}>{t('registers.close.printZ')}</button>
      <button class="btn btn-primary" onclick={() => (open = false)}>{t('common.actions.close')}</button>
    {:else}
      <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
      <button class="btn btn-primary" onclick={submit}>{t('registers.close.action')}</button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .result { font-size: 1.2em; font-weight: 600; }
  .short { color: var(--danger); }
  .over { color: var(--warning); }
</style>
```

`register_report` sends `expectedCash: null` to a cashier when blind closing is on, so the dialog shows the "count the drawer" sentence. The expected amount appears only in the result.

- [ ] **Step 4: Write `CashMoveDialog.svelte`, `ReportDialog.svelte` and `RegisterEditor.svelte`**

`CashMoveDialog.svelte`:

```svelte
<script lang="ts">
  import { t } from '../../lib/i18n.svelte';
  import { cashMove } from '../../lib/register.svelte';
  import { currency } from '../../lib/settings.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  let { open = $bindable(false), kind }: { open?: boolean; kind: 'in' | 'out' } = $props();
  let amount = $state(0);
  let reason = $state('');

  $effect(() => { if (open) { amount = 0; reason = ''; } });

  async function submit(): Promise<void> {
    try {
      await cashMove(kind, amount, reason);
      toast(t('registers.move.done'), 'success');
      open = false;
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<Dialog bind:open title={t(`registers.move.${kind}`)}>
  <label class="field"><span>{t('registers.move.amount')}</span><MoneyInput bind:value={amount} decimals={currency().decimals} autofocus /></label>
  <label class="field"><span>{t('registers.move.reason')}</span><input class="input" bind:value={reason} /></label>
  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
    <button class="btn btn-primary" onclick={submit} disabled={amount <= 0 || !reason.trim()}>{t('common.actions.confirm')}</button>
  {/snippet}
</Dialog>
```

`ReportDialog.svelte`:
- A wide `Dialog`. Props: `open` (bindable) and `sessionId: number | null`.
- When opened, it loads `register_report { sessionId }`. The title is `t('registers.report.title', { id, register })`.
- It shows two `<dl>` columns. The first has float, sales (count and total), VAT, refunds, cancelled documents, cash in and cash out. The second has the totals by payment method (`t(\`documents.methods.${method}\`)`).
- Under them: expected, counted and difference. Expected shows `t('registers.report.hidden')` when it is null. A difference below 0 is in `var(--danger)`, above 0 in `var(--warning)`.
- Then the cash movements table: time, kind (`registers.move.in` or `out`), amount, reason and user.
- The footer button "Imprimer" calls `printZReport(sessionId)`.

`RegisterEditor.svelte`:
- A `Dialog`. Props: `open` (bindable), `editing: { id: number; name: string; active: boolean } | null` and `onsaved: () => void`.
- It has a name field and an "active" checkbox. Save calls `save_register { id: editing?.id ?? null, name, active }`.

- [ ] **Step 5: Write `src/screens/registers/Registers.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { t } from '../../lib/i18n.svelte';
  import { chooseRegister, loadRegister, openRegister, register, type RegisterInfo } from '../../lib/register.svelte';
  import { can } from '../../lib/session.svelte';
  import { currency, money } from '../../lib/settings.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';
  import CashMoveDialog from './CashMoveDialog.svelte';
  import CloseDialog from './CloseDialog.svelte';
  import RegisterEditor from './RegisterEditor.svelte';
  import ReportDialog from './ReportDialog.svelte';

  type SessionRow = {
    id: number; registerName: string; openedByName: string; openedAt: string; closedByName: string | null; closedAt: string | null;
    openingFloat: number; expectedCash: number | null; countedCash: number | null; difference: number | null;
  };

  let registers = $state<RegisterInfo[]>([]);
  let float = $state(0);
  let moveOpen = $state(false);
  let moveKind = $state<'in' | 'out'>('in');
  let closing = $state(false);
  let reportOpen = $state(false);
  let reportOf = $state<number | null>(null);
  let editing = $state<RegisterInfo | null>(null);
  let editorOpen = $state(false);
  let history = $state<{ rows: SessionRow[]; total: number }>({ rows: [], total: 0 });
  let from = $state('');
  let to = $state('');

  async function reload(): Promise<void> {
    registers = await loadRegister();
    if (can('registers.manage')) history = await execute('register_sessions', { from, to, limit: 50, offset: 0 });
  }
  $effect(() => { from; to; reload().catch(toastError); });

  function showMove(kind: 'in' | 'out'): void {
    moveKind = kind;
    moveOpen = true;
  }

  function showReport(sessionId: number): void {
    reportOf = sessionId;
    reportOpen = true;
  }

  async function openNow(): Promise<void> {
    try {
      await openRegister(float);
      toast(t('registers.open.done'), 'success');
      await reload();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<section class="screen">
  <div class="toolbar"><h1 class="grow">{t('registers.title')}</h1></div>

  <div class="card workstation">
    <h2>{t('registers.workstation.title')}</h2>
    {#if !registers.some((item) => item.active)}
      <p class="muted">{t('registers.workstation.none')}</p>
    {:else}
      <label class="field"><span>{t('registers.workstation.choose')}</span>
        <select class="input" value={register.id} onchange={(event) => {
          const choice = registers.find((item) => item.id === Number(event.currentTarget.value));
          if (choice) chooseRegister(choice);
        }}>
          <option value={null} disabled>—</option>
          {#each registers.filter((item) => item.active) as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
        </select>
      </label>

      {#if register.id !== null && !register.session}
        <p><span class="badge">{t('registers.state.closed')}</span></p>
        {#if can('registers.operate')}
          <div class="row">
            <label class="field"><span>{t('registers.open.float')}</span><MoneyInput bind:value={float} decimals={currency().decimals} /></label>
            <button class="btn btn-primary btn-big" onclick={openNow}>{t('registers.open.action')}</button>
          </div>
        {/if}
      {:else if register.session}
        <p>
          <span class="badge success">{t('registers.state.open', { name: register.session.openedByName, date: register.session.openedAt.slice(0, 16) })}</span>
          <span class="muted">{t('registers.state.float', { amount: money(register.session.openingFloat) })}</span>
        </p>
        {#if can('registers.operate')}
          <div class="row">
            <button class="btn" onclick={() => showMove('in')}>{t('registers.move.in')}</button>
            <button class="btn" onclick={() => showMove('out')}>{t('registers.move.out')}</button>
            <button class="btn" onclick={() => showReport(register.session!.id)}>{t('registers.report.x')}</button>
            <span class="grow"></span>
            <button class="btn btn-danger btn-big" onclick={() => (closing = true)}>{t('registers.close.action')}</button>
          </div>
        {/if}
      {/if}
    {/if}
  </div>

  {#if can('registers.manage')}
    <div class="card">
      <div class="toolbar">
        <h2 class="grow">{t('registers.manage.title')}</h2>
        <button class="btn" onclick={() => { editing = null; editorOpen = true; }}>{t('registers.manage.new')}</button>
      </div>
      <table class="table">
        <thead><tr><th>{t('registers.manage.name')}</th><th>{t('common.labels.status')}</th><th></th></tr></thead>
        <tbody>
          {#each registers as item (item.id)}
            <tr>
              <td>{item.name}{#if !item.active} <span class="badge">{t('registers.manage.inactive')}</span>{/if}</td>
              <td>{item.session ? t('registers.state.open', { name: item.session.openedByName, date: item.session.openedAt.slice(0, 16) }) : t('registers.state.closed')}</td>
              <td><button class="btn" onclick={() => { editing = item; editorOpen = true; }}>{t('common.actions.edit')}</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    <div class="card">
      <div class="toolbar">
        <h2 class="grow">{t('registers.manage.history')}</h2>
        <label>{t('common.labels.from')} <input class="input" type="date" bind:value={from} /></label>
        <label>{t('common.labels.to')} <input class="input" type="date" bind:value={to} /></label>
      </div>
      <table class="table">
        <thead>
          <tr>
            <th>{t('registers.manage.register')}</th><th>{t('registers.manage.opened')}</th><th>{t('registers.manage.closed')}</th>
            <th class="num">{t('registers.report.float')}</th><th class="num">{t('registers.report.expected')}</th>
            <th class="num">{t('registers.report.counted')}</th><th class="num">{t('registers.report.difference')}</th>
          </tr>
        </thead>
        <tbody>
          {#each history.rows as row (row.id)}
            <tr onclick={() => showReport(row.id)}>
              <td>{row.registerName}</td>
              <td>{row.openedAt.slice(0, 16)} · {row.openedByName}</td>
              <td>{row.closedAt ? `${row.closedAt.slice(0, 16)} · ${row.closedByName}` : t('registers.manage.openNow')}</td>
              <td class="num">{money(row.openingFloat)}</td>
              <td class="num">{row.expectedCash === null ? '' : money(row.expectedCash)}</td>
              <td class="num">{row.countedCash === null ? '' : money(row.countedCash)}</td>
              <td class="num" class:short={(row.difference ?? 0) < 0} class:over={(row.difference ?? 0) > 0}>{row.difference === null ? '' : money(row.difference)}</td>
            </tr>
          {:else}
            <tr><td colspan="7" class="muted">{t('common.states.empty')}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

<CashMoveDialog bind:open={moveOpen} kind={moveKind} />
<CloseDialog bind:open={closing} ondone={() => reload().catch(toastError)} />
<ReportDialog bind:open={reportOpen} sessionId={reportOf} />
<RegisterEditor bind:open={editorOpen} {editing} onsaved={() => reload().catch(toastError)} />

<style>
  .card { margin-bottom: 1em; }
  .workstation { max-width: 760px; }
  .row { display: flex; flex-wrap: wrap; align-items: end; gap: 0.75em; }
  .short { color: var(--danger); }
  .over { color: var(--warning); }
</style>
```

- [ ] **Step 6: Register and try it**

Add `registers: Registers` to `SCREENS` in `Shell.svelte` (import from `./registers/Registers.svelte`). Run: `npm run check` → 0 errors, langs ok, themes ok.

In the app, as the administrator:
- The single register "Caisse 1" is already chosen. Open it with a float of 100,00. Record a cash in of 50,00 ("monnaie") and a cash out of 20,00 ("fournitures").
- The X report shows float 100,00, cash in 50,00, cash out 20,00 and expected 130,00.
- Close it with 125,00 counted. The result reads "écart −5,00" in red. "Imprimer le rapport Z" opens the print dialog with an 80 mm report.
- The history lists the session with its difference.

As a cashier with blind closing on, the close dialog does not show the expected amount before closing.

- [ ] **Step 7: Commit**

```powershell
git add -A
git commit -m "feat: register screens with open, cash movements, blind close and Z report"
```

### Task 18: The POS screen (vente comptoir)

**Files:**
- Create: `src/lib/cart.ts`, `src/lib/cart.test.ts`, `src/screens/pos/Pos.svelte`, `src/screens/pos/PaymentDialog.svelte`, `src/screens/pos/RefundDialog.svelte`, `src/langs/{fr,en,ar}/pos.json`
- Modify: `src/lib/i18n.svelte.ts` (`pos`), `Shell.svelte` (`pos: Pos`)

**Interfaces:**
- Consumes: `pos_checkout`, `pos_refund`, `pos_recent_tickets` (Task 14), `get_document` (Task 13), `lookup_barcode`, `search_products`, `list_price_levels` (Task 7), `computeTotals`, `METHODS`, `PaymentMethod`, `Doc` (Task 16), `register` (Task 17), `printDocument` (Task 15), `setting` (Task 6).
- Produces (`src/lib/cart.ts`):

```ts
export type CartLine = { key: number; product: Product; qty: number; listPrice: number; unitPrice: number | null; discountBp: number };
export type Cart = { lines: CartLine[]; levelId: number | null; customer: Customer | null; discount: number };
export type Payment = { method: PaymentMethod; amount: number };
export function emptyCart(): Cart
export function levelOf(cart: Cart, levels: PriceLevel[]): number
export function priceOfLine(line: CartLine): number
export function lineAmount(line: CartLine): number
export function addProduct(cart: Cart, product: Product, levels: PriceLevel[], qty?: number): CartLine
export function reprice(cart: Cart, levels: PriceLevel[]): void
export function cartTotals(cart: Cart): Totals
export function settle(ttc: number, payments: Payment[]): { nonCash: number; cash: number; change: number; missing: number; valid: boolean }
export function cashSuggestions(ttc: number, decimals: number): number[]
export function checkoutPayload(cart: Cart, sessionId: number, payments: Payment[]): Record<string, unknown>
```

The cart mirrors the backend rules so the cashier sees the right total. The backend still prices the sale and checks every permission; the screen only hides what a cashier cannot do.

- [ ] **Step 1: Write the failing tests** in `src/lib/cart.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import {
  addProduct, cartTotals, cashSuggestions, checkoutPayload, emptyCart, levelOf, reprice, settle,
} from './cart';
import type { Customer, PriceLevel, Product } from './catalog';

const levels: PriceLevel[] = [
  { id: 1, name: 'Détail', position: 1, isDefault: true },
  { id: 2, name: 'Gros', position: 2, isDefault: false },
];
const product = (id: number, retail: number, wholesale: number, taxRate = 0): Product => ({
  id, sku: `P${id}`, name: `Produit ${id}`, categoryId: null, categoryName: null, unit: 'pc', cost: 0, taxRate,
  trackStock: true, stockQty: 0, minQty: 0, active: true, prices: { '1': retail, '2': wholesale }, barcodes: [],
});
const wholesaler: Customer = { id: 4, name: 'Nour', phone: '', address: '', taxId: '', priceLevelId: 2, priceLevelName: 'Gros', active: true };

describe('cart', () => {
  it('adds a product once and counts the units', () => {
    const cart = emptyCart();
    addProduct(cart, product(1, 15_000, 12_000), levels);
    addProduct(cart, product(1, 15_000, 12_000), levels);
    expect(cart.lines).toHaveLength(1);
    expect(cart.lines[0].qty).toBe(2_000);
    expect(cartTotals(cart).ttc).toBe(30_000);
  });

  it('takes the level from the choice, then the customer, then the default', () => {
    const cart = emptyCart();
    expect(levelOf(cart, levels)).toBe(1);
    cart.customer = wholesaler;
    expect(levelOf(cart, levels)).toBe(2);
    cart.levelId = 1;
    expect(levelOf(cart, levels)).toBe(1);
  });

  it('reprices the lines when the level changes, but not a price typed by hand', () => {
    const cart = emptyCart();
    addProduct(cart, product(1, 15_000, 12_000), levels);
    const typed = addProduct(cart, product(2, 9_000, 8_000), levels);
    typed.unitPrice = 5_000;
    cart.customer = wholesaler;
    reprice(cart, levels);
    expect(cart.lines.map((line) => line.listPrice)).toEqual([12_000, 8_000]);
    expect(cartTotals(cart).ttc).toBe(17_000);
  });

  it('applies line and cart discounts with the backend rounding', () => {
    const cart = emptyCart();
    addProduct(cart, product(1, 11_900, 11_900, 1_900), levels).discountBp = 1_000;
    cart.discount = 710;
    expect(cartTotals(cart)).toMatchObject({ ttc: 10_000, ht: 8_403, tax: 1_597 });
  });

  it('settles cash with change and mixed payments', () => {
    expect(settle(12_000, [{ method: 'cash', amount: 20_000 }])).toEqual({ nonCash: 0, cash: 20_000, change: 8_000, missing: 0, valid: true });
    expect(settle(12_000, [{ method: 'card', amount: 5_000 }, { method: 'cash', amount: 10_000 }]))
      .toEqual({ nonCash: 5_000, cash: 10_000, change: 3_000, missing: 0, valid: true });
    expect(settle(12_000, [{ method: 'cash', amount: 1_000 }])).toMatchObject({ missing: 11_000, valid: false });
    expect(settle(12_000, [{ method: 'card', amount: 13_000 }])).toMatchObject({ valid: false });
  });

  it('suggests round cash amounts above the total', () => {
    expect(cashSuggestions(129_900, 2)).toEqual([129_900, 130_000, 150_000, 200_000]);
  });

  it('sends a typed price only when it overrides the level price', () => {
    const cart = emptyCart();
    addProduct(cart, product(1, 15_000, 12_000), levels);
    addProduct(cart, product(2, 9_000, 8_000), levels).unitPrice = 5_000;
    cart.customer = wholesaler;
    expect(checkoutPayload(cart, 7, [{ method: 'cash', amount: 20_000 }])).toEqual({
      sessionId: 7, customerId: 4, priceLevelId: null, discount: 0,
      lines: [
        { productId: 1, qty: 1_000, unitPrice: null, discountBp: 0 },
        { productId: 2, qty: 1_000, unitPrice: 5_000, discountBp: 0 },
      ],
      payments: [{ method: 'cash', amount: 20_000 }],
    });
  });
});
```

The discount check: 11 900 less 10 % is 10 710, less 710 is 10 000 TTC. At 19 % that is 8 403 HT and 1 597 VAT.

Run: `npm test -- cart` → FAIL, "Failed to resolve import ./cart".

- [ ] **Step 2: Write `src/lib/cart.ts`**

```ts
import { priceOf, type Customer, type PriceLevel, type Product } from './catalog';
import { computeTotals, type PaymentMethod, type Totals } from './documents';
import { lineTotal } from './money';

export type CartLine = { key: number; product: Product; qty: number; listPrice: number; unitPrice: number | null; discountBp: number };
export type Cart = { lines: CartLine[]; levelId: number | null; customer: Customer | null; discount: number };
export type Payment = { method: PaymentMethod; amount: number };

let nextKey = 1;

export function emptyCart(): Cart {
  return { lines: [], levelId: null, customer: null, discount: 0 };
}

/** Mirrors pos::level_for: the level chosen, else the customer's, else the default. */
export function levelOf(cart: Cart, levels: PriceLevel[]): number {
  return cart.levelId ?? cart.customer?.priceLevelId ?? levels.find((level) => level.isDefault)?.id ?? levels[0]?.id ?? 0;
}

export function priceOfLine(line: CartLine): number {
  return line.unitPrice ?? line.listPrice;
}

export function lineAmount(line: CartLine): number {
  return lineTotal(priceOfLine(line), line.qty, line.discountBp);
}

/** Adds `qty` of a product. A plain line of the same product (no typed price, no discount) grows instead. */
export function addProduct(cart: Cart, product: Product, levels: PriceLevel[], qty = 1000): CartLine {
  const same = cart.lines.find((line) => line.product.id === product.id && line.unitPrice === null && line.discountBp === 0);
  if (same) {
    same.qty += qty;
    return same;
  }
  const line: CartLine = { key: nextKey++, product, qty, listPrice: priceOf(product, levelOf(cart, levels), levels), unitPrice: null, discountBp: 0 };
  cart.lines.push(line);
  return line;
}

export function reprice(cart: Cart, levels: PriceLevel[]): void {
  const level = levelOf(cart, levels);
  for (const line of cart.lines) line.listPrice = priceOf(line.product, level, levels);
}

export function cartTotals(cart: Cart): Totals {
  return computeTotals(cart.lines.map((line) => [lineAmount(line), line.product.taxRate]), cart.discount);
}

/** Mirrors pos_checkout: non-cash payments are taken as given, cash covers the rest, the surplus is change. */
export function settle(ttc: number, payments: Payment[]): { nonCash: number; cash: number; change: number; missing: number; valid: boolean } {
  const nonCash = payments.filter((payment) => payment.method !== 'cash').reduce((sum, payment) => sum + payment.amount, 0);
  const cash = payments.filter((payment) => payment.method === 'cash').reduce((sum, payment) => sum + payment.amount, 0);
  const cashNeeded = Math.max(0, ttc - nonCash);
  const missing = Math.max(0, cashNeeded - cash);
  const change = Math.max(0, cash - cashNeeded);
  return { nonCash, cash, change, missing, valid: missing === 0 && nonCash <= ttc && payments.every((payment) => payment.amount > 0) };
}

/** The exact total, then the next round amounts a customer is likely to hand over (at most four buttons). */
export function cashSuggestions(ttc: number, decimals: number): number[] {
  const unit = 10 ** decimals;
  const amounts = [ttc];
  for (const step of [10, 50, 100, 500, 1000, 2000, 5000]) {
    const rounded = Math.ceil(ttc / (step * unit)) * step * unit;
    if (rounded > ttc && !amounts.includes(rounded)) amounts.push(rounded);
  }
  return amounts.slice(0, 4);
}

export function checkoutPayload(cart: Cart, sessionId: number, payments: Payment[]): Record<string, unknown> {
  return {
    sessionId, customerId: cart.customer?.id ?? null, priceLevelId: cart.levelId, discount: cart.discount,
    lines: cart.lines.map((line) => ({ productId: line.product.id, qty: line.qty, unitPrice: line.unitPrice, discountBp: line.discountBp })),
    payments,
  };
}
```

Run: `npm test -- cart` → PASS.

- [ ] **Step 3: Write the `pos` language files**

`src/langs/fr/pos.json`:

```json
{
  "search": "Code-barres ou nom d'article (F2)", "noProduct": "Aucun article pour « {query} ».",
  "noRegister": "Aucune caisse n'est choisie pour ce poste.", "closed": "La caisse « {register} » est fermée.", "goRegisters": "Aller aux caisses",
  "cart": { "empty": "Scannez ou cherchez un article.", "label": "Article", "qty": "Qté", "price": "Prix", "discount": "Remise %", "amount": "Montant", "clear": "Vider le panier", "confirmClear": "Vider le panier ?" },
  "customer": "Client", "level": "Niveau de prix", "discount": "Remise sur le ticket",
  "total": "Total", "pay": "Encaisser (F12)", "refund": "Remboursement",
  "payment": {
    "title": "Encaissement", "due": "À payer", "method": "Mode", "amount": "Montant", "addMethod": "Autre mode de paiement",
    "missing": "Manque {amount}", "change": "Rendu {amount}", "confirm": "Valider la vente"
  },
  "sold": "Ticket {number} enregistré.", "lastChange": "Monnaie à rendre : {amount}",
  "refundDialog": {
    "title": "Remboursement", "pick": "Choisissez le ticket", "number": "Ticket", "sold": "Vendu", "toRefund": "À rembourser",
    "method": "Rembourser en", "confirm": "Rembourser", "done": "Avoir {number} enregistré."
  },
  "stock": "Stock : {qty}"
}
```

`src/langs/en/pos.json`:

```json
{
  "search": "Barcode or product name (F2)", "noProduct": "No product for \"{query}\".",
  "noRegister": "No register is chosen for this workstation.", "closed": "Register \"{register}\" is closed.", "goRegisters": "Go to registers",
  "cart": { "empty": "Scan or search a product.", "label": "Product", "qty": "Qty", "price": "Price", "discount": "Discount %", "amount": "Amount", "clear": "Clear cart", "confirmClear": "Clear the cart?" },
  "customer": "Customer", "level": "Price level", "discount": "Receipt discount",
  "total": "Total", "pay": "Take payment (F12)", "refund": "Refund",
  "payment": {
    "title": "Payment", "due": "To pay", "method": "Method", "amount": "Amount", "addMethod": "Another payment method",
    "missing": "{amount} missing", "change": "Change {amount}", "confirm": "Complete sale"
  },
  "sold": "Receipt {number} recorded.", "lastChange": "Change to give: {amount}",
  "refundDialog": {
    "title": "Refund", "pick": "Choose the receipt", "number": "Receipt", "sold": "Sold", "toRefund": "To refund",
    "method": "Refund as", "confirm": "Refund", "done": "Credit note {number} recorded."
  },
  "stock": "Stock: {qty}"
}
```

`src/langs/ar/pos.json`:

```json
{
  "search": "الرمز الشريطي أو اسم المنتج (F2)", "noProduct": "لا يوجد منتج لـ «{query}».",
  "noRegister": "لم يُختر صندوق لهذا الجهاز.", "closed": "الصندوق «{register}» مغلق.", "goRegisters": "الذهاب إلى الصناديق",
  "cart": { "empty": "امسح أو ابحث عن منتج.", "label": "المنتج", "qty": "الكمية", "price": "السعر", "discount": "التخفيض %", "amount": "المبلغ", "clear": "إفراغ السلة", "confirmClear": "إفراغ السلة؟" },
  "customer": "العميل", "level": "مستوى السعر", "discount": "تخفيض على الوصل",
  "total": "المجموع", "pay": "الدفع (F12)", "refund": "استرجاع",
  "payment": {
    "title": "الدفع", "due": "المطلوب", "method": "الطريقة", "amount": "المبلغ", "addMethod": "طريقة دفع أخرى",
    "missing": "ينقص {amount}", "change": "الباقي {amount}", "confirm": "تأكيد البيع"
  },
  "sold": "تم تسجيل الوصل {number}.", "lastChange": "الباقي للعميل: {amount}",
  "refundDialog": {
    "title": "استرجاع", "pick": "اختر الوصل", "number": "الوصل", "sold": "المباع", "toRefund": "للاسترجاع",
    "method": "الاسترجاع بـ", "confirm": "استرجاع", "done": "تم تسجيل فاتورة الإرجاع {number}."
  },
  "stock": "المخزون: {qty}"
}
```

Add `pos: typeof import('../langs/fr/pos.json');` to `Reference`.

- [ ] **Step 4: Write `src/screens/pos/PaymentDialog.svelte`**

```svelte
<script lang="ts">
  import { cashSuggestions, settle, type Payment } from '../../lib/cart';
  import { METHODS } from '../../lib/documents';
  import { t } from '../../lib/i18n.svelte';
  import { currency, money } from '../../lib/settings.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';

  let { open = $bindable(false), total, onconfirm }: { open?: boolean; total: number; onconfirm: (payments: Payment[]) => void } = $props();
  let payments = $state<Payment[]>([]);
  const decimals = $derived(currency().decimals);
  const status = $derived(settle(total, payments));

  $effect(() => {
    if (open) payments = [{ method: 'cash', amount: total }];
  });

  function complete(): void {
    if (!status.valid) return;
    open = false;
    onconfirm(payments.filter((payment) => payment.amount > 0));
  }
</script>

<Dialog bind:open title={t('pos.payment.title')}>
  <p class="due">{t('pos.payment.due')} <strong>{money(total)}</strong></p>
  <div class="quick">
    {#each cashSuggestions(total, decimals) as amount (amount)}
      <button class="btn btn-big" onclick={() => (payments = [{ method: 'cash', amount }])}>{money(amount)}</button>
    {/each}
  </div>
  {#each payments as payment, index (index)}
    <div class="payment">
      <select class="input" bind:value={payment.method}>
        {#each METHODS as method (method)}<option value={method}>{t(`documents.methods.${method}`)}</option>{/each}
      </select>
      <MoneyInput bind:value={payment.amount} {decimals} autofocus={index === 0} />
      {#if payments.length > 1}<button class="btn" aria-label={t('common.actions.delete')} onclick={() => payments.splice(index, 1)}>✕</button>{/if}
    </div>
  {/each}
  <button class="btn" onclick={() => payments.push({ method: 'card', amount: status.missing })}>{t('pos.payment.addMethod')}</button>
  <p class="state" class:missing={status.missing > 0}>
    {status.missing > 0 ? t('pos.payment.missing', { amount: money(status.missing) }) : t('pos.payment.change', { amount: money(status.change) })}
  </p>
  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
    <button class="btn btn-primary btn-big" onclick={complete} disabled={!status.valid}>{t('pos.payment.confirm')}</button>
  {/snippet}
</Dialog>

<svelte:window onkeydown={(event) => {
  if (open && event.key === 'Enter' && !(event.target instanceof HTMLSelectElement) && !(event.target instanceof HTMLButtonElement)) complete();
}} />

<style>
  .due { font-size: 1.3em; }
  .quick { display: flex; flex-wrap: wrap; gap: 0.5em; margin-bottom: 0.75em; }
  .payment { display: grid; grid-template-columns: 1fr 1fr auto; gap: 0.5em; margin-bottom: 0.5em; }
  .state { font-size: 1.4em; font-weight: 700; color: var(--success); }
  .state.missing { color: var(--danger); }
</style>
```

`MoneyInput` commits its text on Enter before the window handler runs, because the input's `keydown` fires first. So typing "2000" and pressing Enter settles with 2000.

- [ ] **Step 5: Write `src/screens/pos/RefundDialog.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { METHODS, type Doc, type DocumentRow, type PaymentMethod } from '../../lib/documents';
  import { t } from '../../lib/i18n.svelte';
  import { printDocument } from '../../lib/print/print';
  import { money, qty, setting } from '../../lib/settings.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import QtyInput from '../../lib/ui/QtyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  let { open = $bindable(false), sessionId }: { open?: boolean; sessionId: number } = $props();
  let tickets = $state<DocumentRow[]>([]);
  let filter = $state('');
  let ticket = $state<Doc | null>(null);
  let amounts = $state<Record<number, number>>({});
  let method = $state<PaymentMethod>('cash');

  $effect(() => {
    if (!open) return;
    ticket = null;
    filter = '';
    execute<DocumentRow[]>('pos_recent_tickets', { limit: 50 }).then((rows) => (tickets = rows)).catch(toastError);
  });

  async function pick(id: number): Promise<void> {
    ticket = await execute<Doc>('get_document', { id });
    amounts = Object.fromEntries(ticket.lines.map((line) => [line.id!, 0]));
  }

  async function submit(): Promise<void> {
    if (!ticket) return;
    const lines = Object.entries(amounts).filter(([, amount]) => amount > 0).map(([lineId, amount]) => ({ lineId: Number(lineId), qty: amount }));
    try {
      const credit = await execute<{ id: number; number: string }>('pos_refund', { sessionId, ticketId: ticket.id, lines, method });
      toast(t('pos.refundDialog.done', { number: credit.number }), 'success');
      open = false;
      if (setting('pos.autoPrint') === '1') await printDocument(credit.id);
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<Dialog bind:open title={t('pos.refundDialog.title')} wide>
  {#if !ticket}
    <input class="input" placeholder={t('pos.refundDialog.pick')} bind:value={filter} />
    <table class="table">
      <tbody>
        {#each tickets.filter((row) => row.status === 'validated' && (row.number ?? '').includes(filter.trim())) as row (row.id)}
          <tr onclick={() => pick(row.id).catch(toastError)}>
            <td>{row.number}</td><td>{row.date}</td><td>{row.customerName ?? ''}</td><td class="num">{money(row.totalTtc)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <h3>{t('pos.refundDialog.number')} {ticket.number}</h3>
    <table class="table">
      <thead><tr><th>{t('pos.cart.label')}</th><th class="num">{t('pos.refundDialog.sold')}</th><th class="num">{t('pos.refundDialog.toRefund')}</th></tr></thead>
      <tbody>
        {#each ticket.lines as line (line.id)}
          <tr><td>{line.label}</td><td class="num">{qty(line.qty)}</td><td class="num"><QtyInput bind:value={amounts[line.id!]} /></td></tr>
        {/each}
      </tbody>
    </table>
    <label class="field"><span>{t('pos.refundDialog.method')}</span>
      <select class="input" bind:value={method}>
        {#each METHODS as item (item)}<option value={item}>{t(`documents.methods.${item}`)}</option>{/each}
      </select>
    </label>
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={() => (ticket ? (ticket = null) : (open = false))}>{t('common.actions.back')}</button>
    {#if ticket}
      <button class="btn btn-primary" onclick={submit} disabled={!Object.values(amounts).some((amount) => amount > 0)}>{t('pos.refundDialog.confirm')}</button>
    {/if}
  {/snippet}
</Dialog>
```

`pos_recent_tickets` returns the same fields as a `DocumentRow` apart from `kind`, `supplierName` and `paid`, which this dialog does not read. The backend refuses a quantity above what is left to refund (`errors.pos.refundTooMuch`). That covers refunds already made, which this dialog does not know about.

- [ ] **Step 6: Write `src/screens/pos/Pos.svelte`**

```svelte
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { execute } from '../../lib/api';
  import { addProduct, cartTotals, checkoutPayload, emptyCart, levelOf, lineAmount, priceOfLine, reprice, type Cart, type Payment } from '../../lib/cart';
  import { priceOf, type PriceLevel, type Product } from '../../lib/catalog';
  import { t } from '../../lib/i18n.svelte';
  import { printDocument } from '../../lib/print/print';
  import { register } from '../../lib/register.svelte';
  import { go } from '../../lib/router.svelte';
  import { can } from '../../lib/session.svelte';
  import { currency, money, qty, setting } from '../../lib/settings.svelte';
  import CustomerPicker from '../../lib/ui/CustomerPicker.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import QtyInput from '../../lib/ui/QtyInput.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';
  import PaymentDialog from './PaymentDialog.svelte';
  import RefundDialog from './RefundDialog.svelte';

  let cart = $state<Cart>(emptyCart());
  let levels = $state<PriceLevel[]>([]);
  let query = $state('');
  let results = $state<Product[]>([]);
  let paying = $state(false);
  let refunding = $state(false);
  let lastChange = $state<number | null>(null);
  let busy = $state(false);
  let search: HTMLInputElement | undefined = $state();
  const totals = $derived(cartTotals(cart));
  const decimals = $derived(currency().decimals);

  onMount(() => {
    execute<PriceLevel[]>('list_price_levels').then((rows) => (levels = rows)).catch(toastError);
    search?.focus();
  });

  async function find(): Promise<void> {
    const text = query.trim();
    if (!text) return;
    const found = await execute<Product | null>('lookup_barcode', { code: text });
    if (found) return add(found);
    results = (await execute<{ rows: Product[] }>('search_products', { query: text, limit: 24 })).rows;
    if (results.length === 1) add(results[0]);
    else if (!results.length) toast(t('pos.noProduct', { query: text }), 'error');
  }

  function add(product: Product): void {
    addProduct(cart, product, levels);
    lastChange = null;
    query = '';
    results = [];
    search?.focus();
  }

  function clear(): void {
    if (cart.lines.length && !confirm(t('pos.cart.confirmClear'))) return;
    cart = emptyCart();
    search?.focus();
  }

  async function checkout(payments: Payment[]): Promise<void> {
    if (!register.session || busy) return;
    busy = true;
    try {
      const sale = await execute<{ id: number; number: string; change: number }>('pos_checkout', checkoutPayload(cart, register.session.id, payments));
      toast(t('pos.sold', { number: sale.number }), 'success');
      lastChange = sale.change;
      cart = emptyCart();
      if (setting('pos.autoPrint') === '1') await printDocument(sale.id);
    } catch (problem) {
      toastError(problem);
    } finally {
      busy = false;
      await tick();
      search?.focus();
    }
  }

  function keys(event: KeyboardEvent): void {
    if (event.key === 'F2') { event.preventDefault(); search?.focus(); }
    if (event.key === 'F12' && cart.lines.length && !paying) { event.preventDefault(); paying = true; }
  }
</script>

<svelte:window onkeydown={keys} />

{#if register.id === null || !register.session}
  <section class="screen closed">
    <p>{register.id === null ? t('pos.noRegister') : t('pos.closed', { register: register.name })}</p>
    {#if can('registers.operate') || can('registers.manage')}
      <button class="btn btn-primary btn-big" onclick={() => go('registers')}>{t('pos.goRegisters')}</button>
    {/if}
  </section>
{:else}
  <section class="pos">
    <div class="left">
      <input class="input big" bind:this={search} bind:value={query} placeholder={t('pos.search')}
        onkeydown={(event) => { if (event.key === 'Enter') find().catch(toastError); if (event.key === 'Escape') { query = ''; results = []; } }} />
      <div class="tiles">
        {#each results as product (product.id)}
          <button class="tile" onclick={() => add(product)}>
            <span class="name">{product.name}</span>
            <span class="price">{money(priceOf(product, levelOf(cart, levels), levels))}</span>
            {#if product.trackStock}<span class="muted">{t('pos.stock', { qty: qty(product.stockQty) })}</span>{/if}
          </button>
        {/each}
      </div>
      {#if lastChange !== null}<p class="change">{t('pos.lastChange', { amount: money(lastChange) })}</p>{/if}
    </div>

    <div class="right card">
      <div class="who">
        <CustomerPicker bind:value={cart.customer} onchange={() => reprice(cart, levels)} />
        {#if levels.length > 1}
          <select class="input" bind:value={cart.levelId} onchange={() => reprice(cart, levels)} aria-label={t('pos.level')}>
            <option value={null}>{t('customers.defaultLevel')}</option>
            {#each levels as level (level.id)}<option value={level.id}>{level.name}</option>{/each}
          </select>
        {/if}
      </div>

      <div class="lines">
        {#each cart.lines as line, index (line.key)}
          <div class="line">
            <span class="label">{line.product.name}</span>
            <span class="cell qty"><QtyInput bind:value={line.qty} /></span>
            {#if can('pos.price_override')}
              <span class="cell price"><MoneyInput {decimals} bind:value={() => priceOfLine(line), (value) => (line.unitPrice = value === line.listPrice ? null : value)} /></span>
            {:else}
              <span class="cell price num">{money(priceOfLine(line))}</span>
            {/if}
            {#if can('pos.discount')}<span class="cell pct"><MoneyInput decimals={2} bind:value={line.discountBp} /></span>{/if}
            <span class="cell price num amount">{money(lineAmount(line))}</span>
            <button class="btn" aria-label={t('common.actions.delete')} onclick={() => cart.lines.splice(index, 1)}>✕</button>
          </div>
        {:else}
          <p class="muted empty">{t('pos.cart.empty')}</p>
        {/each}
      </div>

      {#if can('pos.discount')}
        <label class="discount">{t('pos.discount')} <MoneyInput {decimals} bind:value={cart.discount} /></label>
      {/if}
      <div class="total"><span>{t('pos.total')}</span><strong>{money(totals.ttc)}</strong></div>
      <div class="actions">
        <button class="btn" onclick={clear}>{t('pos.cart.clear')}</button>
        {#if can('pos.refund')}<button class="btn" onclick={() => (refunding = true)}>{t('pos.refund')}</button>{/if}
        <button class="btn btn-primary btn-big pay" disabled={!cart.lines.length || busy} onclick={() => (paying = true)}>{t('pos.pay')}</button>
      </div>
    </div>
  </section>

  <PaymentDialog bind:open={paying} total={totals.ttc} onconfirm={checkout} />
  <RefundDialog bind:open={refunding} sessionId={register.session.id} />
{/if}

<style>
  .closed { display: grid; place-content: center; gap: 1em; text-align: center; font-size: 1.2em; }
  .pos { display: grid; grid-template-columns: 1fr minmax(420px, 40%); gap: 1em; height: 100%; padding: 1em; }
  .left { display: grid; grid-template-rows: auto 1fr auto; gap: 0.75em; min-height: 0; }
  .big { font-size: 1.3em; min-height: 52px; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 0.5em; align-content: start; overflow: auto; }
  .tile { display: grid; gap: 0.25em; padding: 0.75em; border: 1px solid var(--border); border-radius: var(--radius); background: var(--surface);
    color: var(--text); font: inherit; text-align: start; cursor: pointer; min-height: 88px; }
  .tile:hover { border-color: var(--primary); }
  .tile .name { font-weight: 600; } .tile .price { color: var(--primary); }
  .change { font-size: 1.6em; font-weight: 700; color: var(--success); }
  .right { display: grid; grid-template-rows: auto 1fr auto auto auto; gap: 0.75em; min-height: 0; }
  .who { display: grid; grid-template-columns: 1fr auto; gap: 0.5em; }
  .lines { overflow: auto; }
  .line { display: flex; gap: 0.4em; align-items: center; padding: 0.3em 0; border-bottom: 1px solid var(--border); }
  .label { flex: 1; min-width: 0; }
  .cell.qty { width: 80px; } .cell.price { width: 110px; } .cell.pct { width: 70px; }
  .amount { font-weight: 600; }
  .empty { text-align: center; padding: 2em 0; }
  .total { display: flex; justify-content: space-between; align-items: baseline; font-size: 1.8em; }
  .actions { display: flex; gap: 0.5em; }
  .pay { flex: 1; }
</style>
```

- [ ] **Step 7: Register and try it**

Add `pos: Pos` to `SCREENS` in `Shell.svelte` (import from `./pos/Pos.svelte`). Run: `npm test` → PASS. Run: `npm run check` → 0 errors, langs ok, themes ok.

In the app (register opened in Task 17's check, or open it again):
- Scan or type a barcode (`BC-<sku>` from a product made earlier), press Enter, then scan it again. One line with quantity 2.
- Pick a customer on the "Gros" level: the line price drops to the wholesale price.
- Press F12, then click a round cash amount. The change shows in green; Enter completes the sale. The toast gives `TK<year>-…`, the change stays on screen and the print dialog opens with the 80 mm ticket.
- As the cashier: the price and discount fields are gone. Pressing F12 with an empty cart does nothing.
- "Remboursement": pick the ticket, refund one unit in cash. The credit note prints and the stock goes back up by one.
- Close the register from "Caisses": the expected cash is the float plus the sale minus the refund.

- [ ] **Step 8: Commit**

```powershell
git add -A
git commit -m "feat: POS screen with barcode entry, price levels, mixed payments and refunds"
```


---

## Phase 7 — Customization, journal, users, delivery

### Task 19: Template editor (customize every printed document)

**Files:**
- Create: `src/lib/print/blocks.ts`, `src/lib/print/blocks.test.ts`, `src/screens/templates/Templates.svelte`, `src/screens/templates/TemplateEditor.svelte`, `src/screens/templates/BlockFields.svelte`, `src/langs/{fr,en,ar}/templates.json`
- Modify: `src/lib/i18n.svelte.ts` (`templates`), `Shell.svelte` (`templates: Templates`)

**Interfaces:**
- Consumes: `list_templates`, `save_template`, `delete_template` (Task 15), `Template`, `Block`, `BlockType`, `Column`, `InfoField`, `TemplateRow`, `DocKind`, `DOC_KINDS`, `renderDocument`, `sampleData`, `DEFAULT_TEMPLATES`, `copyOf`, `FIELDS` (Task 15), `LANGUAGES` (Task 4).
- Produces (`src/lib/print/blocks.ts`):

```ts
export const BLOCK_TYPES: BlockType[]
export const ALL_COLUMNS: Column[]
export const INFO_FIELDS: InfoField[]
export function newBlock(type: BlockType): Block
export function moveItem<T>(items: T[], index: number, delta: -1 | 1): T[]
export function toggleColumn(columns: Column[], column: Column): Column[]
export function isTemplate(value: unknown): value is Template
export type TemplateDraft = { id: number | null; kind: DocKind; name: string; language: string; isDefault: boolean; body: Template }
```

A template is saved per document kind and document language. Exporting writes the template JSON to a file and importing reads one back, so a shop can share a layout with another shop.

- [ ] **Step 1: Write the failing tests** in `src/lib/print/blocks.test.ts`

```ts
import { describe, expect, it } from 'vitest';
import { BLOCK_TYPES, isTemplate, moveItem, newBlock, toggleColumn } from './blocks';
import { DEFAULT_TEMPLATES } from './defaults';

describe('blocks', () => {
  it('creates every block type with its defaults', () => {
    for (const type of BLOCK_TYPES) expect(newBlock(type).type).toBe(type);
    expect(newBlock('lines')).toEqual({ type: 'lines', columns: ['label', 'qty', 'unitPrice', 'total'] });
  });

  it('moves an item without leaving the list', () => {
    expect(moveItem(['a', 'b', 'c'], 0, 1)).toEqual(['b', 'a', 'c']);
    expect(moveItem(['a', 'b', 'c'], 0, -1)).toEqual(['a', 'b', 'c']);
    expect(moveItem(['a', 'b', 'c'], 2, 1)).toEqual(['a', 'b', 'c']);
  });

  it('toggles columns and keeps their natural order', () => {
    expect(toggleColumn(['label', 'total'], 'qty')).toEqual(['label', 'qty', 'total']);
    expect(toggleColumn(['label', 'qty', 'total'], 'qty')).toEqual(['label', 'total']);
  });

  it('recognises a template file', () => {
    expect(isTemplate(DEFAULT_TEMPLATES.invoice)).toBe(true);
    expect(isTemplate({ version: 1, paper: 'A3', margins: 10, fontSize: 10, blocks: [] })).toBe(false);
    expect(isTemplate({ version: 1, paper: 'A4', margins: 10, fontSize: 10, blocks: [{ type: 'video' }] })).toBe(false);
    expect(isTemplate('nope')).toBe(false);
  });
});
```

Run: `npm test -- blocks` → FAIL, "Failed to resolve import ./blocks".

- [ ] **Step 2: Write `src/lib/print/blocks.ts`**

```ts
import type { Block, BlockType, Column, DocKind, InfoField, Template } from './types';

/** A template being edited: the save_template payload. */
export type TemplateDraft = { id: number | null; kind: DocKind; name: string; language: string; isDefault: boolean; body: Template };

export const BLOCK_TYPES: BlockType[] = [
  'header', 'title', 'info', 'customer', 'lines', 'totals', 'amountInWords', 'payments', 'text', 'separator', 'signature', 'spacer',
];
export const ALL_COLUMNS: Column[] = ['sku', 'label', 'qty', 'unit', 'unitPrice', 'discount', 'taxRate', 'total'];
export const INFO_FIELDS: InfoField[] = ['number', 'date', 'user', 'source'];
const PAPERS = ['A4', 'A5', 'ticket80', 'ticket58'];

export function newBlock(type: BlockType): Block {
  switch (type) {
    case 'header': return { type, showLogo: true, showAddress: true, showContacts: true, showTaxIds: true, align: 'start' };
    case 'title': return { type, text: '{document.title} {document.number}', align: 'start', size: 14 };
    case 'info': return { type, fields: ['number', 'date'] };
    case 'customer': return { type, showAddress: true, showTaxId: true };
    case 'lines': return { type, columns: ['label', 'qty', 'unitPrice', 'total'] };
    case 'totals': return { type, showHt: true, showTaxDetail: true, showPaid: false };
    case 'text': return { type, text: '', align: 'start', size: 10 };
    case 'signature': return { type, left: '', right: '' };
    case 'spacer': return { type, height: 5 };
    case 'amountInWords':
    case 'payments':
    case 'separator':
      return { type };
  }
}

export function moveItem<T>(items: T[], index: number, delta: -1 | 1): T[] {
  const target = index + delta;
  if (target < 0 || target >= items.length) return items;
  const copy = [...items];
  [copy[index], copy[target]] = [copy[target], copy[index]];
  return copy;
}

export function toggleColumn(columns: Column[], column: Column): Column[] {
  const chosen = columns.includes(column) ? columns.filter((item) => item !== column) : [...columns, column];
  return ALL_COLUMNS.filter((item) => chosen.includes(item));
}

/** A shape check for imported files: known paper, numbers where numbers go, known block types. */
export function isTemplate(value: unknown): value is Template {
  if (typeof value !== 'object' || value === null) return false;
  const template = value as Record<string, unknown>;
  return template.version === 1 && PAPERS.includes(template.paper as string)
    && typeof template.margins === 'number' && typeof template.fontSize === 'number'
    && Array.isArray(template.blocks)
    && template.blocks.every((block) => typeof block === 'object' && block !== null && BLOCK_TYPES.includes((block as Block).type));
}
```

Run: `npm test -- blocks` → PASS.

- [ ] **Step 3: Write the `templates` language files**

`src/langs/fr/templates.json`:

```json
{
  "title": "Modèles d'impression", "new": "Nouveau modèle", "duplicate": "Dupliquer", "copyOf": "Copie de {name}", "default": "Par défaut",
  "builtIn": "Un document sans modèle enregistré utilise le modèle intégré.", "confirmDelete": "Supprimer le modèle « {name} » ?",
  "columns": { "kind": "Document", "name": "Nom", "language": "Langue", "updated": "Modifié le" },
  "editor": {
    "title": "Modèle : {name}", "name": "Nom du modèle", "kind": "Document", "language": "Langue du document",
    "isDefault": "Modèle par défaut pour ce document dans cette langue", "paper": "Papier", "margins": "Marges (mm)", "fontSize": "Taille du texte (pt)",
    "blocks": "Blocs", "addBlock": "Ajouter un bloc", "up": "Monter", "down": "Descendre", "remove": "Retirer",
    "reset": "Revenir au modèle intégré", "confirmReset": "Remplacer la mise en page par celle du modèle intégré ?",
    "preview": "Aperçu avec des données d'exemple", "placeholders": "Champs à insérer dans un titre ou un texte",
    "export": "Exporter", "import": "Importer", "badFile": "Ce fichier n'est pas un modèle StockEasy.", "saved": "Modèle enregistré."
  },
  "papers": { "A4": "A4", "A5": "A5", "ticket80": "Ticket 80 mm", "ticket58": "Ticket 58 mm" },
  "aligns": { "start": "Début", "center": "Centre", "end": "Fin" },
  "blocks": {
    "header": "En-tête de la société", "title": "Titre", "info": "Informations du document", "customer": "Client ou fournisseur",
    "lines": "Lignes", "totals": "Totaux", "amountInWords": "Montant en lettres", "payments": "Paiements", "text": "Texte libre",
    "separator": "Séparateur", "signature": "Signatures", "spacer": "Espace"
  },
  "fields": {
    "showLogo": "Logo", "showAddress": "Adresse", "showContacts": "Téléphone et e-mail", "showTaxIds": "NIF et RC", "align": "Alignement",
    "text": "Texte", "size": "Taille (pt)", "showTaxId": "NIF", "columns": "Colonnes", "infoFields": "Informations", "showHt": "Total HT",
    "showTaxDetail": "TVA par taux", "showPaid": "Payé, rendu et reste", "left": "Signature de gauche", "right": "Signature de droite", "height": "Hauteur (mm)"
  }
}
```

`src/langs/en/templates.json`:

```json
{
  "title": "Print templates", "new": "New template", "duplicate": "Duplicate", "copyOf": "Copy of {name}", "default": "Default",
  "builtIn": "A document with no saved template uses the built-in one.", "confirmDelete": "Delete template \"{name}\"?",
  "columns": { "kind": "Document", "name": "Name", "language": "Language", "updated": "Updated" },
  "editor": {
    "title": "Template: {name}", "name": "Template name", "kind": "Document", "language": "Document language",
    "isDefault": "Default template for this document in this language", "paper": "Paper", "margins": "Margins (mm)", "fontSize": "Text size (pt)",
    "blocks": "Blocks", "addBlock": "Add a block", "up": "Move up", "down": "Move down", "remove": "Remove",
    "reset": "Back to the built-in template", "confirmReset": "Replace the layout with the built-in template's?",
    "preview": "Preview with sample data", "placeholders": "Fields to insert in a title or text",
    "export": "Export", "import": "Import", "badFile": "This file is not a StockEasy template.", "saved": "Template saved."
  },
  "papers": { "A4": "A4", "A5": "A5", "ticket80": "80 mm receipt", "ticket58": "58 mm receipt" },
  "aligns": { "start": "Start", "center": "Centre", "end": "End" },
  "blocks": {
    "header": "Company header", "title": "Title", "info": "Document details", "customer": "Customer or supplier",
    "lines": "Lines", "totals": "Totals", "amountInWords": "Amount in words", "payments": "Payments", "text": "Free text",
    "separator": "Separator", "signature": "Signatures", "spacer": "Space"
  },
  "fields": {
    "showLogo": "Logo", "showAddress": "Address", "showContacts": "Phone and e-mail", "showTaxIds": "Tax ID and trade register", "align": "Alignment",
    "text": "Text", "size": "Size (pt)", "showTaxId": "Tax ID", "columns": "Columns", "infoFields": "Details", "showHt": "Total excl. tax",
    "showTaxDetail": "VAT by rate", "showPaid": "Paid, change and balance", "left": "Left signature", "right": "Right signature", "height": "Height (mm)"
  }
}
```

`src/langs/ar/templates.json`:

```json
{
  "title": "نماذج الطباعة", "new": "نموذج جديد", "duplicate": "نسخ", "copyOf": "نسخة من {name}", "default": "افتراضي",
  "builtIn": "الوثيقة التي ليس لها نموذج محفوظ تستعمل النموذج المدمج.", "confirmDelete": "حذف النموذج «{name}»؟",
  "columns": { "kind": "الوثيقة", "name": "الاسم", "language": "اللغة", "updated": "آخر تعديل" },
  "editor": {
    "title": "النموذج: {name}", "name": "اسم النموذج", "kind": "الوثيقة", "language": "لغة الوثيقة",
    "isDefault": "النموذج الافتراضي لهذه الوثيقة بهذه اللغة", "paper": "الورق", "margins": "الهوامش (مم)", "fontSize": "حجم النص (نقطة)",
    "blocks": "الكتل", "addBlock": "إضافة كتلة", "up": "إلى الأعلى", "down": "إلى الأسفل", "remove": "إزالة",
    "reset": "الرجوع إلى النموذج المدمج", "confirmReset": "استبدال التصميم بتصميم النموذج المدمج؟",
    "preview": "معاينة ببيانات تجريبية", "placeholders": "حقول للإدراج في عنوان أو نص",
    "export": "تصدير", "import": "استيراد", "badFile": "هذا الملف ليس نموذج StockEasy.", "saved": "تم حفظ النموذج."
  },
  "papers": { "A4": "A4", "A5": "A5", "ticket80": "وصل 80 مم", "ticket58": "وصل 58 مم" },
  "aligns": { "start": "البداية", "center": "الوسط", "end": "النهاية" },
  "blocks": {
    "header": "ترويسة الشركة", "title": "العنوان", "info": "معلومات الوثيقة", "customer": "العميل أو المورد",
    "lines": "الأسطر", "totals": "المجاميع", "amountInWords": "المبلغ بالحروف", "payments": "الدفعات", "text": "نص حر",
    "separator": "فاصل", "signature": "التوقيعات", "spacer": "فراغ"
  },
  "fields": {
    "showLogo": "الشعار", "showAddress": "العنوان", "showContacts": "الهاتف والبريد", "showTaxIds": "الرقم الجبائي والسجل التجاري", "align": "المحاذاة",
    "text": "النص", "size": "الحجم (نقطة)", "showTaxId": "الرقم الجبائي", "columns": "الأعمدة", "infoFields": "المعلومات", "showHt": "المجموع دون رسم",
    "showTaxDetail": "الرسم حسب النسبة", "showPaid": "المدفوع والباقي والمتبقي", "left": "التوقيع الأيسر", "right": "التوقيع الأيمن", "height": "الارتفاع (مم)"
  }
}
```

Add `templates: typeof import('../langs/fr/templates.json');` to `Reference`.

- [ ] **Step 4: Write `src/screens/templates/BlockFields.svelte`**

```svelte
<script lang="ts">
  import { t } from '../../lib/i18n.svelte';
  import { ALL_COLUMNS, INFO_FIELDS, toggleColumn } from '../../lib/print/blocks';
  import type { Align, Block } from '../../lib/print/types';

  let { block = $bindable() }: { block: Block } = $props();
  const ALIGNS: Align[] = ['start', 'center', 'end'];
</script>

<div class="fields">
  {#if block.type === 'header'}
    <label><input type="checkbox" bind:checked={block.showLogo} /> {t('templates.fields.showLogo')}</label>
    <label><input type="checkbox" bind:checked={block.showAddress} /> {t('templates.fields.showAddress')}</label>
    <label><input type="checkbox" bind:checked={block.showContacts} /> {t('templates.fields.showContacts')}</label>
    <label><input type="checkbox" bind:checked={block.showTaxIds} /> {t('templates.fields.showTaxIds')}</label>
  {:else if block.type === 'title' || block.type === 'text'}
    <label class="field"><span>{t('templates.fields.text')}</span><textarea class="input" rows="3" bind:value={block.text}></textarea></label>
    <label class="field"><span>{t('templates.fields.size')}</span><input class="input" type="number" min="6" max="40" bind:value={block.size} /></label>
  {:else if block.type === 'info'}
    <span class="caption">{t('templates.fields.infoFields')}</span>
    {#each INFO_FIELDS as field (field)}
      <label><input type="checkbox" checked={block.fields.includes(field)}
        onchange={() => { if (block.type === 'info') block.fields = block.fields.includes(field) ? block.fields.filter((item) => item !== field) : INFO_FIELDS.filter((item) => item === field || block.fields.includes(item)); }} />
        {t(`print.fields.${field}`)}</label>
    {/each}
  {:else if block.type === 'customer'}
    <label><input type="checkbox" bind:checked={block.showAddress} /> {t('templates.fields.showAddress')}</label>
    <label><input type="checkbox" bind:checked={block.showTaxId} /> {t('templates.fields.showTaxId')}</label>
  {:else if block.type === 'lines'}
    <span class="caption">{t('templates.fields.columns')}</span>
    {#each ALL_COLUMNS as column (column)}
      <label><input type="checkbox" checked={block.columns.includes(column)}
        onchange={() => { if (block.type === 'lines') block.columns = toggleColumn(block.columns, column); }} /> {t(`print.columns.${column}`)}</label>
    {/each}
  {:else if block.type === 'totals'}
    <label><input type="checkbox" bind:checked={block.showHt} /> {t('templates.fields.showHt')}</label>
    <label><input type="checkbox" bind:checked={block.showTaxDetail} /> {t('templates.fields.showTaxDetail')}</label>
    <label><input type="checkbox" bind:checked={block.showPaid} /> {t('templates.fields.showPaid')}</label>
  {:else if block.type === 'signature'}
    <label class="field"><span>{t('templates.fields.left')}</span><input class="input" bind:value={block.left} placeholder={t('print.signature.left')} /></label>
    <label class="field"><span>{t('templates.fields.right')}</span><input class="input" bind:value={block.right} placeholder={t('print.signature.right')} /></label>
  {:else if block.type === 'spacer'}
    <label class="field"><span>{t('templates.fields.height')}</span><input class="input" type="number" min="1" max="100" bind:value={block.height} /></label>
  {/if}

  {#if block.type === 'header' || block.type === 'title' || block.type === 'text'}
    <label class="field"><span>{t('templates.fields.align')}</span>
      <select class="input" bind:value={block.align}>
        {#each ALIGNS as value (value)}<option {value}>{t(`templates.aligns.${value}`)}</option>{/each}
      </select>
    </label>
  {/if}
</div>

<style>
  .fields { display: grid; gap: 0.4em; }
  .caption { font-size: 0.9em; color: var(--text-muted); }
</style>
```

The `if (block.type === …)` inside each handler narrows the union for TypeScript; the outer `{#if}` does not carry into the closure.

- [ ] **Step 5: Write `src/screens/templates/TemplateEditor.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { LANGUAGES, t } from '../../lib/i18n.svelte';
  import { BLOCK_TYPES, isTemplate, moveItem, newBlock, type TemplateDraft } from '../../lib/print/blocks';
  import { copyOf, DEFAULT_TEMPLATES } from '../../lib/print/defaults';
  import { FIELDS } from '../../lib/print/fields';
  import { renderDocument } from '../../lib/print/render';
  import { sampleData } from '../../lib/print/sample';
  import { DOC_KINDS, type BlockType, type Paper } from '../../lib/print/types';
  import { toast, toastError } from '../../lib/ui/toast.svelte';
  import BlockFields from './BlockFields.svelte';

  let { draft = $bindable(), onclose }: { draft: TemplateDraft; onclose: () => void } = $props();
  const PAPERS: Paper[] = ['A4', 'A5', 'ticket80', 'ticket58'];
  let selected = $state(0);
  let adding = $state<BlockType>('text');
  let importer: HTMLInputElement | undefined = $state();
  const preview = $derived(renderDocument(draft.body, sampleData(draft.kind, draft.language)));
  const block = $derived(draft.body.blocks[selected]);

  function add(): void {
    draft.body.blocks.splice(selected + 1, 0, newBlock(adding));
    selected = Math.min(selected + 1, draft.body.blocks.length - 1);
  }

  function move(delta: -1 | 1): void {
    const target = selected + delta;
    draft.body.blocks = moveItem(draft.body.blocks, selected, delta);
    if (target >= 0 && target < draft.body.blocks.length) selected = target;
  }

  function remove(): void {
    draft.body.blocks.splice(selected, 1);
    selected = Math.max(0, Math.min(selected, draft.body.blocks.length - 1));
  }

  function insert(key: string): void {
    if (block?.type === 'title' || block?.type === 'text') block.text += `{${key}}`;
  }

  function reset(): void {
    if (confirm(t('templates.editor.confirmReset'))) { draft.body = copyOf(DEFAULT_TEMPLATES[draft.kind]); selected = 0; }
  }

  function exportFile(): void {
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([JSON.stringify(draft.body, null, 2)], { type: 'application/json' }));
    link.download = `${draft.kind}-${draft.language}-${draft.name || 'modele'}.json`;
    link.click();
    URL.revokeObjectURL(link.href);
  }

  async function importFile(event: Event & { currentTarget: HTMLInputElement }): Promise<void> {
    const file = event.currentTarget.files?.[0];
    event.currentTarget.value = '';
    if (!file) return;
    try {
      const parsed: unknown = JSON.parse(await file.text());
      if (!isTemplate(parsed)) throw new Error('shape');
      draft.body = parsed;
      selected = 0;
    } catch {
      toast(t('templates.editor.badFile'), 'error');
    }
  }

  async function save(): Promise<void> {
    try {
      const { id } = await execute<{ id: number }>('save_template', { ...draft });
      draft.id = id;
      toast(t('templates.editor.saved'), 'success');
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<section class="screen editor">
  <div class="toolbar">
    <button class="btn" onclick={onclose}>{t('common.actions.back')}</button>
    <h1 class="grow">{t('templates.editor.title', { name: draft.name })}</h1>
    <button class="btn" onclick={() => importer?.click()}>{t('templates.editor.import')}</button>
    <input type="file" accept="application/json,.json" hidden bind:this={importer} onchange={importFile} />
    <button class="btn" onclick={exportFile}>{t('templates.editor.export')}</button>
    <button class="btn" onclick={reset}>{t('templates.editor.reset')}</button>
    <button class="btn btn-primary" onclick={save}>{t('common.actions.save')}</button>
  </div>

  <div class="layout">
    <div class="side">
      <div class="card form-grid">
        <label class="field"><span>{t('templates.editor.name')}</span><input class="input" bind:value={draft.name} /></label>
        <label class="field"><span>{t('templates.editor.kind')}</span>
          <select class="input" bind:value={draft.kind} disabled={draft.id !== null}>
            {#each DOC_KINDS as kind (kind)}<option value={kind}>{t(`documents.kinds.${kind}`)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('templates.editor.language')}</span>
          <select class="input" bind:value={draft.language}>
            {#each LANGUAGES as item (item.code)}<option value={item.code}>{item.nativeName}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('templates.editor.paper')}</span>
          <select class="input" bind:value={draft.body.paper}>
            {#each PAPERS as paper (paper)}<option value={paper}>{t(`templates.papers.${paper}`)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('templates.editor.margins')}</span><input class="input" type="number" min="0" max="40" bind:value={draft.body.margins} /></label>
        <label class="field"><span>{t('templates.editor.fontSize')}</span><input class="input" type="number" min="6" max="20" bind:value={draft.body.fontSize} /></label>
        <label><input type="checkbox" bind:checked={draft.isDefault} /> {t('templates.editor.isDefault')}</label>
      </div>

      <div class="card">
        <h2>{t('templates.editor.blocks')}</h2>
        <ol class="blocks">
          {#each draft.body.blocks as item, index (index)}
            <li><button class:active={index === selected} onclick={() => (selected = index)}>{t(`templates.blocks.${item.type}`)}</button></li>
          {/each}
        </ol>
        <div class="row">
          <button class="btn" onclick={() => move(-1)} aria-label={t('templates.editor.up')}>↑</button>
          <button class="btn" onclick={() => move(1)} aria-label={t('templates.editor.down')}>↓</button>
          <button class="btn btn-danger" onclick={remove} disabled={!block}>{t('templates.editor.remove')}</button>
        </div>
        <div class="row">
          <select class="input" bind:value={adding}>
            {#each BLOCK_TYPES as type (type)}<option value={type}>{t(`templates.blocks.${type}`)}</option>{/each}
          </select>
          <button class="btn" onclick={add}>{t('templates.editor.addBlock')}</button>
        </div>
      </div>

      {#if block}
        <div class="card">
          <h2>{t(`templates.blocks.${block.type}`)}</h2>
          <BlockFields bind:block={draft.body.blocks[selected]} />
          {#if block.type === 'title' || block.type === 'text'}
            <p class="caption">{t('templates.editor.placeholders')}</p>
            <div class="chips">
              {#each FIELDS as field (field.key)}<button class="chip" onclick={() => insert(field.key)}>{`{${field.key}}`}</button>{/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="card preview">
      <h2>{t('templates.editor.preview')}</h2>
      <iframe title={t('templates.editor.preview')} srcdoc={preview} sandbox=""></iframe>
    </div>
  </div>
</section>

<style>
  .layout { display: grid; grid-template-columns: minmax(340px, 420px) 1fr; gap: 1em; align-items: start; }
  .side { display: grid; gap: 1em; }
  .blocks { list-style: none; margin: 0 0 0.5em; padding: 0; display: grid; gap: 2px; }
  .blocks button { width: 100%; text-align: start; padding: 0.4em 0.6em; border: 1px solid transparent; border-radius: var(--radius);
    background: transparent; color: var(--text); font: inherit; cursor: pointer; }
  .blocks button.active { border-color: var(--primary); background: var(--surface-2); }
  .row { display: flex; gap: 0.5em; margin-top: 0.5em; }
  .caption { font-size: 0.9em; color: var(--text-muted); margin: 0.75em 0 0.25em; }
  .chips { display: flex; flex-wrap: wrap; gap: 0.3em; }
  .chip { border: 1px solid var(--border); border-radius: 999px; background: var(--surface); color: var(--text); font: inherit; font-size: 0.8em; padding: 0.15em 0.6em; cursor: pointer; }
  .preview iframe { width: 100%; height: 75vh; border: 1px solid var(--border); background: white; }
</style>
```

`sandbox=""` keeps the preview from running anything a template could contain. `renderDocument` escapes user text anyway. The preview background is the keyword `white` because it shows paper; `check-themes` only rejects hex colours.

- [ ] **Step 6: Write `src/screens/templates/Templates.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { language, t } from '../../lib/i18n.svelte';
  import { copyOf, DEFAULT_TEMPLATES } from '../../lib/print/defaults';
  import type { TemplateRow } from '../../lib/print/types';
  import { setting } from '../../lib/settings.svelte';
  import { toastError } from '../../lib/ui/toast.svelte';
  import type { TemplateDraft } from '../../lib/print/blocks';
  import TemplateEditor from './TemplateEditor.svelte';

  let rows = $state<TemplateRow[]>([]);
  let draft = $state<TemplateDraft | null>(null);

  async function load(): Promise<void> {
    rows = await execute<TemplateRow[]>('list_templates', {});
  }
  $effect(() => { load().catch(toastError); });

  function create(): void {
    draft = { id: null, kind: 'invoice', name: t('templates.new'), language: setting('documents.language'), isDefault: true, body: copyOf(DEFAULT_TEMPLATES.invoice) };
  }

  function edit(row: TemplateRow, duplicate = false): void {
    draft = {
      id: duplicate ? null : row.id, kind: row.kind, language: row.language, body: copyOf(row.body),
      name: duplicate ? t('templates.copyOf', { name: row.name }) : row.name, isDefault: duplicate ? false : row.isDefault,
    };
  }

  async function remove(row: TemplateRow): Promise<void> {
    if (!confirm(t('templates.confirmDelete', { name: row.name }))) return;
    try {
      await execute('delete_template', { id: row.id });
      await load();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

{#if draft}
  <TemplateEditor bind:draft={draft} onclose={() => { draft = null; load().catch(toastError); }} />
{:else}
  <section class="screen">
    <div class="toolbar">
      <h1 class="grow">{t('templates.title')}</h1>
      <button class="btn btn-primary" onclick={create}>{t('templates.new')}</button>
    </div>
    <p class="muted">{t('templates.builtIn')}</p>
    <table class="table">
      <thead>
        <tr><th>{t('templates.columns.kind')}</th><th>{t('templates.columns.name')}</th><th>{t('templates.columns.language')}</th><th>{t('templates.columns.updated')}</th><th></th></tr>
      </thead>
      <tbody>
        {#each rows as row (row.id)}
          <tr ondblclick={() => edit(row)}>
            <td>{t(`documents.kinds.${row.kind}`)}</td>
            <td>{row.name} {#if row.isDefault}<span class="badge success">{t('templates.default')}</span>{/if}</td>
            <td>{language(row.language).nativeName}</td>
            <td>{row.updatedAt.slice(0, 16)}</td>
            <td>
              <button class="btn" onclick={() => edit(row)}>{t('common.actions.edit')}</button>
              <button class="btn" onclick={() => edit(row, true)}>{t('templates.duplicate')}</button>
              <button class="btn btn-danger" onclick={() => remove(row)}>{t('common.actions.delete')}</button>
            </td>
          </tr>
        {:else}
          <tr><td colspan="5" class="muted">{t('common.states.empty')}</td></tr>
        {/each}
      </tbody>
    </table>
  </section>
{/if}
```

- [ ] **Step 7: Register and try it**

Add `templates: Templates` to `SCREENS` in `Shell.svelte` (import from `./templates/Templates.svelte`). Run: `npm test` → PASS. Run: `npm run check` → 0 errors, langs ok, themes ok.

In the app:
- "Nouveau modèle": the preview shows the sample invoice. Untick the "Remise" column, move the title above the header and add a text block "Merci {customer.name}". The preview follows each change.
- Save, then print a real invoice from Documents: it uses the new layout.
- Switch the template language to English and save it as the default. Set "Langue des documents imprimés" to English in Settings: invoices now print with English labels.
- Export the template, delete it, then import the file into a new template: it comes back the same.

- [ ] **Step 8: Commit**

```powershell
git add -A
git commit -m "feat: print template editor with live preview, import and export"
```

### Task 20: Journal (sales journal, daily summary, activity log)

**Files:**
- Create: `src-tauri/src/commands/journal.rs`, `src/screens/journal/Journal.svelte`, `src/langs/{fr,en,ar}/journal.json`
- Modify: `src-tauri/src/commands/mod.rs` (`pub mod journal;`), `dispatch.rs`, `src/lib/i18n.svelte.ts` (`journal`), `Shell.svelte` (`journal: Journal`)

**Interfaces:**
- Consumes: the documents, payments and register sessions written by Tasks 12–14; `activity_log` rows written by every task.
- Produces:
  - `sales_journal { from, to, kinds?: DocKind[], userId? }` → `{ rows: JournalRow[], summary: { count, ht, tax, ttc, byKind: [{ kind, count, ttc }] } }`. `JournalRow` = `{ id, kind, number, date, customerName, supplierName, userName, totalHt, totalTax, totalTtc, paid, counted }`.
  - `daily_summary { date }` → `{ date, ticketCount, sales, byMethod: [{ method, amount }], byUser: [{ userName, count, ttc }], topProducts: [{ label, qty, total }], sessions: [{ registerName, openedByName, closedAt, difference }] }`
  - `activity_log { from, to, userId?, limit, offset }` → `{ rows: [{ id, createdAt, userName, action, entity, entityId, detail }], total }`

**The counting rule** decides how revenue is added up:
- Tickets and delivery notes count.
- Invoices count only when they were not made from a ticket or delivery note, because the sale was already counted then.
- Credit notes count negative.
- Goods received notes never count.
- Only validated documents count.

- [ ] **Step 1: Write `src-tauri/src/commands/journal.rs` with its tests**

```rust
use crate::commands::{page, text_of};
use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

/// Validated documents that make revenue (see the counting rule in the plan). `d` is the documents alias.
const COUNTED: &str = "(d.kind IN ('ticket', 'delivery', 'credit') OR (d.kind = 'invoice' AND d.source_id IS NULL))";
const SIGN: &str = "(CASE WHEN d.kind = 'credit' THEN -1 ELSE 1 END)";

fn period(payload: &Value) -> AppResult<(String, String)> {
    let (from, to) = (text_of(payload, "from"), text_of(payload, "to"));
    if from.len() != 10 || to.len() != 10 { return Err(AppError::invalid("errors.badPayload")); }
    Ok((from, to))
}

pub fn sales_journal(conn: &Connection, payload: Value) -> AppResult<Value> {
    let (from, to) = period(&payload)?;
    let user = payload.get("userId").and_then(Value::as_i64);
    let kinds = serde_json::to_string(&payload.get("kinds").cloned().unwrap_or_else(|| json!([])))?;
    let filter = "FROM documents d LEFT JOIN customers c ON c.id = d.customer_id JOIN users u ON u.id = d.user_id
        WHERE d.status = 'validated' AND d.date BETWEEN ?1 AND ?2 AND (?3 IS NULL OR d.user_id = ?3)
        AND (?4 = '[]' OR d.kind IN (SELECT value FROM json_each(?4)))";
    let mut statement = conn.prepare(&format!(
        "SELECT d.id, d.kind, d.number, d.date, c.name, d.supplier_name, u.display_name, d.total_ht, d.total_tax, d.total_ttc, d.paid, {COUNTED}
         {filter} ORDER BY d.date, d.id LIMIT 5000"
    ))?;
    let rows: Vec<Value> = statement
        .query_map(params![from, to, user, kinds], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "kind": row.get::<_, String>(1)?, "number": row.get::<_, Option<String>>(2)?,
                "date": row.get::<_, String>(3)?, "customerName": row.get::<_, Option<String>>(4)?, "supplierName": row.get::<_, String>(5)?,
                "userName": row.get::<_, String>(6)?, "totalHt": row.get::<_, i64>(7)?, "totalTax": row.get::<_, i64>(8)?,
                "totalTtc": row.get::<_, i64>(9)?, "paid": row.get::<_, i64>(10)?, "counted": row.get::<_, bool>(11)?
            }))
        })?
        .collect::<Result<_, _>>()?;
    let (count, ht, tax, ttc): (i64, i64, i64, i64) = conn.query_row(
        &format!("SELECT COUNT(*), COALESCE(SUM({SIGN} * d.total_ht), 0), COALESCE(SUM({SIGN} * d.total_tax), 0), COALESCE(SUM({SIGN} * d.total_ttc), 0)
                  {filter} AND {COUNTED}"),
        params![from, to, user, kinds],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    let mut statement = conn.prepare(&format!("SELECT d.kind, COUNT(*), SUM(d.total_ttc) {filter} GROUP BY d.kind ORDER BY d.kind"))?;
    let by_kind: Vec<Value> = statement
        .query_map(params![from, to, user, kinds], |row| {
            Ok(json!({ "kind": row.get::<_, String>(0)?, "count": row.get::<_, i64>(1)?, "ttc": row.get::<_, i64>(2)? }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "summary": { "count": count, "ht": ht, "tax": tax, "ttc": ttc, "byKind": by_kind } }))
}

pub fn daily_summary(conn: &Connection, payload: Value) -> AppResult<Value> {
    let date = text_of(&payload, "date");
    if date.len() != 10 { return Err(AppError::invalid("errors.badPayload")); }
    let (ticket_count, sales): (i64, i64) = conn.query_row(
        &format!("SELECT COALESCE(SUM(d.kind = 'ticket'), 0), COALESCE(SUM({SIGN} * d.total_ttc), 0) FROM documents d
                  WHERE d.status = 'validated' AND d.date = ?1 AND {COUNTED}"),
        [&date],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let collect = |sql: &str, map: fn(&rusqlite::Row) -> rusqlite::Result<Value>| -> AppResult<Vec<Value>> {
        let mut statement = conn.prepare(sql)?;
        let rows = statement.query_map([&date], map)?.collect::<Result<_, _>>()?;
        Ok(rows)
    };
    let by_method = collect(
        &format!("SELECT p.method, SUM({SIGN} * p.amount) FROM payments p JOIN documents d ON d.id = p.document_id
                  WHERE date(p.created_at) = ?1 AND d.status != 'cancelled' AND d.kind != 'receipt' GROUP BY p.method ORDER BY p.method"),
        |row| Ok(json!({ "method": row.get::<_, String>(0)?, "amount": row.get::<_, i64>(1)? })),
    )?;
    let by_user = collect(
        &format!("SELECT u.display_name, COUNT(*), SUM({SIGN} * d.total_ttc) FROM documents d JOIN users u ON u.id = d.user_id
                  WHERE d.status = 'validated' AND d.date = ?1 AND {COUNTED} GROUP BY d.user_id ORDER BY 3 DESC"),
        |row| Ok(json!({ "userName": row.get::<_, String>(0)?, "count": row.get::<_, i64>(1)?, "ttc": row.get::<_, i64>(2)? })),
    )?;
    let top_products = collect(
        &format!("SELECT l.label, SUM({SIGN} * l.qty), SUM({SIGN} * l.total) FROM document_lines l JOIN documents d ON d.id = l.document_id
                  WHERE d.status = 'validated' AND d.date = ?1 AND {COUNTED} GROUP BY COALESCE(l.product_id, l.label) ORDER BY 3 DESC LIMIT 10"),
        |row| Ok(json!({ "label": row.get::<_, String>(0)?, "qty": row.get::<_, i64>(1)?, "total": row.get::<_, i64>(2)? })),
    )?;
    let sessions = collect(
        "SELECT r.name, o.display_name, s.closed_at, s.counted_cash - s.expected_cash FROM register_sessions s
         JOIN registers r ON r.id = s.register_id JOIN users o ON o.id = s.opened_by WHERE date(s.closed_at) = ?1 ORDER BY s.closed_at",
        |row| Ok(json!({ "registerName": row.get::<_, String>(0)?, "openedByName": row.get::<_, String>(1)?,
                         "closedAt": row.get::<_, String>(2)?, "difference": row.get::<_, i64>(3)? })),
    )?;
    Ok(json!({ "date": date, "ticketCount": ticket_count, "sales": sales, "byMethod": by_method, "byUser": by_user,
               "topProducts": top_products, "sessions": sessions }))
}

pub fn activity_log(conn: &Connection, payload: Value) -> AppResult<Value> {
    let (from, to) = period(&payload)?;
    let user = payload.get("userId").and_then(Value::as_i64);
    let (limit, offset) = page(&payload);
    const FILTER: &str = "FROM activity_log a LEFT JOIN users u ON u.id = a.user_id
        WHERE date(a.created_at) BETWEEN ?1 AND ?2 AND (?3 IS NULL OR a.user_id = ?3)";
    let total: i64 = conn.query_row(&format!("SELECT COUNT(*) {FILTER}"), params![from, to, user], |row| row.get(0))?;
    let mut statement = conn.prepare(&format!(
        "SELECT a.id, a.created_at, u.display_name, a.action, a.entity, a.entity_id, a.detail {FILTER} ORDER BY a.id DESC LIMIT ?4 OFFSET ?5"
    ))?;
    let rows: Vec<Value> = statement
        .query_map(params![from, to, user, limit, offset], |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "createdAt": row.get::<_, String>(1)?, "userName": row.get::<_, Option<String>>(2)?,
                "action": row.get::<_, String>(3)?, "entity": row.get::<_, String>(4)?, "entityId": row.get::<_, Option<i64>>(5)?,
                "detail": row.get::<_, String>(6)?
            }))
        })?
        .collect::<Result<_, _>>()?;
    Ok(json!({ "rows": rows, "total": total }))
}

#[cfg(test)]
mod tests {
    use crate::commands::today;
    use crate::test_support::*;
    use serde_json::json;

    #[test]
    fn revenue_counts_each_sale_once_and_subtracts_refunds() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 10_000, 10_000, 0);
        let session = open_register(&state, 0);
        let sale = call(&state, "pos_checkout", json!({ "sessionId": session, "customerId": null, "priceLevelId": null,
            "lines": [{ "productId": product, "qty": 2_000 }], "payments": [{ "method": "cash", "amount": 20_000 }] }));
        let delivery = call(&state, "save_document", json!({ "kind": "delivery", "date": today(), "customerId": null, "priceLevelId": null,
            "lines": [{ "productId": product, "label": "Café", "qty": 1_000, "unitPrice": 10_000, "taxRate": 0 }] }))["id"].clone();
        call(&state, "validate_document", json!({ "id": delivery }));
        let invoice = call(&state, "convert_document", json!({ "id": delivery, "to": "invoice" }))["id"].clone();
        call(&state, "validate_document", json!({ "id": invoice }));
        let line = call(&state, "get_document", json!({ "id": sale["id"] }))["lines"][0]["id"].clone();
        call(&state, "pos_refund", json!({ "sessionId": session, "ticketId": sale["id"], "lines": [{ "lineId": line, "qty": 1_000 }], "method": "cash" }));

        let journal = call(&state, "sales_journal", json!({ "from": today(), "to": today() }));
        assert_eq!(journal["rows"].as_array().unwrap().len(), 4);
        assert_eq!((journal["summary"]["count"].as_i64(), journal["summary"]["ttc"].as_i64()), (Some(3), Some(20_000)));
        let invoices = call(&state, "sales_journal", json!({ "from": today(), "to": today(), "kinds": ["invoice"] }));
        assert_eq!((invoices["rows"][0]["counted"].as_bool(), invoices["summary"]["ttc"].as_i64()), (Some(false), Some(0)));
    }

    #[test]
    fn the_day_shows_payments_by_method_and_closed_registers() {
        let state = admin_state();
        let product = create_product(&state, "A1", "Café", 10_000, 10_000, 0);
        let session = open_register(&state, 0);
        call(&state, "pos_checkout", json!({ "sessionId": session, "customerId": null, "priceLevelId": null,
            "lines": [{ "productId": product, "qty": 1_000 }], "payments": [{ "method": "card", "amount": 4_000 }, { "method": "cash", "amount": 6_000 }] }));
        call(&state, "register_close", json!({ "sessionId": session, "countedCash": 5_000, "note": "" }));
        let day = call(&state, "daily_summary", json!({ "date": today() }));
        assert_eq!((day["ticketCount"].as_i64(), day["sales"].as_i64()), (Some(1), Some(10_000)));
        assert_eq!(day["byMethod"], json!([{ "method": "card", "amount": 4_000 }, { "method": "cash", "amount": 6_000 }]));
        assert_eq!(day["sessions"][0]["difference"], -1_000);
        assert_eq!(day["topProducts"][0]["label"], "Café");
    }

    #[test]
    fn the_activity_log_needs_its_permission() {
        let state = admin_state();
        let log = call(&state, "activity_log", json!({ "from": today(), "to": today() }));
        assert!(log["rows"].as_array().unwrap().iter().any(|row| row["action"] == "login"));
        login_with_permissions(&state, "boss", &["journal.view"]);
        assert_eq!(fail(&state, "activity_log", json!({ "from": today(), "to": today() })).message, "journal.activity");
        call(&state, "daily_summary", json!({ "date": today() }));
    }
}
```

- [ ] **Step 2: Register the module and the arms**

`commands/mod.rs`: add `pub mod journal;`. In `dispatch.rs`, add `journal` to the `use` line and:

```rust
        "sales_journal" => journal::sales_journal(conn, payload),
        "daily_summary" => journal::daily_summary(conn, payload),
        "activity_log" => journal::activity_log(conn, payload),
```

Run: `npm run test:rust` → PASS, 52 tests.

- [ ] **Step 3: Write the `journal` language files**

`src/langs/fr/journal.json`:

```json
{
  "title": "Journal", "tabs": { "sales": "Ventes", "day": "Journée", "activity": "Activité" }, "kinds": "Documents",
  "sales": {
    "note": "Une facture issue d'un ticket ou d'un bon de livraison n'est comptée qu'une fois ; les avoirs sont déduits.",
    "notCounted": "déjà compté", "count": "Documents comptés", "ht": "Total HT", "tax": "TVA", "ttc": "Chiffre d'affaires TTC"
  },
  "day": {
    "tickets": "Tickets", "sales": "Chiffre du jour", "byMethod": "Encaissements par mode", "byUser": "Par vendeur",
    "top": "Meilleurs articles (avant remise globale)", "sessions": "Caisses fermées ce jour", "qty": "Qté", "amount": "Montant", "difference": "Écart"
  },
  "activity": { "when": "Date", "user": "Utilisateur", "action": "Action", "detail": "Détail" }
}
```

`src/langs/en/journal.json`:

```json
{
  "title": "Journal", "tabs": { "sales": "Sales", "day": "Day", "activity": "Activity" }, "kinds": "Documents",
  "sales": {
    "note": "An invoice made from a receipt or a delivery note counts once; credit notes are subtracted.",
    "notCounted": "already counted", "count": "Documents counted", "ht": "Total excl. tax", "tax": "VAT", "ttc": "Revenue incl. tax"
  },
  "day": {
    "tickets": "Receipts", "sales": "Day's revenue", "byMethod": "Takings by method", "byUser": "By seller",
    "top": "Best sellers (before document discounts)", "sessions": "Registers closed today", "qty": "Qty", "amount": "Amount", "difference": "Difference"
  },
  "activity": { "when": "Date", "user": "User", "action": "Action", "detail": "Detail" }
}
```

`src/langs/ar/journal.json`:

```json
{
  "title": "السجل", "tabs": { "sales": "المبيعات", "day": "اليوم", "activity": "النشاط" }, "kinds": "الوثائق",
  "sales": {
    "note": "الفاتورة المنشأة من وصل أو وصل تسليم تُحسب مرة واحدة؛ وتُخصم فواتير الإرجاع.",
    "notCounted": "محسوب سابقا", "count": "الوثائق المحسوبة", "ht": "المجموع دون رسم", "tax": "الرسم", "ttc": "رقم الأعمال بالرسم"
  },
  "day": {
    "tickets": "الوصولات", "sales": "رقم أعمال اليوم", "byMethod": "المقبوضات حسب الطريقة", "byUser": "حسب البائع",
    "top": "الأكثر مبيعا (قبل التخفيض الإجمالي)", "sessions": "الصناديق المغلقة اليوم", "qty": "الكمية", "amount": "المبلغ", "difference": "الفرق"
  },
  "activity": { "when": "التاريخ", "user": "المستخدم", "action": "الإجراء", "detail": "التفاصيل" }
}
```

Add `journal: typeof import('../langs/fr/journal.json');` to `Reference`.

- [ ] **Step 4: Write `src/screens/journal/Journal.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { todayIso } from '../../lib/documents';
  import { i18n, t, translate } from '../../lib/i18n.svelte';
  import { DOC_KINDS, type DocKind } from '../../lib/print/types';
  import { can } from '../../lib/session.svelte';
  import { money, qty } from '../../lib/settings.svelte';
  import { toastError } from '../../lib/ui/toast.svelte';

  type JournalRow = { id: number; kind: DocKind; number: string; date: string; customerName: string | null; supplierName: string;
    userName: string; totalHt: number; totalTax: number; totalTtc: number; paid: number; counted: boolean };
  type Journal = { rows: JournalRow[]; summary: { count: number; ht: number; tax: number; ttc: number; byKind: { kind: DocKind; count: number; ttc: number }[] } };
  type Day = { ticketCount: number; sales: number; byMethod: { method: string; amount: number }[]; byUser: { userName: string; count: number; ttc: number }[];
    topProducts: { label: string; qty: number; total: number }[]; sessions: { registerName: string; openedByName: string; closedAt: string; difference: number }[] };
  type Activity = { rows: { id: number; createdAt: string; userName: string | null; action: string; detail: string }[]; total: number };

  const tabs = $derived([...(can('journal.view') ? ['sales', 'day'] as const : []), ...(can('journal.activity') ? ['activity'] as const : [])]);
  let tab = $state<'sales' | 'day' | 'activity'>(can('journal.view') ? 'sales' : 'activity');
  let from = $state(todayIso());
  let to = $state(todayIso());
  let date = $state(todayIso());
  let kinds = $state<DocKind[]>(['ticket', 'delivery', 'invoice', 'credit']);
  let offset = $state(0);
  let journal = $state<Journal | null>(null);
  let day = $state<Day | null>(null);
  let activity = $state<Activity | null>(null);

  $effect(() => {
    if (tab === 'sales') execute<Journal>('sales_journal', { from, to, kinds }).then((value) => (journal = value)).catch(toastError);
    if (tab === 'day') execute<Day>('daily_summary', { date }).then((value) => (day = value)).catch(toastError);
    if (tab === 'activity') execute<Activity>('activity_log', { from, to, limit: 100, offset }).then((value) => (activity = value)).catch(toastError);
  });

  function toggle(kind: DocKind): void {
    kinds = kinds.includes(kind) ? kinds.filter((item) => item !== kind) : DOC_KINDS.filter((item) => item === kind || kinds.includes(item));
  }
</script>

<section class="screen">
  <div class="toolbar">
    <h1 class="grow">{t('journal.title')}</h1>
    {#each tabs as item (item)}<button class="btn" class:btn-primary={tab === item} onclick={() => (tab = item)}>{t(`journal.tabs.${item}`)}</button>{/each}
  </div>

  {#if tab === 'day'}
    <div class="toolbar"><input class="input narrow" type="date" bind:value={date} /></div>
    {#if day}
      <div class="cards">
        <div class="card"><span class="muted">{t('journal.day.sales')}</span><strong class="big">{money(day.sales)}</strong></div>
        <div class="card"><span class="muted">{t('journal.day.tickets')}</span><strong class="big">{day.ticketCount}</strong></div>
      </div>
      <div class="cards">
        <div class="card"><h2>{t('journal.day.byMethod')}</h2>
          <table class="table">{#each day.byMethod as part (part.method)}<tr><td>{translate(i18n.code, `documents.methods.${part.method}`)}</td><td class="num">{money(part.amount)}</td></tr>{/each}</table></div>
        <div class="card"><h2>{t('journal.day.byUser')}</h2>
          <table class="table">{#each day.byUser as part (part.userName)}<tr><td>{part.userName}</td><td class="num">{part.count}</td><td class="num">{money(part.ttc)}</td></tr>{/each}</table></div>
        <div class="card"><h2>{t('journal.day.top')}</h2>
          <table class="table">{#each day.topProducts as part (part.label)}<tr><td>{part.label}</td><td class="num">{qty(part.qty)}</td><td class="num">{money(part.total)}</td></tr>{/each}</table></div>
        <div class="card"><h2>{t('journal.day.sessions')}</h2>
          <table class="table">{#each day.sessions as part (part.closedAt)}<tr><td>{part.registerName}</td><td>{part.openedByName}</td><td class="num">{money(part.difference)}</td></tr>{/each}</table></div>
      </div>
    {/if}
  {:else}
    <div class="toolbar">
      <label>{t('common.labels.from')} <input class="input narrow" type="date" bind:value={from} /></label>
      <label>{t('common.labels.to')} <input class="input narrow" type="date" bind:value={to} /></label>
      {#if tab === 'sales'}
        <span class="muted">{t('journal.kinds')}</span>
        {#each DOC_KINDS as kind (kind)}
          <label><input type="checkbox" checked={kinds.includes(kind)} onchange={() => toggle(kind)} /> {t(`documents.tabs.${kind}`)}</label>
        {/each}
      {/if}
    </div>

    {#if tab === 'sales' && journal}
      <div class="cards">
        <div class="card"><span class="muted">{t('journal.sales.ttc')}</span><strong class="big">{money(journal.summary.ttc)}</strong></div>
        <div class="card"><span class="muted">{t('journal.sales.ht')}</span><strong>{money(journal.summary.ht)}</strong></div>
        <div class="card"><span class="muted">{t('journal.sales.tax')}</span><strong>{money(journal.summary.tax)}</strong></div>
        <div class="card"><span class="muted">{t('journal.sales.count')}</span><strong>{journal.summary.count}</strong></div>
      </div>
      <p class="muted">{t('journal.sales.note')}</p>
      <table class="table">
        <thead><tr>
          <th>{t('documents.columns.date')}</th><th>{t('documents.columns.number')}</th><th>{t('documents.columns.kind')}</th>
          <th>{t('documents.columns.party')}</th><th>{t('common.labels.user')}</th><th class="num">{t('journal.sales.ht')}</th>
          <th class="num">{t('journal.sales.tax')}</th><th class="num">{t('documents.columns.total')}</th>
        </tr></thead>
        <tbody>
          {#each journal.rows as row (row.id)}
            <tr class:muted={!row.counted}>
              <td>{row.date}</td><td>{row.number}</td>
              <td>{t(`documents.kinds.${row.kind}`)}{#if !row.counted} · {t('journal.sales.notCounted')}{/if}</td>
              <td>{row.customerName ?? row.supplierName}</td><td>{row.userName}</td>
              <td class="num">{money(row.totalHt)}</td><td class="num">{money(row.totalTax)}</td>
              <td class="num">{money(row.kind === 'credit' ? -row.totalTtc : row.totalTtc)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if tab === 'activity' && activity}
      <table class="table">
        <thead><tr><th>{t('journal.activity.when')}</th><th>{t('journal.activity.user')}</th><th>{t('journal.activity.action')}</th><th>{t('journal.activity.detail')}</th></tr></thead>
        <tbody>
          {#each activity.rows as row (row.id)}
            <tr><td>{row.createdAt}</td><td>{row.userName ?? ''}</td><td><code>{row.action}</code></td><td>{row.detail}</td></tr>
          {/each}
        </tbody>
      </table>
      <div class="toolbar">
        <span class="grow"></span>
        <span>{t('common.pager', { from: activity.total ? offset + 1 : 0, to: Math.min(offset + 100, activity.total), total: activity.total })}</span>
        <button class="btn" disabled={offset === 0} onclick={() => (offset = Math.max(0, offset - 100))}>‹</button>
        <button class="btn" disabled={offset + 100 >= activity.total} onclick={() => (offset += 100)}>›</button>
      </div>
    {/if}
  {/if}
</section>

<style>
  .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 0.75em; margin-bottom: 1em; }
  .cards .card { display: grid; gap: 0.25em; }
  .big { font-size: 1.6em; }
  .narrow { width: auto; }
</style>
```

`translate` takes the method as a run-time key, because `daily_summary` types it as a plain string. The `payments` table's CHECK limits it to the five translated methods.

- [ ] **Step 5: Register and try it**

Add `journal: Journal` to `SCREENS` in `Shell.svelte` (import from `./journal/Journal.svelte`). Run: `npm run check` → 0 errors, langs ok, themes ok.

In the app, after the sales made in Tasks 16–18:
- "Ventes" for today lists the ticket, the delivery note, its invoice ("déjà compté") and the credit note. The revenue equals ticket + delivery note − credit note.
- "Journée" shows the cash and card takings and the closed register with its difference.
- "Activité" lists logins, validations and cash movements, newest first.
- A user with only `journal.view` sees no "Activité" tab.

- [ ] **Step 6: Commit**

```powershell
git add -A
git commit -m "feat: sales journal, daily summary and activity log"
```

### Task 21: Users and roles screens

**Files:**
- Create: `src/screens/users/Users.svelte`, `src/screens/users/UserEditor.svelte`, `src/screens/users/RoleEditor.svelte`, `src/langs/{fr,en,ar}/users.json`
- Modify: `src/lib/i18n.svelte.ts` (`users`), `Shell.svelte` (`users: Users`)

**Interfaces:**
- Consumes: `list_users`, `save_user`, `list_roles`, `save_role`, `delete_role` (Task 3); `Permission`, `PERMISSION_GROUPS` (Task 4).
- Produces: the screens only. Types local to them:

```ts
type User = { id: number; username: string; displayName: string; roleId: number; roleName: string; active: boolean; createdAt: string };
type Role = { id: number; name: string; isAdmin: boolean; userCount: number; permissions: Permission[] };
```

- [ ] **Step 1: Write the `users` language files**

`src/langs/fr/users.json`:

```json
{
  "title": "Utilisateurs et rôles", "tabs": { "users": "Utilisateurs", "roles": "Rôles" },
  "user": {
    "new": "Nouvel utilisateur", "edit": "Modifier l'utilisateur", "username": "Identifiant", "displayName": "Nom affiché", "role": "Rôle",
    "active": "Actif", "inactive": "Désactivé", "password": "Mot de passe", "passwordKeep": "Laisser vide pour garder le mot de passe actuel", "saved": "Utilisateur enregistré."
  },
  "role": {
    "new": "Nouveau rôle", "edit": "Modifier le rôle", "name": "Nom du rôle", "permissions": "Droits",
    "users": { "one": "{count} utilisateur", "other": "{count} utilisateurs" },
    "admin": "Le rôle administrateur a tous les droits.", "confirmDelete": "Supprimer le rôle « {name} » ?", "saved": "Rôle enregistré.", "all": "Tout cocher"
  }
}
```

`src/langs/en/users.json`:

```json
{
  "title": "Users and roles", "tabs": { "users": "Users", "roles": "Roles" },
  "user": {
    "new": "New user", "edit": "Edit user", "username": "Username", "displayName": "Display name", "role": "Role",
    "active": "Active", "inactive": "Disabled", "password": "Password", "passwordKeep": "Leave empty to keep the current password", "saved": "User saved."
  },
  "role": {
    "new": "New role", "edit": "Edit role", "name": "Role name", "permissions": "Permissions",
    "users": { "one": "{count} user", "other": "{count} users" },
    "admin": "The administrator role has every permission.", "confirmDelete": "Delete role \"{name}\"?", "saved": "Role saved.", "all": "Select all"
  }
}
```

`src/langs/ar/users.json`:

```json
{
  "title": "المستخدمون والأدوار", "tabs": { "users": "المستخدمون", "roles": "الأدوار" },
  "user": {
    "new": "مستخدم جديد", "edit": "تعديل المستخدم", "username": "اسم الدخول", "displayName": "الاسم المعروض", "role": "الدور",
    "active": "نشط", "inactive": "معطل", "password": "كلمة المرور", "passwordKeep": "اتركها فارغة للإبقاء على كلمة المرور الحالية", "saved": "تم حفظ المستخدم."
  },
  "role": {
    "new": "دور جديد", "edit": "تعديل الدور", "name": "اسم الدور", "permissions": "الصلاحيات",
    "users": { "zero": "لا مستخدم", "one": "مستخدم واحد", "two": "مستخدمان", "few": "{count} مستخدمين", "many": "{count} مستخدما", "other": "{count} مستخدم" },
    "admin": "لدور المدير كل الصلاحيات.", "confirmDelete": "حذف الدور «{name}»؟", "saved": "تم حفظ الدور.", "all": "تحديد الكل"
  }
}
```

Add `users: typeof import('../langs/fr/users.json');` to `Reference`. `check-langs.mjs` (Task 4) treats any object holding `other` as one leaf, so the Arabic plural categories pass.

- [ ] **Step 2: Write `src/screens/users/RoleEditor.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { t, translate, i18n } from '../../lib/i18n.svelte';
  import { PERMISSION_GROUPS, type Permission } from '../../lib/session.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  type Role = { id: number; name: string; isAdmin: boolean; userCount: number; permissions: Permission[] };
  let { open = $bindable(false), role, onsaved }: { open?: boolean; role: Role | null; onsaved: () => void } = $props();
  let name = $state('');
  let chosen = $state<Permission[]>([]);

  $effect(() => {
    if (!open) return;
    name = role?.name ?? '';
    chosen = [...(role?.permissions ?? [])];
  });

  function toggle(permission: Permission): void {
    chosen = chosen.includes(permission) ? chosen.filter((item) => item !== permission) : [...chosen, permission];
  }

  function toggleGroup(permissions: Permission[]): void {
    const all = permissions.every((permission) => chosen.includes(permission));
    chosen = all ? chosen.filter((item) => !permissions.includes(item)) : [...new Set([...chosen, ...permissions])];
  }

  async function save(): Promise<void> {
    try {
      await execute('save_role', { id: role?.id ?? null, name, permissions: chosen });
      toast(t('users.role.saved'), 'success');
      open = false;
      onsaved();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<Dialog bind:open title={role ? t('users.role.edit') : t('users.role.new')} wide>
  <label class="field"><span>{t('users.role.name')}</span><input class="input" bind:value={name} disabled={role?.isAdmin} /></label>
  {#if role?.isAdmin}
    <p class="muted">{t('users.role.admin')}</p>
  {:else}
    <div class="groups">
      {#each PERMISSION_GROUPS as group (group.group)}
        <fieldset>
          <legend>
            <label><input type="checkbox" checked={group.permissions.every((permission) => chosen.includes(permission))}
              onchange={() => toggleGroup(group.permissions)} /> {t(`permissions.groups.${group.group}`)}</label>
          </legend>
          {#each group.permissions as permission (permission)}
            <label><input type="checkbox" checked={chosen.includes(permission)} onchange={() => toggle(permission)} />
              {translate(i18n.code, `permissions.${permission}`)}</label>
          {/each}
        </fieldset>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
    {#if !role?.isAdmin}<button class="btn btn-primary" onclick={save}>{t('common.actions.save')}</button>{/if}
  {/snippet}
</Dialog>

<style>
  .groups { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 0.75em; }
  fieldset { border: 1px solid var(--border); border-radius: var(--radius); display: grid; gap: 0.3em; }
  legend { font-weight: 600; }
</style>
```

`translate` with a run-time key is used for `permissions.${permission}` because a permission such as `pos.price_override` is not a key path the `Key` type can build from a template literal.

- [ ] **Step 3: Write `src/screens/users/UserEditor.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { t } from '../../lib/i18n.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import { toast, toastError } from '../../lib/ui/toast.svelte';

  type User = { id: number; username: string; displayName: string; roleId: number; active: boolean };
  let { open = $bindable(false), user, roles, onsaved }: {
    open?: boolean; user: User | null; roles: { id: number; name: string }[]; onsaved: () => void;
  } = $props();
  let form = $state({ username: '', displayName: '', roleId: 0, active: true, password: '' });

  $effect(() => {
    if (!open) return;
    form = { username: user?.username ?? '', displayName: user?.displayName ?? '', roleId: user?.roleId ?? roles.at(-1)?.id ?? 0, active: user?.active ?? true, password: '' };
  });

  async function save(): Promise<void> {
    try {
      await execute('save_user', { id: user?.id ?? null, ...form, password: form.password || null });
      toast(t('users.user.saved'), 'success');
      open = false;
      onsaved();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<Dialog bind:open title={user ? t('users.user.edit') : t('users.user.new')}>
  <label class="field"><span>{t('users.user.username')}</span><input class="input" bind:value={form.username} autocomplete="off" /></label>
  <label class="field"><span>{t('users.user.displayName')}</span><input class="input" bind:value={form.displayName} /></label>
  <label class="field"><span>{t('users.user.role')}</span>
    <select class="input" bind:value={form.roleId}>{#each roles as role (role.id)}<option value={role.id}>{role.name}</option>{/each}</select>
  </label>
  <label class="field"><span>{t('users.user.password')}</span>
    <input class="input" type="password" bind:value={form.password} autocomplete="new-password" placeholder={user ? t('users.user.passwordKeep') : ''} />
  </label>
  <label><input type="checkbox" bind:checked={form.active} /> {t('users.user.active')}</label>
  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>{t('common.actions.cancel')}</button>
    <button class="btn btn-primary" onclick={save}>{t('common.actions.save')}</button>
  {/snippet}
</Dialog>
```

`save_user` (Task 3) requires a password for a new user and keeps the stored one when `password` is null. It refuses to disable or demote the last active administrator (`errors.user.lastAdmin`).

- [ ] **Step 4: Write `src/screens/users/Users.svelte`**

```svelte
<script lang="ts">
  import { execute } from '../../lib/api';
  import { t } from '../../lib/i18n.svelte';
  import type { Permission } from '../../lib/session.svelte';
  import { toastError } from '../../lib/ui/toast.svelte';
  import RoleEditor from './RoleEditor.svelte';
  import UserEditor from './UserEditor.svelte';

  type User = { id: number; username: string; displayName: string; roleId: number; roleName: string; active: boolean; createdAt: string };
  type Role = { id: number; name: string; isAdmin: boolean; userCount: number; permissions: Permission[] };

  let tab = $state<'users' | 'roles'>('users');
  let users = $state<User[]>([]);
  let roles = $state<Role[]>([]);
  let user = $state<User | null>(null);
  let role = $state<Role | null>(null);
  let userOpen = $state(false);
  let roleOpen = $state(false);

  async function load(): Promise<void> {
    [users, roles] = await Promise.all([execute<User[]>('list_users'), execute<Role[]>('list_roles')]);
  }
  $effect(() => { load().catch(toastError); });

  async function removeRole(item: Role): Promise<void> {
    if (!confirm(t('users.role.confirmDelete', { name: item.name }))) return;
    try {
      await execute('delete_role', { id: item.id });
      await load();
    } catch (problem) {
      toastError(problem);
    }
  }
</script>

<section class="screen">
  <div class="toolbar">
    <h1 class="grow">{t('users.title')}</h1>
    <button class="btn" class:btn-primary={tab === 'users'} onclick={() => (tab = 'users')}>{t('users.tabs.users')}</button>
    <button class="btn" class:btn-primary={tab === 'roles'} onclick={() => (tab = 'roles')}>{t('users.tabs.roles')}</button>
  </div>

  {#if tab === 'users'}
    <div class="toolbar"><span class="grow"></span><button class="btn" onclick={() => { user = null; userOpen = true; }}>{t('users.user.new')}</button></div>
    <table class="table">
      <thead><tr><th>{t('users.user.username')}</th><th>{t('users.user.displayName')}</th><th>{t('users.user.role')}</th><th>{t('common.labels.status')}</th></tr></thead>
      <tbody>
        {#each users as item (item.id)}
          <tr onclick={() => { user = item; userOpen = true; }}>
            <td>{item.username}</td><td>{item.displayName}</td><td>{item.roleName}</td>
            <td>{#if item.active}<span class="badge success">{t('users.user.active')}</span>{:else}<span class="badge">{t('users.user.inactive')}</span>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    <div class="toolbar"><span class="grow"></span><button class="btn" onclick={() => { role = null; roleOpen = true; }}>{t('users.role.new')}</button></div>
    <table class="table">
      <thead><tr><th>{t('users.role.name')}</th><th>{t('users.role.permissions')}</th><th></th><th></th></tr></thead>
      <tbody>
        {#each roles as item (item.id)}
          <tr onclick={() => { role = item; roleOpen = true; }}>
            <td>{item.name}</td>
            <td>{item.isAdmin ? t('users.role.admin') : item.permissions.length}</td>
            <td>{t('users.role.users', { count: item.userCount })}</td>
            <td>{#if !item.isAdmin}<button class="btn btn-danger" onclick={(event) => { event.stopPropagation(); removeRole(item); }}>{t('common.actions.delete')}</button>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<UserEditor bind:open={userOpen} {user} {roles} onsaved={() => load().catch(toastError)} />
<RoleEditor bind:open={roleOpen} {role} onsaved={() => load().catch(toastError)} />
```

- [ ] **Step 5: Register and try it**

Add `users: Users` to `SCREENS` in `Shell.svelte` (import from `./users/Users.svelte`). Run: `npm run check` → 0 errors, langs ok, themes ok.

In the app:
- Create a role "Magasinier" with `stock.view`, `stock.receive` and `products.view`, and a user with it. Log in as that user: the menu shows Articles, Stock and Bons & factures (receipts only).
- As the administrator, deleting the "Caissier" role while a user has it shows `errors.role.inUse`. Disabling the only administrator shows `errors.user.lastAdmin`.
- Switch the interface to Arabic: the layout turns right to left and the role list reads "مستخدمان" for two users.

- [ ] **Step 6: Commit**

```powershell
git add -A
git commit -m "feat: users and roles screens"
```

### Task 22: Packaging, extension guides and final verification

**Files:**
- Create: `docs/ADDING_A_THEME.md`, `docs/ADDING_A_LANGUAGE.md`, `README.md`, `app-icon.png` (your 1024×1024 logo)
- Modify: `src-tauri/icons/*` (generated), `src-tauri/tauri.conf.json` (installer languages)

**Interfaces:**
- Consumes: everything.
- Produces: `src-tauri/target/release/bundle/nsis/StockEasy_0.1.0_x64-setup.exe`.

- [ ] **Step 1: Generate the icons**

Put a square 1024×1024 PNG at `app-icon.png`, then run:

```powershell
npx tauri icon app-icon.png
```

Expected: `src-tauri/icons/` holds `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`, `icon.ico` and the Windows Store sizes.

- [ ] **Step 2: Set the installer languages** in `src-tauri/tauri.conf.json`

Replace the `bundle` object with:

```json
  "bundle": {
    "active": true,
    "targets": ["nsis"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns", "icons/icon.ico"],
    "windows": {
      "nsis": { "languages": ["French", "English", "Arabic"], "displayLanguageSelector": true, "installMode": "currentUser" }
    }
  }
```

`currentUser` installs without administrator rights. The database lives in `%APPDATA%\com.stockeasy.app\stockeasy.sqlite3` either way.

- [ ] **Step 3: Write `docs/ADDING_A_THEME.md`**

````markdown
# Adding a theme

A theme is a folder in `src/themes/`. The app finds it at build time; nothing else needs to change.

1. Copy `src/themes/clair` to `src/themes/<id>`, for example `src/themes/sable`. The folder name is the theme id.
2. Edit `src/themes/<id>/theme.json`:

   ```json
   { "id": "sable", "name": { "fr": "Sable", "en": "Sand", "ar": "رملي" }, "mode": "light", "swatch": ["#f6efe3", "#3b2f22", "#b4532a", "#2f7d6d"] }
   ```

   - `id` must equal the folder name.
   - `name` needs at least the French name. A language without a name falls back to it.
   - `mode` is `light` or `dark` and sets the browser's `color-scheme` (form controls, scrollbars).
   - `swatch` holds the four colours the theme picker shows.

3. Edit `src/themes/<id>/theme.css`. It holds one rule, `[data-theme='<id>'] { … }`, that sets **every** token of the contract in `src/styles/base.css`: `--bg`, `--surface`, `--surface-2`, `--border`, `--text`, `--text-muted`, `--primary`, `--primary-text`, `--accent`, `--success`, `--warning`, `--danger`, `--focus`, `--nav-bg`, `--nav-text`, `--nav-active`, `--radius`, `--shadow`, `--font`, `--font-size`.
4. Run `npm run check`. `check-themes` fails when a token is missing, when `theme.json` does not match the folder, or when a component style uses a hex colour instead of a token.
5. Check contrast: `--text` on `--bg` and `--surface`, and `--primary-text` on `--primary`, need a ratio of at least 4.5:1.
6. Run `npm run tauri dev` and pick the theme in Préférences.

Components only use tokens. A theme can therefore restyle the whole app, but it cannot change the layout.
A new token is a contract change. Add it to `base.css`, add it to every theme, then update `check-themes.mjs`'s expected count.
````

- [ ] **Step 4: Write `docs/ADDING_A_LANGUAGE.md`**

````markdown
# Adding a language

A language is a folder in `src/langs/`. French (`fr`) is the reference: its files define every key.

1. Copy `src/langs/en` to `src/langs/<code>`, using the ISO 639-1 code (for example `es`).
2. Edit `src/langs/<code>/language.json`:

   ```json
   { "code": "es", "name": "Spanish", "nativeName": "Español", "dir": "ltr", "locale": "es-ES" }
   ```

   `dir` is `rtl` for right-to-left languages. `locale` formats numbers, amounts and dates.
3. Translate every JSON file of the folder. Keep the keys and the `{placeholders}` as they are.
   - Plural texts are objects such as `{ "one": "…", "other": "…" }`. Use the categories your language needs (`zero`, `one`, `two`, `few`, `many`, `other`); `other` is required.
4. Run `npm run check`. `check-langs` lists any key that is missing or extra compared with French. A missing key shows the French text in the app.
5. Printed documents: `print.json` holds the labels of printed bons, factures and tickets. Translate it too, then choose the language in Paramètres → "Langue des documents imprimés".
   - Amounts in words exist in French and English. Other languages print the French wording until `src/lib/print/words.ts` gets a speller for them; add a function there and a case in `amountInWords`.
6. Run the app, choose the language in Préférences, and walk through the POS, a document and the print preview.

Languages in backend errors: the backend never returns text, only `errors.*` keys, so `errors.json` covers them.
````

- [ ] **Step 5: Write `README.md`**

````markdown
# StockEasy

A simple desktop point of sale and stock application: counter sales on cash registers, several selling prices,
stock, delivery notes, invoices and credit notes with customizable print templates, a sales journal, users and
permissions, in French, English and Arabic, with themes.

## Develop

Requirements: Node.js 20+, Rust (stable), and on Windows the WebView2 runtime (built into Windows 11).

```powershell
npm install
npm run tauri dev
```

The first start asks for the shop name, the administrator account and the first register.

## Check

```powershell
npm test
npm run test:rust
npm run check
```

## Build the installer

```powershell
npm run tauri build
```

The installer is `src-tauri/target/release/bundle/nsis/StockEasy_<version>_x64-setup.exe`.

## Data

Everything is in one SQLite file: `%APPDATA%\com.stockeasy.app\stockeasy.sqlite3`. To back it up, close the app and
copy that file. Schema changes are numbered migrations in `src-tauri/src/db/migrations/`; the app applies them on start.

## Extend

- Themes: [docs/ADDING_A_THEME.md](docs/ADDING_A_THEME.md)
- Languages: [docs/ADDING_A_LANGUAGE.md](docs/ADDING_A_LANGUAGE.md)
- Print layouts are edited in the app (Modèles d'impression) and can be exported and imported as JSON.
````

- [ ] **Step 6: Run every automated check**

Run: `npm test` → PASS: money, words, render, zreport, documents, cart and blocks.
Run: `npm run test:rust` → PASS, 52 tests.
Run: `npm run check` → `svelte-check found 0 errors and 0 warnings`, `langs: ok`, `themes: ok (20 tokens)`.

- [ ] **Step 7: Build the installer**

Run: `npm run tauri build`
Expected: `Finished 1 bundle at: …\bundle\nsis\StockEasy_0.1.0_x64-setup.exe`.

- [ ] **Step 8: Walk through a full day on the installed app**

Install the build on a Windows machine that has never run StockEasy, then:
1. Setup: shop "Boutique Test", administrator, register "Caisse 1". Settings: company details, logo, currency DA with 2 decimals.
2. Catalog: two categories and five products. Give one product a wholesale price and two barcodes. Receive goods with a goods received note: the stock and the cost are set.
3. Users: a cashier with the default "Caissier" role.
4. As the cashier: open the register with 5 000,00, sell three tickets (one with card and cash) and refund one item. Record a cash out with a reason. Close blind.
5. As the administrator: check the Z report against the drawer. Invoice the day's ticket for a customer: the stock does not move again. Make a delivery note, then its invoice, and record a transfer payment on it.
6. Journal: the day's revenue equals the tickets plus the delivery note minus the refund. The activity log shows each step.
7. Switch to Arabic and to the dark theme. Every screen reads right to left and nothing is left untranslated. Print a French invoice from the Arabic interface.
8. Close the app, copy the database file, reopen it: everything is still there.

- [ ] **Step 9: Commit**

```powershell
git add -A
git commit -m "chore: installer, extension guides and README"
```

