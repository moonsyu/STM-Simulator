// Replays a recorded trace on the signal lines of a module (`Signals`, `Line`, `UartReceiver`, `decodeUart`) and
// answers what each step gave and a digest of the state after it. The traces of
// tests/fixtures/moved-emu/signals-*.json were recorded with src/emu/stm32f446/signals.js as it was before its lines,
// noise and decoders moved to Rust (feature 62 stage 5 ③); signals-moved.test.js replays them on the module of today.
import { createHash } from 'node:crypto';

const digest = value => createHash('sha1').update(JSON.stringify(value)).digest('hex').slice(0, 16);

/** Runs `ops` on new signals of module `M` and answers [[result, state digest], …]. */
export function replaySignals(M, ops) {
  const events = [], log = [], receivers = [];
  const scheduler = { atUs(t, fn) { const e = { t, fn, dead: false, cancel() { e.dead = true; } }; events.push(e); return e; } };
  const sig = new M.Signals({}, () => 0);
  const fire = until => { let fired = 0; for (let guard = 0; guard < 10000; guard++) { const e = events.filter(x => !x.dead && x.t <= until).sort((a, b) => a.t - b.t)[0]; if (!e) break; e.dead = true; e.fn(); fired++; } events.splice(0, events.length, ...events.filter(x => !x.dead)); return fired; };
  const state = () => {
    const lines = {};
    for (const [name, l] of sig.lines) lines[name] = [l.edges, l.end, l.dropped, l.idle, l.protocol, l.uart ?? null, l.limit];
    return { lines, stats: { ...sig.stats }, noise: sig.noise(), channels: sig.channels(), log: log.splice(0), pending: events.filter(e => !e.dead).length, rx: receivers.map(r => [r.scanFrom, !!r.pending, !!r.idleEvent]), recording: [...sig.recording] };
  };
  return ops.map((op, step) => {
    let result;
    try {
      const [kind, a, b, c, d, e] = op;
      if (kind === 'push') result = sig.line(a, d).push(b, c);
      else if (kind === 'frame') { const l = sig.line(a); let at = Math.max(b, l.end); result = []; for (let i = 0; i < e; i++) { at = sig.uartFrame(l, at, (c + i * 37) & 511, d); result.push(at); } }
      else if (kind === 'drive') result = sig.drive(sig.line(a), b, c, { noisy: d });
      else if (kind === 'i2c') {
        const scl = sig.line('PB6'), sda = sig.line('PB7'), sck = sig.line('PA5', 0), mosi = sig.line('PA7'), T = c; let at = Math.max(b, scl.end, sda.end, sck.end, mosi.end);
        sda.push(at, 0); scl.push(at + T / 2, 0); at += T;
        for (const byte of a) for (let i = 7; i >= -1; i--) { const level = i < 0 ? d : (byte >> i) & 1; sda.push(at, level); mosi.push(at, level); scl.push(at + T / 4, 1); sck.push(at + T / 4, 1); scl.push(at + 3 * T / 4, 0); sck.push(at + 3 * T / 4, 0); at += T; }
        sda.push(at, 0); scl.push(at + T / 4, 1); sda.push(at + T / 2, 1); scl.end = sda.end = sck.end = mosi.end = at + T;
        sig.channel('I2C1', 'I2C1', 'i2c', [{ id: 'PB7', label: 'SDA', role: 'sda' }, { id: 'PB6', label: 'SCL', role: 'scl' }]);
        sig.channel('SPI1', 'SPI1', 'spi', [{ id: 'PA5', label: 'SCK', role: 'sck' }, { id: 'PA7', label: 'MOSI', role: 'mosi' }, { id: e.miso ? 'PA6' : null, label: 'MISO', role: 'miso' }, { id: e.nss ? 'PA4' : null, label: 'NSS', role: 'nss' }], e.opts);
        result = at;
      } else if (kind === 'query') { const l = sig.line(a); result = [l.levelAt(b), l.nextEdgeAfter(b), l.samples(b, b + 2500), l.samples(), sig.samples(a, b, b + 4000, 7)]; }
      else if (kind === 'noise') result = sig.setNoise(a);
      else if (kind === 'rand') result = [sig.random(), sig.flip(), sig.glitch(), sig.jitter(), sig.active];
      else if (kind === 'cut') { for (const l of sig.lines.values()) { l.edges = l.edges.filter(x => x[0] <= a); l.end = Math.min(l.end, a); } result = 0; }
      else if (kind === 'gpio') { sig.record(a); sig.gpio(a[0], b, c); sig.gpio('PC13', b, c); result = sig.decode('gpio:' + a[0]); }
      else if (kind === 'decode') { if (a.startsWith('u:')) sig.channel(a, a.slice(2), 'uart', [{ id: a.slice(2), label: a.slice(2), role: 'tx' }]); if (a === 'SYNC') sig.channel('SYNC', 'sync', 'usart-sync', [{ id: 'PA5', label: 'CK', role: 'ck' }, { id: 'PA7', label: 'TX', role: 'tx' }, { id: 'PA6', label: 'RX', role: 'rx' }], c); result = [sig.decode(a, b), a.startsWith('u:') ? M.decodeUart(sig.line(a.slice(2)), { baud: d }) : null]; }
      else if (kind === 'rx') {
        // A receiver on some lines; with frames (`d`) they are sent on the first line and decoded at once.
        if (receivers.length >= 4) receivers.shift().dispose();
        const tag = 'rx' + step, r = new M.UartReceiver(sig, scheduler, { sources: () => a.map(n => sig.lines.get(n)).filter(Boolean), config: () => b, onFrame: (f, edge) => log.push([tag, 'frame', edge, f]), ...(c ? { onIdle: () => log.push([tag, 'idle']) } : {}) });
        receivers.push(r);
        if (!d) { r.start(e); result = 0; }
        else { const l = sig.line(a[0]); let at = Math.max(e, l.end); r.start(at); for (let i = 0; i < d.count; i++) at = sig.uartFrame(l, at + d.gap, (d.value + 31 * i) & 511, b); result = [at, fire(at + 4e7 / b.baud)]; }
      } else if (kind === 'limit') { const l = new M.Line('x', a, b); for (let i = 0; i < c; i++) l.push(d + i, i & 1); result = [l.edges, l.dropped, l.levelAt(d - 5), l.levelAt(d + c), l.nextEdgeAfter(d + 3), l.end]; }
      else result = fire(a);
    } catch (error) { result = 'throw:' + (error?.constructor?.name ?? error); }
    // A long answer (samples, decoded frames) is kept as its digest.
    const answer = result ?? null;
    return [JSON.stringify(answer).length > 160 ? { sha: digest(answer) } : answer, digest(state())];
  });
}
