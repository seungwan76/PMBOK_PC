/**
 * Builds the standalone Windows GUI desktop application using Tauri v2 + Rust.
 *
 * Corporate security / AV-friendly advantages over Electron:
 *  - Produces a single lightweight native Windows executable (~5-10 MB) with embedded frontend assets.
 *  - ZERO `%TEMP%` extraction and ZERO bundled Chromium/Node DLLs.
 *  - Preserves user runtime `*.json` data files inside `release/PMBOK_Manager_App/`.
 *
 * Zero external npm dependencies (uses Node.js built-ins only).
 *
 * Usage:
 *  - `node scripts/build-desktop.mjs`          -> Builds both `release/PMBOK_Manager_App/PMBOK Manager.exe` and `release/PMBOK Manager.exe`
 *  - `node scripts/build-desktop.mjs --folder` -> Builds `release/PMBOK_Manager_App/PMBOK Manager.exe` only
 */
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { execFileSync, execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const folderOnly = process.argv.includes('--folder');
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const tauriDir = path.join(root, 'src-tauri');
const stagingDir = path.join(root, 'dist');
const releaseDir = path.join(root, 'release');
const appFolderDir = path.join(releaseDir, 'PMBOK_Manager_App');

const LOCAL_JS_LIBS = ['tailwind-cdn.js', 'sortable.min.js', 'mermaid.min.js'];
const EXE_NAME = 'PMBOK Manager.exe';

const log = (msg) => console.log(`\n\x1b[36m▶ ${msg}\x1b[0m`);

function resolveMsvcEnv(baseEnv) {
  // If link.exe is already on PATH, keep environment as-is
  try {
    execFileSync('where.exe', ['link.exe'], { env: baseEnv, stdio: 'ignore' });
    return baseEnv;
  } catch {
    // Fall back to common VS2022/2019 vcvars64.bat locations
  }

  const candidates = [
    'C:\\Program Files\\Microsoft Visual Studio\\2022\\Community\\VC\\Auxiliary\\Build\\vcvars64.bat',
    'C:\\Program Files\\Microsoft Visual Studio\\2022\\Professional\\VC\\Auxiliary\\Build\\vcvars64.bat',
    'C:\\Program Files\\Microsoft Visual Studio\\2022\\Enterprise\\VC\\Auxiliary\\Build\\vcvars64.bat',
    'C:\\Program Files\\Microsoft Visual Studio\\2022\\BuildTools\\VC\\Auxiliary\\Build\\vcvars64.bat',
    'C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools\\VC\\Auxiliary\\Build\\vcvars64.bat',
  ];
  const vcvars = candidates.find((p) => fs.existsSync(p));
  if (!vcvars) return baseEnv;

  try {
    const out = execSync(`call "${vcvars}" >nul && set`, {
      env: baseEnv,
      shell: 'cmd.exe',
      encoding: 'utf8',
      maxBuffer: 8 * 1024 * 1024,
    });
    const merged = { ...baseEnv };
    for (const line of out.split(/\r?\n/)) {
      const idx = line.indexOf('=');
      if (idx > 0) {
        merged[line.slice(0, idx)] = line.slice(idx + 1);
      }
    }
    return merged;
  } catch (err) {
    console.warn(`Warning: failed to load MSVC env from ${vcvars}: ${err.message}`);
    return baseEnv;
  }
}

function resolveCargoBin() {
  const cargoHomeBin = path.join(os.homedir(), '.cargo', 'bin');
  const candidate = path.join(cargoHomeBin, process.platform === 'win32' ? 'cargo.exe' : 'cargo');
  const baseEnv = fs.existsSync(candidate)
    ? {
        ...process.env,
        PATH: `${cargoHomeBin}${path.delimiter}${process.env.PATH || ''}`,
      }
    : { ...process.env };

  return {
    cargoCmd: fs.existsSync(candidate) ? candidate : 'cargo',
    env: process.platform === 'win32' ? resolveMsvcEnv(baseEnv) : baseEnv,
  };
}

function stageFrontendAssets() {
  fs.rmSync(stagingDir, { recursive: true, force: true });
  fs.mkdirSync(stagingDir, { recursive: true });

  const entries = fs.readdirSync(root, { withFileTypes: true });
  const htmlFiles = entries
    .filter((e) => e.isFile() && e.name.toLowerCase().endsWith('.html'))
    .map((e) => e.name)
    .sort();

  for (const name of htmlFiles) {
    fs.copyFileSync(path.join(root, name), path.join(stagingDir, name));
  }

  const cssFiles = entries
    .filter((e) => e.isFile() && e.name.toLowerCase().endsWith('.css'))
    .map((e) => e.name)
    .sort();

  for (const name of cssFiles) {
    fs.copyFileSync(path.join(root, name), path.join(stagingDir, name));
  }

  for (const lib of LOCAL_JS_LIBS) {
    const src = path.join(root, lib);
    if (!fs.existsSync(src)) {
      throw new Error(`Required offline JS library missing: ${src}`);
    }
    fs.copyFileSync(src, path.join(stagingDir, lib));
  }

  console.log(`  Staged ${htmlFiles.length} HTML pages, ${cssFiles.length} CSS files, and ${LOCAL_JS_LIBS.length} JS libraries into dist/`);
}

function cleanAppFolderPreservingUserJson(appFolder) {
  fs.mkdirSync(appFolder, { recursive: true });
  for (const entry of fs.readdirSync(appFolder)) {
    if (entry.toLowerCase().endsWith('.json')) continue;
    const fullPath = path.join(appFolder, entry);
    try {
      fs.rmSync(fullPath, { recursive: true, force: true });
    } catch (e) {
      console.warn(`Warning: could not remove ${entry}: ${e.message}`);
    }
  }
}

function copyExecutableSafely(srcExe, destExe) {
  fs.mkdirSync(path.dirname(destExe), { recursive: true });
  try {
    fs.copyFileSync(srcExe, destExe);
  } catch {
    const oldExe = `${destExe}.old.${Date.now()}`;
    fs.renameSync(destExe, oldExe);
    fs.copyFileSync(srcExe, destExe);
    try {
      fs.rmSync(oldExe, { force: true });
    } catch {
      // Old executable may still be running; cleaned up on next build
    }
  }
}

async function build() {
  // 1. Stage offline HTML/JS assets into dist/ for embedding by tauri-build
  log('1/3: Staging offline HTML/JS assets into dist/');
  stageFrontendAssets();

  // 2. Compile Rust Tauri v2 release binary (with custom-protocol so dist/ is embedded in the exe)
  log('2/3: Compiling Tauri v2 Rust release executable (src-tauri, custom-protocol)');
  const { cargoCmd, env } = resolveCargoBin();
  execFileSync(
    cargoCmd,
    [
      'build',
      '--release',
      '--features',
      'custom-protocol',
      '--manifest-path',
      path.join(tauriDir, 'Cargo.toml'),
    ],
    {
      cwd: root,
      env,
      stdio: 'inherit',
    },
  );

  const candidateExes = [
    path.join(tauriDir, 'target', 'release', 'PMBOK_Manager.exe'),
    path.join(tauriDir, 'target', 'release', 'pmbok-manager.exe'),
  ];
  const builtExe = candidateExes.find((p) => fs.existsSync(p));
  if (!builtExe) {
    throw new Error(`Expected built executable not found in: ${path.join(tauriDir, 'target', 'release')}`);
  }

  // 3. Stage outputs into release/ and clean temporary dist/ folder
  log('3/3: Packaging Tauri v2 native executable into release/');
  fs.mkdirSync(releaseDir, { recursive: true });
  cleanAppFolderPreservingUserJson(appFolderDir);

  const folderExe = path.join(appFolderDir, EXE_NAME);
  copyExecutableSafely(builtExe, folderExe);

  const sizeMb = (fs.statSync(folderExe).size / 1024 / 1024).toFixed(2);
  console.log(
    `\n\x1b[32m✔ Tauri v2 folder app created (zero-extraction, user JSON preserved): ${folderExe} (${sizeMb} MB)\x1b[0m`,
  );

  if (!folderOnly) {
    const standaloneExe = path.join(releaseDir, EXE_NAME);
    copyExecutableSafely(builtExe, standaloneExe);
    console.log(
      `\x1b[32m✔ Tauri v2 standalone single executable created: ${standaloneExe} (${sizeMb} MB)\x1b[0m`,
    );
  }

  // Clean temporary staging dist/ directory after embedding into binary
  fs.rmSync(stagingDir, { recursive: true, force: true });
  console.log('  Removed temporary dist/ staging folder.');
}

build().catch((err) => {
  console.error('\n\x1b[31m[ERROR] Tauri v2 desktop build failed:\x1b[0m', err);
  process.exit(1);
});
