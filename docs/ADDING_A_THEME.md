# Adding a Theme

Themes are source assets discovered by Vite's `import.meta.glob` in [src/lib/themes.svelte.ts](../src/lib/themes.svelte.ts). Add a folder, then rebuild the application. Dropping files into app data or an installed application's directory does not install a theme at runtime.

## Add the Folder

1. Copy [src/themes/clair](../src/themes/clair) to a new folder under [src/themes](../src/themes), for example `forest`.
2. Set the copied metadata to the following. The `id` must match the folder name, and `name` is a nonempty string, not a translations object.

```json
{ "id": "forest", "name": "Forest" }
```

3. Change the copied CSS selector to `:root[data-theme='forest']`. Keep all token declarations inside that scope and adjust their values.
4. Set `color-scheme: light` or `color-scheme: dark` in the CSS as appropriate. Metadata fields such as `mode` and `swatch` are not part of the current loader contract.

## Token Contract

[src/styles/base.css](../src/styles/base.css) is the authoritative contract. Copying an existing complete theme is safer than starting with a partial rule. Current tokens are:

```text
--bg --surface --surface-alt --text --muted --border
--primary --primary-hover --primary-soft --on-primary
--danger --danger-soft --warning --warning-soft --success --success-soft
--focus --overlay --shadow --font-body --font-heading
--radius --sidebar-width --control-height
```

Use `var(--token)` for component colors. Hex colors belong in theme definitions, not screens or library components. Themes also control fonts and some dimensions, so check layout when changing those values.

A new token is a shared contract change: declare it in the base stylesheet and every theme, then use it where needed. The validator derives the contract from the stylesheet; there is no fixed token count to edit.

## Validate and Rebuild

```powershell
npm run check
npm run build
```

[scripts/check-themes.mjs](../scripts/check-themes.mjs) checks metadata, the theme scope, missing/unknown tokens and forbidden hex colors in screens/library code. It does not test contrast, layout or actual CSS rendering.

Restart desktop development with `npm run tauri dev`, choose the theme in Preferences, and inspect POS, tables, dialogs, focus, disabled controls and error states. Check both left-to-right and Arabic layouts. Normal text should have at least 4.5:1 contrast against its background, including `--on-primary` on `--primary`.

For distribution, rebuild the native application with `npm run tauri build` after packaging is configured and verified. A frontend build alone does not update an already installed application. Theme selection is stored in local storage as `stockeasy.theme`; an unknown ID falls back to `clair`.