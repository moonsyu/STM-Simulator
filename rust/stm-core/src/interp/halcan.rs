//! HAL_CAN_* (stm32f4xx_hal_can.c / stm32f1xx_hal_can.c) on the built-in interpreter (`src/hal-can.js`; feature 62
//! stage 6, feature 65): the driver's steps function by function on the emulator's bxCAN model.
//!
//! The model and the wires of the circuit (the transceivers, the virtual node, the other boards) are reached through
//! the JavaScript side: the registers with `can.read` / `can.write`.
//!
//! Differences from the driver: the 10 ms timeouts of HAL_CAN_Init / Start / Stop cannot run out (the model answers the
//! mode requests within the time the driver waits); the time stamp of a received frame is 0 (no time triggered mode).

use super::exec::{invoke, stop, Run};
use super::halwdg::field;
use super::{abi, fail, Machine, Request, Value, R};
use crate::cparse::to_int32;
use serde_json::{json, Map, Value as Json};
use std::cell::RefCell;
use std::rc::Rc;

// bxCAN register offsets (RM0390 30.9).
const MCR: u32 = 0x00;
const MSR: u32 = 0x04;
const TSR: u32 = 0x08;
const RF0R: u32 = 0x0c;
const IER: u32 = 0x14;
const ESR: u32 = 0x18;
const BTR: u32 = 0x1c;
const TI0R: u32 = 0x180;
const RI0R: u32 = 0x1b0;
const FMR: u32 = 0x200;
const FM1R: u32 = 0x204;
const FS1R: u32 = 0x20c;
const FFA1R: u32 = 0x214;
const FA1R: u32 = 0x21c;
const F0R1: u32 = 0x240;

const RESET: u32 = 0;
const READY: u32 = 1;
const LISTENING: u32 = 2;
const ERROR_STATE: u32 = 5;

const E_FOV: [u32; 2] = [0x200, 0x400];
const E_ALST0: u32 = 0x800;
const E_TERR0: u32 = 0x1000;
const E_TIMEOUT: u32 = 0x20000;
const E_NOT_INITIALIZED: u32 = 0x40000;
const E_NOT_READY: u32 = 0x80000;
const E_NOT_STARTED: u32 = 0x10_0000;
const E_PARAM: u32 = 0x20_0000;
const E_INTERNAL: u32 = 0x80_0000;
/// The error code of ESR's LEC field (1 stuff … 6 CRC).
const LEC: [u32; 8] = [0, 0x8, 0x10, 0x20, 0x40, 0x80, 0x100, 0];

