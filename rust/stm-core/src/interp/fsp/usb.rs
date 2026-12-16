//! R_USB_* (r_usb_basic with r_usb_pcdc, peripheral mode, Full-Speed, bare metal; feature 41): FSP 6.6 r_usb_basic.c and
//! the peripheral driver under it (r_usb_pdriver.c, r_usb_pstdrequest.c, r_usb_plibusbip.c, r_usb_preg_abs.c,
//! r_usb_cdataio.c, r_usb_clibusbip.c, r_usb_creg_*.c, r_usb_pcdc_driver.c) function by function, in the configuration the
//! app generates (r_usb_basic_cfg.h: USB_CFG_PARAM_CHECKING_ENABLE 1, DBLB on, no DMA/DTC, battery charging, compliance
//! test or request notifications), on the emulator's USBFS model with its PC — so the checks and their return codes, the
//! order of the events R_USB_EventGet gives (one interrupt record handled and at most one event returned a call, the
//! event queue of 10 and the interrupt queue of 8), the pipes and the bytes moved are the driver's, and both engines
//! share one model of the hardware and of the host.
//!
//! The interrupt (usbfs_interrupt_handler → usb_pstd_interrupt_handler) runs at the USBI priority as an interrupt job;
//! what it records is handled in R_USB_EventGet, where the callback (p_usb_apl_callback or R_USB_Callback) is called as
//! usb_set_event calls it.
//!
//! Differences from the driver: the descriptors are FSP's template (r_usb_pcdc_descriptor.c.template, which the
//! project's src/r_usb_pcdc_descriptor.c starts as; the interpreter does not read that file), and of the standard
//! requests only the ones the PC sends (GET_DESCRIPTOR of the device and configuration, SET_CONFIGURATION; SET_ADDRESS is
//! the hardware's) are answered — the others STALL here. R_USB_Write copies the bytes when it is called (the driver
//! reads the buffer as packets go). The members of an event's usb_event_info_t that the driver leaves unset (an
//! uninitialised local in the driver) are 0.

use super::*;
use crate::interp::exec::stop;
use crate::interp::{number_bytes, Request};

const FAILED: f64 = 1500.0;
const BUSY: f64 = 1501.0;
const SIZE_SHORT: f64 = 1502.0;
const SIZE_OVER: f64 = 1503.0;
const USB_NOT_OPEN: f64 = 1504.0;
const PARAMETER: f64 = 1506.0;
/// FSP's r_usb_pcdc_descriptor.c.template: the device and the Full-Speed configuration descriptor (bDescriptorType of
/// the configuration is USB_SOFT_CHANGE, 0, until the driver's bus reset writes 2 there).
const DEVICE: [u8; 18] = [
    18, 1, 0x00, 0x02, 0x02, 0x02, 0, 64, 0x00, 0x00, 0x02, 0x00, 0x00, 0x02, 1, 2, 6, 1,
];
const CONFIGURATION: [u8; 67] = [
    9, 0, 67, 0, 2, 1, 0, 0xc0, 5, 9, 4, 0, 0, 1, 0x02, 0x02, 1, 0, 5, 0x24, 0, 0x10, 0x01, 4,
    0x24, 2, 2, 5, 0x24, 6, 0, 1, 5, 0x24, 1, 3, 1, 7, 5, 0x83, 3, 16, 0, 0x10, 9, 4, 1, 0, 2,
    0x0a, 0, 0, 0, 7, 5, 0x81, 2, 64, 0, 0, 7, 5, 0x02, 2, 64, 0, 0,
];
/// The number the JavaScript side gives the event USBFS_INT.
pub const INTERRUPT: u32 = 3;
// usb_status_t
const EV_DEFAULT: u32 = 1;
const EV_ADDRESS: u32 = 2;
const EV_CONFIGURED: u32 = 3;
const EV_SUSPEND: u32 = 4;
const EV_RESUME: u32 = 5;
const EV_DETACH: u32 = 6;
const EV_REQUEST: u32 = 7;
const EV_REQUEST_COMPLETE: u32 = 8;
const EV_READ_COMPLETE: u32 = 9;
const EV_WRITE_COMPLETE: u32 = 10;
const EV_NONE: u32 = 14;
// usb_class_t
const PCDC: u32 = 0x80;
const PCDCC: u32 = 0x81;
const CLASS_REQUEST: u32 = 0x94;
const CLASS_END: u32 = 0x96;
// usb_class_internal_t (the class without its 0x80)
const IN_PCDC: u32 = 0;
const IN_PCDCC: u32 = 1;
const IN_PCDC2: u32 = 2;
const IN_PCDCC2: u32 = 3;
const IN_PVND: u32 = 10;
const IN_HCDCC: u32 = 12;
const IN_HVND: u32 = 14;
const IN_HMSC: u32 = 15;
const IN_PMSC: u32 = 16;
/// The driver's result codes (usb_er_t).
#[derive(Clone, Copy, PartialEq)]
enum Started {
    Ok,
    Error,
    Overlap,
}
// The status of a transfer.
const DATA_NONE: u32 = 1;
const DATA_OK: u32 = 3;
const DATA_SHORT: u32 = 4;
const DATA_OVER: u32 = 5;
const DATA_STALL: u32 = 6;
const DATA_ERR: u32 = 7;
const DATA_STOP: u32 = 8;
const DATA_FIFO_ERR: u32 = 21;
/// What a step of the FIFO says: more to come, a short packet, the end …
#[derive(Clone, Copy, PartialEq)]
enum Step {
    End,
    Short,
    More,
    Over,
    Error,
}
// USBFS register offsets (R7FA6E10F.h R_USB_FS0).
const SYSCFG: u32 = 0x00;
const SYSSTS0: u32 = 0x04;
const DVSTCTR0: u32 = 0x08;
const CFIFO: u32 = 0x14;
const CFIFOSEL: u32 = 0x20;
const CFIFOCTR: u32 = 0x22;
const D0FIFOSEL: u32 = 0x28;
const D1FIFOSEL: u32 = 0x2c;
const INTENB0: u32 = 0x30;
const BRDYENB: u32 = 0x36;
const NRDYENB: u32 = 0x38;
const BEMPENB: u32 = 0x3a;
const INTSTS0: u32 = 0x40;
const BRDYSTS: u32 = 0x46;
const NRDYSTS: u32 = 0x48;
const BEMPSTS: u32 = 0x4a;
const USBREQ: u32 = 0x54;
const USBVAL: u32 = 0x56;
const USBINDX: u32 = 0x58;
const USBLENG: u32 = 0x5a;
const DCPCFG: u32 = 0x5c;
const DCPMAXP: u32 = 0x5e;
const DCPCTR: u32 = 0x60;
const PIPESEL: u32 = 0x64;
const PIPECFG: u32 = 0x68;
const PIPEMAXP: u32 = 0x6c;
const PIPEPERI: u32 = 0x6e;
const DPUSR0R_FS: u32 = 0x400;
const ENABLES: [u32; 3] = [BRDYENB, NRDYENB, BEMPENB];
const STATUSES: [u32; 3] = [BRDYSTS, NRDYSTS, BEMPSTS];
/// PIPEnCTR as the driver addresses it: &PIPE_CTR[0] + (pipe - 1), DCPCTR for pipe 0.
fn ctr(p: u32) -> u32 {
    if p == 0 {
        DCPCTR
    } else {
        0x70 + (p - 1) * 2
    }
}
fn tre(p: u32) -> u32 {
    0x90 + (p - 1) * 4
}

