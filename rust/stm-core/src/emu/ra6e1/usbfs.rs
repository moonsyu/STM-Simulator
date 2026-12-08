//! RA6E1 USB 2.0 Full-Speed module (USBFS) in peripheral mode with the PC it is plugged into: `src/emu/ra6e1/usbfs.js`
//! before the move (feature 41; the device side as FSP r_usb_basic drives it, the host's fixed enumeration and the
//! bulk endpoints of the serial monitor). What is modelled, and which points are guesses at the hardware, is written
//! at the top of that file, which is now the face of this model.
//!
//! The device and its host are one model here: the host's timed steps (`soc.after` in the JavaScript model, each
//! dropped when the host had started over meanwhile) are the model's timed events, numbered by what they do and
//! tagged with the host's generation.
//!
//! The state is behind one `RefCell`: what the model asks of its chip meanwhile (the time, a timed event, the event
//! request, the PC's log and terminal) does not come back into the model.

use crate::emu::periph::{soc, Model, Regs};
use std::cell::RefCell;

const SIZE: u32 = 0x408;
const VBINT: u32 = 0x8000;
const RESM: u32 = 0x4000;
const SOFR: u32 = 0x2000;
const DVST: u32 = 0x1000;
const CTRT: u32 = 0x0800;
const BEMP: u32 = 0x0400;
const NRDY: u32 = 0x0200;
const BRDY: u32 = 0x0100;
const VBSTS: u32 = 0x0080;
const VALID: u32 = 0x0008;
const LATCHED: u32 = VBINT | RESM | SOFR | DVST | CTRT | VALID;
const PID_NAK: u32 = 0;
const PID_BUF: u32 = 1;
const PID_STALL: u32 = 2;
const HOST_LATENCY_US: f64 = 10.0;
const ATTACH_US: f64 = 1000.0;
const RESET_US: f64 = 10000.0;
const GAP_US: f64 = 1000.0;
const GIVE_UP_US: f64 = 100_000.0;
/// Line coding the host sets: 115200 bps, 1 stop bit, no parity, 8 data bits.
const LINE_CODING: [u8; 7] = [0x00, 0xc2, 0x01, 0x00, 0x00, 0x00, 0x08];

/// What the JavaScript class does for the model (`_face`).
/// Whether the module is in the module-stop state (MSTPCRB bit 11).
const FACE_STOPPED: u32 = 0;
/// USBFS_INT is requested (`soc.raiseEvent`).
const FACE_RAISE: u32 = 1;
/// The PC's record gets the line of the code `a` (`LOG_*`).
const FACE_LOG: u32 = 2;
/// The PC's record gets GET_DESCRIPTOR(`a` 1 Device / 2 Configuration, `b` bytes).
const FACE_LOG_GET: u32 = 3;
/// The PC's terminal gets the byte `a`.
const FACE_OUTPUT: u32 = 4;
/// A packet for the terminal is complete (it keeps its last 4096 bytes).
const FACE_OUTPUT_END: u32 = 5;

const LOG_RESET: u32 = 0;
const LOG_DETACH: u32 = 1;
const LOG_STALL: u32 = 2;
const LOG_TIMEOUT: u32 = 3;
const LOG_SET_ADDRESS: u32 = 4;
const LOG_SET_CONFIGURATION: u32 = 5;
const LOG_SET_LINE_CODING: u32 = 6;
const LOG_SET_CONTROL_LINE_STATE: u32 = 7;

/// The host's timed events (the low three bits of an event's number; the rest is its tag).
const EV_BUS_RESET: u32 = 1;
const EV_ENUMERATE: u32 = 2;
const EV_NEXT_STEP: u32 = 3;
const EV_GIVE_UP: u32 = 4;
const EV_PUMP: u32 = 5;

#[derive(Default)]
struct Bank {
    data: Vec<u8>,
    valid: bool,
    read: usize,
}
struct Pipe {
    n: usize,
    cfg: u32,
    maxp: u32,
    peri: u32,
    pid: u32,
    ctr_bits: u32,
    tre: u32,
    trn: u32,
    trn_left: u32,
    banks: [Bank; 2],
    cpu: usize,
    sie: usize,
}
impl Pipe {
    fn new(n: usize) -> Pipe {
        Pipe {
            n,
            cfg: 0,
            maxp: if n == 0 { 0x40 } else { 0 },
            peri: 0,
            pid: PID_NAK,
            ctr_bits: 0,
            tre: 0,
            trn: 0,
            trn_left: 0,
            banks: [Bank::default(), Bank::default()],
            cpu: 0,
            sie: 0,
        }
    }
    fn clear(&mut self) {
        self.banks = [Bank::default(), Bank::default()];
        self.cpu = 0;
        self.sie = 0;
    }
    /// Pipes 1-5 have two buffers when PIPECFG.DBLB is set.
    fn count(&self) -> usize {
        if (1..=5).contains(&self.n) && self.cfg & 0x0200 != 0 {
            2
        } else {
            1
        }
    }
    fn size(&self) -> usize {
        let size = if self.n == 0 {
            self.maxp & 0x7f
        } else {
            self.maxp & 0x7ff
        };
        if size == 0 {
            64
        } else {
            size as usize
        }
    }
    fn transmit(&self) -> bool {
        self.cfg & 0x0010 != 0
    }
    fn ep(&self) -> u32 {
        self.cfg & 0x000f
    }
    fn next(&self, i: usize) -> usize {
        if self.count() == 2 {
            i ^ 1
        } else {
            0
        }
    }
    fn any_valid(&self) -> bool {
        (0..self.count()).any(|i| self.banks[i].valid)
    }
}