/// The names a project's source may use.
pub fn constants() -> Json {
    let mut out = Map::new();
    for (name, value) in [("CAN1", "CAN1"), ("CAN2", "CAN2")] {
        out.insert(name.into(), json!(value));
    }
    for (prefix, count, shift) in [("SJW", 4u32, 24), ("BS1", 16, 16), ("BS2", 8, 20)] {
        for i in 0..count {
            out.insert(format!("CAN_{prefix}_{}TQ", i + 1), json!(i << shift));
        }
    }
    let names: [(&str, u32); 67] = [
        ("GPIO_AF9_CAN1", 9),
        ("GPIO_AF9_CAN2", 9),
        ("CAN_MODE_NORMAL", 0),
        ("CAN_MODE_LOOPBACK", 0x4000_0000),
        ("CAN_MODE_SILENT", 0x8000_0000),
        ("CAN_MODE_SILENT_LOOPBACK", 0xC000_0000),
        ("CAN_ID_STD", 0),
        ("CAN_ID_EXT", 4),
        ("CAN_RTR_DATA", 0),
        ("CAN_RTR_REMOTE", 2),
        ("CAN_FILTERMODE_IDMASK", 0),
        ("CAN_FILTERMODE_IDLIST", 1),
        ("CAN_FILTERSCALE_16BIT", 0),
        ("CAN_FILTERSCALE_32BIT", 1),
        ("CAN_FILTER_DISABLE", 0),
        ("CAN_FILTER_ENABLE", 1),
        ("CAN_FILTER_FIFO0", 0),
        ("CAN_FILTER_FIFO1", 1),
        ("CAN_RX_FIFO0", 0),
        ("CAN_RX_FIFO1", 1),
        ("CAN_TX_MAILBOX0", 1),
        ("CAN_TX_MAILBOX1", 2),
        ("CAN_TX_MAILBOX2", 4),
        ("CAN_IT_TX_MAILBOX_EMPTY", 0x1),
        ("CAN_IT_RX_FIFO0_MSG_PENDING", 0x2),
        ("CAN_IT_RX_FIFO0_FULL", 0x4),
        ("CAN_IT_RX_FIFO0_OVERRUN", 0x8),
        ("CAN_IT_RX_FIFO1_MSG_PENDING", 0x10),
        ("CAN_IT_RX_FIFO1_FULL", 0x20),
        ("CAN_IT_RX_FIFO1_OVERRUN", 0x40),
        ("CAN_IT_ERROR_WARNING", 0x100),
        ("CAN_IT_ERROR_PASSIVE", 0x200),
        ("CAN_IT_BUSOFF", 0x400),
        ("CAN_IT_LAST_ERROR_CODE", 0x800),
        ("CAN_IT_ERROR", 0x8000),
        ("CAN_IT_WAKEUP", 0x10000),
        ("CAN_IT_SLEEP_ACK", 0x20000),
        ("HAL_CAN_STATE_RESET", RESET),
        ("HAL_CAN_STATE_READY", READY),
        ("HAL_CAN_STATE_LISTENING", LISTENING),
        ("HAL_CAN_STATE_SLEEP_PENDING", 3),
        ("HAL_CAN_STATE_SLEEP_ACTIVE", 4),
        ("HAL_CAN_STATE_ERROR", ERROR_STATE),
        ("HAL_CAN_ERROR_NONE", 0),
        ("HAL_CAN_ERROR_EWG", 0x1),
        ("HAL_CAN_ERROR_EPV", 0x2),
        ("HAL_CAN_ERROR_BOF", 0x4),
        ("HAL_CAN_ERROR_STF", 0x8),
        ("HAL_CAN_ERROR_FOR", 0x10),
        ("HAL_CAN_ERROR_ACK", 0x20),
        ("HAL_CAN_ERROR_BR", 0x40),
        ("HAL_CAN_ERROR_BD", 0x80),
        ("HAL_CAN_ERROR_CRC", 0x100),
        ("HAL_CAN_ERROR_RX_FOV0", E_FOV[0]),
        ("HAL_CAN_ERROR_RX_FOV1", E_FOV[1]),
        ("HAL_CAN_ERROR_TX_ALST0", E_ALST0),
        ("HAL_CAN_ERROR_TX_TERR0", E_TERR0),
        ("HAL_CAN_ERROR_TX_ALST1", E_ALST0 << 2),
        ("HAL_CAN_ERROR_TX_TERR1", E_TERR0 << 2),
        ("HAL_CAN_ERROR_TX_ALST2", E_ALST0 << 4),
        ("HAL_CAN_ERROR_TX_TERR2", E_TERR0 << 4),
        ("HAL_CAN_ERROR_TIMEOUT", E_TIMEOUT),
        ("HAL_CAN_ERROR_NOT_INITIALIZED", E_NOT_INITIALIZED),
        ("HAL_CAN_ERROR_NOT_READY", E_NOT_READY),
        ("HAL_CAN_ERROR_NOT_STARTED", E_NOT_STARTED),
        ("HAL_CAN_ERROR_PARAM", E_PARAM),
        ("HAL_CAN_ERROR_INTERNAL", E_INTERNAL),
    ];
    for (name, value) in names {
        out.insert(name.to_string(), json!(value));
    }
    Json::Object(out)
}

