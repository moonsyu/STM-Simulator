// Replays a recorded trace on a scheduler (feature 62 stage 5 ③: the order of the events moved to Rust). An event
// that fires may ask for more events and cancel an earlier one, by rules of its number alone, so the same trace
// gives the same story on any scheduler that keeps the order. Ops: a (an event at a cycle), c (cancel the i-th
// event), n (the next cycle), r (run to a cycle), x (clear).
export function replay(Scheduler, ops) {
  const s = new Scheduler(), events = [], log = [];
  const schedule = (cycle, depth) => { const n = events.length; events.push(s.at(cycle, at => { log.push([n, at]); if (depth < 3 && (n * 7 + depth) % 3 === 0) schedule(at + (n % 5) * 3, depth + 1); if ((n + depth) % 11 === 0 && events[n >> 1]) events[n >> 1].cancel(); })); return n; };
  return ops.map(op => {
    let result;
    if (op[0] === 'a') result = schedule(op[1] ?? Infinity, 0);
    else if (op[0] === 'c') { const e = events[op[1] % (events.length || 1)]; if (e) { e.cancel(); result = [e.cancelled, e.at]; } else result = null; }
    else if (op[0] === 'n') result = s.next();
    else if (op[0] === 'r') result = s.run(op[1]);
    else { s.clear(); result = 0; }
    return JSON.parse(JSON.stringify([result, s.size, s.next(), s.size, log.splice(0)]));
  });
}
