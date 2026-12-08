# Adding a Language

Languages are source folders discovered at build time by [src/lib/i18n.svelte.ts](../src/lib/i18n.svelte.ts). A new folder requires a rebuild; app-data folders are not scanned for runtime language packs.

## Add and Translate

1. Copy the entire [src/langs/fr](../src/langs/fr) folder into a new code-named folder under [src/langs](../src/langs), for example `es`. French is the reference for files and keys.
2. Set the copied language metadata as follows. `code` must match the folder, `name` is the displayed name, and `dir` must be `ltr` or `rtl`.

```json
{ "code": "es", "name": "Spanish", "dir": "ltr" }
```

3. Translate every namespace file, including errors, permissions and print labels. Keep file names, keys and nesting identical to French. Values must be nonempty strings or nested objects of such strings.
4. Preserve every `{placeholder}` name and its occurrence count. For example, translate the words around `{count}` without renaming or removing it. Keep JSON valid and UTF-8 encoded.

Use the actual reference folder, including its separate setup and login namespaces, rather than the illustrative file list in the plan. Adding an application key requires adding it to all languages.

## Runtime Behavior

The loader flattens nested keys to `namespace.key`. It substitutes named placeholders, falls back to French when a translation is missing, and displays the key if neither language contains it. This fallback is not a substitute for complete catalogs.

There is no automatic plural-category selection in the current translator. Nested objects are ordinary keys; callers must choose a key explicitly. Metadata such as `nativeName` or `locale` is not used by the current language interface. Adding a folder does not add locale-specific number/date rules or an amount-in-words algorithm.

Selecting a language updates the document's `lang` and `dir` attributes and the `stockeasy.language` local-storage preference. Use `dir: "rtl"` for right-to-left languages and manually check controls, dialogs, tables and mixed-direction product codes.

## Validate and Rebuild

```powershell
npm run check
npm run build
```

[scripts/check-langs.mjs](../scripts/check-langs.mjs) compares namespace files, flattened keys and placeholder occurrences against French, validates metadata and values, and checks supported literal translation/error references in source. Dynamic keys, untranslated markup and translation quality still need review.

Restart desktop development with `npm run tauri dev` and select the language in Preferences. Walk through setup/login on a test profile, POS, documents, stock, registers, errors and print previews. Verify text fits and that RTL order is usable, not merely that the root has `dir="rtl"`.

Printed output needs a separate review: translate the print namespace and inspect [src/lib/print](../src/lib/print) for template language selection, labels and amount-in-words support. Do not assume a new UI language automatically provides fully localized printed documents. Test document language independently of interface language and test physical output as part of native acceptance.

For distribution, run `npm run tauri build` once packaging is configured and verified. The new language must be included in the rebuilt application; it cannot be added to an existing installation by copying a source folder.