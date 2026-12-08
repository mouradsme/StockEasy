import { readdir, readFile } from 'node:fs/promises';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const errors = [];
const declarations = text => new Set([...text.matchAll(/(--[a-z][\w-]*)\s*:/g)].map(match => match[1]));
const contract = declarations(await readFile(join(root, 'src/styles/base.css'), 'utf8'));
if (!contract.size) errors.push('Missing theme token contract');
const themes = (await readdir(join(root, 'src/themes'), { withFileTypes: true })).filter(entry => entry.isDirectory());
if (!themes.length) errors.push('No themes found');
for (const theme of themes) {
  try {
    const folder = join(root, 'src/themes', theme.name);
    const metadata = JSON.parse(await readFile(join(folder, 'theme.json'), 'utf8'));
    if (metadata.id !== theme.name || typeof metadata.name !== 'string' || !metadata.name) errors.push(`${theme.name}: invalid metadata`);
    const css = await readFile(join(folder, 'theme.css'), 'utf8');
    if (!css.includes(`data-theme='${theme.name}'`) && !css.includes(`data-theme="${theme.name}"`)) errors.push(`${theme.name}: missing theme scope`);
    const tokens = declarations(css);
    for (const token of contract) if (!tokens.has(token)) errors.push(`${theme.name}: missing token ${token}`);
    for (const token of tokens) if (!contract.has(token)) errors.push(`${theme.name}: unknown token ${token}`);
  } catch (error) { errors.push(`${theme.name}: ${error.message}`); }
}

async function walk(folder) {
  let entries;
  try { entries = await readdir(folder, { withFileTypes: true }); }
  catch (error) { if (error.code === 'ENOENT') return; throw error; }
  for (const entry of entries) {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) await walk(path);
    else if (/\.(svelte|css|[cm]?[jt]sx?)$/.test(entry.name)) {
      const text = await readFile(path, 'utf8');
      for (const match of text.matchAll(/#[\da-f]{8}\b|#[\da-f]{6}\b|#[\da-f]{4}\b|#[\da-f]{3}\b/gi)) {
        const line = text.slice(0, match.index).split('\n').length;
        errors.push(`${relative(root, path)}:${line}: hex color ${match[0]} is forbidden`);
      }
    }
  }
}
await walk(join(root, 'src/screens'));
await walk(join(root, 'src/lib'));
if (errors.length) { console.error(errors.join('\n')); process.exitCode = 1; }
else console.log(`Themes OK: ${themes.length} themes, ${contract.size} required tokens; no hex colors in screens/lib.`);