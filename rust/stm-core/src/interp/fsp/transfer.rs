//! R_ELC_*, R_DTC_* and R_DMAC_* of an FSP project (feature 36), and the events that drive them: r_elc.c, r_dtc.c and
//! r_dmac.c (FSP 6.x) call by call — the same checks in the same order and the same return codes — with the emulator's
//! rules for what a transfer does: a DTC reads and writes back the transfer_info_t of its vector, a DMAC copies it into
//! its channel registers when it is configured, ELC links pass an event on (the ADC0 scan start is the modelled
//! consumer).
//!
//! Transfers move the interpreter's values: a unit is one element of a variable or an array whose size is the transfer
//! size (uint16_t samples[] for 2-byte transfers); another size, or a pointer the interpreter has no memory behind, stops
//! with the reason. R_ADC_InfoGet's p_address points at ADC0's ADDRn (R_ADC0->ADDR[n] also reads them).

use super::*;
use crate::raconfig;

const NOT_ENABLED: f64 = 19.0;
const IP_CHANNEL_NOT_PRESENT: f64 = 1402.0;
// transfer_mode_t
const NORMAL: u32 = 0;
const REPEAT: u32 = 1;
const BLOCK: u32 = 2;
const REPEAT_BLOCK: u32 = 3;
// transfer_addr_mode_t
const OFFSET: u32 = 1;
const INCREMENTED: u32 = 2;
const DECREMENTED: u32 = 3;
/// elc_peripheral_t of the ADC0 scan start, and how many a link may name.
const ELC_ADC0: usize = 8;
const ELC_LINKS: usize = 23;

