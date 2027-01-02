// Runs every check in one go. From the repository root:
//
//   node verify.mjs            everything, including the production build
//   node verify.mjs --quick    skips the production build, the pictures and the C# parts
//   node verify.mjs --rehearse everything, plus real updates between practice copies (about five minutes more)
//   node verify.mjs --no-window    for machines without a screen or graphics driver
//
// It stops at the first failure. A check that can't run here is reported as skipped, never as passed.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const rust = path.join(root, 'rust');
const flag = name => process.argv.includes(`--${name}`);
const quick = flag('quick');
const exe = process.platform === 'win32' ? '.exe' : '';
const results = [];

class Skip extends Error {}
const skip = why => {
  throw new Skip(why);
};
// Asks Cargo, because its own settings can move the folder, and an old program left in the usual place mustn't be tested instead.
const target = () =>
  JSON.parse(
    execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'], { cwd: rust, maxBuffer: 1e8 }).toString(),
  ).target_directory;
const has = (program, args = ['--version']) => spawnSync(program, args, { stdio: 'ignore' }).status === 0;

function run(program, args, cwd = root) {
  const done = spawnSync(program, args, { cwd, stdio: 'inherit' });
  if (done.error) throw done.error;
  if (done.status !== 0) throw new Error(`${program} ${args.join(' ')} ended with ${done.status ?? done.signal}`);
}

function step(name, job) {
  console.log(`\n== ${name}`);
  const start = Date.now();
  const seconds = () => `${((Date.now() - start) / 1000).toFixed(0)} s`;
  try {
    job();
    results.push(`  ok       ${name} (${seconds()})`);
  } catch (e) {
    if (e instanceof Skip) {
      console.log(`skipped: ${e.message}`);
      results.push(`  SKIPPED  ${name}: ${e.message}`);
      return;
    }
    results.push(`  FAILED   ${name}: ${e.message}`);
    finish(1);
  }
}

function finish(code) {
  console.log(`\n${results.join('\n')}\n\n${code ? 'Not ready.' : 'All checks that ran here passed.'}`);
  process.exit(code);
}

// Tracked files, plus new ones Git doesn't ignore, so a secret is caught before it's committed.
const files = () =>
  execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], { cwd: root })
    .toString()
    .split('\0')
    .filter(f => f && fs.existsSync(path.join(root, f)));

step('No secrets or personal files', () => {
  const never =
    /(^|\/)(\.env(\.(?!example$)[^/]*)?|settings(-new|-before)?\.json(\.bad)?|greenant backup[^/]*\.json|errors\.log|battery-history\.csv|[^/]*\.(protected|pem|pfx|p12|sqlite3?|db))$/i;
  const secrets = [
    /AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_\w{30,}|sk-[A-Za-z0-9_-]{20,}|xox[abpr]-[\w-]{10,}/,
    /-----BEGIN [A-Z ]*PRIVATE KEY-----/,
    /300506032b6570042204/i, // the update signing key, as hexadecimal
    /"about":\s*"GreenAnt update key/, // its encrypted backup
    /[A-Za-z]:[\\/]+Users[\\/]+(?!you\b|me\b|Public\b)[^\\/\s"'`<>|]+/i, // someone's own folder
    /(?<![\w.~}])\/(home|Users)\/(?!you\b|me\b|runner\b)[a-z][\w.-]{2,}/,
  ];
  const bad = [];
  for (const f of files()) {
    if (never.test(f)) bad.push(`${f} should never be committed`);
    const data = fs.readFileSync(path.join(root, f));
    if (data.length > 2_000_000 || data.includes(0)) {
      if (!/\.(png|ico|icns|jpg|webp)$/i.test(f)) bad.push(`${f} couldn't be read as text, so it couldn't be checked`);
      continue;
    }
    data
      .toString()
      .split('\n')
      .forEach((line, i) => {
        if (secrets.some(s => s.test(line)) && f !== 'verify.mjs') bad.push(`${f}:${i + 1} looks like a secret or a personal path`); // never printed
      });
  }
  if (bad.length) throw new Error(bad.join('\n           '));
});

