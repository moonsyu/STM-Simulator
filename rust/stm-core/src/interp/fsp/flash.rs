//! R_FLASH_HP_* (feature 39): FSP r_flash_hp.c (6.x) for the data flash, function by function, on the emulator's flash
//! sequencer model (the same FACI registers and commands) — so the order of the checks, the error codes, the command
//! sequences, the two interrupt routines of background operation (BGO) and what an error leaves behind are the
//! driver's, and both engines share one model of the hardware.
//!
//! The build is the generated one: FLASH_HP_CFG_PARAM_CHECKING_ENABLE 1, FLASH_HP_CFG_DATA_FLASH_PROGRAMMING_ENABLE 1,
//! FLASH_HP_CFG_CODE_FLASH_PROGRAMMING_ENABLE 0 (a code flash address is FSP_ERR_INVALID_ADDRESS, and the
//! code-flash-only calls return FSP_ERR_UNSUPPORTED, as r_flash_hp.c does without it), BSP_FEATURE_FLASH_HP_VERSION 40.
//! The wait loops of the driver (FLASH_HP_REGISTER_WAIT_TIMEOUT, the FRDY polls) become waits for the model's FRDY; its
//! time-outs cannot be reached (the model's times are below FSP's maximums), so FSP_ERR_TIMEOUT is not returned.
//! One difference from the driver: R_FLASH_HP_Write copies the source bytes when it is called; the driver reads the
//! buffer as it goes (in BGO from the interrupt), which shows only if the program changes the buffer during the write.

use super::*;
use crate::interp::exec::stop;
use crate::interp::{new_array, Request};

const INVALID_BLOCKS: f64 = 21.0;
const INVALID_ADDRESS: f64 = 22.0;
const INVALID_SIZE: f64 = 23.0;
const WRITE_FAILED: f64 = 24.0;
const ERASE_FAILED: f64 = 25.0;
const PE_FAILURE: f64 = 500.0;
const CMD_LOCKED: f64 = 501.0;
const FCLK: f64 = 502.0;
const BLANK_CHECK_FAILED: f64 = 504.0;
// The data flash, its blocks and its program units.
const BASE: u32 = 0x0800_0000;
const SIZE: u32 = 8192;
const END: u32 = BASE + SIZE;
const BLOCK: u32 = 64;
const UNIT: u32 = 4;
// R_FACI_HP register offsets, the flags of FSTATR and FASTAT.
const FASTAT: u32 = 0x10;
const FAEINT: u32 = 0x14;
const FRDYIE: u32 = 0x18;
const FSADDR: u32 = 0x30;
const FEADDR: u32 = 0x34;
const FSTATR: u32 = 0x80;
const FENTRYR: u32 = 0x84;
const FBCCNT: u32 = 0xd0;
const FBCSTAT: u32 = 0xd4;
const FCPSR: u32 = 0xe0;
const FPCKAR: u32 = 0xe4;
const ILGLERR: u32 = 0x4000;
const ERSERR: u32 = 0x2000;
const PRGERR: u32 = 0x1000;
const CMDLK: u32 = 0x10;
/// The events of the ICU.
pub const FIFERR: u32 = 0x30;
pub const FRDYI: u32 = 0x31;
// flash_event_t
const ERASE_COMPLETE: f64 = 0.0;
const WRITE_COMPLETE: f64 = 1.0;
const BLANK: f64 = 2.0;
const NOT_BLANK: f64 = 3.0;
const ERR_DF_ACCESS: f64 = 4.0;
const ERR_CF_ACCESS: f64 = 5.0;
const ERR_CMD_LOCKED: f64 = 6.0;
const ERR_FAILURE: f64 = 7.0;
const CODE_FLASH: &str = "코드 플래시 주소입니다. 이 프로젝트는 코드 플래시 프로그래밍 없이 빌드하므로(r_flash_hp_cfg.h FLASH_HP_CFG_CODE_FLASH_PROGRAMMING_ENABLE 0) FSP_ERR_INVALID_ADDRESS를 돌려줍니다. 데이터 플래시는 0x08000000~0x08001FFF입니다.";