#[derive(Default)]
pub struct Elc {
    open: Cell<bool>,
    /// ELCR.ELCON.
    on: Cell<bool>,
    links: RefCell<[u32; ELC_LINKS]>,
}
#[derive(Default)]
pub struct Transfer {
    number: u32,
    /// The DMAC (else the DTC), and its channel.
    dmac: bool,
    channel: u32,
    /// A UART's own transfer.
    own: bool,
    pub uart: Cell<Option<(u32, bool)>>,
    pub rx_left: Cell<f64>,
    pub open: Cell<bool>,
    pub enabled: Cell<bool>,
    event: RefCell<String>,
    callback: RefCell<Rc<str>>,
    ipl: Cell<f64>,
    has_vector: Cell<bool>,
    /// A software request stands (DMAC).
    asked: Cell<bool>,
    /// The DTC's information (Null: none), the DMAC's registers.
    info: RefCell<Option<Value>>,
    regs: RefCell<Option<Registers>>,
}
/// The channel registers of a DMAC.
#[derive(Clone)]
struct Registers {
    mode: u32,
    bytes: f64,
    /// How the source and the destination move, and which of them the repeat area is (1 source, 0 destination).
    sm: u32,
    dm: u32,
    area: u32,
    source: Value,
    dest: Value,
    size: f64,
    left: f64,
    blocks: f64,
    each: bool,
}
/// A transfer_info_t of the program (for the write-back) and its fields.
struct Info {
    cells: Rc<StructObj>,
    mode: u32,
    size: u32,
    sm: u32,
    dm: u32,
    area: u32,
    irq: bool,
    chain: u32,
    source: Value,
    dest: Value,
    length: u32,
    blocks: u32,
}
impl Info {
    fn bytes(&self) -> Option<f64> {
        [1.0, 2.0, 4.0].get(self.size as usize).copied()
    }
    fn offset(&self) -> bool {
        self.sm == OFFSET || self.dm == OFFSET
    }
}
fn info_at(m: &Machine, ptr: &Value, index: f64) -> R<Info> {
    let cell = m.pointer_cell(ptr.clone(), &num(index))?;
    let found = match m.get(&cell)? {
        Value::Struct(s) => match member(&s, "transfer_settings_word_b") {
            Value::Struct(settings) => Some((s, settings)),
            _ => None,
        },
        _ => None,
    };
    let Some((cells, settings)) = found else {
        return fail("transfer_info_t 구조체가 필요합니다.");
    };
    let n = |key: &str| u32_of(&member(&settings, key));
    Ok(Info {
        mode: n("mode"),
        size: n("size"),
        sm: n("src_addr_mode"),
        dm: n("dest_addr_mode"),
        area: n("repeat_area"),
        irq: n("irq") != 0,
        chain: n("chain_mode"),
        source: member(&cells, "p_src"),
        dest: member(&cells, "p_dest"),
        length: u32_of(&member(&cells, "length")) & 0xffff,
        blocks: u32_of(&member(&cells, "num_blocks")) & 0xffff,
        cells,
    })
}
/// The information of a chain, as r_dtc walks it (until chain_mode DISABLED).
fn chain_of(m: &Machine, ptr: &Value) -> R<Vec<Info>> {
    let mut list = Vec::new();
    for i in 0..64 {
        let info = info_at(m, ptr, f64::from(i))?;
        let last = info.chain == 0;
        list.push(info);
        if last {
            break;
        }
    }
    Ok(list)
}
/// A pointer moved by `by` elements (one to a single variable keeps how far it went).
fn moved(p: &Value, mode: u32, by: f64) -> Value {
    match p {
        Value::Pointer(p) if mode == INCREMENTED || mode == DECREMENTED => {
            let by = if mode == INCREMENTED { by } else { -by };
            Value::Pointer(Pointer {
                array: p.array.clone(),
                index: p.index + by,
                cell: p.cell.clone(),
            })
        }
        other => other.clone(),
    }
}
fn unit_cell(
    m: &Machine,
    p: &Value,
    bytes: f64,
    function: &str,
    what: &str,
) -> R<super::super::CellRef> {
    if matches!(p, Value::Pointer(p) if p.array.is_none() && p.index != 0.0) {
        return fail(format!("{function}: {what}가 변수 하나를 가리키는데 주소가 늘어나도록(INCREMENTED/DECREMENTED) 정해 그 다음을 옮기려 했습니다. 배열을 가리키거나 주소 모드를 FIXED로 정하세요."));
    }
    let cell = match m.pointer_cell(p.clone(), &num(0.0)) {
        Ok(cell) => cell,
        Err(fault) => {
            return match message(&fault) {
                Some(text) => fail(format!("{function}: {what}로 옮길 수 없습니다 — {text} (내장 해석기는 변수·배열과 R_ADC_InfoGet의 ADC 결과 레지스터 사이에서만 옮깁니다.)")),
                None => Err(fault),
            }
        }
    };
    let size = match cell.ty() {
        Some(ty) => m.type_size(&ty)?,
        None => bytes,
    };
    if size != bytes {
        return fail(format!("{function}: {what}의 원소는 {size}바이트인데 전송 단위는 {bytes}바이트입니다. 내장 해석기는 전송 단위와 같은 크기의 원소(예: 2바이트 전송은 uint16_t 배열) 사이에서만 옮깁니다."));
    }
    Ok(cell)
}
/// One unit from `source` to `dest`, which move on by their modes.
fn move_unit(
    m: &Machine,
    (source, sm): (&mut Value, u32),
    (dest, dm): (&mut Value, u32),
    bytes: f64,
    function: &str,
) -> R<()> {
    if is_null(source) || is_null(dest) {
        return fail(format!(
            "{function}: 전송 정보의 p_src · p_dest가 NULL입니다."
        ));
    }
    // An array passed by name is a pointer to its first element.
    for p in [&mut *source, &mut *dest] {
        *p = m.pointer(m.literal(p.clone())?);
    }
    let from = unit_cell(m, source, bytes, function, "p_src")?;
    let to = unit_cell(m, dest, bytes, function, "p_dest")?;
    m.set(&to, m.get(&from)?)?;
    *source = moved(source, sm, 1.0);
    *dest = moved(dest, dm, 1.0);
    Ok(())
}
/// r_dtc_length_assert
fn dtc_lengths(m: &Machine, ptr: &Value) -> R<f64> {
    for i in chain_of(m, ptr)? {
        if i.offset() {
            return Ok(UNSUPPORTED);
        }
        if i.mode != NORMAL && i.length > 0x100 {
            return Ok(ASSERTION);
        }
    }
    Ok(SUCCESS)
}
fn dtc_configure(m: &Machine, st: &Transfer, ptr: &Value) -> R<()> {
    for i in chain_of(m, ptr)? {
        if i.mode != NORMAL {
            let size = i.length & 0xff;
            set_field(m, &i.cells, "length", f64::from(size << 8 | size))?;
        }
    }
    *st.info.borrow_mut() = Some(m.pointer(ptr.clone()));
    Ok(())
}
fn dtc_enable(m: &Machine, st: &Transfer) -> R<f64> {
    let info = st.info.borrow().clone();
    for i in chain_of(m, &info.unwrap_or(Value::Null))? {
        if i.offset() {
            return Ok(UNSUPPORTED);
        }
        if is_null(&i.source) || is_null(&i.dest) {
            return Ok(ASSERTION);
        }
    }
    st.enabled.set(true);
    Ok(SUCCESS)
}
/// An activation: the chain of the vector's information, as the emulator's DTC runs it. Whether the CPU gets the
/// interrupt.
fn dtc_run(m: &Machine, st: &Transfer) -> R<bool> {
    let mut ptr = st.info.borrow().clone().unwrap_or(Value::Null);
    let (mut cpu, mut ends) = (false, false);
    for _ in 0..64 {
        let i = info_at(m, &ptr, 0.0)?;
        let Some(bytes) = i.bytes() else {
            return fail("DTC: 8바이트 전송은 RA6E1에 없습니다.");
        };
        let (mut source, mut dest) = (i.source.clone(), i.dest.clone());
        let (mut length, mut blocks) = (i.length, i.blocks);
        // The end of the transfer, and the count that a chain waits for.
        let mut ended = false;
        let zero;
        let size = match length >> 8 & 0xff {
            0 => 256,
            n => n,
        };
        let units = match i.mode {
            NORMAL | REPEAT => 1,
            BLOCK => size,
            _ => return fail("DTC: 정의되지 않은 전송 모드입니다."),
        };
        for _ in 0..units {
            move_unit(m, (&mut source, i.sm), (&mut dest, i.dm), bytes, "DTC")?;
        }
        let mut back = || {
            let by = -f64::from(size);
            if i.area != 0 {
                source = moved(&source, i.sm, by);
            } else {
                dest = moved(&dest, i.dm, by);
            }
        };
        match i.mode {
            NORMAL => {
                length = length.wrapping_sub(1) & 0xffff;
                zero = length == 0;
                ended = zero;
            }
            REPEAT => {
                let area = length >> 8 & 0xff;
                let left = length.wrapping_sub(1) & 0xff;
                zero = left == 0;
                if zero {
                    back();
                }
                length = area << 8 | if zero { area } else { left };
            }
            _ => {
                back();
                blocks = blocks.wrapping_sub(1) & 0xffff;
                zero = blocks == 0;
                ended = zero;
            }
        }
        put(&i.cells, "p_src", source);
        put(&i.cells, "p_dest", dest);
        set_field(m, &i.cells, "length", f64::from(length))?;
        set_field(m, &i.cells, "num_blocks", f64::from(blocks))?;
        cpu |= i.irq || ended;
        ends |= ended && !i.irq;
        if i.chain == 0 || i.chain == 3 && !zero {
            break;
        }
        ptr = match &ptr {
            Value::Pointer(p) if p.array.is_some() => moved(&ptr, INCREMENTED, 1.0),
            _ => return fail("DTC: 체인 전송의 전송 정보는 transfer_info_t 배열로 두세요."),
        };
    }
    if ends {
        st.enabled.set(false);
    }
    Ok(cpu)
}
/// The channel registers from a transfer_info_t (r_dmac_config_transfer_info).
fn dmac_configure(m: &Machine, st: &Transfer, ptr: &Value) -> R<()> {
    let i = info_at(m, ptr, 0.0)?;
    st.enabled.set(false);
    st.asked.set(false);
    let repeats = i.mode != NORMAL;
    let size = f64::from(i.length & 0x3ff);
    let calls = !st.callback.borrow().is_empty();
    *st.regs.borrow_mut() = Some(Registers {
        mode: i.mode,
        bytes: i.bytes().unwrap_or(f64::NAN),
        sm: i.sm,
        dm: i.dm,
        area: if repeats { i.area } else { 2 },
        source: i.source,
        dest: i.dest,
        size: if repeats { size } else { 0.0 },
        left: if repeats { size } else { f64::from(i.length) },
        blocks: if repeats { f64::from(i.blocks) } else { 0.0 },
        each: calls && i.irq,
    });
    Ok(())
}
fn dmac_enable(st: &Transfer) -> f64 {
    let regs = st.regs.borrow();
    let ready = regs.as_ref().is_some_and(|g| {
        let nothing = g.mode == NORMAL && g.left == 0.0;
        !is_null(&g.source) && !is_null(&g.dest) && !nothing
    });
    if ready {
        st.enabled.set(true);
        SUCCESS
    } else {
        ASSERTION
    }
}
impl Fsp {
    /// An event of a peripheral (an ELC_EVENT_ name): the DTC on its vector, the DMAC channels, the ELC links (the
    /// emulator's order). `own(cpu)` queues the peripheral's own interrupt — the CPU gets it unless a DTC took it —
    /// before a DMAC end interrupt the event causes: at the same priority the emulator's NVIC takes the lower vector
    /// first, and the DMAC vectors are the last ones.
    #[allow(clippy::type_complexity)]
    pub fn event(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        event: &str,
        own: Option<&dyn Fn(bool) -> R<()>>,
    ) -> R<()> {
        let list = self.transfers.borrow().clone();
        let takes =
            |t: &&Rc<Transfer>| t.open.get() && t.enabled.get() && *t.event.borrow() == event;
        let dtc = list.iter().filter(takes).find(|t| !t.dmac && !t.own);
        let cpu = match dtc {
            Some(t) => dtc_run(m, t)?,
            None => true,
        };
        if let Some(own) = own {
            own(cpu)?;
        }
        let mut dmacs: Vec<&Rc<Transfer>> = list.iter().filter(takes).filter(|t| t.dmac).collect();
        dmacs.sort_by_key(|t| t.channel);
        for t in dmacs {
            self.dmac_request(m, t)?;
        }
        // An event through the ELC links (ELCR.ELCON set): ELSR8 starts an ADC0 scan; a link to another peripheral does
        // nothing, as in the emulator.
        if self.elc.on.get() {
            let code = raconfig::elc_event(event).unwrap_or(0);
            if code != 0 && self.elc.links.borrow()[ELC_ADC0] == code {
                self.adc_trigger(m)?;
            }
        }
        Ok(())
    }
    fn transfer_at(&self, t: &Json) -> Rc<Transfer> {
        let number = t["n"].as_u64().unwrap_or(0) as u32;
        let mut list = self.transfers.borrow_mut();
        if let Some(st) = list.iter().find(|st| st.number == number) {
            return st.clone();
        }
        let st = Rc::new(Transfer {
            number,
            dmac: t["driver"] == "DMAC",
            channel: t["channel"].as_u64().unwrap_or(0) as u32,
            own: !t["own"].is_null(),
            event: RefCell::new(t["activation"].as_str().unwrap_or("").into()),
            callback: RefCell::new(Rc::from(t["callback"].as_str().unwrap_or(""))),
            ipl: Cell::new(t["priority"].as_f64().unwrap_or(f64::NAN)),
            ..Transfer::default()
        });
        list.push(st.clone());
        st
    }
    /// A UART's own transfer, by its name in the settings (TRANSFER0 …).
    pub fn uart_transfer(&self, id: &str) -> Option<Rc<Transfer>> {
        let mut all = self.instances["transfers"].as_array()?.iter();
        all.find(|t| t["id"] == id).map(|t| self.transfer_at(t))
    }
    fn transfer_of(&self, m: &Machine, ptr: &Value, function: &str) -> R<Rc<Transfer>> {
        let driver = if function.starts_with("R_DTC_") {
            "DTC"
        } else {
            "DMAC"
        };
        let n = self.instance(m, ptr, function, &TRANSFER)?;
        let all = self.instances["transfers"].as_array();
        let found = all.and_then(|all| all.iter().find(|t| t["n"] == n));
        let Some(t) = found else {
            return fail(format!(
                "{function}: Stacks에서 g_transfer{n} (r_{})를 추가하세요.",
                driver.to_lowercase()
            ));
        };
        let has = t["driver"].as_str().unwrap_or("");
        if has != driver {
            let action = function.splitn(3, '_').nth(2).unwrap_or("");
            return fail(format!("{function}: g_transfer{n}은(는) {has} (r_{}) 전송입니다. R_{has}_{action}를 쓰세요.", has.to_lowercase()));
        }
        Ok(self.transfer_at(t))
    }
    /// One request of a DMAC channel; returns the units moved.
    fn dmac_request(self: &Rc<Self>, m: &Rc<Machine>, st: &Rc<Transfer>) -> R<f64> {
        let Some(mut g) = st.regs.borrow().clone() else {
            return Ok(0.0);
        };
        let size = if g.size == 0.0 { 1024.0 } else { g.size };
        if g.sm == OFFSET || g.dm == OFFSET {
            return fail("DMAC: 오프셋 주소 모드(TRANSFER_ADDR_MODE_OFFSET)는 내장 해석기가 지원하지 않습니다. ARM GCC 빌드로 실행하세요.");
        }
        let units = if g.mode == NORMAL || g.mode == REPEAT {
            1.0
        } else {
            size
        };
        let mut i = 0.0;
        while i < units {
            move_unit(
                m,
                (&mut g.source, g.sm),
                (&mut g.dest, g.dm),
                g.bytes,
                "DMAC",
            )?;
            i += 1.0;
        }
        let (mut end, mut escape) = (false, false);
        let mut wrapped = false;
        match g.mode {
            NORMAL => {
                g.left = f64::from((g.left as i64 - 1) as u32 & 0x3ff_ffff);
                end = g.left == 0.0;
            }
            REPEAT => {
                g.left = if g.left == 0.0 { size } else { g.left } - 1.0;
                if g.left == 0.0 {
                    g.left = g.size;
                    wrapped = true;
                }
            }
            _ => wrapped = true,
        }
        if wrapped {
            match g.area {
                1 => g.source = moved(&g.source, g.sm, -size),
                0 => g.dest = moved(&g.dest, g.dm, -size),
                _ => {}
            }
            g.blocks = if g.blocks == 0.0 { 65536.0 } else { g.blocks } - 1.0;
            end = g.blocks == 0.0;
            escape = !end && g.each;
        }
        *st.regs.borrow_mut() = Some(g);
        if !end && !escape {
            return Ok(units);
        }
        st.enabled.set(false);
        if st.callback.borrow().is_empty() {
            return Ok(units);
        }
        // DMACn_INT: other consumers first (the event goes everywhere), then the CPU's dmac_int_isr when the vector is
        // there.
        let irq = format!("DMAC{}_INT", st.channel);
        self.event(
            m,
            &irq,
            Some(&|cpu| {
                if !cpu || !st.has_vector.get() || st.callback.borrow().is_empty() {
                    return Ok(());
                }
                let channel = st.clone();
                let run: NativeJob = Rc::new(move |m| {
                    let (st, m) = (channel.clone(), m.clone());
                    Box::pin(async move { dmac_isr(&m, &st).await.map(|()| Value::Undefined) })
                });
                let key = format!("DMAC{}:{}", st.channel, self.irq.number());
                self.queue(m, &irq, st.ipl.get(), "dmac_int_isr", &key, run)
            }),
        )?;
        Ok(units)
    }
    fn dtc_open(&self, m: &Machine, st: &Rc<Transfer>, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        if is_null(cfg) {
            return Ok(ASSERTION);
        }
        let cfg = struct_at(m, cfg, "transfer_cfg_t", function)?;
        let Ok(ext) = element(m, &member(&cfg, "p_extend"), 0.0) else {
            return Ok(ASSERTION);
        };
        let irq = number(&member(&ext, "activation_source"));
        if irq < 0.0 {
            return Ok(IRQ_BSP_DISABLED);
        }
        let Some(event) = self.vector_event(irq) else {
            return fail(format!(
                "{function}: activation_source {}은(는) 이 프로젝트의 벡터가 아닙니다.",
                crate::jsval::js_number(irq)
            ));
        };
        let taken =
            self.transfers.borrow().iter().any(|t| {
                !Rc::ptr_eq(t, st) && !t.dmac && t.open.get() && *t.event.borrow() == event
            });
        if taken {
            return Ok(IN_USE);
        }
        *st.event.borrow_mut() = event;
        let info = member(&cfg, "p_info");
        if is_null(&info) {
            *st.info.borrow_mut() = None;
        } else {
            let err = dtc_lengths(m, &info)?;
            if err != SUCCESS {
                return Ok(err);
            }
            dtc_configure(m, st, &info)?;
        }
        st.open.set(true);
        st.enabled.set(false);
        Ok(SUCCESS)
    }
    fn dtc_call(&self, m: &Machine, action: &str, name: &str, args: &[Value]) -> R<f64> {
        let a = |i: usize| arg(args, i);
        if ["SoftwareStart", "SoftwareStop", "Reload", "CallbackSet"].contains(&action) {
            return Ok(UNSUPPORTED);
        }
        if is_null(&a(0)) {
            return Ok(ASSERTION);
        }
        let st = self.transfer_of(m, &a(0), name)?;
        if action == "Open" {
            return self.dtc_open(m, &st, &a(1), name);
        }
        if !st.open.get() {
            return Ok(NOT_OPEN);
        }
        let enabled = |err: f64| if err == SUCCESS { SUCCESS } else { NOT_ENABLED };
        match action {
            "Reconfigure" => {
                // r_dtc: FSP_ASSERT(FSP_SUCCESS == r_dtc_length_assert(p_info))
                if is_null(&a(1)) || dtc_lengths(m, &a(1))? != SUCCESS {
                    return Ok(ASSERTION);
                }
                if info_at(m, &a(1), 0.0)?.size == 3 {
                    return Ok(UNSUPPORTED);
                }
                st.enabled.set(false);
                dtc_configure(m, &st, &a(1))?;
                return dtc_enable(m, &st).map(enabled);
            }
            "Reset" => {
                let Some(info) = st.info.borrow().clone() else {
                    return fail(format!("{name}: 전송 정보가 없습니다(p_info NULL로 연 DTC는 먼저 R_DTC_Reconfigure)."));
                };
                st.enabled.set(false);
                let i = info_at(m, &info, 0.0)?;
                for (key, given) in [("p_src", a(1)), ("p_dest", a(2))] {
                    if !is_null(&given) {
                        put(&i.cells, key, given);
                    }
                }
                let n = f64::from(u32_of(&a(3)) & 0xffff);
                match i.mode {
                    BLOCK => set_field(m, &i.cells, "num_blocks", n)?,
                    NORMAL => set_field(m, &i.cells, "length", n)?,
                    _ => {}
                }
                return dtc_enable(m, &st).map(enabled);
            }
            "Enable" => return dtc_enable(m, &st),
            "Disable" => st.enabled.set(false),
            "InfoGet" => {
                if is_null(&a(1)) {
                    return Ok(ASSERTION);
                }
                let v = struct_at(m, &a(1), "transfer_properties_t", name)?;
                let mut shown = [0.0, 0.0, 65536.0, 0.0];
                if st.own {
                    if let Some((channel, receives)) = st.uart.get() {
                        shown[3] = self.uart(channel).left(m, &st, receives);
                    }
                } else {
                    let info = st.info.borrow().clone().unwrap_or(Value::Null);
                    let i = info_at(m, &info, 0.0)?;
                    if i.mode == NORMAL {
                        shown[3] = f64::from(i.length);
                    } else {
                        shown[2] = 256.0;
                        shown[3] = f64::from(i.length & 0xff);
                        if i.mode == BLOCK {
                            shown[0] = 65536.0;
                            shown[1] = f64::from(i.blocks);
                        }
                    }
                }
                properties(m, &v, shown)?;
            }
            _ => {
                st.enabled.set(false);
                st.open.set(false);
            }
        }
        Ok(SUCCESS)
    }
    fn dmac_open(&self, m: &Machine, st: &Transfer, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        if is_null(cfg) {
            return Ok(ASSERTION);
        }
        let cfg = struct_at(m, cfg, "transfer_cfg_t", function)?;
        let Ok(ext) = element(m, &member(&cfg, "p_extend"), 0.0) else {
            return Ok(ASSERTION);
        };
        let f = |key: &str| number(&member(&ext, key));
        if f("channel") >= 8.0 {
            return Ok(IP_CHANNEL_NOT_PRESENT);
        }
        // The callback of the configuration (p_extend->p_callback): Open sets it again, after a CallbackSet before a
        // Close.
        let all = self.instances["transfers"].as_array();
        let t = all.and_then(|all| all.iter().find(|t| t["n"] == st.number));
        let name = t.and_then(|t| t["callback"].as_str()).unwrap_or("");
        if !name.is_empty() && f("irq") < 0.0 {
            return Ok(IRQ_BSP_DISABLED);
        }
        let info = member(&cfg, "p_info");
        if is_null(&info) {
            return Ok(ASSERTION);
        }
        let i = info_at(m, &info, 0.0)?;
        if i.mode != NORMAL && i.length > 0x400 || i.mode == REPEAT_BLOCK && i.irq {
            return Ok(ASSERTION);
        }
        if i.mode == REPEAT_BLOCK {
            return fail(format!("{function}: Repeat-Block 모드(TRANSFER_MODE_REPEAT_BLOCK)는 시뮬레이터가 지원하지 않습니다."));
        }
        let code = f("activation_source");
        let event = if code == 0.0 {
            Some("SOFTWARE".into())
        } else {
            raconfig::elc_event_name(code)
        };
        st.ipl.set(f("ipl"));
        let Some(event) = event else {
            return fail(format!(
                "{function}: activation_source 0x{:X}은(는) 시뮬레이터가 내는 이벤트가 아닙니다.",
                to_int32(code)
            ));
        };
        *st.event.borrow_mut() = event;
        st.has_vector.set(f("irq") >= 0.0);
        *st.callback.borrow_mut() = Rc::from(name);
        dmac_configure(m, st, &info)?;
        st.open.set(true);
        Ok(SUCCESS)
    }
    fn dmac_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        action: &str,
        name: &str,
        args: &[Value],
    ) -> R<f64> {
        let a = |i: usize| arg(args, i);
        if action == "Reload" {
            return Ok(UNSUPPORTED);
        }
        if is_null(&a(0)) {
            return Ok(ASSERTION);
        }
        let st = self.transfer_of(m, &a(0), name)?;
        // r_dmac.c R_DMAC_CallbackSet: FSP_ASSERT(p_callback) before FSP_ERR_NOT_OPEN.
        if action == "CallbackSet" && is_null(&a(1)) {
            return Ok(ASSERTION);
        }
        if action == "Open" {
            return self.dmac_open(m, &st, &a(1), name);
        }
        if !st.open.get() {
            return Ok(NOT_OPEN);
        }
        let enabled = |err: f64| if err == SUCCESS { SUCCESS } else { NOT_ENABLED };
        match action {
            "Reconfigure" => {
                if is_null(&a(1)) {
                    return Ok(ASSERTION);
                }
                let i = info_at(m, &a(1), 0.0)?;
                if i.mode != NORMAL && i.length > 0x400 || i.mode == REPEAT_BLOCK && i.irq {
                    return Ok(ASSERTION);
                }
                if i.size == 3 {
                    return Ok(UNSUPPORTED);
                }
                if i.mode == REPEAT_BLOCK {
                    return fail(format!(
                        "{name}: Repeat-Block 모드는 시뮬레이터가 지원하지 않습니다."
                    ));
                }
                dmac_configure(m, &st, &a(1))?;
                return Ok(enabled(dmac_enable(&st)));
            }
            "Reset" => {
                st.enabled.set(false);
                st.asked.set(false);
                if let Some(g) = &mut *st.regs.borrow_mut() {
                    if !is_null(&a(1)) {
                        g.source = a(1);
                    }
                    if !is_null(&a(2)) {
                        g.dest = a(2);
                    }
                    let n = f64::from(u32_of(&a(3)) & 0xffff);
                    if g.mode == NORMAL {
                        g.left = n;
                        g.size = 0.0;
                    } else {
                        g.blocks = n;
                    }
                }
                return Ok(enabled(dmac_enable(&st)));
            }
            "SoftwareStart" => {
                if *st.event.borrow() != "SOFTWARE" {
                    return Ok(UNSUPPORTED);
                }
                let repeats = number(&a(1)) == 1.0;
                st.asked.set(true);
                if st.enabled.get() {
                    let mut units = 0.0;
                    loop {
                        units += self.dmac_request(m, &st)?;
                        let more = repeats && st.enabled.get() && st.asked.get();
                        if !more || units >= 1_048_576.0 {
                            break;
                        }
                    }
                    if !repeats || !st.enabled.get() {
                        st.asked.set(false);
                    }
                }
            }
            "SoftwareStop" => st.asked.set(false),
            "Enable" => return Ok(dmac_enable(&st)),
            "InfoGet" => {
                if is_null(&a(1)) {
                    return Ok(ASSERTION);
                }
                let v = struct_at(m, &a(1), "transfer_properties_t", name)?;
                let shown = match &*st.regs.borrow() {
                    Some(g) => [
                        65536.0,
                        g.blocks,
                        if g.mode == NORMAL { 65535.0 } else { 1024.0 },
                        f64::from(g.left as u32 & 0xffff),
                    ],
                    None => [0.0; 4],
                };
                properties(m, &v, shown)?;
            }
            "CallbackSet" => {
                if let Value::Func(name) = a(1) {
                    *st.callback.borrow_mut() = name;
                }
            }
            _ => {
                st.enabled.set(false);
                st.asked.set(false);
                if action == "Close" {
                    st.open.set(false);
                    self.irq.drop_jobs(&format!("DMAC{}:", st.channel));
                }
            }
        }
        Ok(SUCCESS)
    }
    fn elc_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        action: &str,
        name: &str,
        args: &[Value],
    ) -> R<f64> {
        let a = |i: usize| arg(args, i);
        if !self.enabled("ELC") {
            return fail(format!(
                "{name}: Stacks에서 Event Link Controller (g_elc)를 추가하세요."
            ));
        }
        self.instance(m, &a(0), name, &ELC)?;
        let st = &self.elc;
        if action == "Open" {
            // r_elc.c: FSP_ASSERT(p_cfg) before FSP_ERR_ALREADY_OPEN.
            if is_null(&a(1)) {
                return Ok(ASSERTION);
            }
            if st.open.get() {
                return Ok(ALREADY_OPEN);
            }
            let cfg = struct_at(m, &a(1), "elc_cfg_t", name)?;
            if let Value::Array(link) = member(&cfg, "link") {
                for (_, i) in raconfig::ELC_PERIPHERALS {
                    let given = link.at(i as usize).map(|c| u32_of(&c.value.borrow()));
                    st.links.borrow_mut()[i as usize] = given.unwrap_or(0);
                }
            }
            st.open.set(true);
            return Ok(SUCCESS);
        }
        if !st.open.get() {
            return Ok(NOT_OPEN);
        }
        let peripheral = number(&a(1));
        let known = (0.0..ELC_LINKS as f64).contains(&peripheral);
        match action {
            "Close" => {
                st.open.set(false);
                st.on.set(false);
            }
            "Enable" => st.on.set(true),
            "Disable" => st.on.set(false),
            "LinkSet" => {
                if !known {
                    return fail(format!(
                        "{name}: elc_peripheral_t 값(ELC_PERIPHERAL_ADC0 등)이 필요합니다."
                    ));
                }
                st.links.borrow_mut()[peripheral as usize] = u32_of(&a(2)) & 0x1ff;
            }
            "LinkBreak" => {
                if !known {
                    return fail(format!("{name}: elc_peripheral_t 값이 필요합니다."));
                }
                st.links.borrow_mut()[peripheral as usize] = 0;
            }
            _ => {
                if peripheral != 0.0 && peripheral != 1.0 {
                    return fail(format!(
                        "{name}: ELC_SOFTWARE_EVENT_0 또는 ELC_SOFTWARE_EVENT_1을 넘기세요."
                    ));
                }
                self.event(m, &format!("ELC_SOFTWARE_EVENT_{peripheral}"), None)?;
            }
        }
        Ok(SUCCESS)
    }
    pub fn transfer_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let shared = [
            "Open",
            "Reconfigure",
            "Reset",
            "Enable",
            "Disable",
            "SoftwareStart",
            "SoftwareStop",
            "InfoGet",
            "Reload",
            "CallbackSet",
            "Close",
        ];
        let links = [
            "Open",
            "Close",
            "Enable",
            "Disable",
            "LinkSet",
            "LinkBreak",
            "SoftwareEventGenerate",
        ];
        let answer = if let Some(action) = name.strip_prefix("R_ELC_") {
            if !links.contains(&action) {
                return Ok(None);
            }
            self.elc_call(m, action, name, args)?
        } else {
            let (dtc, action) = match name.strip_prefix("R_DTC_") {
                Some(action) => (true, action),
                None => (false, name.strip_prefix("R_DMAC_").unwrap_or("")),
            };
            if !shared.contains(&action) {
                return Ok(None);
            }
            if dtc {
                self.dtc_call(m, action, name, args)?
            } else {
                self.dmac_call(m, action, name, args)?
            }
        };
        Ok(Some(num(answer)))
    }
}
/// transfer_properties_t: the blocks and what is left of them, the length and what is left of it.
fn properties(m: &Machine, v: &StructObj, shown: [f64; 4]) -> R<()> {
    let keys = [
        "block_count_max",
        "block_count_remaining",
        "transfer_length_max",
        "transfer_length_remaining",
    ];
    for (key, value) in keys.iter().zip(shown) {
        set_field(m, v, key, value)?;
    }
    Ok(())
}
/// r_dmac dmac_int_isr: the callback, then the channel enabled again while blocks remain (each-repeat interrupts).
async fn dmac_isr(m: &Rc<Machine>, st: &Transfer) -> R<()> {
    let name = st.callback.borrow().clone();
    callback(m, &name, "dmac_callback_args_t", Vec::new()).await?;
    let more = st.regs.borrow().as_ref().is_some_and(|g| g.blocks > 0.0);
    if st.open.get() && more {
        st.enabled.set(true);
    }
    Ok(())
}
