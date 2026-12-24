// `node scripts/start.mjs sync|dev|start`: brings the leaderboard's sources in, then starts the engine that runs the
// benchmarks (`../leaderboard/engine.py`) together with the web app. Both listen to this computer only.

import { spawn, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, parse } from 'node:path';
import { fileURLToPath } from 'node:url';

const web = fileURLToPath(new URL('..', import.meta.url));
// The data folder's own Python, with uv and pyarrow in it, when it was set up (catalog.DATA_HOME).
const tools = join(parse(web).root, 'sid-bench', 'tools', 'Scripts', 'python.exe');
const python = process.env.PYTHON || (process.platform === 'win32' ? (existsSync(tools) ? tools : 'python') : 'python3');
const mode = process.argv[2] || 'dev';

const synced = spawnSync(python, ['scripts/sync.py'], { cwd: web, stdio: 'inherit' });
if (synced.status !== 0) process.exit(synced.status ?? 1);
if (mode === 'sync') process.exit(0);

const port = process.env.PORT || '3000';
const enginePort = process.env.SID_ENGINE_PORT || '8787';
const next = createRequire(import.meta.url).resolve('next/dist/bin/next');

if (mode === 'start') {
  const built = spawnSync(process.execPath, [next, 'build'], { cwd: web, stdio: 'inherit' });
  if (built.status !== 0) process.exit(built.status ?? 1);
}

const children = [
  spawn(python, ['../leaderboard/engine.py', '--port', enginePort], { cwd: web, stdio: 'inherit' }),
  spawn(process.execPath, [next, mode, '-H', '127.0.0.1', '-p', port], {
    cwd: web,
    stdio: 'inherit',
    env: { ...process.env, NEXT_TELEMETRY_DISABLED: '1', SID_ENGINE: `http://127.0.0.1:${enginePort}` },
  }),
];

// Ctrl+C reaches both from the console, and the engine stops its runs as it ends, so it is waited for and not killed.
let asked = false;
process.on('SIGINT', () => { asked = true; });
for (const child of children) {
  child.on('exit', (code) => {
    if (!asked) for (const other of children) if (other !== child && other.exitCode === null) other.kill('SIGINT');
    process.exitCode = process.exitCode || code || 0;
  });
}