/// flash_bgo_operation_t
#[derive(Clone, Copy, PartialEq)]
enum Operation {
    NonBgo,
    Write,
    Erase,
    BlankCheck,
}
/// One of the two interrupts: the NVIC enable, the status flag of its IELSR, its priority.
#[derive(Default)]
struct Line {
    on: Cell<bool>,
    pending: Cell<bool>,
    ipl: Cell<f64>,
    irq: Cell<f64>,
}
pub struct Flash {
    /// The callback of the Stacks, and FCLK in Hz.
    stack_callback: String,
    fclk: f64,
    open: Cell<bool>,
    bgo: Cell<bool>,
    op: Cell<Operation>,
    callback: RefCell<Rc<str>>,
    context: RefCell<Option<Value>>,
    ready: Line,
    error: Line,
    /// What is being written: the bytes, how many of them went, where to; or erased: the next block.
    data: RefCell<Vec<u32>>,
    at: Cell<usize>,
    dest: Cell<u32>,
    src: Cell<u32>,
    remaining: Cell<u32>,
}
fn u(v: u32) -> Value {
    num(f64::from(v))
}
fn read(m: &Rc<Machine>, off: u32, size: u32) -> R<u32> {
    abi::host_fn(m, "faci.read", &[u(off), u(size)]).map(|v| u32_of(&v))
}
fn write(m: &Rc<Machine>, off: u32, value: u32, size: u32) -> R<()> {
    abi::host_fn(m, "faci.write", &[u(off), u(value), u(size)]).map(|_| ())
}
fn command(m: &Rc<Machine>, value: u32, size: u32) -> R<()> {
    abi::host_fn(m, "faci.command", &[u(value), u(size)]).map(|_| ())
}
/// The wait for FRDY. Where a call cannot wait (a callback inside a transfer) the command ends at once.
async fn ready(m: &Rc<Machine>) -> R<()> {
    loop {
        let us = number(&abi::host_fn(m, "faci.busy", &[])?);
        if us <= 0.0 {
            return Ok(());
        }
        if m.atomic.get() == 0.0 {
            stop(m, Request::Wait((us / 1000.0).max(0.001))).await;
        } else {
            abi::host_fn(m, "faci.finish", &[])?;
        }
    }
}
/// A pointer into the data flash given where an address is taken is its address; a (uint32_t) cast of one already is.
fn address_of(m: &Rc<Machine>, v: &Value) -> Option<u32> {
    m.memory_address(v).map(|a| to_int32(a) as u32)
}
fn address_or_number(m: &Rc<Machine>, v: &Value) -> Option<u32> {
    address_of(m, v).or(match v {
        Value::Num(n) => Some(to_int32(*n) as u32),
        _ => None,
    })
}
fn unsigned(m: &Rc<Machine>, v: &Value, function: &str, what: &str) -> R<u32> {
    if let Some(address) = address_of(m, v) {
        return Ok(address);
    }
    match v {
        Value::Num(n) if n.is_finite() => Ok(to_int32(*n) as u32),
        _ => fail(format!("{function}: {what}은(는) 정수로 넘기세요.")),
    }
}
/// The error that came first.
fn first(err: f64, other: f64) -> f64 {
    if err == SUCCESS {
        other
    } else {
        err
    }
}
/// Calls that need code flash programming, an ID code, an access window, anti-rollback counters or a user lockable area:
/// none of them is in this build or on the RA6E1 (bsp_feature.h), and r_flash_hp.c returns FSP_ERR_UNSUPPORTED.
fn unsupported(name: &str) -> Option<&'static str> {
    Some(match name {
        "IdCodeSet" => "코드 플래시 프로그래밍과 ID 코드",
        "AccessWindowSet" | "AccessWindowClear" => "코드 플래시 프로그래밍과 액세스 윈도",
        "StartUpAreaSelect" | "BankSwap" => "코드 플래시 프로그래밍",
        "AntiRollbackCounterIncrement"
        | "AntiRollbackCounterRefresh"
        | "AntiRollbackCounterRead" => "안티 롤백 카운터",
        "UserLockableAreaWrite" => "사용자 잠금 영역",
        _ => return None,
    })
}
const CALLS: [&str; 10] = [
    "Open",
    "Close",
    "Write",
    "Erase",
    "BlankCheck",
    "StatusGet",
    "InfoGet",
    "CallbackSet",
    "Reset",
    "UpdateFlashClockFreq",
];
pub fn start(fsp: &Rc<Fsp>, m: &Rc<Machine>, name: &str, args: Vec<Value>) -> Option<Run<Value>> {
    let short = name.strip_prefix("R_FLASH_HP_")?.to_string();
    let (m, name) = (m.clone(), name.to_string());
    if let Some(what) = unsupported(&short) {
        return Some(Box::pin(async move {
            let text = format!("{name}: {what} 기능은 이 빌드와 RA6E1에 없어 FSP_ERR_UNSUPPORTED를 돌려줍니다(실제 r_flash_hp.c도 같습니다).");
            warn_once(&m, &format!("flash:{name}"), &text)?;
            Ok(num(UNSUPPORTED))
        }));
    }
    if !CALLS.contains(&&*short) {
        return None;
    }
    let (fsp, flash) = (fsp.clone(), fsp.flash.clone());
    Some(Box::pin(async move {
        flash.call(&fsp, &m, &short, &name, args).await.map(num)
    }))
}
impl Flash {
    pub fn new(callback: &str, fclk: f64) -> Rc<Flash> {
        Rc::new(Flash {
            stack_callback: callback.into(),
            fclk,
            open: Cell::new(false),
            bgo: Cell::new(false),
            op: Cell::new(Operation::NonBgo),
            callback: RefCell::new(Rc::from("")),
            context: RefCell::default(),
            ready: Line::default(),
            error: Line::default(),
            data: RefCell::default(),
            at: Cell::new(0),
            dest: Cell::new(0),
            src: Cell::new(0),
            remaining: Cell::new(0),
        })
    }
    /// Whether the control structure is there (false: NULL); another pointer is refused.
    fn control(&self, fsp: &Fsp, m: &Rc<Machine>, ptr: &Value, function: &str) -> R<bool> {
        if is_zero(ptr) {
            return Ok(false);
        }
        if !fsp.enabled("FLASH") {
            return fail(format!(
                "{function}: Stacks에서 g_flash0 (r_flash_hp)을 추가하세요."
            ));
        }
        if fsp.global_name(m, ptr).as_deref() != Some("g_flash0_ctrl") {
            return fail(format!(
                "{function}: 첫 인수로 인스턴스의 제어 구조체 주소(&g_flash0_ctrl 등)를 넘기세요."
            ));
        }
        Ok(true)
    }
    // ---- the two interrupts (ICU IELSR status flag and NVIC enable, as R_BSP_IrqEnable / IrqDisable / IrqStatusClear
    // use them)
    fn line(&self, of_ready: bool) -> (&Line, &'static str) {
        if of_ready {
            (&self.ready, "FCU:frdy")
        } else {
            (&self.error, "FCU:err")
        }
    }
    pub fn event(self: &Rc<Self>, m: &Rc<Machine>, event: u32) -> R<()> {
        self.line(event == FRDYI).0.pending.set(true);
        self.deliver(m, event == FRDYI)
    }
    fn deliver(self: &Rc<Self>, m: &Rc<Machine>, of_ready: bool) -> R<()> {
        let (line, key) = self.line(of_ready);
        if !line.on.get() || !line.pending.get() {
            return Ok(());
        }
        let flash = self.clone();
        let run: NativeJob = Rc::new(move |m| {
            let (flash, m) = (flash.clone(), m.clone());
            Box::pin(async move {
                if of_ready {
                    flash.ready_isr(&m).await?;
                } else {
                    flash.error_isr(&m).await?;
                }
                Ok(Value::Undefined)
            })
        });
        let (irq, isr) = if of_ready {
            ("FCU_FRDYI", "fcu_frdyi_isr")
        } else {
            ("FCU_FIFERR", "fcu_fiferr_isr")
        };
        queue(m, irq, line.ipl.get(), isr, key, run)
    }
    fn irq_enable(self: &Rc<Self>, m: &Rc<Machine>, of_ready: bool, clear: bool) -> R<()> {
        let (line, key) = self.line(of_ready);
        if clear {
            line.pending.set(false);
            drop_jobs(m, key)?;
        }
        line.on.set(true);
        self.deliver(m, of_ready)
    }
    fn irq_disable(&self, m: &Rc<Machine>, of_ready: bool) -> R<()> {
        let (line, key) = self.line(of_ready);
        line.on.set(false);
        drop_jobs(m, key)
    }
    // ---- r_flash_hp.c private functions
    /// flash_hp_init: FWEPROR, the FCLK check, FPCKAR.
    fn init(&self, m: &Rc<Machine>) -> R<f64> {
        self.op.set(Operation::NonBgo);
        abi::host_fn(m, "faci.enable", &[])?;
        if self.fclk < 4e6 {
            return Ok(FCLK);
        }
        write(m, FPCKAR, 0x1e00 + (self.fclk / 1e6).ceil() as u32, 2)?;
        Ok(SUCCESS)
    }
    /// FENTRYR to a mode: whether it took it.
    fn mode(&self, m: &Rc<Machine>, value: u32) -> R<f64> {
        write(m, FENTRYR, 0xaa00 | value, 2)?;
        Ok(if read(m, FENTRYR, 2)? == value {
            SUCCESS
        } else {
            PE_FAILURE
        })
    }
    /// flash_hp_enter_pe_df_mode
    fn enter_pe(self: &Rc<Self>, m: &Rc<Machine>) -> R<f64> {
        if self.bgo.get() {
            self.irq_enable(m, true, true)?;
            self.irq_enable(m, false, true)?;
        }
        self.mode(m, 0x80)
    }
    /// flash_hp_pe_mode_exit
    fn exit_pe(&self, m: &Rc<Machine>) -> R<f64> {
        self.mode(m, 0)
    }
    /// flash_hp_stop / flash_hp_status_clear
    async fn simple(&self, m: &Rc<Machine>, byte: u32) -> R<f64> {
        command(m, byte, 1)?;
        ready(m).await?;
        Ok(if read(m, FASTAT, 1)? & CMDLK != 0 {
            CMD_LOCKED
        } else {
            SUCCESS
        })
    }
    /// flash_hp_check_errors
    async fn check_errors(&self, m: &Rc<Machine>, bits: u32, failed: f64) -> R<f64> {
        let mut err = SUCCESS;
        if read(m, FASTAT, 1)? & CMDLK != 0 {
            if read(m, FSTATR, 4)? & ILGLERR != 0 {
                read(m, FASTAT, 1)?;
                write(m, FASTAT, 0, 1)?;
            }
            err = CMD_LOCKED;
        }
        if read(m, FSTATR, 4)? & bits != 0 {
            err = failed;
        }
        if err != SUCCESS {
            self.simple(m, 0xb3).await?;
        }
        Ok(err)
    }
    /// flash_hp_write_data (BSP_FEATURE_FLASH_HP_DF_WRITE_SIZE 4: two 16-bit words a command)
    async fn write_data(self: &Rc<Self>, m: &Rc<Machine>, wait: bool) -> R<()> {
        if !wait {
            self.irq_disable(m, true)?;
        }
        write(m, FSADDR, self.dest.get(), 4)?;
        command(m, 0xe8, 1)?;
        command(m, UNIT / 2, 1)?;
        for _ in 0..UNIT / 2 {
            let at = self.at.get();
            let word = {
                let data = self.data.borrow();
                let byte = |i: usize| data.get(i).copied().unwrap_or(0);
                byte(at) | (byte(at + 1) << 8)
            };
            command(m, word, 2)?;
            self.at.set(at + 2);
            self.dest.set(self.dest.get().wrapping_add(2));
            self.remaining.set(self.remaining.get().wrapping_sub(1));
        }
        command(m, 0xd0, 1)?;
        if wait {
            ready(m).await
        } else {
            self.irq_enable(m, true, false)
        }
    }
    /// flash_hp_erase_block
    async fn erase_block(&self, m: &Rc<Machine>, wait: bool) -> R<()> {
        write(m, FSADDR, self.src.get(), 4)?;
        command(m, 0x20, 1)?;
        command(m, 0xd0, 1)?;
        self.src.set(self.src.get().wrapping_add(BLOCK));
        self.remaining.set(self.remaining.get().wrapping_sub(1));
        if wait {
            ready(m).await?;
        }
        Ok(())
    }
    /// flash_hp_reset
    async fn reset(self: &Rc<Self>, m: &Rc<Machine>) -> R<f64> {
        if self.bgo.get() {
            self.irq_disable(m, true)?;
            self.irq_disable(m, false)?;
        }
        if read(m, FENTRYR, 2)? == 0 {
            self.enter_pe(m)?;
        }
        let mut err = self.simple(m, 0xb3).await?;
        err = first(err, self.simple(m, 0x50).await?);
        err = first(err, self.exit_pe(m)?);
        self.op.set(Operation::NonBgo);
        Ok(err)
    }
    /// r_flash_hp_common_parameter_checking
    fn common(&self, m: &Rc<Machine>, there: bool) -> R<f64> {
        if !there {
            return Ok(ASSERTION);
        }
        if !self.open.get() {
            return Ok(NOT_OPEN);
        }
        Ok(if read(m, FENTRYR, 2)? & 0x81 != 0 {
            IN_USE
        } else {
            SUCCESS
        })
    }
    /// An address that is not in the data flash: one of the code flash is said once.
    fn outside(&self, m: &Rc<Machine>, start: u32, address: u32, function: &str) -> R<f64> {
        if start < 0x10_0000 {
            let text = format!("{function}: 0x{address:08X}은(는) {CODE_FLASH}");
            warn_once(m, "flash-cf", &text)?;
        }
        Ok(INVALID_ADDRESS)
    }
    /// r_flash_hp_write_bc_parameter_checking
    fn check(
        &self,
        m: &Rc<Machine>,
        there: bool,
        (address, bytes): (u32, u32),
        writes: bool,
        function: &str,
    ) -> R<f64> {
        let err = self.common(m, there)?;
        if err != SUCCESS {
            return Ok(err);
        }
        if self.bgo.get() && self.callback.borrow().is_empty() {
            return Ok(ASSERTION);
        }
        if !(BASE..END).contains(&address) {
            return self.outside(m, address, address, function);
        }
        // flash_address + num_bytes in uint32_t, as the driver adds them (a sum past 0xFFFFFFFF wraps).
        if address.wrapping_add(bytes) > END {
            return Ok(INVALID_SIZE);
        }
        if writes {
            if address & (UNIT - 1) != 0 {
                return Ok(INVALID_ADDRESS);
            }
            if bytes & (UNIT - 1) != 0 {
                return Ok(INVALID_SIZE);
            }
        }
        Ok(if bytes == 0 { INVALID_SIZE } else { SUCCESS })
    }
    /// The bytes R_FLASH_HP_Write programs: the variable, array or structure `source` points at.
    fn source(&self, m: &Rc<Machine>, source: &Value, bytes: u32, function: &str) -> R<Vec<u32>> {
        let bytes_of = |list: Vec<f64>| list.into_iter().map(|b| b as u32).collect();
        if let Some(address) = address_or_number(m, source) {
            if address >= BASE && u64::from(address) + u64::from(bytes) <= u64::from(END) {
                let list = abi::host_fn(m, "faci.bytes", &[u(address - BASE), u(bytes)])?;
                return Ok(match list {
                    Value::Init(list) => bytes_of(list.iter().map(number).collect()),
                    _ => Vec::new(),
                });
            }
            return fail(format!("{function}: 쓸 데이터(src_address)는 변수나 배열의 주소로 넘기세요 — (uint32_t) buffer, (uint32_t) &value."));
        }
        match m.read_bytes(source, bytes as usize, function) {
            Ok(list) => Ok(bytes_of(list)),
            Err(fault) => match message(&fault) {
                Some(text) => fail(format!("{function}: src_address에서 {bytes}바이트를 읽을 수 없습니다 ({text}) — 그 길이의 배열이나 구조체의 주소를 넘기세요.")),
                None => Err(fault),
            },
        }
    }
    /// r_flash_hp_call_callback
    async fn call_back(&self, m: &Rc<Machine>, event: f64) -> R<()> {
        let name = self.callback.borrow().clone();
        if name.is_empty() {
            return warn_once(m, "flash-nocb", "[FLASH] BGO 인터럽트가 왔지만 콜백이 없습니다(p_callback NULL) — 실제 FSP는 여기서 NULL 함수를 불러 멈춥니다. Stacks의 g_flash0에 콜백 이름을 쓰거나 R_FLASH_HP_CallbackSet을 부르세요.");
        }
        let mut fields = vec![("event", num(event)), ("data", num(0.0))];
        if let Some(context) = self.context.borrow().clone() {
            fields.push(("p_context", context));
        }
        callback(m, &name, "flash_callback_args_t", fields).await
    }
    /// fcu_frdyi_isr
    async fn ready_isr(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        self.ready.pending.set(false);
        let more = self.remaining.get() != 0;
        let event = match self.op.get() {
            Operation::Write if more => return self.write_data(m, false).await,
            Operation::Write => WRITE_COMPLETE,
            Operation::Erase if more => return self.erase_block(m, false).await,
            Operation::Erase => ERASE_COMPLETE,
            // Blank check is a single operation (and what the driver takes any other flash-ready interrupt for).
            _ if read(m, FBCSTAT, 1)? == 1 => NOT_BLANK,
            _ => BLANK,
        };
        self.exit_pe(m)?;
        self.op.set(Operation::NonBgo);
        self.call_back(m, event).await
    }
    /// fcu_fiferr_isr
    async fn error_isr(self: &Rc<Self>, m: &Rc<Machine>) -> R<()> {
        let (fastat, errors) = (read(m, FASTAT, 1)?, read(m, FSTATR, 4)?);
        let event = if fastat & 0x08 != 0 {
            ERR_DF_ACCESS
        } else if fastat & 0x80 != 0 {
            ERR_CF_ACCESS
        } else if fastat & CMDLK != 0 && errors & (PRGERR | ERSERR) == 0 {
            ERR_CMD_LOCKED
        } else {
            ERR_FAILURE
        };
        self.reset(m).await?;
        self.error.pending.set(false);
        self.call_back(m, event).await
    }
    // ---- the calls
    async fn call(
        self: &Rc<Self>,
        fsp: &Fsp,
        m: &Rc<Machine>,
        name: &str,
        function: &str,
        args: Vec<Value>,
    ) -> R<f64> {
        let a = |i: usize| arg(&args, i);
        if name == "Open" && (is_zero(&a(1)) || is_zero(&a(0))) {
            return Ok(ASSERTION);
        }
        let there = self.control(fsp, m, &a(0), function)?;
        match name {
            "Open" => return self.open(m, &a(1), function),
            "Write" => return self.write(m, there, [a(1), a(2), a(3)], function).await,
            "Erase" => return self.erase(m, there, [a(1), a(2)], function).await,
            "BlankCheck" => {
                let given = [a(1), a(2), a(3)];
                return self.blank_check(m, there, given, function).await;
            }
            "UpdateFlashClockFreq" => {
                let err = self.common(m, there)?;
                return if err == SUCCESS {
                    self.init(m)
                } else {
                    Ok(err)
                };
            }
            _ => {}
        }
        let given = match name {
            "StatusGet" | "InfoGet" => !is_zero(&a(1)),
            "CallbackSet" => a(1).truthy(),
            _ => true,
        };
        if !there || !given {
            return Ok(ASSERTION);
        }
        if !self.open.get() {
            return Ok(NOT_OPEN);
        }
        match name {
            "Close" => {
                self.open.set(false);
                for (of_ready, enable) in [(true, FRDYIE), (false, FAEINT)] {
                    if self.line(of_ready).0.irq.get() >= 0.0 {
                        self.irq_disable(m, of_ready)?;
                    }
                    write(m, enable, 0, 1)?;
                }
            }
            "StatusGet" => {
                let busy = read(m, FENTRYR, 2)? & 0x81 != 0;
                out(m, &a(1), f64::from(u8::from(busy)), function)?;
            }
            "InfoGet" => info(m, &a(1), function)?,
            "CallbackSet" => {
                *self.callback.borrow_mut() = callback_name(m, &a(1))?;
                *self.context.borrow_mut() = Some(a(2)).filter(Value::is_pointer);
            }
            _ => return self.reset(m).await,
        }
        Ok(SUCCESS)
    }
    fn open(self: &Rc<Self>, m: &Rc<Machine>, cfg: &Value, function: &str) -> R<f64> {
        if self.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "flash_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        let bgo = f("data_flash_bgo") != 0.0;
        // Background operation needs both interrupts.
        if bgo && (f("irq") < 0.0 || f("err_irq") < 0.0) {
            return Ok(IRQ_BSP_DISABLED);
        }
        self.bgo.set(bgo);
        for (line, irq, ipl) in [
            (&self.ready, "irq", "ipl"),
            (&self.error, "err_irq", "err_ipl"),
        ] {
            line.irq.set(f(irq));
            line.ipl.set(f(ipl));
            line.on.set(false);
            line.pending.set(false);
        }
        // Only with BGO does Open take the callback and the context of the configuration.
        if bgo {
            *self.callback.borrow_mut() = Rc::from(&*self.stack_callback);
            *self.context.borrow_mut() = Some(member(&cfg, "p_context")).filter(Value::is_pointer);
            write(m, FRDYIE, 1, 1)?;
            self.irq_enable(m, true, true)?;
            write(m, FAEINT, 0x98, 1)?;
            self.irq_enable(m, false, true)?;
        } else {
            write(m, FRDYIE, 0, 1)?;
            write(m, FAEINT, 0, 1)?;
        }
        let err = self.init(m)?;
        self.open.set(err == SUCCESS);
        Ok(err)
    }
    async fn write(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        there: bool,
        [source, address, bytes]: [Value; 3],
        function: &str,
    ) -> R<f64> {
        let address = unsigned(m, &address, function, "flash_address")?;
        let bytes = unsigned(m, &bytes, function, "num_bytes")?;
        let mut err = self.check(m, there, (address, bytes), true, function)?;
        if err != SUCCESS {
            return Ok(err);
        }
        let data = self.source(m, &source, bytes, function)?;
        *self.data.borrow_mut() = data;
        self.at.set(0);
        self.remaining.set(bytes >> 1);
        self.dest.set(address);
        self.op.set(Operation::NonBgo);
        // flash_hp_df_write
        err = self.enter_pe(m)?;
        if err != SUCCESS {
            return Ok(err);
        }
        // The driver reads the source as it writes, in P/E mode: a source in the data flash is read there (the
        // sequencer model says that the value is not assured, as on the emulator).
        let from = address_or_number(m, &source).filter(|from| (BASE..END).contains(from));
        if let Some(from) = from {
            abi::host_fn(m, "faci.dataRead", &[u(from - BASE), u(UNIT)])?;
        }
        if self.bgo.get() {
            self.op.set(Operation::Write);
        }
        loop {
            self.write_data(m, !self.bgo.get()).await?;
            if self.bgo.get() {
                return Ok(SUCCESS); // the rest, and any error, from the interrupts
            }
            err = self.check_errors(m, PRGERR, WRITE_FAILED).await?;
            if self.remaining.get() == 0 || err != SUCCESS {
                break;
            }
        }
        Ok(first(err, self.exit_pe(m)?))
    }
    async fn erase(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        there: bool,
        [address, blocks]: [Value; 2],
        function: &str,
    ) -> R<f64> {
        let mut err = self.common(m, there)?;
        if err != SUCCESS {
            return Ok(err);
        }
        if self.bgo.get() && self.callback.borrow().is_empty() {
            return Ok(ASSERTION);
        }
        let address = unsigned(m, &address, function, "address")?;
        let blocks = unsigned(m, &blocks, function, "num_blocks")?;
        if blocks == 0 {
            return Ok(INVALID_BLOCKS);
        }
        self.op.set(Operation::NonBgo);
        let start = address & !(BLOCK - 1);
        if !(BASE..END).contains(&start) {
            return self.outside(m, start, address, function);
        }
        // num_bytes = num_blocks * 64 and start_address + num_bytes, both in uint32_t as in the driver.
        if start.wrapping_add(blocks.wrapping_mul(BLOCK)) > END {
            return Ok(INVALID_BLOCKS);
        }
        // flash_hp_df_erase
        self.src.set(start);
        self.remaining.set(blocks);
        if self.enter_pe(m)? != SUCCESS {
            return Ok(PE_FAILURE);
        }
        if self.bgo.get() {
            self.op.set(Operation::Erase);
        }
        write(m, FCPSR, 1, 2)?;
        loop {
            self.erase_block(m, !self.bgo.get()).await?;
            if self.bgo.get() {
                return Ok(SUCCESS);
            }
            err = self.check_errors(m, ERSERR, ERASE_FAILED).await?;
            if self.remaining.get() == 0 || err != SUCCESS {
                break;
            }
        }
        Ok(first(err, self.exit_pe(m)?))
    }
    async fn blank_check(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        there: bool,
        [address, bytes, result]: [Value; 3],
        function: &str,
    ) -> R<f64> {
        let address = unsigned(m, &address, function, "address")?;
        let bytes = unsigned(m, &bytes, function, "num_bytes")?;
        let mut err = self.check(m, there, (address, bytes), false, function)?;
        if err != SUCCESS {
            return Ok(err);
        }
        if is_zero(&result) {
            return Ok(ASSERTION);
        }
        // flash_hp_df_blank_check
        err = self.enter_pe(m)?;
        if err != SUCCESS {
            return Ok(err);
        }
        write(m, FBCCNT, 0, 1)?;
        write(m, FSADDR, address, 4)?;
        write(m, FEADDR, address.wrapping_add(bytes).wrapping_sub(1), 4)?;
        command(m, 0x71, 1)?;
        command(m, 0xd0, 1)?;
        if self.bgo.get() {
            self.op.set(Operation::BlankCheck);
            // FLASH_RESULT_BGO_ACTIVE: the result comes with the callback
            out(m, &result, 2.0, function)?;
            return Ok(SUCCESS);
        }
        ready(m).await?;
        err = self.check_errors(m, 0, BLANK_CHECK_FAILED).await?;
        let written = read(m, FBCSTAT, 1)? == 1;
        out(m, &result, f64::from(u8::from(written)), function)?;
        Ok(first(err, self.exit_pe(m)?))
    }
}
/// R_FLASH_HP_InfoGet: g_code_flash_macro_info / g_data_flash_macro_info of r_flash_hp.c with the RA6E1's bsp_feature.h
/// values (1 MB code flash: 8 KB blocks below 0x10000, 32 KB above, 128-byte writes; 8 KB data flash: 64-byte blocks,
/// 4-byte writes).
fn info(m: &Rc<Machine>, ptr: &Value, function: &str) -> R<()> {
    let code = [[0, 0xffff, 0x2000, 128], [0x1_0000, 0xf_ffff, 0x8000, 128]];
    let data = [[BASE, END - 1, BLOCK, UNIT]];
    let keys = [
        "block_section_st_addr",
        "block_section_end_addr",
        "block_size",
        "block_size_write",
    ];
    let value = struct_at(m, ptr, "flash_info_t", function)?;
    let globals = m.global_scope();
    for (key, regions) in [("code_flash", &code[..]), ("data_flash", &data[..])] {
        let Some(Value::Struct(region)) = value.field(key).map(|c| m.get(&c)).transpose()? else {
            continue;
        };
        set_field(m, &region, "num_regions", regions.len() as f64)?;
        let mut cells = Vec::new();
        for block in regions {
            let info = m.default_value("flash_block_info_t", Some(&globals), 0)?;
            if let Value::Struct(s) = &info {
                for (key, v) in keys.iter().zip(block) {
                    put(s, key, u(*v));
                }
            }
            let cell = new_cell(info, true, Some(&globals));
            cell.set_ty(&Rc::from("flash_block_info_t"));
            cells.push(cell);
        }
        let list = Value::Pointer(Pointer {
            array: Some(new_array(cells)),
            index: 0.0,
            cell: None,
        });
        put(&region, "p_block_array", list);
    }
    Ok(())
}
