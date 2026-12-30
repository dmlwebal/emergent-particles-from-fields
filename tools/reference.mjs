// Records readings from the browser version, for the Rust version to be compared with.
//   node tools/reference.mjs            writes rust/browser-reference.txt
// Each line: run name, time, energy, charge, electromagnetic energy, deepest dip, unevenness, lumps
import { createRequire } from 'module'; import { fileURLToPath, pathToFileURL } from 'url'; import path from 'path'; import fs from 'fs';
const here = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
// Needs puppeteer: run "npm install" here first, or set QF_MODULES to a folder that already has it.
const puppeteer = createRequire(process.env.QF_MODULES ? pathToFileURL(path.join(process.env.QF_MODULES, 'x.js')) : import.meta.url)('puppeteer');
const b = await puppeteer.launch({ headless: true, args: ['--enable-unsafe-webgpu', '--enable-gpu'], ...(process.env.CHROME ? { executablePath: process.env.CHROME } : {}) });
try {
  const p = await b.newPage(); await p.goto(pathToFileURL(path.join(here, 'index.html')).href + '?manual&n=64'); await p.waitForFunction('window.app', { timeout: 20000 });
  const lines = [];
  for (const [name, kind, o] of [['stir', 'stir', { every: 125, times: 6 }], ['fast-lump', { single: true, speed: 0.6 }, { e: 0.1, Q: 800, every: 50, times: 4 }], ['gravity', 'stir', { e: 0.1, boost: 1e30, every: 125, times: 6 }]])
    lines.push(...await p.evaluate(async (name, kind, o) => {
      const { sim, start, read, device } = app; sim.use('real'); if (o.e) sim.cfg.e = o.e; if (o.Q) sim.cfg.Q = o.Q; sim.cfg.boost = o.boost || 0; sim.cfg.T = 0; start(kind); sim.cfg.cool = 0; const out = [];
      for (let k = 0; k <= o.times; k++) {
        if (k) { sim.step(o.every, false); await device.queue.onSubmittedWorkDone(); }
        const m = await read(); let a = 0, s = 0, c = 0; for (let i = 0; i < m.grid.length; i += 12) { a += m.grid[i]; s += m.grid[i] ** 2; c++; }
        out.push([name, m.time.toFixed(4), m.E, m.Q, m.EM, m.dip, Math.sqrt(Math.max(0, s / c - (a / c) ** 2)) / Math.abs(a / c), app.lumps.length].join(' '));
      }
      return out;
    }, name, kind, o));
  fs.writeFileSync(path.join(here, 'rust', 'browser-reference.txt'), lines.join('\n') + '\n'); console.log(lines.join('\n'));
} finally { await b.close(); }
