// Practises real updates on this computer, with a practice server and a practice key made for this run only.
// It builds three versions, then checks: a good update, a second one after it, a broken one that must go back, and a fake one that must be refused.
// Use: node update/rehearse.mjs build|run WORKFOLDER [old|good|next|broken, to build just one]   (from the rust folder)
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
const [what, work, only] = process.argv.slice(2),
  here = process.cwd(),
  win = process.platform === 'win32',
  mac = process.platform === 'darwin',
  sys = win ? 'windows' : mac ? 'mac' : 'linux';
const at = (...p) => path.join(work, ...p),
  exe = win ? '.exe' : '';
const V = { old: '0.5.101-beta', good: '0.5.102-beta', next: '0.5.103-beta', broken: '0.5.104-beta' },
  name = sys === 'linux' ? 'GreenAnt-linux.tar.gz' : `GreenAnt-${sys}.zip`;
const sleep = ms => new Promise(r => setTimeout(r, ms));
const inner = win ? 'GreenAnt/GreenAnt.exe' : mac ? 'GreenAnt.app/Contents/MacOS/greenant' : 'greenant/greenant';
if (what === 'build') {
  fs.mkdirSync(at('src'), { recursive: true });
  fs.cpSync(here, at('src'), { recursive: true, filter: p => !/[\\/]target([\\/]|$)/.test(p) });
  for (const n of ['LICENSE', 'PRIVACY.md']) fs.copyFileSync(path.join(here, '..', n), at(n));
  const toml = at('src', 'Cargo.toml'),
    first = fs.readFileSync(toml, 'utf8');
  for (const [k, v] of Object.entries(V).filter(([k]) => !only || k === only)) {
    fs.writeFileSync(toml, first.replace(/^version = ".*"$/m, `version = "${v}"`));
    const env = { ...process.env, CARGO_TARGET_DIR: at('target') };
    delete env.GREENANT_REHEARSAL_BROKEN;
    if (k === 'broken') env.GREENANT_REHEARSAL_BROKEN = '1';
    execFileSync('cargo', ['build', '-q', '-p', 'greenant', '--features', 'rehearsal'], { cwd: at('src'), env, stdio: 'inherit' });
    const d = at('pack', k);
    fs.mkdirSync(path.dirname(path.join(d, inner)), { recursive: true });
    fs.copyFileSync(at('target', 'debug', 'greenant' + exe), path.join(d, inner));
    if (mac) {
      const c = path.join(d, 'GreenAnt.app/Contents');
      fs.writeFileSync(
        path.join(c, 'Info.plist'),
        fs.readFileSync(path.join(here, 'app/mac/Info.plist'), 'utf8').replaceAll('VERSION', v.split('-')[0]),
      );
      execFileSync('codesign', ['--force', '--options', 'runtime', '--sign', '-', path.join(d, 'GreenAnt.app')]);
    }
    const top = inner.split('/')[0];
    if (win) execFileSync(path.join(process.env.SystemRoot, 'System32/tar.exe'), ['-a', '-cf', name, top], { cwd: d });
    else if (mac) execFileSync('ditto', ['-c', '-k', '--keepParent', top, name], { cwd: d });
    else execFileSync('tar', ['czf', name, top], { cwd: d });
    console.log('built', v);
  }
  execFileSync('cargo', ['build', '-q', '-p', 'greenant-update', '--example', 'sign'], {
    cwd: here,
    env: { ...process.env, CARGO_TARGET_DIR: at('target') },
    stdio: 'inherit',
  });
} else {
  const sign = (args, input) =>
    execFileSync(at('target', 'debug', 'examples', 'sign' + exe), args, { input })
      .toString()
      .trim();
  const [secret, open] = sign(['new']).split(/\r?\n/),
    [fakeSecret] = sign(['new']).split(/\r?\n/);
  let offer = 'good',
    key = secret,
    swap = false,
    cut = false,
    served = [];
  const srv = http.createServer((q, r) => {
    served.push(q.url + (q.headers.range ? ` ${q.headers.range}` : ''));
    const data = fs.readFileSync(at('pack', offer, name));
    if (q.url === '/latest.json') {
      const f = at('list.json');
      fs.writeFileSync(
        f,
        JSON.stringify({
          version: V[offer],
          released: '2027-01-02',
          kind: 'feature',
          summary: 'Practice.',
          notes: ['Practice'],
          files: { [sys]: { name, size: data.length, sha256: createHash('sha256').update(data).digest('hex') } },
          history: [],
        }),
      );
      return r.end(sign(['list', f], key + '\n') + '\n');
    }
    if (q.url !== `/v${V[offer]}/${name}`) {
      r.statusCode = 404;
      return r.end();
    }
    if (swap) data[data.length >> 1] ^= 1;
    const m = /bytes=(\d+)-/.exec(q.headers.range || ''),
      from = m ? +m[1] : 0;
    r.writeHead(m ? 206 : 200, {
      'Content-Length': data.length - from,
      ...(m && { 'Content-Range': `bytes ${from}-${data.length - 1}/${data.length}` }),
    });
    if (cut) {
      cut = false;
      r.write(data.subarray(0, data.length >> 1));
      return setTimeout(() => r.destroy(), 300);
    }
    r.end(data.subarray(from));
  });
  await new Promise(r => srv.listen(0, '127.0.0.1', r));
  const env = { ...process.env, GREENANT_REHEARSAL: `http://127.0.0.1:${srv.address().port}/`, GREENANT_REHEARSAL_KEY: open };
  const home = at('install');
  fs.rmSync(home, { recursive: true, force: true });
  fs.cpSync(at('pack', 'old', inner.split('/')[0]), mac ? path.join(home, 'GreenAnt.app') : home, { recursive: true });
  const app = path.join(home, mac ? inner : path.basename(inner)),
    data = mac ? path.join(path.dirname(app), 'data') : path.join(home, 'data');
  // A Mac app keeps its settings outside itself, so point it at a practice home folder.
  const conf = win ? data : mac ? at('home', 'Library/Application Support/GreenAnt') : at('home', '.config/GreenAnt');
  fs.rmSync(at('home'), { recursive: true, force: true });
  fs.mkdirSync(conf, { recursive: true });
  if (!win) {
    env.HOME = at('home');
    delete env.XDG_CONFIG_HOME;
  }
  const file = path.join(conf, 'settings.json'),
    settings = () => JSON.parse(fs.readFileSync(file, 'utf8'));
  fs.writeFileSync(
    file,
    JSON.stringify({
      AcceptedRisk: true,
      AskedControl: true,
      Welcomed: true,
      AutoSaver: false,
      FollowButton: false,
      HeatAlerts: false,
      ChargeReminder: false,
      BatteryBrightness: 63,
      Games: [{ Name: 'Kept', Exe: 'Kept' }],
      UpdateHours: 24,
      UpdateDownload: true,
    }),
  );
  const version = () => {
    try {
      return execFileSync(app, ['--version']).toString().trim().split(' ')[1];
    } catch {
      return 'moving';
    }
  };
  const until = async (f, s) => {
    const t = Date.now();
    while (Date.now() - t < s * 1000) {
      if (await f()) return true;
      await sleep(250);
    }
    return false;
  };
  // Only ever stops programs running from the practice folder.
  const running = () => {
    if (win)
      return execFileSync('powershell', [
        '-NoProfile',
        '-Command',
        `Get-Process greenant -EA SilentlyContinue | Where-Object { $_.Path -like '${home.replaceAll('/', '\\')}\\*' } | ForEach-Object Id`,
      ])
        .toString()
        .trim()
        .split(/\s+/)
        .filter(Boolean)
        .map(Number);
    try {
      return execFileSync('pgrep', ['-f', home]).toString().trim().split('\n').map(Number);
    } catch {
      return [];
    }
  };
  const stop = async () => {
    for (const p of running())
      try {
        process.kill(p);
      } catch {}
    await until(() => running().length === 0, 10);
  };
  const outcomes = [];
  const go = () => {
    const s = settings();
    s.UpdateChecked = 0;
    s.UpdateTried = 0;
    fs.writeFileSync(file, JSON.stringify(s));
    served = [];
    spawn(app, [], { env, stdio: 'ignore', detached: true }).unref();
  };
  let bad = 0;
  const check = (ok, t) => {
    console.log(ok ? '  ok  ' : '  BAD ', t);
    if (!ok) bad++;
  };
  const kept = () => {
    const s = settings();
    return s.BatteryBrightness === 63 && s.Games?.[0]?.Name === 'Kept';
  };
  const healthy = path.join(conf, 'updates', 'healthy'),
    says = () => {
      try {
        return fs.readFileSync(healthy, 'utf8').trim();
      } catch {
        return '';
      }
    };
  try {
    check(version() === V.old, `starts at ${V.old}`);
    offer = 'good';
    cut = true;
    go();
    check(await until(() => served.some(s => s.endsWith(name)), 20), 'found and began downloading by itself');
    await sleep(1500);
    check(version() === V.old, 'a cut-off download changes nothing');
    await stop();
    go();
    check(await until(() => says() === V.good, 60), `updated to ${V.good} and it says it works`);
    check(
      served.some(s => s.includes('bytes=')),
      'the download carried on from where it stopped',
    );
    check(version() === V.good && running().length > 0, 'the new version is in place and open again');
    check(kept(), 'settings kept');
    await sleep(1500);
    await stop();
    offer = 'next';
    go();
    check(await until(() => says() === V.next, 60), `updated again, to ${V.next}`);
    check(version() === V.next && kept(), 'in place, settings kept');
    await sleep(1500);
    await stop();
    offer = 'broken';
    go();
    check(await until(() => served.some(s => s.endsWith(name)), 20), `downloaded ${V.broken}, which can't start`);
    const ran = path.join(conf, 'broken-ran');
    check(await until(() => fs.existsSync(ran), 60), 'the broken version was put in place and tried');
    check(await until(() => version() === V.next && running().length > 0, 60), `went back to ${V.next} and opened it`);
    check(kept(), 'settings kept');
    const settled = settings().UpdateSeen;
    check(settled === V.broken || settled === V.next, 'remembers what it has seen');
    await sleep(1500);
    await stop();
    offer = 'broken';
    swap = true;
    fs.rmSync(path.join(conf, 'updates'), { recursive: true, force: true });
    go();
    check(await until(() => served.some(s => s.endsWith(name)), 20), 'offered a tampered download');
    await sleep(3000);
    check(version() === V.next && !fs.readdirSync(path.join(conf, 'updates')).some(f => f.endsWith(name)), 'refused it, and deleted it');
    await stop();
    swap = false;
    key = fakeSecret;
    go();
    check(await until(() => served.length > 0, 20), 'offered a list signed by someone else');
    await sleep(2500);
    check(served.length === 1 && version() === V.next, 'refused it, and downloaded nothing');
    await stop();
    key = secret;
    offer = 'good';
    go();
    check(await until(() => served.length > 0, 20), 'offered an older version');
    await sleep(2500);
    check(served.length === 1 && version() === V.next, 'refused to go backwards');
    await stop();
  } finally {
    await stop();
    srv.close();
  }
  console.log(bad ? `${bad} problems` : 'All good.');
  process.exit(bad ? 1 : 0);
}
