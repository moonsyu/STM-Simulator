// ELF32 little-endian reader: segments, sections, symbols and DWARF .debug_line (v2–v5). The file is read on the
// Rust side (rust/stm-core/src/emu/elf.rs; feature 62 stage 5) and answered as tables; this file lays the byte
// ranges over the file it was given and looks addresses and lines up in the tables.
import { rustBytes, rustFn, rustPure } from '../rust-core.js';

const PT_LOAD = 1;
const SHT_NOBITS = 8;

function toBytes(input) {
  if (input instanceof Uint8Array) return input;
  if (input instanceof ArrayBuffer) return new Uint8Array(input);
  if (ArrayBuffer.isView(input)) return new Uint8Array(input.buffer, input.byteOffset, input.byteLength);
  throw new TypeError('parseElf: ArrayBuffer 또는 Uint8Array가 필요합니다');
}

const normalized = rustPure('elf_normalize_path');
export function normalizePath(p) { return p ? normalized(String(p)) : ''; }
/** File names compared: the whole path, a path suffix, then the base name. */
export function fileMatches(candidate, query) { return rustFn('elf_file_matches', candidate ? String(candidate) : '', query ? String(query) : ''); }

// A number the Rust side could not send as JSON (a line of a broken table) comes as null.
const number = (v) => (v === null ? NaN : v);

function lineTableOf(table) {
  const names = table.names;
  const rows = table.rows.map(([address, name, line, column, isStmt, end, seq]) => ({ address, file: names[name], line: number(line), column: number(column), isStmt, end, seq }));
  const ranges = table.ranges.map(([start, end, name, line, column, isStmt]) => ({ start, end, file: names[name], line: number(line), column: number(column), isStmt }));
  const entries = table.entries.map(([address, name, line]) => ({ address, file: names[name], line: number(line), name }));

  function addrToLine(addr) {
    addr >>>= 0;
    let lo = 0, hi = ranges.length - 1, best = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (ranges[mid].start <= addr) { best = mid; lo = mid + 1; } else hi = mid - 1;
    }
    if (best < 0) return null;
    const rg = ranges[best];
    if (addr >= rg.end || rg.line === 0) return null;
    return { file: rg.file, line: rg.line, column: rg.column, address: rg.start, end: rg.end, isStmt: rg.isStmt };
  }

  // Which of the table's file names a query matches, asked of the Rust side once for each query.
  const matching = new Map();
  const matches = (file) => {
    const key = file ? String(file) : '';
    if (!matching.has(key)) matching.set(key, rustFn('elf_files_matching', names, key));
    return matching.get(key);
  };
  function lineToAddrs(file, line) {
    const hit = matches(file), out = new Set();
    for (const e of entries) if (e.line === line && hit[e.name]) out.add(e.address);
    return [...out].sort((a, b) => a - b);
  }

  function resolveBreakpoint(file, line, maxForward = 50) {
    for (let l = line; l <= line + maxForward; l++) {
      const addrs = lineToAddrs(file, l);
      if (addrs.length) return { line: l, addrs };
    }
    return null;
  }

  const result = { rows, files: table.files, ranges, entries: entries.map(({ address, file, line }) => ({ address, file, line })), addrToLine, lineToAddrs, resolveBreakpoint };
  if (table.error !== undefined) result.error = table.error;
  return result;
}

export function parseElf(input) {
  const bytes = toBytes(input);
  const parsed = rustBytes(0, bytes);
  const header = parsed.header;
  const segments = parsed.segments.map((seg) => ({ ...seg, data: bytes.subarray(seg.offset, seg.offset + seg.filesz) }));
  const sections = parsed.sections.map((s) => ({ ...s, data: s.type === SHT_NOBITS ? new Uint8Array(0) : bytes.subarray(s.offset, s.offset + s.size) }));
  const sectionByName = (name) => sections.find((s) => s.name === name) || null;
  const symbols = parsed.symbols.map(([name, value, size, type, bind, shndx]) => ({ name, value, size, type, bind, shndx }));
  const funcs = parsed.functions.map(([symbol, start, end]) => ({ name: symbols[symbol].name, start, end, sym: symbols[symbol] }));
  const symbolByName = new Map(parsed.byName.map((i) => [symbols[i].name, symbols[i]]));
  const lineTable = lineTableOf(parsed.lineTable);
  // A table that could not be read has no rows and answers nothing.
  if (lineTable.error !== undefined || parsed.lineTable.none) { delete lineTable.ranges; delete lineTable.entries; }

  function functionAt(addr) {
    addr >>>= 0;
    let lo = 0, hi = funcs.length - 1, best = null;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (funcs[mid].start <= addr) { best = mid; lo = mid + 1; } else hi = mid - 1;
    }
    for (let i = best; i !== null && i >= 0 && i > best - 4; i--) {
      const f = funcs[i];
      if (addr >= f.start && addr < f.end) return f;
    }
    return null;
  }

  return {
    header,
    entry: header.entry,
    segments,
    loadSegments: segments.filter((s) => s.type === PT_LOAD),
    sections,
    sectionByName,
    symbols,
    functions: funcs,
    lineTable,
    findSymbol(name) { return symbolByName.get(name) || null; },
    functionAt,
    symbolize(addr) {
      const f = functionAt(addr);
      if (!f) return null;
      const off = (addr >>> 0) - f.start;
      return { name: f.name, offset: off, text: off ? `${f.name}+0x${off.toString(16)}` : f.name };
    },
  };
}
