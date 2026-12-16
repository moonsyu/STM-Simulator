//! R_CAN_* (r_can, normal mailbox mode, no FIFO; feature 40): FSP 6.6 r_can.c function by function, in the
//! configuration the app generates (r_can_cfg.h: CAN_CFG_PARAM_CHECKING_ENABLE 1, CAN_CFG_FIFO_SUPPORT 0), on the
//! emulator's CAN0 model with its virtual node — so the checks and their return codes, the register sequences, the
//! interrupts (can_error_isr, can_rx_isr, can_tx_isr at the configuration's ipl, raised again while a cause remains)
//! and the callback's events and frames are the driver's, and both engines share one model of the hardware and the bus.
//!
//! Differences from the driver: the members of the callback's argument the driver leaves unset (an uninitialised local
//! in the receive and transmit ISRs: `error`, and the frame of a transmit event) are 0 here, and so are the bytes of
//! frame.data past the DLC; can_instance_ctrl_t.p_reg is a void * (no register block in the interpreter) and is not
//! set; g_can0.p_api is NULL.

use super::*;
use crate::interp::exec::stop;
use crate::interp::Request;

const INIT_FAILED: f64 = 60002.0;
const TRANSMIT_NOT_READY: f64 = 60003.0;
const RECEIVE_MAILBOX: f64 = 60004.0;
const CAN_OPEN: u32 = 0x5243_414e;
const XTAL_HZ: f64 = 24e6;
// R_CAN0 register offsets (R7FA6E10F.h).
const MB: u32 = 0x200;
const MKR: u32 = 0x400;
const MKIVLR: u32 = 0x428;
const MIER: u32 = 0x42c;
const MCTL: u32 = 0x820;
const CTLR: u32 = 0x840;
const STR: u32 = 0x842;
const BCR: u32 = 0x844;
const EIER: u32 = 0x84c;
const EIFR: u32 = 0x84d;
const RECR: u32 = 0x84e;
const TECR: u32 = 0x84f;
const ECSR: u32 = 0x850;
const MSSR: u32 = 0x852;
const MSMR: u32 = 0x853;
const TCR: u32 = 0x858;
// can_operation_mode_t
const NORMAL: u32 = 0;
const RESET: u32 = 1;
const HALT: u32 = 2;
const SLEEP: u32 = 5;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Error,
    Receive,
    Transmit,
}
/// The three interrupts: vector, ISR, key of the job (the JavaScript side gives the events the numbers 0, 1, 2).
const LINES: [(Kind, &str, &str, &str); 3] = [
    (Kind::Error, "CAN0_ERROR", "can_error_isr", "CAN0:error"),
    (Kind::Receive, "CAN0_MAILBOX_RX", "can_rx_isr", "CAN0:rx"),
    (Kind::Transmit, "CAN0_MAILBOX_TX", "can_tx_isr", "CAN0:tx"),
];
/// An interrupt Open enabled (R_BSP_IrqCfgEnable).
#[derive(Clone)]
struct Line {
    irq: f64,
    ipl: f64,
    ctrl: Value,
}
pub struct Can {
    pclkb: f64,
    lines: RefCell<[Option<Line>; 3]>,
}
fn u(v: u32) -> Value {
    num(f64::from(v))
}
fn read(m: &Rc<Machine>, off: u32, size: u32) -> R<u32> {
    abi::host_fn(m, "can0.read", &[u(off), u(size)]).map(|v| u32_of(&v))
}
fn write(m: &Rc<Machine>, off: u32, value: u32, size: u32) -> R<()> {
    abi::host_fn(m, "can0.write", &[u(off), u(value), u(size)]).map(|_| ())
}
fn get(s: &StructObj, key: &str) -> u32 {
    u32_of(&member(s, key))
}
async fn wait(m: &Rc<Machine>) {
    stop(m, Request::Wait(0.01)).await;
}
/// r_can_switch_to_operation_mode (FSP_HARDWARE_REGISTER_WAIT waits as long as it takes)
async fn switch(m: &Rc<Machine>, mode: u32) -> R<()> {
    write(m, CTLR, read(m, CTLR, 2)? & !0x400, 2)?;
    write(m, CTLR, (read(m, CTLR, 2)? & !0x300) | ((mode & 3) << 8), 2)?;
    while read(m, STR, 2)? & 0x700 != (mode & 0xff) << 8 {
        wait(m).await;
    }
    Ok(())
}
/// r_can_mode_transition
async fn transition(m: &Rc<Machine>, ctrl: &StructObj, mode: u32, test: u32) -> R<()> {
    let set = |key: &str, v: u32| set_field(m, ctrl, key, f64::from(v));
    if get(ctrl, "test_mode") != test {
        switch(m, HALT).await?;
        write(m, TCR, test & 0xff, 1)?;
        set("test_mode", test)?;
        set("operation_mode", HALT)?;
    }
    if get(ctrl, "operation_mode") != mode {
        if mode == SLEEP {
            switch(m, HALT).await?;
            write(m, CTLR, read(m, CTLR, 2)? | 0x400, 2)?;
            while read(m, STR, 2)? & 0x400 == 0 {
                wait(m).await;
            }
        } else {
            switch(m, mode).await?;
        }
        set("operation_mode", mode)?;
    }
    Ok(())
}
/// r_can_mailbox_id_set: the id, its mode and the frame type from the members `keys` of a structure.
fn set_id(m: &Rc<Machine>, ext: &StructObj, off: u32, from: &StructObj, keys: [&str; 3]) -> R<()> {
    let global = get(ext, "global_id_mode");
    let [id, id_mode, frame] = keys.map(|key| get(from, key));
    let value = if global == 0 || global == 2 && id_mode == 0 {
        (id & 0x7ff) << 18
    } else if global == 2 && id_mode == 1 {
        0x8000_0000 | (id & 0x1fff_ffff)
    } else {
        id & 0x1fff_ffff
    };
    write(m, off, frame << 30 | value, 4)
}
/// A can_frame_t value with the frame the driver reads from a mailbox (r_can_mailbox_read).
fn read_frame(m: &Rc<Machine>, ext: &StructObj, mailbox: u32) -> R<Value> {
    let at = MB + 16 * mailbox;
    let id = read(m, at, 4)?;
    let value = m.default_value("can_frame_t", Some(&m.global_scope()), 0)?;
    let Value::Struct(f) = &value else {
        return Ok(value);
    };
    let extended = (get(ext, "global_id_mode") | id >> 31) & 1;
    put(f, "type", u(id >> 30 & 1));
    put(f, "id_mode", u(extended));
    let short = id >> 18 & 0x7ff;
    let shown = if extended == 0 {
        short
    } else {
        id & 0x1fff_ffff
    };
    put(f, "id", u(shown));
    let dlc = (read(m, at + 4, 2)? & 0xf).min(8);
    put(f, "data_length_code", u(dlc));
    if let Value::Array(data) = member(f, "data") {
        for i in 0..dlc {
            let byte = read(m, at + 6 + i, 1)?;
            if let Some(cell) = data.at(i as usize) {
                *cell.value.borrow_mut() = u(byte);
            }
        }
    }
    write(m, MCTL + mailbox, 0x44, 1)?;
    put(f, "options", u(0));
    Ok(value)
}
/// r_can_call_callback: the callback memory (R_CAN_CallbackSet) takes the arguments when given, as the driver copies
/// them.
async fn call_back(m: &Rc<Machine>, ctrl: &StructObj, fields: Vec<(&str, Value)>) -> R<()> {
    let Value::Func(name) = member(ctrl, "p_callback") else {
        return Ok(());
    };
    let memory = member(ctrl, "p_callback_memory");
    if is_null(&memory) {
        return callback(m, &name, "can_callback_args_t", fields).await;
    }
    let there = element(m, &memory, 0.0)?;
    let owner = there.field("channel").and_then(|c| c.owner_scope());
    let saved = m.clone_value(&Value::Struct(there.clone()), owner.as_ref(), 0)?;
    let fresh = m.default_value("can_callback_args_t", Some(&m.global_scope()), 0)?;
    let copy = |from: &Value| {
        if let Value::Struct(from) = from {
            for (key, cell) in &there.fields {
                *cell.value.borrow_mut() = member(from, key);
            }
        }
    };
    if let Value::Struct(s) = &fresh {
        for (key, v) in fields {
            put(s, key, v);
        }
    }
    copy(&fresh);
    if defined(m, &name)? {
        invoke(m, name, vec![memory]).await?;
    }
    copy(&saved);
    Ok(())
}
/// The mailbox the search of a mode finds (MSMR, MSSR).
fn search(m: &Rc<Machine>, mode: u32) -> R<u32> {
    let saved = read(m, MSMR, 1)?;
    write(m, MSMR, mode, 1)?;
    let mailbox = read(m, MSSR, 1)? & 0x1f;
    write(m, MSMR, saved, 1)?;
    Ok(mailbox)
}
/// One run of an ISR: whether its cause is there still (its own NVIC_SetPendingIRQ).
async fn isr_once(m: &Rc<Machine>, kind: Kind, ctrl: &Value) -> R<bool> {
    let ctrl = element(m, ctrl, 0.0)?;
    let cfg = element(m, &member(&ctrl, "p_cfg"), 0.0)?;
    let ext = element(m, &member(&cfg, "p_extend"), 0.0)?;
    let mut fields = vec![
        ("channel", u(get(&cfg, "channel"))),
        ("p_context", member(&ctrl, "p_context")),
    ];
    let (event, mailbox) = match kind {
        Kind::Error => {
            let (mut event, mut mailbox) = (read(m, EIFR, 1)?, 0);
            write(m, EIFR, 0, 1)?;
            if read(m, STR, 2)? & 0x10 != 0 {
                event |= 0x20;
                mailbox = search(m, 2)?;
                write(m, MCTL + mailbox, read(m, MCTL + mailbox, 1)? & !4, 1)?;
            }
            (event, mailbox)
        }
        Kind::Receive => {
            let mailbox = search(m, 0)?;
            fields.push(("frame", read_frame(m, &ext, mailbox)?));
            (0x400, mailbox)
        }
        Kind::Transmit => {
            let mailbox = search(m, 1)?;
            write(m, MCTL + mailbox, 0, 1)?;
            write(m, MCTL + mailbox, 0, 1)?;
            (0x800, mailbox)
        }
    };
    fields.push(("event", u(event)));
    fields.push(("mailbox", u(mailbox)));
    fields.push(("buffer", u(mailbox)));
    call_back(m, &ctrl, fields).await?;
    let status = read(m, STR, 2)?;
    Ok(match kind {
        Kind::Error => status & 0x10 != 0 && get(&ext, "message_mode") != 0,
        Kind::Receive => status & 1 != 0,
        Kind::Transmit => status & 2 != 0,
    })
}
impl Can {
    pub fn new(pclkb: f64) -> Rc<Can> {
        Rc::new(Can {
            pclkb,
            lines: RefCell::default(),
        })
    }
    fn line(&self, kind: Kind) -> Option<Line> {
        self.lines.borrow()[kind as usize].clone()
    }
    /// An event the ICU passes on (its place in LINES).
    pub fn raise(self: &Rc<Self>, fsp: &Fsp, m: &Rc<Machine>, event: u32) -> R<()> {
        let Some((kind, vector, ..)) = LINES.get(event as usize) else {
            return Ok(());
        };
        match self.line(*kind) {
            Some(on) if fsp.vector(vector) == Some(on.irq) => self.pend(m, *kind),
            _ => Ok(()),
        }
    }
    /// The CAN jobs that wait: the number of the interrupt and the key.
    fn waiting(&self, m: &Rc<Machine>) -> R<Vec<(f64, &'static str)>> {
        let keys = match &*m.fsp.borrow() {
            Some(fsp) => fsp.irq.waiting("CAN0:"),
            None => Vec::new(),
        };
        let there = LINES.iter().filter(|l| keys.iter().any(|k| **k == *l.3));
        Ok(there
            .map(|l| (self.line(l.0).map_or(0.0, |on| on.irq), l.3))
            .collect())
    }
    /// NVIC_SetPendingIRQ (and an event the ICU passes on): the ISR as an interrupt job at the configuration's ipl. The
    /// three share the ipl: pending together, the NVIC takes the lowest IRQ number first (error, receive, transmit), so
    /// the CAN jobs waiting are taken in that order.
    fn pend(self: &Rc<Self>, m: &Rc<Machine>, kind: Kind) -> R<()> {
        let Some(on) = self.line(kind) else {
            return Ok(());
        };
        let (_, irq, isr, key) = LINES[kind as usize];
        let (can, ctrl) = (self.clone(), on.ctrl);
        let run: NativeJob = Rc::new(move |m| {
            let (can, m, ctrl) = (can.clone(), m.clone(), ctrl.clone());
            Box::pin(async move { can.isr(&m, kind, &ctrl).await.map(|()| Value::Undefined) })
        });
        queue(m, irq, on.ipl, isr, key, run)?;
        let mut mine = self.waiting(m)?;
        if mine.len() < 2 {
            return Ok(());
        }
        mine.sort_by(|a, b| a.0.total_cmp(&b.0));
        let keys: Vec<&str> = mine.iter().map(|(_, key)| *key).collect();
        if let Some(fsp) = &*m.fsp.borrow() {
            fsp.irq.arrange(&keys);
        }
        Ok(())
    }
    /// The ISR, entered again while its interrupt is pending at its end (its own NVIC_SetPendingIRQ, or a new event
    /// during it) — in the same job, as the NVIC takes the pending CAN interrupt with the lowest number next; when a
    /// lower-numbered CAN interrupt waits, this one waits as a job behind it.
    async fn isr(self: &Rc<Self>, m: &Rc<Machine>, kind: Kind, ctrl: &Value) -> R<()> {
        let key = LINES[kind as usize].3;
        loop {
            let again = isr_once(m, kind, ctrl).await?;
            let waiting = self.waiting(m)?;
            let own = waiting.iter().any(|(_, k)| *k == key);
            if !again && !own {
                return Ok(());
            }
            let Some(on) = self.line(kind) else {
                return Ok(());
            };
            if waiting.iter().any(|(irq, k)| *k != key && *irq < on.irq) {
                if !own {
                    self.pend(m, kind)?;
                }
                return Ok(());
            }
            if own {
                drop_jobs(m, key)?;
            }
        }
    }
    fn close(&self, m: &Rc<Machine>, ctrl: &StructObj) -> R<f64> {
        // R_BSP_IrqDisable: the CAN interrupts waiting are not taken any more (a later Open's R_BSP_IrqCfgEnable
        // clears them).
        set_field(m, ctrl, "open", 0.0)?;
        *self.lines.borrow_mut() = Default::default();
        drop_jobs(m, "CAN0:")?;
        write(m, EIER, 0, 1)?;
        write(m, MIER, 0, 4)?;
        // R_BSP_MODULE_STOP
        abi::host_fn(m, "can0.stop", &[Value::Bool(true)])?;
        Ok(SUCCESS)
    }
    async fn open(&self, m: &Rc<Machine>, ptr: &Value, cfg_ptr: &Value, function: &str) -> R<f64> {
        let ctrl = struct_at(m, ptr, "can_instance_ctrl_t", function)?;
        let cfg = struct_at(m, cfg_ptr, "can_cfg_t", function)?;
        let pointers = ["p_extend", "p_callback", "p_bit_timing"];
        if pointers.iter().any(|key| is_null(&member(&cfg, key))) {
            return Ok(ASSERTION);
        }
        let irqs = ["error_irq", "rx_irq", "tx_irq"].map(|key| get(&cfg, key) as i32);
        if irqs.iter().any(|irq| *irq < 0) {
            return Ok(ASSERTION);
        }
        let ext = element(m, &member(&cfg, "p_extend"), 0.0)?;
        let x = |key: &str| get(&ext, key);
        let count = x("mailbox_count");
        if count > 32 || count % 4 != 0 {
            return Ok(INIT_FAILED);
        }
        if get(&ctrl, "open") == CAN_OPEN {
            return Ok(ALREADY_OPEN);
        }
        let mut masks = Vec::new();
        for i in 0..count / 4 {
            let cell = m.pointer_cell(member(&ext, "p_mailbox_mask"), &u(i))?;
            let mask = u32_of(&m.get(&cell)?);
            if mask > 0x1fff_ffff {
                return Ok(INIT_FAILED);
            }
            masks.push(mask);
        }
        let timing = element(m, &member(&cfg, "p_bit_timing"), 0.0)?;
        let [prescaler, seg1, seg2, jump] = [
            "baud_rate_prescaler",
            "time_segment_1",
            "time_segment_2",
            "synchronization_jump_width",
        ]
        .map(|key| get(&timing, key));
        // CANMCLK: fPCLKB >= fCANMCLK (BSP_CFG_XTAL_HZ); PCLKB: the system clock is the PLL (always so in the generated
        // BSP).
        if !(1..=1024).contains(&prescaler)
            || seg1 <= seg2
            || seg2 < jump
            || x("clock_source") == 1 && self.pclkb < XTAL_HZ
        {
            return Ok(INIT_FAILED);
        }
        // R_BSP_MODULE_START
        abi::host_fn(m, "can0.stop", &[Value::Bool(false)])?;
        put(&ctrl, "p_cfg", cfg_ptr.clone());
        put(&ctrl, "p_callback", member(&cfg, "p_callback"));
        put(&ctrl, "p_context", member(&cfg, "p_context"));
        put(&ctrl, "p_callback_memory", num(0.0));
        set_field(m, &ctrl, "clock_source", f64::from(x("clock_source")))?;
        transition(m, &ctrl, RESET, 0).await?;
        let id_mode = x("global_id_mode");
        let control = (id_mode << 1) | (x("message_mode") << 3) | (3 << 6) | (1 << 8);
        write(m, CTLR, control & 0xffff, 2)?;
        let bits = (((prescaler - 1) & 0x3ff) << 16)
            | (seg1.wrapping_sub(1) << 28)
            | (seg2.wrapping_sub(1) << 8)
            | (jump.wrapping_sub(1) << 12)
            | x("clock_source");
        write(m, BCR, bits, 4)?;
        transition(m, &ctrl, HALT, 0).await?;
        write(m, ECSR, 0x80, 1)?;
        for off in (MB..MB + 16 * 32).step_by(4) {
            write(m, off, 0, 4)?;
        }
        for i in 0..32 {
            // (an entry past mailbox_count is never a receive mailbox: not read, as an array of mailbox_count entries
            // may end there)
            let mut control = 0;
            if i < count {
                let mailbox = element(m, &member(&ext, "p_mailbox"), f64::from(i))?;
                if get(&mailbox, "mailbox_type") == 0 {
                    let keys = ["mailbox_id", "id_mode", "frame_type"];
                    set_id(m, &ext, MB + 16 * i, &mailbox, keys)?;
                    control = 0x40;
                }
            }
            write(m, MCTL + i, control, 1)?;
        }
        let mut enabled = 0u32;
        for (i, mask) in (0u32..).zip(masks) {
            if mask < 0x1fff_ffff {
                let shown = if id_mode == 0 {
                    (mask & 0x7ff) << 18
                } else {
                    mask
                };
                write(m, MKR + 4 * i, shown, 4)?;
                enabled |= 0xf << (i << 2);
            }
        }
        write(m, MKIVLR, !enabled, 4)?;
        transition(m, &ctrl, NORMAL, 0).await?;
        write(m, CTLR, read(m, CTLR, 2)? | 0x20, 2)?;
        while read(m, CTLR, 2)? & 0x20 != 0 {
            wait(m).await;
        }
        let ipl = f64::from(get(&cfg, "ipl") & 0xff);
        *self.lines.borrow_mut() = irqs.map(|irq| {
            Some(Line {
                irq: f64::from(irq),
                ipl,
                ctrl: ptr.clone(),
            })
        });
        write(m, EIER, 0x3e, 1)?;
        write(m, MIER, 0xffff_ffff, 4)?;
        set_field(m, &ctrl, "open", f64::from(CAN_OPEN))?;
        Ok(SUCCESS)
    }
    fn write(&self, m: &Rc<Machine>, ctrl: &StructObj, args: &[Value], function: &str) -> R<f64> {
        let cfg = element(m, &member(ctrl, "p_cfg"), 0.0)?;
        let ext = element(m, &member(&cfg, "p_extend"), 0.0)?;
        let mailbox = u32_of(&arg(args, 1));
        if mailbox >= get(&ext, "mailbox_count") {
            return Ok(INVALID_ARGUMENT);
        }
        if read(m, MCTL + mailbox, 1)? & 0x40 != 0 {
            return Ok(RECEIVE_MAILBOX);
        }
        let f = struct_at(m, &arg(args, 2), "can_frame_t", function)?;
        let dlc = get(&f, "data_length_code") & 0xff;
        if dlc > 8 {
            return Ok(INVALID_ARGUMENT);
        }
        if read(m, MCTL + mailbox, 1)? & 0x80 != 0 {
            return Ok(TRANSMIT_NOT_READY);
        }
        let at = MB + 16 * mailbox;
        set_id(m, &ext, at, &f, ["id", "id_mode", "type"])?;
        write(m, at + 4, read(m, at + 4, 2)? & !0xf | dlc, 2)?;
        if let Value::Array(data) = member(&f, "data") {
            for i in 0..dlc {
                let cell = data.at(i as usize);
                let byte = cell.map_or(0, |c| u32_of(&c.value.borrow()) & 0xff);
                write(m, at + 6 + i, byte, 1)?;
            }
        }
        write(m, MCTL + mailbox, 0x80, 1)?;
        Ok(SUCCESS)
    }
    async fn call(&self, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> R<f64> {
        let a = |i: usize| arg(&args, i);
        let short = name.strip_prefix("R_CAN_").unwrap_or(name);
        let missing = match short {
            "Read" => return Ok(UNSUPPORTED),
            "Open" | "InfoGet" | "CallbackSet" => is_null(&a(1)),
            "Write" => is_null(&a(2)),
            _ => false,
        };
        if is_null(&a(0)) || missing {
            return Ok(ASSERTION);
        }
        if short == "Open" {
            return self.open(m, &a(0), &a(1), name).await;
        }
        let ctrl = struct_at(m, &a(0), "can_instance_ctrl_t", name)?;
        if get(&ctrl, "open") != CAN_OPEN {
            return Ok(NOT_OPEN);
        }
        match short {
            "Close" => return self.close(m, &ctrl),
            "Write" => return self.write(m, &ctrl, &args, name),
            "ModeTransition" => transition(m, &ctrl, u32_of(&a(1)), u32_of(&a(2))).await?,
            "InfoGet" => {
                let info = struct_at(m, &a(1), "can_info_t", name)?;
                let code = read(m, ECSR, 1)? & 0x7f;
                for (key, v) in [
                    ("status", read(m, STR, 2)?),
                    ("error_count_receive", read(m, RECR, 1)?),
                    ("error_count_transmit", read(m, TECR, 1)?),
                    ("error_code", code),
                ] {
                    set_field(m, &info, key, f64::from(v))?;
                }
                write(m, ECSR, code ^ 0x7f, 1)?;
            }
            _ => {
                let name = callback_name(m, &a(1))?;
                put(&ctrl, "p_callback", Value::Func(name));
                put(&ctrl, "p_context", a(2));
                put(&ctrl, "p_callback_memory", a(3));
            }
        }
        Ok(SUCCESS)
    }
}
const CALLS: [&str; 7] = [
    "Open",
    "Close",
    "Write",
    "Read",
    "ModeTransition",
    "InfoGet",
    "CallbackSet",
];
pub fn start(fsp: &Rc<Fsp>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Option<Run<Value>> {
    if !CALLS.contains(&name.strip_prefix("R_CAN_")?) {
        return None;
    }
    let (can, m, name) = (fsp.can.clone(), m.clone(), name.to_string());
    Some(Box::pin(
        async move { can.call(&m, &name, args).await.map(num) },
    ))
}