pub struct Can {
    family: String,
    /// The instances the family has, and those the Pinout enables.
    has: Vec<String>,
    enabled: Vec<String>,
    /// The handle an instance was initialized with.
    handles: RefCell<Vec<(String, Value)>>,
    /// The lines that were told to be off.
    warned: RefCell<std::collections::HashSet<String>>,
}
/// A handle the program gave: the structure, its instance and the pointer.
struct Dev {
    h: Value,
    id: String,
    ptr: Value,
}
fn num(n: f64) -> Value {
    Value::Num(n)
}
fn text(s: &str) -> Value {
    Value::Str(Rc::from(s))
}
/// `Number(value) >>> 0`
fn u32_of(v: &Value) -> u32 {
    match v {
        Value::Num(n) => to_int32(*n) as u32,
        Value::Bool(b) => u32::from(*b),
        _ => 0,
    }
}
fn read(m: &Machine, id: &str, off: u32) -> R<u32> {
    abi::host_fn(m, "can.read", &[text(id), num(f64::from(off))]).map(|v| u32_of(&v))
}
fn write(m: &Machine, id: &str, off: u32, value: u32) -> R<()> {
    let args = [text(id), num(f64::from(off)), num(f64::from(value))];
    abi::host_fn(m, "can.write", &args).map(|_| ())
}
async fn user(m: &Rc<Machine>, name: &str, ptr: &Value) -> R<()> {
    let name: Rc<str> = Rc::from(name);
    if m.program.functions.contains_key(&name) {
        invoke(m, name, vec![ptr.clone()]).await?;
    }
    Ok(())
}
impl Dev {
    fn get(&self, key: &str) -> R<u32> {
        field(&self.h, key).map(|v| u32_of(&v))
    }
    fn set(&self, key: &str, value: u32) {
        if let Value::Struct(s) = &self.h {
            if let Some(cell) = s.field(key) {
                *cell.value.borrow_mut() = num(f64::from(value));
            }
        }
    }
    /// HAL_ERROR with a bit more in the error code.
    fn refuse(&self, code: u32) -> R<Value> {
        self.set("ErrorCode", self.get("ErrorCode")? | code);
        Ok(num(1.0))
    }
    fn read(&self, m: &Machine, off: u32) -> R<u32> {
        read(m, &self.id, off)
    }
    fn write(&self, m: &Machine, off: u32, value: u32) -> R<()> {
        write(m, &self.id, off, value)
    }
    /// The model follows a mode request a little later: the driver's wait in 10 µs steps until the bits of MSR are `on`.
    async fn wait(&self, m: &Rc<Machine>, bits: u32, on: bool) -> R<bool> {
        let there = || self.read(m, MSR).map(|v| (v & bits != 0) == on);
        for _ in 0..2000 {
            if there()? {
                return Ok(true);
            }
            stop(m, Request::Wait(0.01)).await;
        }
        there()
    }
    async fn mode(&self, m: &Rc<Machine>, bits: u32, on: bool) -> R<bool> {
        let done = self.wait(m, bits, on).await?;
        if !done {
            self.refuse(E_TIMEOUT)?;
            self.set("State", ERROR_STATE);
        }
        Ok(done)
    }
}
impl Can {
    /// `has` and `enabled`: the instances, joined by commas.
    pub fn new(family: &str, has: &str, enabled: &str) -> Rc<Can> {
        let list = |s: &str| {
            s.split(',')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        };
        Rc::new(Can {
            family: family.into(),
            has: list(has),
            enabled: list(enabled),
            handles: RefCell::new(Vec::new()),
            warned: RefCell::default(),
        })
    }
    fn dev(&self, m: &Machine, ptr: &Value) -> R<Dev> {
        let h = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
        if !matches!(&h, Value::Struct(s) if &*s.ty == "CAN_HandleTypeDef") {
            return fail("CAN_HandleTypeDef 포인터가 필요합니다.");
        }
        let id = field(&h, "Instance")?.text();
        if !self.has.contains(&id) {
            return fail(format!(
                "CAN 인스턴스를 확인하세요: {id} ({})",
                self.has.join(" / ")
            ));
        }
        if !self.enabled.contains(&id) {
            return fail(format!(
                "{id}: Pinout & Configuration에서 주변장치를 활성화하세요."
            ));
        }
        let ptr = ptr.clone();
        Ok(Dev { h, id, ptr })
    }
    fn owner(&self, id: &str) -> Option<Value> {
        self.handles
            .borrow()
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, p)| p.clone())
    }
    fn own(&self, m: &Machine, id: &str, ptr: Option<Value>) -> R<()> {
        let on = ptr.is_some();
        {
            let mut handles = self.handles.borrow_mut();
            handles.retain(|(k, _)| k != id);
            handles.extend(ptr.map(|p| (id.to_string(), p)));
        }
        abi::host_fn(m, "can.own", &[text(id), Value::Bool(on)]).map(|_| ())
    }
    /// The functions that wait or call back.
    pub fn run(self: &Rc<Self>, m: &Rc<Machine>, name: &str, ptr: Value) -> Run<Value> {
        let (can, m, name) = (self.clone(), m.clone(), name.to_string());
        Box::pin(async move {
            let d = can.dev(&m, &ptr)?;
            match &*name {
                "HAL_CAN_Init" => can.init(&m, d).await,
                "HAL_CAN_Start" => can.start(&m, &d).await,
                "HAL_CAN_Stop" => can.halt(&m, &d).await,
                "HAL_CAN_DeInit" => {
                    if d.get("State")? == LISTENING {
                        can.halt(&m, &d).await?;
                    }
                    user(&m, "HAL_CAN_MspDeInit", &d.ptr).await?;
                    abi::host_fn(&m, "can.reset", &[text(&d.id)])?;
                    can.own(&m, &d.id, None)?;
                    d.set("ErrorCode", 0);
                    d.set("State", RESET);
                    Ok(num(0.0))
                }
                "HAL_CAN_WakeUp" => {
                    if ![READY, LISTENING].contains(&d.get("State")?) {
                        return d.refuse(E_NOT_INITIALIZED);
                    }
                    d.write(&m, MCR, d.read(&m, MCR)? & !2)?;
                    if !d.wait(&m, 2, false).await? {
                        return d.refuse(E_TIMEOUT);
                    }
                    Ok(num(0.0))
                }
                _ => can.serve(&m, &d.id).await,
            }
        })
    }
    /// A line of an instance (0 TX, 1 RX0, 2 RX1, 3 SCE) is active: it is served while its NVIC line is on (level
    /// triggered, as the hardware's).
    pub fn raise(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        queue: &super::halirq::Irq,
        id: &str,
        line: usize,
    ) -> R<()> {
        let irqs = crate::canconfig::can_irqs(&self.family, id);
        let Some(irq) = irqs.get(line) else {
            return Ok(());
        };
        if queue.is_on(irq) {
            if queue.is_active(irq) {
                return Ok(());
            }
            let (can, id) = (self.clone(), id.to_string());
            return queue.queue(
                m,
                irq,
                &format!("{id}:line{line}"),
                Rc::new(move |m| can.line(m, &id)),
            );
        }
        if self.warned.borrow_mut().insert(irq.clone()) {
            let message = format!("[NVIC] {irq}가 활성화되지 않아 {id}의 인터럽트 콜백이 실행되지 않습니다. NVIC에서 {irq}를 켜세요.");
            abi::host_fn(m, "warn", &[text(&message)])?;
        }
        Ok(())
    }
    /// An interrupt line of an instance is served.
    pub fn line(self: &Rc<Self>, m: &Rc<Machine>, id: &str) -> Run<Value> {
        let (can, m, id) = (self.clone(), m.clone(), id.to_string());
        Box::pin(async move { can.serve(&m, &id).await })
    }
    async fn init(&self, m: &Rc<Machine>, d: Dev) -> R<Value> {
        let init = field(&d.h, "Init")?;
        let get = |key: &str| field(&init, key);
        let id = &d.id;
        let whole = |v: &Value| v.num().filter(|n| n.is_finite() && n.fract() == 0.0);
        let prescaler = match whole(&get("Prescaler")?) {
            Some(n) if (1.0..=1024.0).contains(&n) => n as u32,
            _ => return fail(format!("{id}: Init.Prescaler는 1~1024입니다.")),
        };
        let mut timing = prescaler - 1;
        for (key, mask) in [
            ("Mode", 0xC000_0000),
            ("SyncJumpWidth", 0x0300_0000),
            ("TimeSeg1", 0x000F_0000),
            ("TimeSeg2", 0x0070_0000u32),
        ] {
            let v = get(key)?;
            if whole(&v).is_none() || u32_of(&v) & !mask != 0 {
                return fail(format!("{id}: Init.{key} 값을 확인하세요."));
            }
            timing |= u32_of(&v);
        }
        self.own(m, id, Some(d.ptr.clone()))?;
        if d.get("State")? == RESET {
            user(m, "HAL_CAN_MspInit", &d.ptr).await?;
        }
        d.write(m, MCR, d.read(m, MCR)? | 1)?;
        if !d.mode(m, 1, true).await? {
            return Ok(num(1.0));
        }
        d.write(m, MCR, d.read(m, MCR)? & !2)?;
        if !d.mode(m, 2, false).await? {
            return Ok(num(1.0));
        }
        let mut mcr = d.read(m, MCR)? & !0xfc;
        for (key, bit, on) in [
            ("TimeTriggeredMode", 0x80, true),
            ("AutoBusOff", 0x40, true),
            ("AutoWakeUp", 0x20, true),
            ("AutoRetransmission", 0x10, false),
            ("ReceiveFifoLocked", 0x08, true),
            ("TransmitFifoPriority", 0x04, true),
        ] {
            if get(key)?.truthy() == on {
                mcr |= bit;
            }
        }
        d.write(m, MCR, mcr)?;
        d.write(m, BTR, timing)?;
        d.set("ErrorCode", 0);
        d.set("State", READY);
        Ok(num(0.0))
    }
    async fn start(&self, m: &Rc<Machine>, d: &Dev) -> R<Value> {
        if d.get("State")? != READY {
            return d.refuse(E_NOT_READY);
        }
        d.set("State", LISTENING);
        d.write(m, MCR, d.read(m, MCR)? & !1)?;
        if !d.mode(m, 1, false).await? {
            return Ok(num(1.0));
        }
        d.set("ErrorCode", 0);
        Ok(num(0.0))
    }
    async fn halt(&self, m: &Rc<Machine>, d: &Dev) -> R<Value> {
        if d.get("State")? != LISTENING {
            return d.refuse(E_NOT_STARTED);
        }
        d.write(m, MCR, d.read(m, MCR)? | 1)?;
        if !d.mode(m, 1, true).await? {
            return Ok(num(1.0));
        }
        d.write(m, MCR, d.read(m, MCR)? & !2)?;
        d.set("State", READY);
        Ok(num(0.0))
    }
    /// HAL_CAN_IRQHandler.
    async fn serve(&self, m: &Rc<Machine>, id: &str) -> R<Value> {
        let Some(ptr) = self.owner(id) else {
            return Ok(num(0.0));
        };
        let on = |off: u32| read(m, id, off);
        let call = |what: String| {
            let ptr = ptr.clone();
            async move { user(m, &format!("HAL_CAN_{what}Callback"), &ptr).await }
        };
        let (ier, msr, tsr) = (on(IER)?, on(MSR)?, on(TSR)?);
        let rf = [on(RF0R)?, on(RF0R + 4)?];
        let esr = on(ESR)?;
        let mut code = 0;
        if ier & 1 != 0 {
            for mb in 0..3u32 {
                let s = mb * 8;
                if tsr & (1 << s) == 0 {
                    continue;
                }
                write(m, id, TSR, 1 << s)?;
                if tsr & (2 << s) != 0 {
                    call(format!("TxMailbox{mb}Complete")).await?;
                } else if tsr & (4 << s) != 0 {
                    code |= E_ALST0 << (2 * mb);
                } else if tsr & (8 << s) != 0 {
                    code |= E_TERR0 << (2 * mb);
                } else {
                    call(format!("TxMailbox{mb}Abort")).await?;
                }
            }
        }
        for n in 0..2u32 {
            let (reg, shift) = (RF0R + 4 * n, 3 * n);
            let state = rf[n as usize];
            if ier & (8 << shift) != 0 && state & 0x10 != 0 {
                code |= E_FOV[n as usize];
                write(m, id, reg, 0x10)?;
            }
            if ier & (4 << shift) != 0 && state & 8 != 0 {
                write(m, id, reg, 8)?;
                call(format!("RxFifo{n}Full")).await?;
            }
            if ier & (2 << shift) != 0 && on(reg)? & 3 != 0 {
                call(format!("RxFifo{n}MsgPending")).await?;
            }
        }
        if ier & 0x20000 != 0 && msr & 0x10 != 0 {
            write(m, id, MSR, 0x10)?;
            call("Sleep".into()).await?;
        }
        if ier & 0x10000 != 0 && msr & 8 != 0 {
            write(m, id, MSR, 8)?;
            call("WakeUpFromRxMsg".into()).await?;
        }
        if ier & 0x8000 != 0 && msr & 4 != 0 {
            // EWG, EPV and BOF: the interrupt's bit, the flag's bit and the error's are in the same order.
            for i in 0..3 {
                if ier & (0x100 << i) != 0 && esr & (1 << i) != 0 {
                    code |= 1 << i;
                }
            }
            if ier & 0x800 != 0 && esr & 0x70 != 0 {
                code |= LEC[(esr >> 4) as usize & 7];
                write(m, id, ESR, on(ESR)? & !0x70)?;
            }
            write(m, id, MSR, 4)?;
        }
        if code != 0 {
            let h = m.get(&m.pointer_cell(ptr.clone(), &num(0.0))?)?;
            let d = Dev {
                h,
                id: id.into(),
                ptr: ptr.clone(),
            };
            d.refuse(code)?;
            call("Error".into()).await?;
        }
        Ok(num(0.0))
    }
    pub fn call(&self, m: &Rc<Machine>, name: &str, args: &[Value]) -> R<Value> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
        let zero = Ok(num(0.0));
        if name == "HAL_CAN_MspInit" || name == "HAL_CAN_MspDeInit" {
            return zero;
        }
        let d = self.dev(m, &arg(0))?;
        let (a, id) = (arg(1), &d.id);
        let state = d.get("State")?;
        let ready = state == READY || state == LISTENING;
        let fifo = || match a {
            Value::Num(n) if n == 0.0 || n == 1.0 => Ok(n as u32),
            _ => fail(format!("{id}: CAN_RX_FIFO0 또는 CAN_RX_FIFO1입니다.")),
        };
        let some = |n: u32| Ok(num(f64::from(n)));
        match name {
            "HAL_CAN_GetState" => some(state),
            "HAL_CAN_GetError" => some(d.get("ErrorCode")?),
            "HAL_CAN_GetTxMailboxesFreeLevel" => {
                some(if ready { (d.read(m, TSR)? & 0x1c00_0000).count_ones() } else { 0 })
            }
            "HAL_CAN_IsTxMessagePending" => {
                let mask = (u32_of(&a) & 7) << 26;
                some(u32::from(ready && d.read(m, TSR)? & mask != mask))
            }
            "HAL_CAN_GetRxFifoFillLevel" => {
                let n = fifo()?;
                some(if ready { d.read(m, RF0R + 4 * n)? & 3 } else { 0 })
            }
            "HAL_CAN_IsSleepActive" => some(u32::from(ready && d.read(m, MSR)? & 2 != 0)),
            "HAL_CAN_GetRxMessage" => {
                let n = fifo()?;
                if !ready {
                    return d.refuse(E_NOT_INITIALIZED);
                }
                self.take(m, &d, n, &arg(2), &arg(3))
            }
            "HAL_CAN_ResetError"
            | "HAL_CAN_ConfigFilter"
            | "HAL_CAN_AddTxMessage"
            | "HAL_CAN_AbortTxRequest"
            | "HAL_CAN_ActivateNotification"
            | "HAL_CAN_DeactivateNotification"
            | "HAL_CAN_RequestSleep" => {
                if !ready {
                    return d.refuse(E_NOT_INITIALIZED);
                }
                match name {
                    "HAL_CAN_ResetError" => d.set("ErrorCode", 0),
                    "HAL_CAN_ConfigFilter" => self.filter(m, &d, &a)?,
                    "HAL_CAN_AddTxMessage" => return self.send(m, &d, &a, &arg(2), &arg(3)),
                    "HAL_CAN_AbortTxRequest" => {
                        for mb in (0..3).filter(|mb| u32_of(&a) & (1 << mb) != 0) {
                            d.write(m, TSR, 0x80 << (8 * mb))?;
                        }
                    }
                    "HAL_CAN_RequestSleep" => d.write(m, MCR, d.read(m, MCR)? | 2)?,
                    _ => {
                        let (bits, ier) = (u32_of(&a), d.read(m, IER)?);
                        if name == "HAL_CAN_ActivateNotification" {
                            d.write(m, IER, ier | bits)?;
                            let irqs = crate::canconfig::can_irqs(&self.family, id);
                            for (mask, line) in [(0x1, 0), (0xe, 1), (0x70, 2), (0x38f00, 3)] {
                                if let Some(irq) = irqs.get(line).filter(|_| bits & mask != 0) {
                                    m.watch(irq)?;
                                }
                            }
                        } else {
                            d.write(m, IER, ier & !bits)?;
                        }
                        abi::host_fn(m, "can.update", &[text(id)])?;
                    }
                }
                zero
            }
            _ => fail(format!("{name}: 내장 해석기에서 지원하지 않는 CAN 함수입니다. ARM GCC 시뮬레이터로 실행하세요.")),
        }
    }
    /// HAL_CAN_ConfigFilter: the filter banks are CAN1's registers (CAN2 has none of its own).
    fn filter(&self, m: &Machine, d: &Dev, config: &Value) -> R<()> {
        let config = m.get(&m.pointer_cell(config.clone(), &num(0.0))?)?;
        let f = |key: &str| field(&config, key).map(|v| u32_of(&v));
        let dual = self.has.iter().any(|id| id == "CAN2");
        let (bank, last) = (f("FilterBank")?, if dual { 27 } else { 13 });
        if bank > last {
            return fail(format!("{}: FilterBank는 0~{last}입니다.", d.id));
        }
        let get = |off: u32| read(m, "CAN1", off);
        let put = |off: u32, v: u32| write(m, "CAN1", off, v);
        let bit = 1u32 << bank;
        let choose = |off: u32, on: bool| {
            put(
                off,
                if on {
                    get(off)? | bit
                } else {
                    get(off)? & !bit
                },
            )
        };
        put(FMR, get(FMR)? | 1)?;
        if dual {
            let start = f("SlaveStartFilterBank")?;
            if start > 28 {
                return fail(format!("{}: SlaveStartFilterBank는 0~28입니다.", d.id));
            }
            put(FMR, (get(FMR)? & !0x3f00) | (start << 8))?;
        }
        choose(FA1R, false)?;
        let pair = |high: &str, low: &str| -> R<u32> {
            Ok(((f(high)? & 0xffff) << 16) | (f(low)? & 0xffff))
        };
        let at = F0R1 + 8 * bank;
        if f("FilterScale")? == 0 {
            choose(FS1R, false)?;
            put(at, pair("FilterMaskIdLow", "FilterIdLow")?)?;
            put(at + 4, pair("FilterMaskIdHigh", "FilterIdHigh")?)?;
        } else {
            choose(FS1R, true)?;
            put(at, pair("FilterIdHigh", "FilterIdLow")?)?;
            put(at + 4, pair("FilterMaskIdHigh", "FilterMaskIdLow")?)?;
        }
        choose(FM1R, f("FilterMode")? != 0)?;
        choose(FFA1R, f("FilterFIFOAssignment")? != 0)?;
        if f("FilterActivation")? == 1 {
            choose(FA1R, true)?;
        }
        put(FMR, get(FMR)? & !1)
    }
    /// HAL_CAN_AddTxMessage.
    fn send(
        &self,
        m: &Machine,
        d: &Dev,
        header: &Value,
        data: &Value,
        mailbox: &Value,
    ) -> R<Value> {
        let header = m.get(&m.pointer_cell(header.clone(), &num(0.0))?)?;
        let f = |key: &str| field(&header, key).map(|v| u32_of(&v));
        let (ide, rtr, dlc) = (f("IDE")?, f("RTR")?, f("DLC")?);
        let known = (ide == 0 || ide == 4) && (rtr == 0 || rtr == 2) && dlc <= 8;
        if !known
            || (if ide != 0 {
                f("ExtId")? > 0x1fff_ffff
            } else {
                f("StdId")? > 0x7ff
            })
        {
            return fail(format!(
                "{}: CAN_TxHeaderTypeDef의 IDE / RTR / DLC(0~8) / ID(표준 11비트, 확장 29비트)를 확인하세요.",
                d.id
            ));
        }
        let tsr = d.read(m, TSR)?;
        if tsr & 0x1c00_0000 == 0 {
            return d.refuse(E_PARAM);
        }
        let mb = (tsr >> 24) & 3;
        if mb > 2 {
            return d.refuse(E_INTERNAL);
        }
        if mailbox.truthy() {
            m.set(
                &m.pointer_cell(mailbox.clone(), &num(0.0))?,
                num(f64::from(1 << mb)),
            )?;
        }
        let base = TI0R + 0x10 * mb;
        let id = if ide == 0 {
            f("StdId")? << 21
        } else {
            (f("ExtId")? << 3) | ide
        };
        d.write(m, base, id | rtr)?;
        d.write(
            m,
            base + 4,
            dlc | if f("TransmitGlobalTime")? != 0 {
                0x100
            } else {
                0
            },
        )?;
        let count = if rtr != 0 { 0 } else { dlc };
        let word = |from: u32| -> R<u32> {
            let mut word = 0;
            for i in (0..4).filter(|i| from + i < count) {
                let cell = m.pointer_cell(data.clone(), &num(f64::from(from + i)))?;
                word |= (u32_of(&m.get(&cell)?) & 0xff) << (8 * i);
            }
            Ok(word)
        };
        d.write(m, base + 12, word(4)?)?;
        d.write(m, base + 8, word(0)?)?;
        d.write(m, base, d.read(m, base)? | 1)?;
        Ok(num(0.0))
    }
    /// HAL_CAN_GetRxMessage.
    fn take(&self, m: &Machine, d: &Dev, fifo: u32, header: &Value, data: &Value) -> R<Value> {
        let reg = RF0R + 4 * fifo;
        if d.read(m, reg)? & 3 == 0 {
            return d.refuse(E_PARAM);
        }
        let base = RI0R + 0x10 * fifo;
        let (rir, rdtr) = (d.read(m, base)?, d.read(m, base + 4)?);
        let words = [d.read(m, base + 8)?, d.read(m, base + 12)?];
        let ext = rir & 4;
        let out = m.get(&m.pointer_cell(header.clone(), &num(0.0))?)?;
        for (key, v) in [
            ("IDE", ext),
            ("StdId", if ext != 0 { 0 } else { rir >> 21 }),
            ("ExtId", if ext != 0 { rir >> 3 } else { 0 }),
            ("RTR", rir & 2),
            ("DLC", (rdtr & 0xf).min(8)),
            ("FilterMatchIndex", (rdtr >> 8) & 0xff),
            ("Timestamp", rdtr >> 16),
        ] {
            match &out {
                Value::Struct(s) if s.field(key).is_some() => {
                    if let Some(cell) = s.field(key) {
                        *cell.value.borrow_mut() = num(f64::from(v));
                    }
                }
                _ => return fail("CAN_RxHeaderTypeDef 포인터가 필요합니다."),
            }
        }
        for i in 0..8u32 {
            let byte = (words[i as usize / 4] >> (8 * (i & 3))) & 0xff;
            let cell = m.pointer_cell(data.clone(), &num(f64::from(i)))?;
            m.set(&cell, num(f64::from(byte)))?;
        }
        d.write(m, reg, 0x20)?;
        Ok(num(0.0))
    }
}
