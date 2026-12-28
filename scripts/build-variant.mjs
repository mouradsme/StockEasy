// Builds the installer of one of the other versions:
//   npm run build:no-login       no sign-in (cargo feature "no-login")
//   npm run build:no-registers   no sign-in and no cash registers ("no-login" and "no-registers")
// The result is named "...-no-login-setup.exe" or "...-no-registers-setup.exe" so it cannot be mistaken for
// the normal installer, which is left in place if it was already built. Extra arguments go to "tauri build".
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, renameSync, rmSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const variants = { 'no-login': 'no-login', 'no-registers': 'no-login,no-registers' };
const [variant, ...extra] = process.argv.slice(2);
if (!Object.hasOwn(variants, variant)) { console.error(`Choose a version: ${Object.keys(variants).join(', ')}`); process.exit(1); }

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const { version } = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8'));
const bundle = join(root, 'src-tauri/target/release/bundle/nsis');
const installers = () => existsSync(bundle)
  ? readdirSync(bundle).filter(name => name.includes(`_${version}_`) && name.endsWith('-setup.exe')
    && !Object.keys(variants).some(other => name.endsWith(`-${other}-setup.exe`)))
  : [];

// The build writes to the same file name as the normal one: set existing installers aside.
const kept = installers();
for (const name of kept) renameSync(join(bundle, name), join(bundle, `${name}.normal`));

let status = 1;
const started = Date.now();
try {
  status = spawnSync(process.execPath, [join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'build', '--features', variants[variant], ...extra], { cwd: root, stdio: 'inherit' }).status ?? 1;
  if (status === 0) {
    const built = installers().filter(name => statSync(join(bundle, name)).mtimeMs >= started - 1000);
    if (!built.length) { console.error(`No installer found in ${bundle}`); status = 1; }
    for (const name of built) {
      const target = join(bundle, name.replace(/-setup\.exe$/, `-${variant}-setup.exe`));
      rmSync(target, { force: true });
      renameSync(join(bundle, name), target);
      console.log(`Installer (${variant}): ${target}`);
    }
  }
} finally {
  for (const name of kept) {
    rmSync(join(bundle, name), { force: true });
    renameSync(join(bundle, `${name}.normal`), join(bundle, name));
  }
}
process.exit(status);
