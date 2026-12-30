// Methods of FirmwareSession: UART lines between the chip, the parts and other emulated boards.
import { rustExports as wasm } from '../rust-core.js';
import { UartReceiver } from '../emu/stm32f446/signals.js';
import { keepSerial } from '../uart-text.js';

export const serialLines={
  // ------------------------------------------------------------ serial lines
  lineSources(pin) {
    const r = this.result, out = [];
    const root = r?.uf ? r.uf.find('signal:' + pin) : null;
    for (const [name, line] of this.soc.signals.lines) {
      if (line.protocol !== 'uart' || name === pin) continue;
      let endpoint = null;
      if (/^P(?:[A-H]\d+|\d{3})$/.test(name)) endpoint = 'signal:' + name;
      else if (name.startsWith('uart:')) endpoint = `part:${name.slice(5)}:p3`;
      else if (name === 'vcp') { if (pin === 'PA3') out.push(line); continue; }
      else if (name.startsWith('peer:')) { if (line.rx === pin) out.push(line); continue; }
      if (endpoint && root && r.uf.find(endpoint) === root) out.push(line);
    }
    return out;
  },
  listeners() {
    const list = [];
    const sig = this.soc.signals;
    // ST-LINK VCP receives PA2 at the USART2 configuration (the FPB-RA6E1's J-Link OB has no virtual COM port).
    if (!this.ra) list.push(new UartReceiver(sig, this.soc, {
      sources: () => { const l = sig.lines.get('PA2'); return l ? [l] : []; },
      config: () => { const u = this.soc.usarts.USART2, b = u.baud(); return b && u.txEnabled() ? { baud: b, dataBits: u.frameBits(), parity: u.parity(), stopBits: u.stopBits() } : null; },
      // The host terminal uses the same format: the parity bit is not data (8 bits incl. parity = 7 data bits).
      onFrame: f => { const u = this.soc.usarts.USART2, v = f.value & ((1 << Math.min(8, u.frameBits() - (u.parity() === 'none' ? 0 : 1))) - 1); this.buses.vcpOutput = keepSerial((this.buses.vcpOutput || '') + String.fromCharCode(v)); this.buses.uart.baud = Math.round(this.soc.usarts.USART2.baud()); this.buses.uart.ready = true; this.buses.uart.instance = 'USART2'; },
    }));
    for (const p of this.project.components.filter(p => p.type === 'uart')) {
      list.push(new UartReceiver(sig, this.soc, {
        sources: () => { const r = this.result; if (!r?.uf || !this.buses.powered(p)) return []; const root = r.uf.find(`part:${p.id}:p4`), out = []; for (const [name, line] of sig.lines) if (line.protocol === 'uart' && /^P(?:[A-H]\d+|\d{3})$/.test(name) && r.uf.find('signal:' + name) === root) out.push(line); return out; },
        config: () => ({ baud: p.baud, dataBits: 8, parity: 'none', stopBits: 1 }),
        onFrame: f => { if (!f.framingError) this.buses.received.set(p.id, keepSerial((this.buses.received.get(p.id) || '') + String.fromCharCode(f.value & 0xff))); },
      }));
    }
    // A wireless module's RXD reads the pins on its net; what it answers goes out on a line of its own (wirelessRx).
    for (const p of this.project.components.filter(p => p.type === 'wireless')) {
      list.push(new UartReceiver(sig, this.soc, {
        sources: () => { const r = this.result; if (!r?.uf || !this.wireless.module(p).powered) return []; const root = r.uf.find(`part:${p.id}:p4`), out = []; for (const [name, line] of sig.lines) if (line.protocol === 'uart' && /^P(?:[A-H]\d+|\d{3})$/.test(name) && r.uf.find('signal:' + name) === root) out.push(line); return out; },
        config: () => ({ baud: this.wireless.module(p).uartBaud, dataBits: 8, parity: 'none', stopBits: 1 }),
        onFrame: f => { if (!f.framingError) this.wireless.transmit([{ value: f.value & 0xff, at: this.now }], this.wireless.module(p).uartBaud, id => id === p.id); },
      }));
    }
    return list;
  },
  // ------------------------------------------------------------ other emulated boards (stm32-boards.js linkFirmwareBoards)
  // `boardPeers`: [{session: () => FirmwareSession, view: name on that board -> name here}].
  same(a, b) { const r = this.result; return !!r?.uf && r.uf.find(a) === r.uf.find(b); },
  peerI2c(name, address, pins) {
    for (const peer of this.boardPeers ?? []) {
      const other = peer.session();
      for (const i2c of Object.values(other.soc.i2cs ?? {})) {
        if (!i2c.slaveListens?.(address)) continue;
        const p = i2c.pins();
        if (p.sda && p.scl && this.same(peer.view('signal:' + p.sda), 'signal:' + pins.sda) && this.same(peer.view('signal:' + p.scl), 'signal:' + pins.scl)) return i2c;
      }
    }
    return null;
  },
  peerSpi(pins) {
    for (const peer of this.boardPeers ?? []) {
      const other = peer.session();
      for (const spi of Object.values(other.soc.spis ?? {})) {
        if (!spi.slaveSelected?.()) continue;
        const p = spi.pins();
        if (p.sck && p.mosi && p.miso && this.same(peer.view('signal:' + p.sck), 'signal:' + pins.sck) && this.same(peer.view('signal:' + p.mosi), 'signal:' + pins.mosi) && this.same(peer.view('signal:' + p.miso), 'signal:' + (pins.miso || pins.mosi))) return spi;
      }
    }
    return null;
  },
  // Another emulated STM32 board (`target()`, its pins named by `view` here) has this USART listening on a net of this board's pins.
  linkPeerUart(usart, key, target, view) {
    const sig = this.soc.signals, settings = () => { const u = target().soc.usarts[usart], b = u.baud(); return b && u.rxEnabled() && u.rxPins()[0] ? { baud: b, dataBits: u.frameBits(), parity: u.parity(), stopBits: u.stopBits() } : null; };
    this.receivers.push(new UartReceiver(sig, this.soc, {
      sources: () => { const r = this.result, rx = target().soc.usarts[usart].rxPins()[0]; if (!r?.uf || !rx || !settings()) return []; const root = r.uf.find(view('signal:' + rx)), out = []; for (const [name, line] of sig.lines) if (line.protocol === 'uart' && /^P(?:[A-H]\d+|\d{3})$/.test(name) && r.uf.find('signal:' + name) === root) out.push(line); return out; },
      config: settings,
      onFrame: f => { if (!f.framingError) target().peerFrame(usart, key, f.value, settings()); },
    }));
  },
  peerFrame(usart, key, value, cfg) {
    const sig = this.soc.signals, id = `peer:${key}:${usart}`, rx = this.soc.usarts[usart].rxPins()[0], line = sig.line(id); line.protocol = 'uart'; line.rx = rx;
    sig.channel(id, `다른 보드 → ${usart} RX`, 'uart', [{ id, label: `다른 보드 TX → ${rx}`, role: 'tx' }]);
    sig.uartFrame(line, Math.max(this.now, line.end), value, cfg);
  },
  wirelessRx(module, frames, baud) {
    const sig = this.soc.signals, id = 'uart:' + module.id, line = sig.line(id); line.protocol = 'uart';
    sig.channel(id, `${module.name} TX`, 'uart', [{ id, label: `${module.name} TXD`, role: 'tx' }]);
    for (const f of frames) sig.uartFrame(line, Math.max(f.at - 1e7 / baud, this.now, line.end), f.value, { baud, dataBits: 8, stopBits: 1 });
  },
  inject(text, target = 'Serial1') {
    const bytes = [...String(text)].slice(0, 256).map(c => c.charCodeAt(0) & 255);
    if (!bytes.length) return 0;
    // The USB virtual COM port (feature 41): the PC sends the bytes to the device's bulk OUT endpoint (emu/ra6e1/usbfs.js).
    if (target === 'usb:pcdc') return this.ra ? this.soc.usbfs.host.send(bytes) : 0;
    // The virtual CAN node (feature 40): the line is one frame it puts on the bus (emu/ra6e1/can.js).
    if (target === 'can:node') {
      const line = [...String(text)].slice(0, 256).join('');
      if (this.ra) return this.soc.can.node.send(line);
      // An STM32 circuit: the frame goes to every controller a transceiver puts on a bus.
      const found = this.canWires.parse(line); if (!found) return 0;
      for (const c of this.canControllers()) if (this.canWires.transceiver(c.id)) c.receive(found.frame);
      this.canWires.spread(found.frame);
      return line.length;
    }
    const external = target.endsWith(':external'), id = external ? target.slice(0, -9) : target === 'Serial1' || target === 'Serial' ? 'USART2' : target;
    const usart = this.soc.usarts[id]; if (!usart) return 0;
    const sig = this.soc.signals, t0 = this.now;
    if (!external && id === 'USART2') {
      if (!usart.rxEnabled() || !usart.baud()) return 0;
      const line = sig.line('vcp'); line.protocol = 'uart';
      sig.channel('VCP_TX', 'ST-LINK VCP → USART2 RX', 'uart', [{ id: 'vcp', label: 'VCP TX → PA3', role: 'tx' }]);
      let t = Math.max(t0, line.end); const cfg = { baud: usart.baud(), dataBits: usart.frameBits(), stopBits: usart.stopBits(), parity: usart.parity() };
      for (const b of bytes) t = sig.uartFrame(line, t, this.parityFrame(b, cfg), cfg);
      return bytes.length;
    }
    const rx = usart.rxPins()[0]; if (!rx) return 0;
    const r = this.result, parts = this.project.components.filter(p => p.type === 'uart' && this.buses.powered(p) && r?.uf && r.uf.find(`part:${p.id}:p3`) === r.uf.find('signal:' + rx));
    if (!parts.length) return 0;
    for (const p of parts) {
      const line = sig.line('uart:' + p.id); line.protocol = 'uart';
      sig.channel('uart:' + p.id, `${p.name} TX`, 'uart', [{ id: 'uart:' + p.id, label: `${p.name} TX → ${rx}`, role: 'tx' }]);
      let t = Math.max(t0, line.end);
      for (const b of bytes) t = sig.uartFrame(line, t, b, { baud: p.baud, dataBits: 8, stopBits: 1 });
    }
    return bytes.length;
  },
  parityFrame(b, cfg) { return cfg.parity === 'none' ? b : wasm.stm_parity_frame(b, cfg.dataBits, cfg.parity === 'even' ? 0 : 1); },
};