/// What an IN transaction gave.
enum In {
    Stall,
    Nak,
    Data(Vec<u8>),
}
/// What an OUT transaction did.
#[derive(PartialEq)]
enum Out {
    Stall,
    Nak,
    Taken,
}

#[derive(Clone, Copy, PartialEq)]
enum HostState {
    Detached,
    Attached,
    Reset,
    Enumerating,
    Configured,
    Ready,
    Stalled,
}
#[derive(Clone, Copy, PartialEq)]
enum StepKind {
    /// GET_DESCRIPTOR(`ty`, `len`); what is done with the answer is `done`.
    Get,
    Address,
    SetConfiguration,
    LineCoding,
    ControlLine,
}
#[derive(Clone, Copy, PartialEq)]
enum Done {
    Nothing,
    /// The device descriptor is kept.
    Device,
    /// The first nine bytes of the configuration: the whole of it is asked for next.
    ConfigHead,
    /// The configuration: its value and endpoints.
    Config,
    /// SET_CONFIGURATION's status stage: the device is configured.
    Configured,
}
#[derive(Clone, Copy)]
struct Step {
    kind: StepKind,
    ty: u32,
    len: u32,
    done: Done,
}
impl Step {
    fn get(ty: u32, len: u32, done: Done) -> Step {
        Step {
            kind: StepKind::Get,
            ty,
            len,
            done,
        }
    }
    fn plain(kind: StepKind, done: Done) -> Step {
        Step {
            kind,
            ty: 0,
            len: 0,
            done,
        }
    }
    fn optional(&self) -> bool {
        matches!(self.kind, StepKind::LineCoding | StepKind::ControlLine)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    In,
    Out,
    Status,
}
struct Control {
    id: u32,
    step: Step,
    length: usize,
    data: Vec<u8>,
    sent: usize,
    phase: Phase,
}
#[derive(Clone, Copy)]
struct Endpoint {
    ep: u32,
    maxp: u32,
}
#[derive(Clone, Copy, Default)]
struct Endpoints {
    bulk_in: Option<Endpoint>,
    bulk_out: Option<Endpoint>,
    int_in: Option<Endpoint>,
}

struct Inner {
    // ---- the device
    mem: Vec<u8>,
    syscfg: u32,
    dvstctr: u32,
    intenb0: u32,
    brdyenb: u32,
    nrdyenb: u32,
    bempenb: u32,
    latched: u32,
    vbus: bool,
    dvsq: u32,
    ctsq: u32,
    brdysts: u32,
    nrdysts: u32,
    bempsts: u32,
    req: [u32; 4],
    usbaddr: u32,
    fifosel: [u32; 3],
    pipesel: u32,
    ccpl: u32,
    dcpcfg: u32,
    pipes: Vec<Pipe>,
    // ---- the host
    gen: u32,
    state: HostState,
    pending: bool,
    ctl: Option<Control>,
    controls: u32,
    steps: Vec<Step>,
    at: i64,
    endpoints: Option<Endpoints>,
    config: Option<u32>,
    queue: Vec<u8>,
    /// A packet on its way between the face and the model (`inPacket` / `outPacket` called from JavaScript).
    scratch: Vec<u8>,
}

fn stopped() -> bool {
    soc::face(FACE_STOPPED, 0.0, 0.0) != 0.0
}
fn log(code: u32) {
    soc::face(FACE_LOG, f64::from(code), 0.0);
}

impl Inner {
    fn new() -> Inner {
        let mut inner = Inner {
            mem: Vec::new(),
            syscfg: 0,
            dvstctr: 0,
            intenb0: 0,
            brdyenb: 0,
            nrdyenb: 0,
            bempenb: 0,
            latched: 0,
            vbus: true,
            dvsq: 0,
            ctsq: 0,
            brdysts: 0,
            nrdysts: 0,
            bempsts: 0,
            req: [0; 4],
            usbaddr: 0,
            fifosel: [0; 3],
            pipesel: 0,
            ccpl: 0,
            dcpcfg: 0,
            pipes: Vec::new(),
            gen: 0,
            state: HostState::Detached,
            pending: false,
            ctl: None,
            controls: 0,
            steps: Vec::new(),
            at: -1,
            endpoints: None,
            config: None,
            queue: Vec::new(),
            scratch: Vec::new(),
        };
        inner.reset_device();
        inner
    }
    fn reset_device(&mut self) {
        self.mem = vec![0; SIZE as usize];
        self.syscfg = 0;
        self.dvstctr = 0;
        self.intenb0 = 0;
        self.brdyenb = 0;
        self.nrdyenb = 0;
        self.bempenb = 0;
        // VBUS is connected from power-on: VBSTS, and the VBINT its rise latched (assumed).
        self.latched = VBINT;
        self.vbus = true;
        self.dvsq = 0;
        self.ctsq = 0;
        self.brdysts = 0;
        self.nrdysts = 0;
        self.bempsts = 0;
        self.req = [0; 4];
        self.usbaddr = 0;
        self.fifosel = [0; 3];
        self.pipesel = 0;
        self.ccpl = 0;
        self.dcpcfg = 0;
        self.pipes = (0..10).map(Pipe::new).collect();
        self.host_reset();
    }
    fn mem16(&self, off: u32) -> u32 {
        let o = off as usize;
        u32::from(self.mem[o]) | (u32::from(self.mem[o + 1]) << 8)
    }
    fn mem_sized(&self, off: u32, size: u32) -> u32 {
        match size {
            4 => self.mem16(off) | (self.mem16(off + 2) << 16),
            2 => self.mem16(off),
            _ => u32::from(self.mem[off as usize]),
        }
    }
    // ------------------------------------------------------------ status and the interrupt request
    fn intsts0(&self) -> u32 {
        let mut v = self.latched
            | if self.vbus { VBSTS } else { 0 }
            | ((self.dvsq & 7) << 4)
            | (self.ctsq & 7);
        if self.brdysts & self.brdyenb != 0 {
            v |= BRDY;
        }
        if self.nrdysts & self.nrdyenb != 0 {
            v |= NRDY;
        }
        if self.bempsts & self.bempenb != 0 {
            v |= BEMP;
        }
        v
    }
    fn update(&self) {
        if self.intsts0() & self.intenb0 & 0xff00 != 0 {
            soc::face(FACE_RAISE, 0.0, 0.0);
        }
    }
    fn set_latched(&mut self, bits: u32) {
        self.latched |= bits;
        self.update();
    }
    fn brdy(&mut self, n: usize) {
        self.brdysts |= 1 << n;
        self.update();
    }
    fn bemp(&mut self, n: usize) {
        self.bempsts |= 1 << n;
        self.update();
    }
    // ------------------------------------------------------------ registers
    fn read(&mut self, off: u32, size: u32, peek: bool) -> u32 {
        // past the block: 0
        if stopped() || off + size > SIZE {
            return 0;
        }
        if (0x14..0x20).contains(&off) {
            // The debugger's view: no FIFO data is taken.
            return if peek {
                0
            } else {
                self.fifo_read(((off - 0x14) >> 2) as usize, size)
            };
        }
        let Some(v) = self.reg(off & !1) else {
            return self.mem_sized(off, size);
        };
        if size == 4 && !peek {
            let high = self
                .reg((off & !1) + 2)
                .unwrap_or_else(|| self.mem16(off + 2));
            return v | (high << 16);
        }
        if size == 1 {
            (if off & 1 != 0 { v >> 8 } else { v }) & 0xff
        } else {
            v & 0xffff
        }
    }
    fn write(&mut self, off: u32, value: u32, size: u32) {
        // past the block: ignored
        if stopped() || off + size > SIZE {
            return;
        }
        if (0x14..0x20).contains(&off) {
            self.fifo_write(((off - 0x14) >> 2) as usize, value, size);
            self.after();
            return;
        }
        if size == 4 {
            self.write16(off, value & 0xffff);
            if off + 2 < SIZE {
                self.write16(off + 2, value >> 16);
            }
        } else if size == 2 {
            self.write16(off, value & 0xffff);
        } else {
            let cur = self.reg(off & !1).unwrap_or_else(|| self.mem16(off & !1));
            let v = if off & 1 != 0 {
                (cur & 0xff) | ((value & 0xff) << 8)
            } else {
                (cur & 0xff00) | (value & 0xff)
            };
            self.write16(off & !1, v);
        }
        self.after();
    }
    fn after(&mut self) {
        self.update();
        self.kick();
    }
    /// The pipe a FIFOSEL / PIPESEL value names (None for 10-15).
    fn pipe_of(&self, sel: u32) -> Option<usize> {
        let n = (sel & 0xf) as usize;
        (n < self.pipes.len()).then_some(n)
    }
    /// The pipe the pipe window shows (PIPESEL 1-9).
    fn selected(&self) -> Option<usize> {
        let n = self.pipesel as usize;
        (n != 0 && n < self.pipes.len()).then_some(n)
    }
    /// A register's value, or None for one that only keeps what is written (the byte store).
    fn reg(&self, off: u32) -> Option<u32> {
        if (0x70..=0x80).contains(&off) {
            return Some(self.pipe_ctr((((off - 0x70) >> 1) + 1) as usize));
        }
        if (0x90..0xa4).contains(&off) {
            let p = &self.pipes[(((off - 0x90) >> 2) + 1) as usize];
            return Some(if off & 2 != 0 { p.trn } else { p.tre });
        }
        Some(match off {
            0x00 => self.syscfg,
            // SYSSTS0.LNST: J state while attached (Full-Speed)
            0x04 => u32::from(self.vbus && self.syscfg & 0x10 != 0),
            0x08 => self.dvstctr,
            0x20 => self.fifosel[0],
            0x28 => self.fifosel[1],
            0x2c => self.fifosel[2],
            0x22 => self.fifo_ctr(0),
            0x2a => self.fifo_ctr(1),
            0x2e => self.fifo_ctr(2),
            0x30 => self.intenb0,
            0x36 => self.brdyenb,
            0x38 => self.nrdyenb,
            0x3a => self.bempenb,
            0x40 => self.intsts0(),
            0x46 => self.brdysts,
            0x48 => self.nrdysts,
            0x4a => self.bempsts,
            // FRMNUM: 1 ms frames
            0x4c => ((soc::now_us() / 1000.0).floor() as u64 & 0x7ff) as u32,
            0x50 => self.usbaddr,
            0x54 | 0x56 | 0x58 | 0x5a => self.req[((off - 0x54) >> 1) as usize],
            0x5c => self.dcpcfg,
            0x5e => self.pipes[0].maxp,
            0x60 => self.pipe_ctr(0),
            0x64 => self.pipesel,
            0x68 => self.selected().map_or(0, |n| self.pipes[n].cfg),
            0x6c => self.selected().map_or(0, |n| self.pipes[n].maxp),
            0x6e => self.selected().map_or(0, |n| self.pipes[n].peri),
            _ => return None,
        })
    }
    /// PIPEnCTR / DCPCTR: INBUFM (b14, transmit pipes: a buffer waits for the host), the bits that keep what is
    /// written (ACLRM b9, SQMON b6 …), CCPL (b2, DCP) and PID. PBUSY (b5) is never set.
    fn pipe_ctr(&self, n: usize) -> u32 {
        let p = &self.pipes[n];
        (if p.any_valid() && (p.n == 0 || p.transmit()) {
            0x4000
        } else {
            0
        }) | (p.ctr_bits & 0x0640)
            | (if p.n == 0 { self.ccpl << 2 } else { 0 })
            | p.pid
    }
    fn write16(&mut self, off: u32, v: u32) {
        if (0x70..=0x80).contains(&off) {
            self.write_ctr((((off - 0x70) >> 1) + 1) as usize, v);
            return;
        }
        if (0x90..0xa4).contains(&off) {
            let p = &mut self.pipes[(((off - 0x90) >> 2) + 1) as usize];
            if off & 2 != 0 {
                p.trn = v;
                return;
            }
            // TRCLR
            if v & 0x0100 != 0 {
                p.trn_left = 0;
            }
            // TRENB: count the transactions from here
            if v & 0x0200 != 0 && p.tre & 0x0200 == 0 {
                p.trn_left = p.trn;
            }
            p.tre = v & 0x0200;
            return;
        }
        match off {
            0x00 => {
                let before = self.syscfg;
                self.syscfg = v & 0x07f1;
                // USBE cleared: the module's state starts over
                if (before ^ v) & 0x0001 != 0 && v & 1 == 0 {
                    self.detach();
                }
                if (before ^ v) & 0x0010 != 0 {
                    if v & 0x0010 != 0 {
                        self.pull_up();
                    } else {
                        self.detach();
                    }
                }
            }
            // RHST (b2:0) is read only
            0x08 => self.dvstctr = (self.dvstctr & 7) | (v & !7),
            0x20 => self.fifosel[0] = v & 0xfdef,
            0x28 => self.fifosel[1] = v & 0xfdef,
            0x2c => self.fifosel[2] = v & 0xfdef,
            0x22 => self.fifo_ctr_write(0, v),
            0x2a => self.fifo_ctr_write(1, v),
            0x2e => self.fifo_ctr_write(2, v),
            0x30 => self.intenb0 = v,
            0x36 => self.brdyenb = v & 0x3ff,
            0x38 => self.nrdyenb = v & 0x3ff,
            0x3a => self.bempenb = v & 0x3ff,
            // 0 clears VBINT, RESM, SOFR, DVST, CTRT, VALID; 1 leaves them
            0x40 => self.latched &= v | !LATCHED,
            0x46 => self.brdysts &= v,
            0x48 => self.nrdysts &= v,
            0x4a => self.bempsts &= v,
            0x5c => self.dcpcfg = v,
            0x5e => self.pipes[0].maxp = v,
            0x60 => self.write_ctr(0, v),
            0x64 => self.pipesel = v & 0xf,
            0x68 => {
                if let Some(n) = self.selected() {
                    self.pipes[n].cfg = v;
                }
            }
            0x6c => {
                if let Some(n) = self.selected() {
                    self.pipes[n].maxp = v;
                }
            }
            0x6e => {
                if let Some(n) = self.selected() {
                    self.pipes[n].peri = v;
                }
            }
            // read only
            0x04 | 0x4c | 0x50 | 0x54 | 0x56 | 0x58 | 0x5a => {}
            _ => {
                let o = off as usize;
                self.mem[o] = (v & 0xff) as u8;
                self.mem[o + 1] = ((v >> 8) & 0xff) as u8;
            }
        }
    }
    fn write_ctr(&mut self, n: usize, v: u32) {
        if n == 0 {
            self.ccpl = (v >> 2) & 1;
        }
        let p = &mut self.pipes[n];
        p.pid = v & 3;
        // SQSET: DATA1
        if v & 0x0080 != 0 {
            p.ctr_bits |= 0x0040;
        }
        // SQCLR: DATA0
        if v & 0x0100 != 0 {
            p.ctr_bits &= !0x0040;
        }
        // ACLRM (pipes 1-9): while set, the pipe's buffers are cleared.
        p.ctr_bits = (p.ctr_bits & !0x0600) | (v & if p.n != 0 { 0x0600 } else { 0 });
        if p.n != 0 && v & 0x0200 != 0 {
            p.clear();
        }
    }
    // ------------------------------------------------------------ FIFO ports (0 CFIFO, 1 D0FIFO, 2 D1FIFO)
    /// Whether the CPU side of the port's pipe writes (transmit: the DCP with ISEL, another pipe with PIPECFG.DIR).
    fn writes(&self, port: usize, n: usize) -> bool {
        if n == 0 {
            self.fifosel[port] & 0x20 != 0
        } else {
            self.pipes[n].transmit()
        }
    }
    fn fifo_ctr(&self, port: usize) -> u32 {
        let Some(n) = self.pipe_of(self.fifosel[port]) else {
            return 0;
        };
        let p = &self.pipes[n];
        let b = &p.banks[p.cpu];
        if self.writes(port, n) {
            if b.valid {
                0
            } else {
                0x2000 | b.data.len() as u32
            }
        } else if b.valid {
            0x2000 | (b.data.len() - b.read) as u32
        } else {
            0
        }
    }
    fn fifo_ctr_write(&mut self, port: usize, v: u32) {
        let Some(n) = self.pipe_of(self.fifosel[port]) else {
            return;
        };
        let writes = self.writes(port, n);
        // The buffer the CPU side had when the write began: BVAL below is judged by what it held then, as the
        // JavaScript model kept looking at that buffer (after BCLR on the DCP the pipe has new ones).
        let bank = self.pipes[n].cpu;
        let valid = self.pipes[n].banks[bank].valid;
        // BCLR on the DCP empties its one buffer, a packet waiting for the PC included (assumed).
        if v & 0x4000 != 0 && n == 0 {
            self.pipes[n].clear();
        } else if v & 0x4000 != 0 {
            // BCLR: the CPU side's buffer is emptied
            if writes {
                if !valid {
                    self.pipes[n].banks[bank].data.clear();
                }
            } else if valid {
                self.free_cpu(n);
            } else {
                self.pipes[n].banks[bank].data.clear();
            }
        }
        // BVAL: a short (or empty) packet
        if v & 0x8000 != 0 && writes && !valid {
            self.end_packet(n);
        }
    }
    fn end_packet(&mut self, n: usize) {
        let p = &mut self.pipes[n];
        let b = &mut p.banks[p.cpu];
        b.valid = true;
        b.read = 0;
        p.cpu = p.next(p.cpu);
        // the other buffer can be written (assumed)
        if p.count() == 2 && !p.banks[p.cpu].valid && p.n != 0 {
            self.brdy(n);
        }
    }
    fn free_cpu(&mut self, n: usize) {
        let p = &mut self.pipes[n];
        let b = &mut p.banks[p.cpu];
        b.valid = false;
        b.data.clear();
        b.read = 0;
        p.cpu = p.next(p.cpu);
        // the next packet is ready to read
        if p.count() == 2 && p.banks[p.cpu].valid {
            self.brdy(n);
        }
    }
    fn fifo_write(&mut self, port: usize, value: u32, size: u32) {
        let Some(n) = self.pipe_of(self.fifosel[port]) else {
            return;
        };
        let writes = self.writes(port, n);
        let p = &mut self.pipes[n];
        let limit = p.size();
        let b = &mut p.banks[p.cpu];
        if !writes || b.valid {
            return;
        }
        for i in 0..size {
            if b.data.len() >= limit {
                break;
            }
            b.data.push(((value >> (8 * i)) & 0xff) as u8);
        }
        // a full packet goes out without BVAL
        if b.data.len() >= limit {
            self.end_packet(n);
        }
    }
    fn fifo_read(&mut self, port: usize, size: u32) -> u32 {
        let Some(n) = self.pipe_of(self.fifosel[port]) else {
            return 0;
        };
        let writes = self.writes(port, n);
        let p = &mut self.pipes[n];
        let b = &mut p.banks[p.cpu];
        if writes || !b.valid {
            return 0;
        }
        let mut v = 0u32;
        for i in 0..size {
            if b.read >= b.data.len() {
                break;
            }
            v |= u32::from(b.data[b.read]) << (8 * i);
            b.read += 1;
        }
        if b.read >= b.data.len() {
            self.free_cpu(n);
            self.kick();
        }
        v
    }
    // ------------------------------------------------------------ what the host does to the device
    /// The pull-up went off or USBE was cleared: the host sees the device leave; the bus state starts over.
    fn detach(&mut self) {
        self.dvsq = 0;
        self.ctsq = 0;
        self.dvstctr &= !7;
        self.usbaddr = 0;
        self.host_detached();
    }
    fn bus_reset(&mut self) {
        self.dvsq = 1;
        self.dvstctr = (self.dvstctr & !7) | 2;
        self.usbaddr = 0;
        self.ctsq = 0;
        self.ccpl = 0;
        self.pipes[0].pid = PID_NAK;
        // a bus reset empties the DCP buffer (assumed)
        self.pipes[0].clear();
        self.set_latched(DVST);
    }
    fn setup(&mut self, bytes: &[u8; 8]) {
        let w = |i: usize| u32::from(bytes[i]) | (u32::from(bytes[i + 1]) << 8);
        self.req = [w(0), w(2), w(4), w(6)];
        self.pipes[0].pid = PID_NAK;
        self.ccpl = 0;
        self.ctsq = if bytes[0] & 0x80 != 0 {
            1
        } else if w(6) != 0 {
            3
        } else {
            5
        };
        self.set_latched(VALID | CTRT);
    }
    fn stage(&mut self, ctsq: u32) {
        self.ctsq = ctsq;
        self.set_latched(CTRT);
    }
    fn device_state(&mut self, dvsq: u32) {
        self.dvsq = dvsq;
        self.set_latched(DVST);
    }
    /// The transmit pipe for endpoint `ep` (IN), or the receive pipe (OUT); pipe 0 for endpoint 0.
    fn pipe_for(&self, ep: u32, transmit: bool) -> Option<usize> {
        if ep == 0 {
            return Some(0);
        }
        self.pipes
            .iter()
            .position(|p| p.n != 0 && p.cfg != 0 && p.ep() == ep && p.transmit() == transmit)
    }
    /// An IN transaction: the packet of the pipe's next full buffer, or a NAK / STALL.
    fn in_packet(&mut self, n: usize) -> In {
        let p = &mut self.pipes[n];
        if p.pid == PID_STALL {
            return In::Stall;
        }
        if p.pid != PID_BUF {
            return In::Nak;
        }
        let b = &mut p.banks[p.sie];
        if !b.valid {
            return In::Nak;
        }
        let data = std::mem::take(&mut b.data);
        b.valid = false;
        b.read = 0;
        p.sie = p.next(p.sie);
        // the CPU side's buffer can be written again
        let (ready, empty) = (p.n != 0 && !p.banks[p.cpu].valid, !p.any_valid());
        if ready {
            self.brdy(n);
        }
        if empty {
            self.bemp(n);
        }
        In::Data(data)
    }
    /// An OUT transaction: whether the pipe took the packet.
    fn out_packet(&mut self, n: usize, data: &[u8]) -> Out {
        let p = &mut self.pipes[n];
        if p.pid == PID_STALL {
            return Out::Stall;
        }
        if p.pid != PID_BUF {
            return Out::Nak;
        }
        let size = p.size();
        let b = &mut p.banks[p.sie];
        if b.valid {
            return Out::Nak;
        }
        b.data = data.to_vec();
        b.valid = true;
        b.read = 0;
        let ready = p.sie == p.cpu;
        p.sie = p.next(p.sie);
        // SHTNAK
        if p.n != 0 && data.len() < size && p.cfg & 0x0080 != 0 {
            p.pid = PID_NAK;
        }
        if p.n != 0 && p.tre & 0x0200 != 0 && p.trn_left > 0 {
            p.trn_left -= 1;
            if p.trn_left == 0 {
                p.pid = PID_NAK;
            }
        }
        if ready {
            self.brdy(n);
        }
        Out::Taken
    }