step('Documents point at files that exist', () => {
  const bad = [];
  const pages = files().filter(f => f.endsWith('.md'));
  const known = /^(rust|core|cli|src|shared|fanservice|tests[a-z-]*|docs|\.github)\//;
  for (const page of pages) {
    const text = fs.readFileSync(path.join(root, page), 'utf8').replace(/^```[\s\S]*?^```/gm, '');
    for (const [, to] of text.matchAll(/\]\((?!https?:|#|mailto:)([^)#\s]+)/g))
      if (!fs.existsSync(path.join(root, path.dirname(page), to))) bad.push(`${page} links to ${to}`);
    for (const [, name] of text.matchAll(/`([\w./-]+)`/g))
      if (
        (known.test(name) || /^[\w-]+\.(ps1|mjs|md)$/.test(name)) &&
        !name.startsWith('rust/target') &&
        !fs.existsSync(path.join(root, name))
      )
        bad.push(`${page} mentions ${name}`);
  }
  if (bad.length) throw new Error(bad.join('\n           '));
});

step('Only the updater can go online', () => {
  if (!has('pwsh')) skip('needs PowerShell 7 (pwsh)');
  run('pwsh', ['-NoProfile', '-File', 'check-privacy.ps1']);
});

step('Lint and types', () => {
  run('cargo', ['clippy', '--workspace', '--all-targets', '--locked', '--keep-going'], rust);
  run('cargo', ['clippy', '-p', 'greenant', '--locked', '--features', 'rehearsal'], rust);
});

step('Tests', () => run('cargo', ['test', '--workspace', '--locked'], rust));

step('Known security problems in dependencies', () => {
  if (!has('cargo', ['audit', '--version'])) skip('needs: cargo install cargo-audit --locked');
  run('cargo', ['audit'], rust);
});

step('Windows service and older C# app', () => {
  if (quick) skip('--quick');
  if (process.platform !== 'win32') skip('Windows only');
  if (!has('dotnet')) skip('needs the .NET 10 SDK');
  run('dotnet', ['build', 'fanservice', '-c', 'Release', '-v', 'q']);
  for (const tests of ['tests-service', 'tests', 'tests-core']) run('dotnet', ['run', '--project', tests, '-c', 'Release']);
});

step('Production build', () => {
  if (quick) skip('--quick');
  run('cargo', ['build', '--release', '--locked', '-p', 'greenant'], rust);
  const app = path.join(target(), 'release', `greenant${exe}`);
  const version = /^version = "(.+)"$/m.exec(fs.readFileSync(path.join(rust, 'Cargo.toml'), 'utf8'))[1];
  const says = execFileSync(app, ['--version']).toString().trim();
  if (says !== `GreenAnt ${version}`) throw new Error(`the program says "${says}", but the code is ${version}`);
  if (fs.readFileSync(app).includes('GREENANT_REHEARSAL')) throw new Error('the practice updater is in the production build');
  console.log(says);
});

step('The window opens, with a pretend computer', () => {
  if (quick) skip('--quick');
  if (flag('no-window')) skip('--no-window');
  if (process.platform === 'linux' && !process.env.DISPLAY && !process.env.WAYLAND_DISPLAY) skip('no screen here');
  const at = fs.mkdtempSync(path.join(os.tmpdir(), 'greenant-verify-'));
  try {
    for (const page of ['0', '10']) {
      const picture = path.join(at, `${page}.png`);
      run(path.join(target(), 'release', `greenant${exe}`), ['--demo', '--page', page, '--screenshot', picture]);
      if (!fs.existsSync(picture) || fs.statSync(picture).size < 20_000) throw new Error(`page ${page} wasn't drawn`);
    }
  } finally {
    fs.rmSync(at, { recursive: true, force: true }); // made just above
  }
});

step('Real updates between practice copies', () => {
  if (!flag('rehearse')) skip('add --rehearse to include it');
  const at = fs.mkdtempSync(path.join(os.tmpdir(), 'greenant-rehearsal-'));
  try {
    run('node', ['update/rehearse.mjs', 'build', at], rust);
    run('node', ['update/rehearse.mjs', 'run', at], rust);
  } finally {
    fs.rmSync(at, { recursive: true, force: true, maxRetries: 5 });
  }
});

finish(0);
