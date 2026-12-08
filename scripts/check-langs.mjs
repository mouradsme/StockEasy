import { readdir, readFile } from 'node:fs/promises';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const errors = [];
const base = join(root, 'src/langs');
const directories = (await readdir(base, { withFileTypes: true })).filter(entry => entry.isDirectory());
const catalogs = new Map();

function flatten(value, prefix, result) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) { errors.push(`Invalid namespace: ${prefix}`); return; }
  for (const [key, child] of Object.entries(value)) {
    const name = prefix ? `${prefix}.${key}` : key;
    if (typeof child === 'string' && child.trim()) result.set(name, child);
    else if (child && typeof child === 'object' && !Array.isArray(child)) flatten(child, name, result);
    else errors.push(`Invalid translation: ${name}`);
  }
}

for (const directory of directories) {
  const folder = join(base, directory.name);
  const files = (await readdir(folder)).filter(file => file.endsWith('.json'));
  const catalog = new Map();
  try {
    const language = JSON.parse(await readFile(join(folder, 'language.json'), 'utf8'));
    if (language.code !== directory.name || !language.name || !['ltr', 'rtl'].includes(language.dir)) errors.push(`Invalid language metadata: ${directory.name}`);
  } catch (error) { errors.push(`${directory.name}/language.json: ${error.message}`); }
  for (const file of files.filter(file => file !== 'language.json')) {
    try { flatten(JSON.parse(await readFile(join(folder, file), 'utf8')), file.slice(0, -5), catalog); }
    catch (error) { errors.push(`${directory.name}/${file}: ${error.message}`); }
  }
  catalogs.set(directory.name, { catalog, files: new Set(files) });
}

const reference = catalogs.get('fr');
if (!reference) errors.push('Missing French reference language');
else {
  for (const code of ['en', 'ar']) if (!catalogs.has(code)) errors.push(`Missing language: ${code}`);
  for (const [code, { catalog, files }] of catalogs) {
    for (const file of reference.files) if (!files.has(file)) errors.push(`${code}: missing namespace ${file}`);
    for (const file of files) if (!reference.files.has(file)) errors.push(`${code}: unexpected namespace ${file}`);
    for (const [key, value] of reference.catalog) {
      if (!catalog.has(key)) errors.push(`${code}: missing ${key}`);
      else {
        const params = text => [...text.matchAll(/\{([\w.]+)\}/g)].map(match => match[1]).sort().join(',');
        if (params(value) !== params(catalog.get(key))) errors.push(`${code}: parameter mismatch ${key}`);
      }
    }
    for (const key of catalog.keys()) if (!reference.catalog.has(key)) errors.push(`${code}: unexpected ${key}`);
  }
}

async function walk(folder) {
  for (const entry of await readdir(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name);
    if (['tests', '__tests__', '__mocks__', 'test_support', 'test_support.rs'].includes(entry.name) || entry.name.split('.').some(part => part === 'test' || part === 'spec')) continue;
    if (entry.isDirectory()) await walk(path);
    else if (['svelte', 'ts', 'js', 'rs'].includes(entry.name.split('.').at(-1))) {
      const text = await readFile(path, 'utf8');
      const check = key => { if (reference && !reference.catalog.has(key)) errors.push(`${relative(root, path)}: missing literal key ${key}`); };
      if (entry.name.endsWith('.rs')) {
        for (const match of text.matchAll(/"(errors\.[\w.]+)"/g)) check(match[1]);
        continue;
      }
      const source = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
      const visit = node => {
        if ((ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) && /^errors\.[\w.]+$/.test(node.text)) check(node.text);
        if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === 't') {
          const first = node.arguments[0];
          if (first && (ts.isStringLiteral(first) || ts.isNoSubstitutionTemplateLiteral(first))) check(first.text);
        }
        ts.forEachChild(node, visit);
      };
      visit(source);
      if (entry.name.endsWith('.svelte')) {
        for (const match of text.matchAll(/\bt\(\s*(['"`])([\w.]+)\1/g)) check(match[2]);
        for (const match of text.matchAll(/(['"`])(errors\.[\w.]+)\1/g)) check(match[2]);
      }
    }
  }
}
await walk(join(root, 'src'));
await walk(join(root, 'src-tauri/src'));
if (errors.length) { console.error([...new Set(errors)].join('\n')); process.exitCode = 1; }
else console.log(`Languages OK: ${catalogs.size} languages, ${reference.catalog.size} keys each. Dynamic keys and untranslated markup require review.`);