    // ============================================================ the PC
    /// The PC's terminal and its record stay across a reset of the device (they are the face's); what it had not sent
    /// yet is dropped (the device left the bus).
    fn host_reset(&mut self) {
        self.gen = self.gen.wrapping_add(1) & 0x0fff_ffff;
        self.state = HostState::Detached;
        self.pending = false;
        self.ctl = None;
        self.steps.clear();
        self.endpoints = None;
        self.config = None;
        self.queue.clear();
    }
    /// A step of the host `us` from now; it is dropped when the host has started over by then.
    fn later(&self, us: f64, what: u32) {
        soc::after(us, what | (self.gen << 3), false);
    }
    /// The device turned on its D+ pull-up: reset the bus and enumerate.
    fn pull_up(&mut self) {
        if self.state != HostState::Detached || !self.vbus {
            return;
        }
        self.state = HostState::Attached;
        self.later(ATTACH_US, EV_BUS_RESET);
    }
    fn host_detached(&mut self) {
        if self.state != HostState::Detached {
            log(LOG_DETACH);
        }
        self.host_reset();
    }
    fn enumerate(&mut self) {
        self.steps = vec![
            Step::get(1, 18, Done::Nothing),
            Step::plain(StepKind::Address, Done::Nothing),
            Step::get(1, 18, Done::Device),
            Step::get(2, 9, Done::ConfigHead),
            Step::plain(StepKind::SetConfiguration, Done::Configured),
            Step::plain(StepKind::LineCoding, Done::Nothing),
            Step::plain(StepKind::ControlLine, Done::Nothing),
        ];
        self.at = -1;
        self.state = HostState::Enumerating;
        self.next_step();
    }
    /// The configuration descriptor: its value and the bulk IN / OUT and interrupt IN endpoints with their packet sizes.
    fn configured(&mut self, c: &[u8]) -> bool {
        if c.len() < 9 {
            return false;
        }
        let mut eps = Endpoints::default();
        let mut i = c[0] as usize;
        while i + 1 < c.len() && c[i] > 0 {
            if c[i + 1] == 5 && i + 6 < c.len() {
                let ep = Endpoint {
                    ep: u32::from(c[i + 2] & 0x0f),
                    maxp: u32::from(c[i + 4]) | (u32::from(c[i + 5]) << 8),
                };
                let (ty, in_dir) = (c[i + 3] & 3, c[i + 2] & 0x80 != 0);
                if ty == 2 && in_dir && eps.bulk_in.is_none() {
                    eps.bulk_in = Some(ep);
                } else if ty == 2 && !in_dir && eps.bulk_out.is_none() {
                    eps.bulk_out = Some(ep);
                } else if ty == 3 && in_dir && eps.int_in.is_none() {
                    eps.int_in = Some(ep);
                }
            }
            i += c[i] as usize;
        }
        self.config = Some(u32::from(c[5]));
        self.endpoints = Some(eps);
        true
    }
    fn next_step(&mut self) {
        self.at += 1;
        let Some(step) = self.steps.get(self.at as usize).copied() else {
            self.state = HostState::Ready;
            self.kick();
            return;
        };
        if step.kind == StepKind::Address {
            self.usbaddr = 1;
            self.device_state(2);
            log(LOG_SET_ADDRESS);
            self.later(GAP_US, EV_NEXT_STEP);
            return;
        }
        let setup: [u8; 8] = match step.kind {
            StepKind::Get => [
                0x80,
                6,
                0,
                step.ty as u8,
                0,
                0,
                (step.len & 0xff) as u8,
                (step.len >> 8) as u8,
            ],
            StepKind::SetConfiguration => [0x00, 9, self.config.unwrap_or(1) as u8, 0, 0, 0, 0, 0],
            StepKind::LineCoding => [0x21, 0x20, 0, 0, 0, 0, 7, 0],
            _ => [0x21, 0x22, 3, 0, 0, 0, 0, 0],
        };
        let length = usize::from(setup[6]) | (usize::from(setup[7]) << 8);
        let read = setup[0] & 0x80 != 0;
        self.controls = self.controls.wrapping_add(1) & 0x0fff_ffff;
        let id = self.controls;
        self.ctl = Some(Control {
            id,
            step,
            length,
            data: Vec::new(),
            sent: 0,
            phase: if read {
                Phase::In
            } else if length != 0 {
                Phase::Out
            } else {
                Phase::Status
            },
        });
        self.setup(&setup);
        match step.kind {
            StepKind::Get => {
                soc::face(FACE_LOG_GET, f64::from(step.ty), f64::from(step.len));
            }
            StepKind::SetConfiguration => log(LOG_SET_CONFIGURATION),
            StepKind::LineCoding => log(LOG_SET_LINE_CODING),
            _ => log(LOG_SET_CONTROL_LINE_STATE),
        }
        // A class request after the enumeration the program does not answer is given up after GIVE_UP_US.
        if step.optional() {
            soc::after(GIVE_UP_US, EV_GIVE_UP | (id << 3), false);
        }
        self.kick();
    }
    /// Something changed on the device: try the transactions again HOST_LATENCY_US later.
    fn kick(&mut self) {
        if self.pending || matches!(self.state, HostState::Detached | HostState::Stalled) {
            return;
        }
        self.pending = true;
        self.later(HOST_LATENCY_US, EV_PUMP);
    }
    /// A STALL: a request of the enumeration stops the PC; a class request after it is given up.
    fn stall(&mut self, optional: bool) {
        if optional {
            self.give_up(LOG_STALL);
            return;
        }
        self.ctl = None;
        self.state = HostState::Stalled;
        log(LOG_STALL);
    }
    /// The control transfer given up leaves nothing behind: no control stage, the DCP buffer empty; the next step 1 ms
    /// later.
    fn give_up(&mut self, what: u32) {
        log(what);
        self.ctl = None;
        self.ctsq = 0;
        self.pipes[0].clear();
        self.later(GAP_US, EV_NEXT_STEP);
    }
    fn pump(&mut self) {
        let mut moved = false;
        if let Some(mut c) = self.ctl.take() {
            let optional = c.step.optional();
            let mut keep = true;
            match c.phase {
                Phase::In => match self.in_packet(0) {
                    In::Stall => return self.stall(optional),
                    In::Nak => {}
                    In::Data(r) => {
                        moved = true;
                        c.data.extend_from_slice(&r);
                        if c.data.len() >= c.length || r.len() < self.pipes[0].size() {
                            c.phase = Phase::Status;
                            self.stage(2);
                        }
                    }
                },
                Phase::Out => {
                    let size = self.pipes[0].size();
                    let data: &[u8] = if c.step.kind == StepKind::LineCoding {
                        &LINE_CODING
                    } else {
                        &[]
                    };
                    let chunk = &data[c.sent.min(data.len())..(c.sent + size).min(data.len())];
                    match self.out_packet(0, chunk) {
                        Out::Stall => return self.stall(optional),
                        Out::Nak => {}
                        Out::Taken => {
                            c.sent += chunk.len();
                            moved = true;
                            if c.sent >= c.length {
                                c.phase = Phase::Status;
                                self.stage(4);
                            }
                        }
                    }
                }
                Phase::Status => {
                    if self.pipes[0].pid == PID_STALL {
                        return self.stall(optional);
                    }
                    if self.ccpl != 0 {
                        keep = false;
                        self.ccpl = 0;
                        moved = true;
                        let answer = &c.data[..c.length.min(c.data.len())];
                        let ok = match c.step.done {
                            Done::Nothing | Done::Device => true,
                            Done::ConfigHead => {
                                if answer.len() < 9 {
                                    false
                                } else {
                                    let total = u32::from(answer[2]) | (u32::from(answer[3]) << 8);
                                    self.steps.insert(
                                        (self.at + 1) as usize,
                                        Step::get(2, total, Done::Config),
                                    );
                                    true
                                }
                            }
                            Done::Config => self.configured(answer),
                            Done::Configured => {
                                self.device_state(3);
                                self.state = HostState::Configured;
                                true
                            }
                        };
                        self.stage(0);
                        if !ok {
                            return self.stall(false);
                        }
                        self.later(GAP_US, EV_NEXT_STEP);
                    }
                }
            }
            if keep {
                self.ctl = Some(c);
            }
        }
        if matches!(
            self.state,
            HostState::Configured | HostState::Ready | HostState::Enumerating
        ) && self.endpoints.is_some()
            && self.dvsq == 3
        {
            moved = self.bulk() || moved;
        }
        if moved {
            self.kick();
        }
    }
    /// Bulk IN (and interrupt IN): everything the device has ready; bulk OUT: the next packet of the monitor's bytes.
    fn bulk(&mut self) -> bool {
        let mut moved = false;
        let Some(eps) = self.endpoints else {
            return false;
        };
        for (ep, keep) in [(eps.bulk_in, true), (eps.int_in, false)] {
            let Some(n) = ep.and_then(|e| self.pipe_for(e.ep, true)) else {
                continue;
            };
            if let In::Data(r) = self.in_packet(n) {
                moved = true;
                if keep {
                    for b in &r {
                        soc::face(FACE_OUTPUT, f64::from(*b), 0.0);
                    }
                    soc::face(FACE_OUTPUT_END, 0.0, 0.0);
                }
            }
        }
        if let Some(out_ep) = eps.bulk_out {
            if self.state == HostState::Ready && !self.queue.is_empty() {
                if let Some(n) = self.pipe_for(out_ep.ep, false) {
                    let pipe_size = self.pipes[n].size();
                    let wanted = if out_ep.maxp != 0 {
                        out_ep.maxp as usize
                    } else {
                        pipe_size
                    };
                    let size = wanted.min(pipe_size).max(1).min(self.queue.len());
                    let chunk: Vec<u8> = self.queue[..size].to_vec();
                    if self.out_packet(n, &chunk) == Out::Taken {
                        self.queue.drain(..size);
                        moved = true;
                    }
                }
            }
        }
        moved
    }
    /// A timed step of the host fell due.
    fn event(&mut self, n: u32) {
        let (what, tag) = (n & 7, n >> 3);
        if what == EV_GIVE_UP {
            if self.ctl.as_ref().is_some_and(|c| c.id == tag) {
                self.give_up(LOG_TIMEOUT);
            }
            return;
        }
        if tag != self.gen {
            return;
        }
        match what {
            EV_BUS_RESET => {
                self.bus_reset();
                log(LOG_RESET);
                self.state = HostState::Reset;
                self.later(RESET_US, EV_ENUMERATE);
            }
            EV_ENUMERATE => self.enumerate(),
            EV_NEXT_STEP => self.next_step(),
            EV_PUMP => {
                self.pending = false;
                self.pump();
            }
            _ => {}
        }
    }
}

pub struct UsbFs {
    regs: Regs,
    inner: RefCell<Inner>,
}
impl Default for UsbFs {
    fn default() -> Self {
        Self::new()
    }
}
impl UsbFs {
    pub fn new() -> UsbFs {
        UsbFs {
            regs: Regs::new(4),
            inner: RefCell::new(Inner::new()),
        }
    }
}
impl Model for UsbFs {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.inner.borrow_mut().reset_device();
    }
    /// `shift` 1: the debugger's view (`peek`).
    fn read_reg(&self, off: u32, size: u32, shift: u32) -> u32 {
        self.inner.borrow_mut().read(off, size, shift != 0)
    }
    fn write_reg(&self, off: u32, value: u32, _mask: u32, size: u32) {
        self.inner.borrow_mut().write(off, value, size);
    }
    fn event(&self, n: u32) {
        self.inner.borrow_mut().event(n);
    }
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let mut s = self.inner.borrow_mut();
        let n = a as usize;
        match method {
            // host.reset()
            0 => s.host_reset(),
            // host.state
            1 => {
                return f64::from(match s.state {
                    HostState::Detached => 0,
                    HostState::Attached => 1,
                    HostState::Reset => 2,
                    HostState::Enumerating => 3,
                    HostState::Configured => 4,
                    HostState::Ready => 5,
                    HostState::Stalled => 6,
                })
            }
            // host.queue: its length, a byte of it, a byte more
            2 => return s.queue.len() as f64,
            3 => return s.queue.get(n).map_or(0.0, |v| f64::from(*v)),
            4 => s.queue.push(a as u8),
            5 => s.kick(),
            // host.endpoints: whether they are known (which 3), else a field of one (-1: none).
            6 => {
                let Some(eps) = s.endpoints else {
                    return -1.0;
                };
                let ep = match n {
                    0 => eps.bulk_in,
                    1 => eps.bulk_out,
                    2 => eps.int_in,
                    _ => return 1.0,
                };
                return ep.map_or(-1.0, |e| f64::from(if b == 0.0 { e.ep } else { e.maxp }));
            }
            7 => return f64::from(s.dvsq),
            8 => s.set_latched(a as u32),
            9 => s.bus_reset(),
            10 => return f64::from(u8::from(s.pipes.get(n).is_some_and(Pipe::any_valid))),
            // a packet between the face and the model
            11 => s.scratch.clear(),
            12 => s.scratch.push(a as u8),
            13 => return s.scratch.get(n).map_or(0.0, |v| f64::from(*v)),
            // inPacket(pipe): the packet's length (it is in the scratch), -1 NAK, -2 STALL
            14 => {
                if n >= s.pipes.len() {
                    return -1.0;
                }
                return match s.in_packet(n) {
                    In::Stall => -2.0,
                    In::Nak => -1.0,
                    In::Data(data) => {
                        let len = data.len() as f64;
                        s.scratch = data;
                        len
                    }
                };
            }
            // outPacket(pipe, the scratch): 1 taken, 0 NAK, 2 STALL
            15 => {
                if n >= s.pipes.len() {
                    return 0.0;
                }
                let data = std::mem::take(&mut s.scratch);
                return match s.out_packet(n, &data) {
                    Out::Taken => 1.0,
                    Out::Nak => 0.0,
                    Out::Stall => 2.0,
                };
            }
            _ => {}
        }
        0.0
    }
}