/// Where the bytes of a transfer are: kept here (a copy, or a descriptor), or the program's buffer.
#[derive(Clone, Default)]
enum Place {
    #[default]
    Nowhere,
    Bytes(Vec<u8>),
    Program(Value, String),
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Complete {
    #[default]
    Nothing,
    Read,
    Write,
}
/// usb_utr_t of a pipe.
#[derive(Clone, Default)]
struct Transfer {
    asked: u32,
    place: Place,
    length: u32,
    complete: Complete,
}
#[derive(Clone, Copy, Default, PartialEq)]
struct Setup {
    kind: u32,
    value: u32,
    index: u32,
    length: u32,
}
/// What an event says (the members of usb_event_info_t the driver sets).
#[derive(Clone, Copy, Default)]
struct Info {
    pipe: u32,
    class: u32,
    status: f64,
    size: u32,
    setup: Setup,
}
#[derive(Clone, Copy, Default)]
struct Pipe {
    used: bool,
    cfg: u32,
    maxp: u32,
}
/// The driver's globals (r_usb_basic.c, r_usb_pdriver.c, r_usb_cdataio.c …), as R_USB_Open finds them at reset.
struct State {
    init: bool,
    /// The module runs (MSTPCRB b11 is cleared).
    running: bool,
    /// 2: peripheral.
    mode: u32,
    open_class: u32,
    callback: Rc<str>,
    events: [(u32, Info); 10],
    event_at: (usize, usize),
    records: [(u32, u32); 8],
    record_at: (usize, usize),
    transfers: [Transfer; 10],
    busy: [bool; 10],
    count: [u32; 10],
    data: [(Place, usize); 10],
    skip: [bool; 10],
    pipes: [Pipe; 10],
    pipe_of: [u32; 64],
    bulk_in: u32,
    bulk_out: u32,
    int_in: u32,
    configuration: u32,
    setup: Setup,
    pipe0_request: bool,
    std_request: bool,
    connected: bool,
    descriptor: Vec<u8>,
    irq_on: bool,
    ipl: f64,
}
impl Default for State {
    fn default() -> State {
        State {
            init: false,
            running: false,
            mode: 0,
            open_class: 0,
            callback: Rc::from(""),
            events: [(EV_NONE, Info::default()); 10],
            event_at: (0, 0),
            records: [(0, 0); 8],
            record_at: (0, 0),
            transfers: Default::default(),
            busy: [false; 10],
            count: [0; 10],
            data: Default::default(),
            skip: [false; 10],
            pipes: Default::default(),
            pipe_of: [0; 64],
            bulk_in: 0,
            bulk_out: 0,
            int_in: 0,
            configuration: 0,
            setup: Setup::default(),
            pipe0_request: false,
            std_request: false,
            connected: false,
            descriptor: Vec::new(),
            irq_on: false,
            ipl: 12.0,
        }
    }
}
#[derive(Default)]
pub struct Usb {
    state: RefCell<State>,
}
fn u(v: u32) -> Value {
    num(f64::from(v))
}
async fn wait(m: &Rc<Machine>, ms: f64) {
    stop(m, Request::Wait(ms)).await;
}
// ---- the registers
fn read_as(m: &Rc<Machine>, off: u32, size: u32) -> R<u32> {
    abi::host_fn(m, "usbfs.read", &[u(off), u(size)]).map(|v| u32_of(&v))
}
fn write_as(m: &Rc<Machine>, off: u32, value: u32, size: u32) -> R<()> {
    abi::host_fn(m, "usbfs.write", &[u(off), u(value), u(size)]).map(|_| ())
}
fn read(m: &Rc<Machine>, off: u32) -> R<u32> {
    read_as(m, off, 2)
}
fn write(m: &Rc<Machine>, off: u32, value: u32) -> R<()> {
    write_as(m, off, value & 0xffff, 2)
}
fn clear(m: &Rc<Machine>, off: u32, bits: u32) -> R<()> {
    write(m, off, read(m, off)? & !bits)
}
fn set(m: &Rc<Machine>, off: u32, bits: u32) -> R<()> {
    write(m, off, read(m, off)? | bits)
}
// ---- register helpers (r_usb_creg_access.c, r_usb_creg_abs.c, r_usb_preg_access.c)
fn set_pid(m: &Rc<Machine>, p: u32, pid: u32) -> R<()> {
    clear(m, ctr(p), 3)?;
    set(m, ctr(p), pid)
}
fn set_nak(m: &Rc<Machine>, p: u32) -> R<()> {
    clear(m, ctr(p), 1)?;
    read(m, ctr(p)).map(|_| ()) // PBUSY reads 0 at once
}
fn set_buf(m: &Rc<Machine>, p: u32) -> R<()> {
    set_pid(m, p, 1)
}
fn clear_stall(m: &Rc<Machine>, p: u32) -> R<()> {
    set_nak(m, p)?;
    clear(m, ctr(p), 2)
}
/// Clears a bit of a status register (a 1 leaves the others).
fn clear_status(m: &Rc<Machine>, off: u32, bits: u32) -> R<()> {
    write(m, off, !bits & 0x3ff)
}
fn pid(m: &Rc<Machine>, p: u32) -> R<u32> {
    read(m, ctr(p)).map(|v| v & 3)
}
fn max_packet(m: &Rc<Machine>, p: u32) -> R<u32> {
    if p == 0 {
        return read(m, DCPMAXP).map(|v| v & 0x7ff);
    }
    write(m, PIPESEL, p)?;
    read(m, PIPEMAXP).map(|v| v & 0x7ff)
}
fn buffer_size(m: &Rc<Machine>, p: u32) -> R<u32> {
    if p == 0 {
        return Ok(if read(m, DCPCFG)? & 0x100 != 0 {
            256
        } else {
            read(m, DCPMAXP)? & 0x7f
        });
    }
    max_packet(m, p)
}
fn pipe_cfg(m: &Rc<Machine>, p: u32) -> R<u32> {
    write(m, PIPESEL, p)?;
    read(m, PIPECFG)
}
fn current_pipe(m: &Rc<Machine>, p: u32, isel: u32) -> R<()> {
    loop {
        let others = read(m, CFIFOSEL)? & !(0x8000 | 0x20 | 0xf);
        write(m, CFIFOSEL, others | 0x8000 | isel | p)?;
        if read(m, CFIFOSEL)? & 0x2f == isel | p {
            return Ok(());
        }
    }
}
/// The FIFO of a pipe ready (FRDY): CFIFOCTR then.
async fn fifo_ready(m: &Rc<Machine>, p: u32, isel: u32) -> R<Option<u32>> {
    current_pipe(m, p, isel)?;
    for _ in 0..100 {
        let b = read(m, CFIFOCTR)?;
        if b & 0x2000 != 0 {
            return Ok(Some(b));
        }
        read(m, SYSCFG)?;
        read(m, SYSSTS0)?;
        wait(m, 0.01).await;
    }
    Ok(None)
}
fn set_width(m: &Rc<Machine>, bits: u32) -> R<()> {
    clear(m, CFIFOSEL, 0x0c00)?;
    if bits != 0 {
        set(m, CFIFOSEL, bits)?;
    }
    Ok(())
}
fn clear_buffer(m: &Rc<Machine>, p: u32) -> R<()> {
    set(m, ctr(p), 0x200)?;
    clear(m, ctr(p), 0x200)
}
fn set_counter(m: &Rc<Machine>, p: u32, n: u32) -> R<()> {
    set(m, tre(p), 0x100)?;
    write(m, tre(p) + 2, n)?;
    set(m, tre(p), 0x200)
}
fn clear_counter(m: &Rc<Machine>, p: u32) -> R<()> {
    clear(m, tre(p), 0x200)?;
    set(m, tre(p), 0x100)
}
fn configured_now(m: &Rc<Machine>) -> R<bool> {
    read(m, INTSTS0).map(|v| v & 0x70 == 0x30)
}
/// usb_speed_t from DVSTCTR0.RHST: 2 high, 1 full, else 0.
fn speed_now(m: &Rc<Machine>) -> R<u32> {
    Ok(match read(m, DVSTCTR0)? & 7 {
        3 => 2,
        2 => 1,
        _ => 0,
    })
}
async fn vbus(m: &Rc<Machine>) -> R<bool> {
    loop {
        let mut seen = [0; 3];
        for (i, v) in seen.iter_mut().enumerate() {
            if i > 0 {
                wait(m, 0.01).await;
            }
            *v = read(m, INTSTS0)? & 0x80;
        }
        if seen[0] == seen[1] && seen[1] == seen[2] {
            return Ok(seen[0] != 0);
        }
    }
}
/// The bytes the driver writes at a place of the program's buffer (any element type or a structure).
fn store(m: &Rc<Machine>, ptr: &Value, at: usize, bytes: &[u8], function: &str) -> R<()> {
    if bytes.is_empty() {
        return Ok(());
    }
    let cell_at = |i: usize| m.pointer_cell(ptr.clone(), &num(i as f64));
    let first = cell_at(0)?;
    if let Value::Struct(s) = m.get(&first)? {
        let ty = s.ty.clone();
        let size = m.type_size(&ty)? as usize;
        let mut all: Vec<f64> = Vec::new();
        let mut i = 0;
        while all.len() < at + bytes.len() {
            let value = m.get(&cell_at(i)?)?;
            all.extend(m.value_bytes(&value, &ty, function)?);
            i += 1;
        }
        for (i, b) in bytes.iter().enumerate() {
            all[at + i] = f64::from(*b);
        }
        for (i, part) in all.chunks(size.max(1)).enumerate() {
            let cell = cell_at(i)?;
            let owner = cell.owner_scope();
            let value = m.bytes_value(part, &ty, owner.as_ref(), function, false)?;
            m.set(&cell, value)?;
        }
        return Ok(());
    }
    let size = match first.ty() {
        Some(t) if &*t == "pointer" => 4,
        Some(t) => m.type_size(&t)? as usize,
        None => 1,
    };
    let mut k = 0;
    while k < bytes.len() {
        let at = at + k;
        let cell = cell_at(at / size)?;
        let old = f64::from(u32_of(&m.get(&cell)?));
        let mut merged = number_bytes(old, size, false);
        for slot in merged.iter_mut().skip(at % size) {
            let Some(b) = bytes.get(k) else {
                break;
            };
            *slot = f64::from(*b);
            k += 1;
        }
        let value = merged.iter().take(4).rev().fold(0.0, |v, b| v * 256.0 + b);
        m.set(&cell, num(value))?;
    }
    Ok(())
}
/// A usb_event_info_t's members from the driver's record (setup as its own structure).
fn members(m: &Rc<Machine>, info: &Info, event: u32) -> R<Vec<(&'static str, Value)>> {
    let setup = m.default_value("usb_setup_t", Some(&m.global_scope()), 0)?;
    if let Value::Struct(s) = &setup {
        put(s, "request_type", u(info.setup.kind));
        put(s, "request_value", u(info.setup.value));
        put(s, "request_index", u(info.setup.index));
        put(s, "request_length", u(info.setup.length));
    }
    Ok(vec![
        ("module_number", u(0)),
        ("device_address", u(0)),
        ("pipe", u(info.pipe)),
        ("type", u(info.class)),
        ("status", num(info.status)),
        ("event", u(event)),
        ("data_size", u(info.size)),
        ("setup", setup),
    ])
}
/// A structure of the program behind the control pointer, whatever its type (usb_ctrl_t is void).
fn control(m: &Rc<Machine>, ptr: &Value, function: &str) -> R<Rc<StructObj>> {
    let found = m
        .pointer_cell(ptr.clone(), &num(0.0))
        .and_then(|c| m.get(&c));
    match found {
        Ok(Value::Struct(s)) => Ok(s),
        _ => fail(format!("{function}: 구조체의 주소가 필요합니다.")),
    }
}
fn module_known(ctrl: &StructObj) -> bool {
    matches!(u32_of(&member(ctrl, "module_number")), 0 | 1)
}
impl Usb {
    /// usbfs_interrupt_handler: an interrupt job at the USBI priority while the request stands (a level).
    pub fn raise(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let ipl = {
            let d = self.state.borrow();
            if !d.irq_on {
                return Ok(());
            }
            d.ipl
        };
        let usb = self.clone();
        let run: NativeJob = Rc::new(move |m| {
            let (usb, m) = (usb.clone(), m.clone());
            Box::pin(async move { usb.isr(&m).map(|()| Value::Undefined) })
        });
        queue(
            m,
            "USBFS_INT",
            ipl,
            "usbfs_interrupt_handler",
            "USBFS:int",
            run,
        )
    }
    /// usb_pstd_usb_handler → usb_pstd_interrupt_handler: one cause a call, recorded for the task.
    fn isr(&self, m: &Rc<Machine>) -> R<()> {
        let intsts0 = read(m, INTSTS0)?;
        let [brdy, nrdy, bemp] = [read(m, BRDYSTS)?, read(m, NRDYSTS)?, read(m, BEMPSTS)?];
        let on = intsts0 & read(m, INTENB0)?;
        let brdy = brdy & read(m, BRDYENB)?;
        let nrdy = nrdy & read(m, NRDYENB)?;
        let bemp = bemp & read(m, BEMPENB)?;
        let record = if intsts0 & 0xff00 == 0 {
            (0, 0)
        } else if on & 0x4000 != 0 {
            write(m, INTSTS0, !0x4000)?;
            (0x12, 0)
        } else if on & 0x8000 != 0 {
            write(m, INTSTS0, !0x8000)?;
            (0x11, 0)
        } else if on & 0x2000 != 0 {
            write(m, INTSTS0, !0x2000)?;
            (0x13, 0)
        } else if on & 0x1000 != 0 {
            write(m, INTSTS0, !0x1000)?;
            (0x14, intsts0)
        } else if on & 0x0100 != 0 && brdy & 1 != 0 {
            clear_status(m, BRDYSTS, 1)?;
            (1, 1)
        } else if on & 0x0400 != 0 && bemp & 1 != 0 {
            clear_status(m, BEMPSTS, 1)?;
            (2, 1)
        } else if on & 0x0200 != 0 && nrdy & 1 != 0 {
            clear_status(m, NRDYSTS, 1)?;
            (3, 1)
        } else if on & 0x0800 != 0 {
            let status = read(m, INTSTS0)?;
            write(m, INTSTS0, !0x0800)?;
            if status & 7 == 6 {
                write(m, INTSTS0, !0x0008)?;
                (0, 0)
            } else {
                (0x15, status)
            }
        } else if on & 0x0100 != 0 {
            clear_status(m, BRDYSTS, brdy)?;
            (1, brdy)
        } else if on & 0x0400 != 0 {
            clear_status(m, BEMPSTS, bemp)?;
            (2, bemp)
        } else if on & 0x0200 != 0 {
            clear_status(m, NRDYSTS, nrdy)?;
            (3, nrdy)
        } else {
            (0, 0)
        };
        let mut d = self.state.borrow_mut();
        let at = d.record_at.0;
        d.records[at] = record;
        d.record_at.0 = (at + 1) % 8;
        Ok(())
    }
    fn enable(&self, m: &Rc<Machine>, off: u32, p: u32, on: bool) -> R<()> {
        if !on {
            return clear(m, off, 1 << p);
        }
        if off == BEMPENB {
            self.state.borrow_mut().skip[p as usize] = false;
        }
        set(m, off, 1 << p)
    }
    fn disable_all(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        ENABLES
            .iter()
            .try_for_each(|off| self.enable(m, *off, p, false))
    }
    // ---- FIFO data (usb_pstd_write_fifo / usb_pstd_read_fifo)
    fn fifo_write(&self, m: &Rc<Machine>, p: u32, count: u32) -> R<()> {
        let bytes: Vec<u8> = {
            let mut d = self.state.borrow_mut();
            let (place, at) = &mut d.data[p as usize];
            let from = *at;
            *at += count as usize;
            let all: &[u8] = match place {
                Place::Bytes(all) => all,
                _ => &[],
            };
            (from..from + count as usize)
                .map(|i| all.get(i).copied().unwrap_or(0))
                .collect()
        };
        let pairs = bytes.chunks_exact(2);
        let last = pairs.remainder().first().copied();
        for pair in pairs {
            write(m, CFIFO, u32::from(pair[0]) | u32::from(pair[1]) << 8)?;
        }
        if let Some(b) = last {
            set_width(m, 0)?;
            write_as(m, CFIFO, u32::from(b), 1)?;
            set_width(m, 0x0400)?;
        }
        Ok(())
    }
    fn fifo_read(&self, m: &Rc<Machine>, p: u32, count: u32) -> R<()> {
        let mut bytes: Vec<u8> = Vec::new();
        for _ in 0..count / 2 {
            let v = read(m, CFIFO)?;
            bytes.extend([v as u8, (v >> 8) as u8]);
        }
        if count & 1 != 0 {
            bytes.push(read(m, CFIFO)? as u8);
        }
        let (place, at) = self.state.borrow().data[p as usize].clone();
        if let Place::Program(ptr, function) = place {
            store(m, &ptr, at, &bytes, &function)?;
        }
        self.state.borrow_mut().data[p as usize].1 = at + count as usize;
        Ok(())
    }
    fn count(&self, p: u32) -> u32 {
        self.state.borrow().count[p as usize]
    }
    fn set_count(&self, p: u32, n: u32) {
        self.state.borrow_mut().count[p as usize] = n;
    }
    fn busy(&self, p: u32) -> bool {
        self.state.borrow().busy[p as usize]
    }
    // ---- usb_pstd_write_data / usb_pstd_read_data
    async fn write_data(&self, m: &Rc<Machine>, p: u32) -> R<Step> {
        let isel = if p == 0 { 0x20 } else { 0 };
        if fifo_ready(m, p, isel).await?.is_none() {
            return Ok(Step::Error);
        }
        let (size, packet, left) = (buffer_size(m, p)?, max_packet(m, p)?, self.count(p));
        let (count, end) = if left > size {
            (size, Step::More)
        } else if left == 0 || packet != 0 && left % packet != 0 {
            (left, Step::Short)
        } else if p == 0 {
            (left, Step::More)
        } else {
            (left, Step::End)
        };
        let was = pid(m, p)?;
        set_nak(m, p)?;
        self.fifo_write(m, p, count)?;
        if left < size {
            self.set_count(p, 0);
            if read(m, CFIFOCTR)? & 0x8000 == 0 {
                set(m, CFIFOCTR, 0x8000)?;
            }
        } else {
            self.set_count(p, left - count);
        }
        clear_status(m, BEMPSTS, 1 << p)?;
        if was == 1 {
            set_buf(m, p)?;
        }
        Ok(end)
    }
    async fn read_data(&self, m: &Rc<Machine>, p: u32) -> R<Step> {
        let Some(b) = fifo_ready(m, p, 0).await? else {
            return Ok(Step::Error);
        };
        let (there, packet, left) = (b & 0xfff, max_packet(m, p)?, self.count(p));
        let whole = packet == 0 || there % packet == 0;
        let (count, end) = if left < there {
            set_nak(m, p)?;
            self.set_count(p, there);
            (left, Step::Over)
        } else if left == there {
            if p == 0 && whole {
                (there, Step::More)
            } else {
                set_nak(m, p)?;
                (there, Step::End)
            }
        } else {
            let mut end = Step::More;
            for short in [there == 0, !whole] {
                if short {
                    end = Step::Short;
                    set_nak(m, p)?;
                }
            }
            (there, end)
        };
        if there == 0 {
            write(m, CFIFOCTR, 0x4000)?;
        } else {
            self.fifo_read(m, p, count)?;
        }
        self.set_count(p, self.count(p) - count);
        Ok(end)
    }
    async fn fifo_to_buffer(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        match self.read_data(m, p).await? {
            Step::More => Ok(()),
            Step::End => self.data_end(m, p, DATA_OK).await,
            Step::Short => self.data_end(m, p, DATA_SHORT).await,
            Step::Over => self.forced(m, p, DATA_OVER).await,
            Step::Error => self.forced(m, p, DATA_FIFO_ERR).await,
        }
    }
    async fn buffer_to_fifo(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        self.enable(m, BRDYENB, p, false)?;
        let next = match self.write_data(m, p).await? {
            Step::More => BRDYENB,
            Step::End | Step::Short => BEMPENB,
            _ => return self.forced(m, p, DATA_FIFO_ERR).await,
        };
        self.enable(m, next, p, true)?;
        self.enable(m, NRDYENB, p, true)
    }
    // ---- transfers (usb_pstd_transfer_start / end, send / receive start, data end, forced termination)
    async fn transfer_start(&self, m: &Rc<Machine>, p: u32) -> R<Started> {
        if p == 0 {
            return Ok(Started::Error);
        }
        if self.busy(p) && pipe_cfg(m, p)? & 0xc000 != 0xc000 {
            return Ok(Started::Overlap);
        }
        if !configured_now(m)? {
            return Ok(Started::Error);
        }
        self.state.borrow_mut().busy[p as usize] = true;
        if !configured_now(m)? {
            self.forced(m, p, DATA_ERR).await?;
        } else if pipe_cfg(m, p)? & 0x10 == 0 {
            self.receive_start(m, p)?;
        } else {
            self.send_start(m, p).await?;
        }
        Ok(Started::Ok)
    }
    /// The transfer of a pipe is what its FIFO works on now: its length.
    fn take(&self, p: u32) -> u32 {
        let d = &mut *self.state.borrow_mut();
        let t = &d.transfers[p as usize];
        d.count[p as usize] = t.length;
        d.data[p as usize] = (t.place.clone(), 0);
        t.length
    }
    async fn send_start(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        set_nak(m, p)?;
        self.take(p);
        clear_status(m, BEMPSTS, 1 << p)?;
        clear_status(m, BRDYSTS, 1 << p)?;
        self.buffer_to_fifo(m, p).await?;
        set_buf(m, p)
    }
    fn receive_start(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        set_nak(m, p)?;
        let length = self.take(p);
        current_pipe(m, p, 0)?;
        let packet = max_packet(m, p)?.max(1);
        if length != 0 {
            set_counter(m, p, length.div_ceil(packet))?;
        }
        set_buf(m, p)?;
        self.enable(m, BRDYENB, p, true)?;
        self.enable(m, NRDYENB, p, true)
    }
    /// The end of a pipe's transfer: what was left goes into it, then the class driver's completion.
    async fn finish(&self, m: &Rc<Machine>, p: u32, status: u32) -> R<()> {
        {
            let d = &mut *self.state.borrow_mut();
            if !d.busy[p as usize] {
                return Ok(());
            }
            d.transfers[p as usize].length = d.count[p as usize];
        }
        read(m, ctr(p))?;
        self.complete(m, p, status).await?;
        self.state.borrow_mut().busy[p as usize] = false;
        Ok(())
    }
    async fn data_end(&self, m: &Rc<Machine>, p: u32, status: u32) -> R<()> {
        set_nak(m, p)?;
        self.disable_all(m, p)?;
        clear_counter(m, p)?;
        self.finish(m, p, status).await
    }
    async fn forced(&self, m: &Rc<Machine>, p: u32, status: u32) -> R<()> {
        set_nak(m, p)?;
        self.disable_all(m, p)?;
        clear_counter(m, p)?;
        if read(m, CFIFOSEL)? & 0xf == p {
            current_pipe(m, 0, 0)?;
        }
        clear_buffer(m, p)?;
        set(m, ctr(p), 0x2000)?;
        self.finish(m, p, status).await
    }
    /// usb_pcdc_read_complete / usb_pcdc_write_complete
    async fn complete(&self, m: &Rc<Machine>, p: u32, status: u32) -> R<()> {
        let (event, info) = {
            let d = self.state.borrow();
            let t = &d.transfers[p as usize];
            if !d.connected || t.complete == Complete::Nothing {
                return Ok(());
            }
            let (event, class, status, size) = if t.complete == Complete::Read {
                let status = match status {
                    DATA_OK => SUCCESS,
                    DATA_SHORT => SIZE_SHORT,
                    DATA_OVER => SIZE_OVER,
                    _ => FAILED,
                };
                let size = t.asked.wrapping_sub(t.length);
                (EV_READ_COMPLETE, PCDC, status, size)
            } else {
                let class = if d.bulk_in == p { PCDC } else { PCDCC };
                let status = if status == DATA_NONE { SUCCESS } else { FAILED };
                (EV_WRITE_COMPLETE, class, status, 0)
            };
            let info = Info {
                pipe: p,
                class,
                status,
                size,
                ..Info::default()
            };
            (event, info)
        };
        self.event(m, event, info).await
    }
    /// usb_set_event: into the queue of 10 (an overrun overwrites), and to the callback at once when there is one.
    async fn event(&self, m: &Rc<Machine>, event: u32, info: Info) -> R<()> {
        let name = {
            let mut d = self.state.borrow_mut();
            let at = d.event_at.0;
            d.events[at] = (event, info);
            d.event_at.0 = (at + 1) % 10;
            d.callback.clone()
        };
        if name.is_empty() {
            return Ok(());
        }
        // (usb_callback_args_t is usb_event_info_t: the structure is made by that name.)
        let fields = members(m, &info, event)?;
        callback(m, &name, "usb_event_info_t", fields).await
    }
    async fn simple_event(&self, m: &Rc<Machine>, event: u32) -> R<()> {
        self.event(m, event, Info::default()).await
    }
    // ---- usb_pstd_pcd_task / usb_pstd_interrupt
    async fn task(&self, m: &Rc<Machine>) -> R<()> {
        let (kind, status) = {
            let d = self.state.borrow();
            if d.record_at.0 == d.record_at.1 {
                return Ok(());
            }
            d.records[d.record_at.1]
        };
        self.interrupt(m, kind, status).await?;
        let mut d = self.state.borrow_mut();
        d.record_at.1 = (d.record_at.1 + 1) % 8;
        Ok(())
    }
    async fn interrupt(&self, m: &Rc<Machine>, kind: u32, status: u32) -> R<()> {
        match kind {
            1 => self.ready_pipes(m, status).await,
            2 => self.empty_pipes(m, status).await,
            0x12 => {
                self.simple_event(m, EV_RESUME).await?;
                write(m, INTSTS0, !0x4000)?;
                clear(m, INTENB0, 0x4000)
            }
            0x11 => {
                if vbus(m).await? {
                    wait(m, 10.0).await;
                    set(m, SYSCFG, 0x10)
                } else {
                    self.detach_process(m).await
                }
            }
            // Default; suspend (0x40-0x70) is not modelled
            0x14 if status & 0x70 == 0x10 => self.bus_reset(m).await,
            0x15 => self.control_stage(m, status & 7).await,
            // NRDY (3): the model raises none (and the driver acts only on isochronous pipes)
            _ => Ok(()),
        }
    }
    async fn control_stage(&self, m: &Rc<Machine>, stage: u32) -> R<()> {
        if matches!(stage, 1 | 3 | 5) {
            write(m, INTSTS0, !0x0008)?;
            let setup = Setup {
                kind: read(m, USBREQ)?,
                value: read(m, USBVAL)?,
                index: read(m, USBINDX)?,
                length: read(m, USBLENG)?,
            };
            self.state.borrow_mut().setup = setup;
        }
        let setup = self.state.borrow().setup;
        if setup.kind & 0x60 != 0 {
            return self.class_request(m, setup, stage).await;
        }
        match stage {
            0 => {
                self.state.borrow_mut().pipe0_request = false;
                self.state.borrow_mut().std_request = false;
                self.configured(m, setup).await
            }
            1 => self.get_descriptor(m, setup).await,
            3 => set_pid(m, 0, 2), // usb_pstd_stand_req2: SET_DESCRIPTOR and the rest STALL
            2 | 4 | 5 => self.status_stage(m, setup, stage).await,
            _ => self.control_end(m, DATA_ERR),
        }
    }
    async fn detach_process(&self, m: &Rc<Machine>) -> R<()> {
        clear(m, SYSCFG, 0x10)?;
        self.state.borrow_mut().configuration = 0;
        for p in 1..=9 {
            if self.used(p) {
                self.forced(m, p, DATA_STOP).await?;
                self.clear_pipe(m, p)?;
            }
        }
        self.detach(m).await
    }
    async fn detach(&self, m: &Rc<Machine>) -> R<()> {
        if std::mem::take(&mut self.state.borrow_mut().connected) {
            self.simple_event(m, EV_DETACH).await?;
        }
        Ok(())
    }
    /// usb_pstd_bus_reset → usb_peri_devdefault: the pipes from the configuration descriptor, then USB_STATUS_DEFAULT.
    async fn bus_reset(&self, m: &Rc<Machine>) -> R<()> {
        self.state.borrow_mut().configuration = 0;
        speed_now(m)?;
        self.detach(m).await?;
        {
            let d = &mut *self.state.borrow_mut();
            if let Some(kind) = d.descriptor.get_mut(1) {
                *kind = 2;
            }
            d.clear_pipes();
            let table = d.descriptor.clone();
            let byte = |i: usize| table.get(i).copied().unwrap_or(0);
            let length = usize::from(byte(2)) | usize::from(byte(3)) << 8;
            let (mut at, mut class) = (usize::from(byte(0)), 0);
            while at < length {
                if byte(at + 1) == 4 {
                    class = byte(at + 5);
                }
                if byte(at + 1) == 5 {
                    d.add_pipe(&table[at..(at + 7).min(table.len())], class);
                }
                if byte(at) == 0 {
                    break;
                }
                at += usize::from(byte(at));
            }
        }
        self.simple_event(m, EV_DEFAULT).await?;
        write(m, DCPCFG, 0)?;
        write(m, DCPMAXP, u32::from(DEVICE[7]))
    }
    fn used(&self, p: u32) -> bool {
        self.state.borrow().pipes[p as usize].used
    }
    fn setup_pipe(&self, m: &Rc<Machine>, p: u32, pipe: Pipe) -> R<()> {
        write(m, PIPESEL, p)?;
        write(m, PIPECFG, pipe.cfg)?;
        write(m, PIPEMAXP, pipe.maxp)?;
        write(m, PIPEPERI, 0)?;
        write(m, PIPESEL, 0)?;
        set(m, ctr(p), 0x100)?;
        clear_buffer(m, p)?;
        set(m, ctr(p), 0x2000)
    }
    fn init_pipe(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        self.state.borrow_mut().busy[p as usize] = false;
        self.disable_all(m, p)?;
        clear_stall(m, p)?;
        let pipe = self.state.borrow().pipes[p as usize];
        self.setup_pipe(m, p, pipe)?;
        STATUSES
            .iter()
            .try_for_each(|off| clear_status(m, *off, 1 << p))
    }
    fn clear_pipe(&self, m: &Rc<Machine>, p: u32) -> R<()> {
        self.state.borrow_mut().busy[p as usize] = false;
        clear_stall(m, p)?;
        self.disable_all(m, p)?;
        current_pipe(m, 0, 0)?;
        self.setup_pipe(m, p, Pipe::default())?;
        clear_counter(m, p)?;
        STATUSES
            .iter()
            .try_for_each(|off| clear_status(m, *off, 1 << p))
    }
    // ---- control transfers (r_usb_pcontrolrw.c)
    fn control_start(&self, m: &Rc<Machine>, size: u32, place: Place, isel: u32) -> R<()> {
        {
            let mut d = self.state.borrow_mut();
            d.pipe0_request = true;
            d.count[0] = size;
            d.data[0] = (place, 0);
        }
        current_pipe(m, 0, isel)?;
        write(m, CFIFOCTR, 0x4000)
    }
    async fn control_read(&self, m: &Rc<Machine>, size: u32, bytes: Vec<u8>) -> R<()> {
        self.control_start(m, size, Place::Bytes(bytes), 0x20)?;
        clear_status(m, BEMPSTS, 1)?;
        let end = self.write_data(m, 0).await?;
        if end == Step::Error {
            return Ok(());
        }
        if end != Step::Short {
            self.enable(m, BEMPENB, 0, true)?;
        }
        self.enable(m, NRDYENB, 0, true)?;
        set_buf(m, 0)
    }
    fn control_write(&self, m: &Rc<Machine>, size: u32, place: Place) -> R<()> {
        self.control_start(m, size, place, 0)?;
        self.enable(m, BRDYENB, 0, true)?;
        self.enable(m, NRDYENB, 0, true)?;
        set_buf(m, 0)
    }
    fn control_end(&self, m: &Rc<Machine>, status: u32) -> R<()> {
        {
            let mut d = self.state.borrow_mut();
            d.pipe0_request = false;
            d.std_request = false;
        }
        for off in [BEMPENB, BRDYENB, NRDYENB] {
            self.enable(m, off, 0, false)?;
        }
        set_width(m, 0x0400)?;
        match status {
            DATA_ERR | DATA_OVER => set_pid(m, 0, 2),
            DATA_STOP => set_nak(m, 0),
            _ => set(m, DCPCTR, 0x0004),
        }
    }
    async fn ready_pipes(&self, m: &Rc<Machine>, bits: u32) -> R<()> {
        if bits & 1 != 0 {
            return match self.read_data(m, 0).await? {
                Step::End | Step::Short => self.enable(m, BRDYENB, 0, false),
                Step::More => set_buf(m, 0),
                Step::Over => {
                    write(m, CFIFOCTR, 0x4000)?;
                    self.control_end(m, DATA_OVER)
                }
                Step::Error => self.control_end(m, DATA_ERR),
            };
        }
        for p in (1..=9).filter(|p| bits & (1 << p) != 0) {
            clear_status(m, BEMPSTS, 1 << p)?;
            if !self.busy(p) {
                continue;
            }
            if pipe_cfg(m, p)? & 0x10 != 0 {
                self.buffer_to_fifo(m, p).await?;
            } else {
                self.fifo_to_buffer(m, p).await?;
            }
        }
        Ok(())
    }
    async fn empty_pipes(&self, m: &Rc<Machine>, bits: u32) -> R<()> {
        if bits & 1 != 0 {
            return match self.write_data(m, 0).await? {
                Step::End | Step::Short => self.enable(m, BEMPENB, 0, false),
                Step::More => set_buf(m, 0),
                _ => self.control_end(m, DATA_ERR),
            };
        }
        for p in (1..=9).filter(|p| bits & (1 << p) != 0) {
            if !self.busy(p) || p <= 5 && self.state.borrow().skip[p as usize] {
                continue;
            }
            if pid(m, p)? & 2 != 0 {
                self.forced(m, p, DATA_STALL).await?;
            } else if p > 5 {
                self.data_end(m, p, DATA_NONE).await?;
            } else if read(m, ctr(p))? & 0x4000 == 0 {
                self.state.borrow_mut().skip[p as usize] = true;
                self.data_end(m, p, DATA_NONE).await?;
            } else {
                self.enable(m, BEMPENB, p, true)?;
            }
        }
        Ok(())
    }
    // ---- standard requests (r_usb_pstdrequest.c) the PC sends
    /// usb_pstd_stand_req0: SET_CONFIGURATION took effect.
    async fn configured(&self, m: &Rc<Machine>, setup: Setup) -> R<()> {
        if setup.kind & 0xff00 != 0x0900 {
            return Ok(());
        }
        {
            let mut d = self.state.borrow_mut();
            let old = std::mem::replace(&mut d.configuration, setup.value);
            if old == setup.value {
                return Ok(());
            }
            d.connected = true;
        }
        self.simple_event(m, EV_CONFIGURED).await
    }
    /// usb_pstd_stand_req1: GET_DESCRIPTOR of the device and the configuration; the PC sends no other (string,
    /// qualifier and other-speed descriptors are not requested).
    async fn get_descriptor(&self, m: &Rc<Machine>, q: Setup) -> R<()> {
        let table = match q.value {
            0x0100 => DEVICE.to_vec(),
            0x0200 => self.state.borrow().descriptor.clone(),
            _ => Vec::new(),
        };
        if q.kind & 0xff1f != 0x0600 || q.index != 0 || table.is_empty() {
            return set_pid(m, 0, 2);
        }
        let length = if q.value == 0x0100 {
            u32::from(table[0])
        } else {
            u32::from(table[2]) | u32::from(table[3]) << 8
        };
        self.control_read(m, q.length.min(length), table).await
    }
    /// usb_pstd_stand_req3 (no data stage), usb_pstd_stand_req4 / req5 (status stages)
    async fn status_stage(&self, m: &Rc<Machine>, q: Setup, stage: u32) -> R<()> {
        let request = q.kind & 0xff00;
        let taken = match stage {
            5 => {
                let number = u32::from(self.state.borrow().descriptor.get(5).copied().unwrap_or(0));
                request == 0x0900
                    && q.kind & 0x1f == 0
                    && (q.value == number || q.value == 0)
                    && q.index == 0
                    && q.length == 0
            }
            2 => matches!(request, 0x0000 | 0x0600 | 0x0800 | 0x0a00 | 0x0c00),
            _ => request == 0x0700,
        };
        if taken {
            set_buf(m, 0)?;
        } else {
            set_pid(m, 0, 2)?;
        }
        if stage == 5 && taken && q.value > 0 && q.value != self.state.borrow().configuration {
            let used: Vec<u32> = (1..=9).filter(|p| self.used(*p)).collect();
            for p in &used {
                self.clear_pipe(m, *p)?;
            }
            for p in used {
                if read(m, CFIFOSEL)? & 0xf == p {
                    current_pipe(m, 0, 0)?;
                }
                read(m, D0FIFOSEL)?;
                read(m, D1FIFOSEL)?;
                self.init_pipe(m, p)?;
            }
        }
        if self.state.borrow().std_request {
            let info = Info {
                setup: q,
                class: CLASS_REQUEST,
                ..Info::default()
            };
            self.event(m, EV_REQUEST_COMPLETE, info).await?;
            self.state.borrow_mut().std_request = false;
        }
        self.control_end(m, 0)
    }
    /// usb_peri_class_request (class and vendor requests) and usb_peri_other_request
    async fn class_request(&self, m: &Rc<Machine>, q: Setup, stage: u32) -> R<()> {
        let mut info = Info {
            setup: q,
            class: CLASS_REQUEST,
            ..Info::default()
        };
        if !matches!(q.kind & 0x60, 0x20 | 0x40) {
            return self.event(m, EV_REQUEST, info).await;
        }
        match stage {
            0 => {
                let mut d = self.state.borrow_mut();
                d.pipe0_request = false;
                d.std_request = false;
                return Ok(());
            }
            1 | 3 => return self.event(m, EV_REQUEST, info).await,
            5 => self.event(m, EV_REQUEST, info).await?,
            2 | 4 => {
                set_buf(m, 0)?;
                if stage == 4 {
                    info.size = q.length.wrapping_sub(self.count(0));
                }
                self.event(m, EV_REQUEST_COMPLETE, info).await?;
                self.state.borrow_mut().std_request = false;
            }
            _ => return self.control_end(m, DATA_ERR),
        }
        self.control_end(m, 0)
    }
    // ---- the API
    /// R_USB_InfoGet without writing a structure: the state and the speed, or the error.
    fn info(&self, m: &Rc<Machine>, ctrl: &StructObj) -> R<Result<(u32, u32), f64>> {
        if !module_known(ctrl) {
            return Ok(Err(PARAMETER));
        }
        if self.state.borrow().open_class == 0 {
            return Ok(Err(FAILED));
        }
        let status = match read(m, INTSTS0)? & 0x70 {
            0x00 => EV_DETACH,
            0x10 => EV_DEFAULT,
            0x20 => EV_ADDRESS,
            0x30 => EV_CONFIGURED,
            _ => EV_SUSPEND,
        };
        Ok(Ok((status, speed_now(m)?)))
    }
    async fn open(&self, m: &Rc<Machine>, args: &[Value], function: &str) -> R<f64> {
        let ctrl = control(m, &args[0], function)?;
        let cfg = struct_at(m, &args[1], "usb_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        let module = f("module_number");
        if module != 0.0 && module != 1.0 {
            return Ok(PARAMETER);
        }
        let class = to_int32(f("type")) as u32 & 0x7f;
        set_field(m, &ctrl, "module_number", module)?;
        set_field(m, &ctrl, "type", f64::from(class))?;
        // p_ctrl->p_context and g_usb_apl_callback from the configuration Open is given (its p_usb_apl_callback, NULL:
        // none).
        put(&ctrl, "p_context", member(&cfg, "p_context"));
        self.state.borrow_mut().callback = match member(&cfg, "p_usb_apl_callback") {
            Value::Func(name) => name,
            _ => Rc::from(""),
        };
        let (speed, host) = (f("usb_speed"), f("usb_mode") == 1.0);
        let peripheral_class = matches!(class, 0 | 4 | 10 | 16 | 6 | 9 | 7 | 8);
        let host_class = matches!(class, 11 | 13 | 14 | 15 | 17 | 18 | 19);
        let refused = ![0.0, 1.0, 2.0].contains(&speed) && !host
            || module == 1.0
            || speed == 2.0
            || if peripheral_class {
                f("usb_mode") != 2.0 || speed == 0.0 || !member(&cfg, "p_usb_reg").truthy()
            } else {
                !host_class || !host
            };
        if refused {
            return Ok(PARAMETER);
        }
        {
            let d = &mut *self.state.borrow_mut();
            if d.init {
                return Ok(BUSY);
            }
            if !host {
                d.mode = 2;
            }
            d.init = true;
            d.event_at = (0, 0);
            d.events = Default::default();
            d.open_class = 0;
            d.transfers = Default::default();
            // Host mode is not in this build (USB_CFG_MODE peripheral): the driver goes on to return FSP_SUCCESS without
            // starting anything.
            if host {
                return Ok(SUCCESS);
            }
            // usb_module_start
            if d.running {
                return Ok(BUSY);
            }
            d.running = true;
            // usb_pdriver_init / usb_peri_registration: the template's descriptors (a copy the bus reset may change)
            d.setup = Setup::default();
            d.pipe0_request = false;
            d.std_request = false;
            d.connected = false;
            d.configuration = 0;
            d.count = [0; 10];
            d.data = Default::default();
            d.busy = [false; 10];
            d.descriptor = CONFIGURATION.to_vec();
            for event in &mut d.events {
                event.0 = EV_NONE;
            }
        }
        abi::host_fn(m, "usbfs.stop", &[Value::Bool(false)])?;
        // usb_cpu_usbint_init
        write_as(m, DPUSR0R_FS, read_as(m, DPUSR0R_FS, 4)? & !0x10, 4)?;
        if f("irq") >= 0.0 {
            let mut d = self.state.borrow_mut();
            d.irq_on = true;
            d.ipl = f("ipl");
        }
        // hw_usb_pmodule_init
        loop {
            set(m, SYSCFG, 0x0400)?;
            if read(m, SYSCFG)? & 0x0400 != 0 {
                break;
            }
        }
        clear(m, SYSCFG, 0x0020)?;
        set(m, SYSCFG, 0x0001)?;
        for off in [CFIFOSEL, D0FIFOSEL, D1FIFOSEL] {
            write(m, off, 0x0400)?;
        }
        write(m, INTENB0, 0x0400 | 0x0100 | 0x8000 | 0x1000 | 0x0800)?;
        if vbus(m).await? {
            wait(m, 10.0).await;
            set(m, SYSCFG, 0x0010)?;
        }
        self.state.borrow_mut().open_class |= 1 << IN_PCDC | 1 << IN_PCDCC;
        Ok(SUCCESS)
    }
    fn close(&self, m: &Rc<Machine>) -> R<f64> {
        // usb_module_stop: usb_module_register_clear, then the module stop bit
        write(m, DVSTCTR0, 0)?;
        write(m, DCPCTR, 0x0080)?;
        for i in 0..9 {
            write(m, 0x70 + i * 2, 0)?;
        }
        for off in [
            BRDYENB, NRDYENB, BEMPENB, INTENB0, 0x32, BRDYSTS, NRDYSTS, BEMPSTS,
        ] {
            write(m, off, 0)?;
        }
        for bit in [0x10, 0x20, 0x40, 0x01] {
            clear(m, SYSCFG, bit)?;
        }
        {
            let d = &mut *self.state.borrow_mut();
            if !d.running {
                return Ok(USB_NOT_OPEN);
            }
            d.running = false;
            d.init = false;
            d.descriptor = Vec::new();
            d.clear_pipes();
            d.open_class = 0;
            d.mode = 0;
        }
        abi::host_fn(m, "usbfs.stop", &[Value::Bool(true)])?;
        Ok(SUCCESS)
    }
    /// R_USB_Read, R_USB_Write and R_USB_Stop.
    async fn data(&self, m: &Rc<Machine>, name: &str, args: &[Value], function: &str) -> R<f64> {
        let a = |i: usize| arg(args, i);
        let stop = name == "Stop";
        let class = a(if stop { 2 } else { 3 });
        let peripheral = self.state.borrow().mode == 2;
        let known = number(&class) >= f64::from(PCDC) && number(&class) < f64::from(CLASS_END);
        if peripheral && !known {
            return Ok(PARAMETER);
        }
        let (buffer, size) = (a(1), a(2));
        match name {
            "Read" if !buffer.truthy() || !size.truthy() => return Ok(ASSERTION),
            "Write" if !buffer.truthy() && size.truthy() => return Ok(ASSERTION),
            "Stop" if !is_zero(&buffer) && number(&buffer) != 1.0 => return Ok(PARAMETER),
            _ => {}
        }
        let ctrl = control(m, &args[0], function)?;
        if !module_known(&ctrl) {
            return Ok(PARAMETER);
        }
        let class = u32_of(&class) & 0x7f;
        let outwards = u32_of(&buffer);
        let refused = match name {
            "Read" => matches!(
                class,
                IN_PCDCC | IN_PCDCC2 | IN_PVND | IN_HVND | IN_HMSC | IN_PMSC
            ),
            "Write" => matches!(class, IN_HCDCC | IN_PVND | IN_HVND | IN_HMSC | IN_PMSC),
            _ => {
                matches!(class, IN_PVND | IN_HVND | IN_HMSC | IN_PMSC)
                    || class == IN_HCDCC && outwards == 1
                    || matches!(class, IN_PCDCC | IN_PCDCC2) && outwards == 0
            }
        };
        let opened = self.state.borrow().open_class >> (class & 31) & 1 != 0;
        if refused || !stop && !opened {
            return Ok(PARAMETER);
        }
        if peripheral {
            set_field(m, &ctrl, "type", f64::from(class))?;
        }
        let status = match self.info(m, &ctrl)? {
            Ok((status, _)) => status,
            Err(_) if stop => return Ok(FAILED),
            Err(code) => return Ok(code),
        };
        if status != EV_CONFIGURED {
            return Ok(FAILED);
        }
        let of = |outwards: u32| self.state.borrow().pipe_of[(class * 2 + outwards) as usize & 63];
        let started = match name {
            "Read" => {
                // usb_data_read
                let pipe = of(0);
                let asked = u32_of(&size);
                let complete = match class {
                    IN_PCDC | IN_PCDC2 => Complete::Read,
                    _ => Complete::Nothing,
                };
                self.state.borrow_mut().transfers[pipe as usize] = Transfer {
                    asked,
                    place: Place::Program(buffer, function.into()),
                    length: asked,
                    complete,
                };
                self.transfer_start(m, pipe).await?
            }
            "Write" => {
                // usb_data_write: the bytes, or the SERIAL_STATE notification with the first two of them for the
                // interrupt IN pipe
                let pipe = of(1);
                let notify = pipe == self.state.borrow().int_in;
                let length = u32_of(&size);
                let mut bytes: Vec<u8> = Vec::new();
                if size.truthy() {
                    let count = length.max(if notify { 2 } else { 0 }) as usize;
                    let given = m.read_bytes(&buffer, count, function)?;
                    bytes = given.into_iter().map(|b| b as u8).collect();
                }
                if notify {
                    let state = |i: usize| bytes.get(i).copied().unwrap_or(0);
                    bytes = vec![0xa1, 0x20, 0, 0, 0, 0, 2, 0, state(0), state(1)];
                }
                let complete = match class {
                    0..=3 => Complete::Write,
                    _ => Complete::Nothing,
                };
                self.state.borrow_mut().transfers[pipe as usize] = Transfer {
                    asked: 0,
                    place: Place::Bytes(bytes),
                    length: if notify { 10 } else { length },
                    complete,
                };
                self.transfer_start(m, pipe).await?
            }
            _ => {
                let pipe = of(outwards);
                if pipe == 0 || !self.busy(pipe) {
                    return Ok(FAILED);
                }
                self.forced(m, pipe, DATA_STOP).await?;
                Started::Ok
            }
        };
        Ok(match started {
            Started::Ok => SUCCESS,
            Started::Overlap => BUSY,
            Started::Error => FAILED,
        })
    }
    /// R_USB_EventGet: the driver's task handles one interrupt record, then the oldest event (with its
    /// usb_event_info_t) is returned; USB_STATUS_NONE without one.
    async fn event_get(&self, m: &Rc<Machine>, args: &[Value], function: &str) -> R<f64> {
        let given = arg(args, 1);
        out(m, &given, f64::from(EV_NONE), function)?;
        if self.state.borrow().init {
            self.task(m).await?;
        }
        let (event, info) = {
            let d = self.state.borrow();
            if d.event_at.0 == d.event_at.1 {
                return Ok(SUCCESS);
            }
            d.events[d.event_at.1]
        };
        let ctrl = control(m, &arg(args, 0), function)?;
        for (key, value) in members(m, &info, 0)? {
            put(&ctrl, key, value);
        }
        for key in ["p_data", "p_context", "p_transfer_tx", "p_transfer_rx"] {
            put(&ctrl, key, num(0.0));
        }
        out(m, &given, f64::from(event), function)?;
        let mut d = self.state.borrow_mut();
        d.event_at.1 = (d.event_at.1 + 1) % 10;
        Ok(SUCCESS)
    }
    async fn call(&self, m: &Rc<Machine>, function: &str, args: Vec<Value>) -> R<f64> {
        let a = |i: usize| arg(&args, i);
        let name = function.strip_prefix("R_USB_").unwrap_or(function);
        if name == "EventGet" {
            return self.event_get(m, &args, function).await;
        }
        let second = matches!(
            name,
            "Open" | "InfoGet" | "PeriControlDataGet" | "PeriControlDataSet"
        );
        if !a(0).truthy() || second && !a(1).truthy() {
            return Ok(ASSERTION);
        }
        match name {
            "Open" => return self.open(m, &args, function).await,
            "Read" | "Write" | "Stop" => return self.data(m, name, &args, function).await,
            "Callback" => {
                self.state.borrow_mut().callback = callback_name(m, &a(0))?;
                return Ok(SUCCESS);
            }
            "PullUp" => {
                let state = a(1);
                if !is_zero(&state) && !matches!(state, Value::Num(n) if n == 1.0) {
                    return Ok(PARAMETER);
                }
                if is_zero(&state) {
                    clear(m, SYSCFG, 0x10)?;
                } else {
                    set(m, SYSCFG, 0x10)?;
                }
                return Ok(SUCCESS);
            }
            _ => {}
        }
        let ctrl = control(m, &a(0), function)?;
        if name == "Close" {
            return if module_known(&ctrl) {
                self.close(m)
            } else {
                Ok(PARAMETER)
            };
        }
        let (status, speed) = match self.info(m, &ctrl)? {
            Ok(info) => info,
            Err(code) => return Ok(if name == "InfoGet" { code } else { FAILED }),
        };
        match name {
            "InfoGet" => {
                let v = struct_at(m, &a(1), "usb_info_t", function)?;
                for (key, value) in [
                    ("device_status", status),
                    ("class_type", 0),
                    ("speed", speed),
                    ("bcport", 0),
                ] {
                    set_field(m, &v, key, f64::from(value))?;
                }
            }
            "PeriControlStatusSet" => {
                if let Some(cell) = ctrl.field("status") {
                    m.set(&cell, a(1))?;
                }
                clear(m, DCPCTR, 3)?;
                set(m, DCPCTR, if is_zero(&a(1)) { 1 } else { 2 })?;
            }
            _ => {
                {
                    let mut d = self.state.borrow_mut();
                    if d.mode != 2 {
                        return Ok(SUCCESS);
                    }
                    if d.pipe0_request {
                        return Ok(BUSY);
                    }
                    d.std_request = true;
                }
                let size = u32_of(&a(2));
                if name == "PeriControlDataGet" {
                    self.control_write(m, size, Place::Program(a(1), function.into()))?;
                } else {
                    let bytes = m.read_bytes(&a(1), size as usize, function)?;
                    let bytes = bytes.into_iter().map(|b| b as u8).collect();
                    self.control_read(m, size, bytes).await?;
                }
            }
        }
        Ok(SUCCESS)
    }
}
impl State {
    fn clear_pipes(&mut self) {
        self.pipes = Default::default();
        self.bulk_in = 0;
        self.bulk_out = 0;
        self.int_in = 0;
    }
    /// usb_pstd_set_pipe_table / usb_pstd_get_pipe_no for an endpoint descriptor (CDC data interface: bulk on pipes 1-5;
    /// CDC control: interrupt IN on 6-9).
    fn add_pipe(&mut self, descriptor: &[u8], class: u8) {
        let byte = |i: usize| u32::from(descriptor.get(i).copied().unwrap_or(0));
        let (kind, inwards) = (byte(3) & 3, byte(2) & 0x80 != 0);
        let direction = if inwards { 0x10 } else { 0 };
        let (cfg, pipe) = if class == 0x0a && kind == 2 {
            let taken = if inwards { self.bulk_in } else { self.bulk_out };
            let free = (1..=5).find(|p| !self.pipes[*p as usize].used);
            let Some(pipe) = free.filter(|_| taken == 0) else {
                return;
            };
            if inwards {
                self.bulk_in = pipe;
                self.pipe_of[1] = pipe;
            } else {
                self.bulk_out = pipe;
                self.pipe_of[0] = pipe;
            }
            let wide = if inwards { 0 } else { 0x0080 };
            (0x4000 | 0x0200 | direction | wide, pipe)
        } else if class == 0x02 && kind == 3 && inwards {
            let free = (6..=9).find(|p| !self.pipes[*p as usize].used);
            let Some(pipe) = free.filter(|_| self.int_in == 0) else {
                return;
            };
            self.int_in = pipe;
            self.pipe_of[IN_PCDCC as usize * 2 + 1] = pipe;
            (0x8000 | direction, pipe)
        } else {
            return;
        };
        self.pipes[pipe as usize] = Pipe {
            used: true,
            cfg: cfg | byte(2) & 0x0f,
            maxp: byte(4) | byte(5) << 8,
        };
    }
}
const CALLS: [&str; 12] = [
    "Open",
    "Close",
    "Read",
    "Write",
    "Stop",
    "InfoGet",
    "EventGet",
    "Callback",
    "PeriControlDataGet",
    "PeriControlDataSet",
    "PeriControlStatusSet",
    "PullUp",
];
pub fn start(fsp: &Rc<Fsp>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Option<Run<Value>> {
    let short = name.strip_prefix("R_USB_")?;
    if !CALLS.contains(&short) {
        return None;
    }
    let (usb, m, name) = (fsp.usb.clone(), m.clone(), name.to_string());
    Some(Box::pin(
        async move { usb.call(&m, &name, args).await.map(num) },
    ))
}
