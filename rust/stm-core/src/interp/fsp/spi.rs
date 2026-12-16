//! SPI masters of an FSP project: r_spi (RSPI, SPIn) and r_sci_spi (SCIn simple SPI) on the circuit's SPI engine (on the
//! JavaScript side). A frame of 8-32 bits goes out MSB byte first, its bits reversed for LSB first. SSL0 (r_spi 4-wire)
//! is driven low for the transfer; without it the program drives a GPIO as CS.

use super::*;

#[derive(Default)]
pub struct Spi {
    rspi: bool,
    channel: u32,
    pub open: Cell<bool>,
    /// The number of the transfer under way (0: none).
    busy: Cell<u32>,
    hz: Cell<f64>,
    sck: RefCell<String>,
    mosi: RefCell<String>,
    miso: RefCell<Option<String>>,
    /// SSL0, and the level that selects the slave.
    ssl: RefCell<Option<String>>,
    ssl_active: Cell<f64>,
    cpol: Cell<u32>,
    cpha: Cell<u32>,
    lsb_first: Cell<bool>,
    ipl: Cell<f64>,
    callback: RefCell<Rc<str>>,
    context: RefCell<Option<Value>>,
}
/// A buffer of frames as the driver reaches it: through a uint8_t, uint16_t or uint32_t pointer by the frame width (8,
/// 9-16, 20-32 bits), whatever the C type of the buffer is (little-endian memory: a uint8_t buffer holds a 16-bit frame
/// in two elements, low byte first; a uint32_t buffer holds four 8-bit frames).
#[derive(Clone)]
struct Frames {
    ptr: Value,
    /// The bytes of a frame and of an element of the buffer.
    size: usize,
    element: usize,
}
fn is_integer(ty: &str) -> bool {
    let plain = ty
        .strip_prefix("unsigned ")
        .or(ty.strip_prefix("signed "))
        .unwrap_or(ty);
    let c = ["char", "short", "int", "long", "bool", "_Bool"];
    let sized = [
        "int8_t", "int16_t", "int32_t", "uint8_t", "uint16_t", "uint32_t", "uint",
    ];
    !ty.contains('*') && (c.iter().any(|t| plain.starts_with(t)) || sized.contains(&ty))
}
impl Frames {
    fn new(m: &Machine, ptr: &Value, count: usize, bits: u32) -> R<Frames> {
        let size = match bits {
            0..=8 => 1,
            9..=16 => 2,
            _ => 4,
        };
        let mut frames = Frames {
            ptr: ptr.clone(),
            size,
            element: size,
        };
        if matches!(ptr, Value::Str(_)) {
            return Ok(frames);
        }
        let ty = m.pointer_cell(ptr.clone(), &num(0.0))?.ty();
        if let Some(ty) = ty.filter(|t| is_integer(t)) {
            let element = m.type_size(&ty)? as usize;
            if [1, 2, 4].contains(&element) {
                frames.element = element;
            }
        }
        // The whole buffer is there.
        let elements = (count * size).div_ceil(frames.element);
        m.pointer_cell(ptr.clone(), &num(elements as f64 - 1.0))?;
        Ok(frames)
    }
    fn cell(&self, m: &Machine, i: usize) -> R<super::super::CellRef> {
        m.pointer_cell(self.ptr.clone(), &num(i as f64))
    }
    fn load(&self, m: &Machine, i: usize) -> R<u64> {
        let v = number(&m.get(&self.cell(m, i)?)?);
        Ok((v as i64 as u64) & mask(self.element))
    }
    fn read(&self, m: &Machine, i: usize) -> R<u64> {
        let (size, element) = (self.size, self.element);
        if let Value::Str(s) = &self.ptr {
            let units: Vec<u16> = s.encode_utf16().skip(i * size).take(size).collect();
            let bytes = units.iter().rev();
            return Ok(bytes.fold(0, |v, c| v << 8 | u64::from(c & 255)));
        }
        if element <= size {
            let n = size / element;
            let mut v = 0;
            for j in (0..n).rev() {
                v = v << (8 * element) | self.load(m, i * n + j)?;
            }
            return Ok(v);
        }
        let k = element / size;
        Ok(self.load(m, i / k)? >> (8 * size * (i % k)) & mask(size))
    }
    fn write(&self, m: &Machine, i: usize, v: u64) -> R<()> {
        if matches!(self.ptr, Value::Str(_)) {
            return Ok(());
        }
        let (size, element) = (self.size, self.element);
        if element == size {
            m.set(&self.cell(m, i)?, num(v as f64))?;
        } else if element < size {
            let n = size / element;
            for j in 0..n {
                let part = v >> (8 * element * j) & mask(element);
                m.set(&self.cell(m, i * n + j)?, num(part as f64))?;
            }
        } else {
            let k = element / size;
            let shift = 8 * size * (i % k);
            let old = self.load(m, i / k)?;
            let new = old & !(mask(size) << shift) | (v & mask(size)) << shift;
            m.set(&self.cell(m, i / k)?, num(new as f64))?;
        }
        Ok(())
    }
}
fn mask(bytes: usize) -> u64 {
    (1 << (8 * bytes)) - 1
}
impl Fsp {
    fn spi(&self, rspi: bool, channel: u32) -> Rc<Spi> {
        let mut list = self.spis.borrow_mut();
        if let Some(st) = list.iter().find(|s| s.rspi == rspi && s.channel == channel) {
            return st.clone();
        }
        let st = Rc::new(Spi {
            rspi,
            channel,
            ..Spi::default()
        });
        list.push(st.clone());
        st
    }
    pub fn any_spi_open(&self) -> bool {
        self.spis.borrow().iter().any(|s| s.open.get())
    }
    fn spi_open(&self, m: &Machine, st: &Spi, cfg: &Value, function: &str) -> R<f64> {
        if st.open.get() {
            return Ok(ALREADY_OPEN);
        }
        let cfg = struct_at(m, cfg, "spi_cfg_t", function)?;
        let f = |key: &str| number(&member(&cfg, key));
        let rspi = st.rspi;
        let id = st.id();
        let t = self.stack(if rspi { "spis" } else { "sciSpis" }, st.channel);
        if t.is_null() {
            let what = if rspi {
                " (r_spi)"
            } else {
                " Simple SPI (r_sci_spi)"
            };
            return fail(format!("{function}: Stacks에서 {id}{what}를 추가하세요."));
        }
        if f("operating_mode") != 0.0 {
            return fail(format!(
                "{function}: 내장 해석기는 SPI 마스터(SPI_MODE_MASTER)만 실행합니다."
            ));
        }
        // The bit rate and the slave select from the extended configuration (spck_div / clk_div, spi_clksyn).
        let ext = element(m, &member(&cfg, "p_extend"), 0.0).ok();
        let own = |key: &str| ext.as_ref().and_then(|e| e.field(key));
        let of = |key: &str| own(key).map(|c| number(&c.value.borrow()));
        let divider = |name: &str, key: &str| {
            let given = own(name).and_then(|c| match &*c.value.borrow() {
                Value::Struct(s) => s.field(key).map(|c| number(&c.value.borrow())),
                _ => None,
            });
            given.unwrap_or_else(|| t["div"][key].as_f64().unwrap_or(f64::NAN))
        };
        let pclka = self.hz("pclka");
        let hz = if rspi {
            let rate = divider("spck_div", "spbr") + 1.0;
            pclka / (2.0 * rate * 2f64.powf(divider("spck_div", "brdv")))
        } else {
            let rate = divider("clk_div", "brr") + 1.0;
            pclka / (4.0 * 4f64.powf(divider("clk_div", "cks")) * rate)
        };
        let four_wire = rspi && of("spi_clksyn").map_or(t["ssl"] == "SSL0", |v| v == 0.0);
        let names = if rspi {
            ["RSPCK", "MOSI", "MISO"]
        } else {
            ["SCK", "TXD", "RXD"]
        };
        let pin = |k: &str| self.pin_for(&format!("{id}_{k}"));
        let [sck, mosi, miso] = names.map(pin);
        let ssl = if four_wire { pin("SSL0") } else { None };
        let (Some(sck), Some(mosi)) = (sck, mosi) else {
            let data = if rspi { "MOSI" } else { "TXD(MOSI)" };
            return fail(format!(
                "{function}: 내장 해석기는 {id}의 {}와 {data} 핀을 정한 SPI만 실행합니다(Pins).",
                names[0]
            ));
        };
        if four_wire && ssl.is_none() {
            return fail(format!(
                "{function}: {id}의 Slave Select가 SSL0이면 Pins에서 SSL0 핀을 정하세요."
            ));
        }
        // Only SSL0 has a pin here (Pins and the generator offer no SSL1-3): another ssl_select is said, not driven on
        // SSL0.
        if four_wire && of("ssl_select").unwrap_or(0.0) != 0.0 {
            return fail(format!("{function}: 내장 해석기는 SSL0만 구동합니다(spi_extended_cfg_t ssl_select = SPI_SSL_SELECT_SSL0). 다른 SSL은 시뮬레이터 실행 방식을 ARM GCC 빌드로 바꿔 실행하세요."));
        }
        // SSL0 polarity (spi_extended_cfg_t ssl_polarity): SPI_SSLP_LOW (0) is active low; the callback gets
        // p_cfg->p_context.
        let high = rspi && of("ssl_polarity") == Some(1.0);
        st.open.set(true);
        st.busy.set(0);
        st.hz.set(hz);
        st.ssl_active.set(f64::from(u8::from(high)));
        st.cpol.set(u32_of(&member(&cfg, "clk_polarity")) & 1);
        st.cpha.set(u32_of(&member(&cfg, "clk_phase")) & 1);
        st.lsb_first.set(f("bit_order") == 1.0);
        st.ipl.set(f("tei_ipl"));
        *st.callback.borrow_mut() = Rc::from(t["callback"].as_str().unwrap_or(""));
        *st.context.borrow_mut() = Some(member(&cfg, "p_context")).filter(Value::is_pointer);
        // The pins as the module drives them: RSPCK idles at CPOL, MOSI low, SSL0 inactive, MISO an input.
        let drive = |pin: &str, level: f64| -> R<()> {
            ports::pin_mode(m, pin, "OUTPUT")?;
            ports::pin_write(m, pin, level)
        };
        drive(&sck, f64::from(st.cpol.get()))?;
        drive(&mosi, 0.0)?;
        if let Some(miso) = &miso {
            ports::pin_mode(m, miso, "INPUT")?;
        }
        if let Some(ssl) = &ssl {
            drive(ssl, 1.0 - st.ssl_active.get())?;
        }
        *st.sck.borrow_mut() = sck;
        *st.mosi.borrow_mut() = mosi;
        *st.miso.borrow_mut() = miso;
        *st.ssl.borrow_mut() = ssl;
        self.active_spi.set(None);
        Ok(SUCCESS)
    }
    /// R_SPI_Write / Read / WriteRead: the frames are exchanged with the devices now, but the transfer runs in the
    /// background as on the RSPI / SCI — the call returns at once, the channel is busy (FSP_ERR_IN_USE) for bits / bit
    /// rate a frame, then the received frames are in the buffer, SSL0 goes inactive and the TEI interrupt calls back
    /// TRANSFER_COMPLETE.
    ///
    /// The parameter checks come in the drivers' order (BSP_CFG_PARAM_CHECKING_ENABLE): r_sci_spi checks the bit width,
    /// the buffers, then the open state; r_spi checks WriteRead's two buffers, then the open state, a buffer, the length
    /// and the width (r_spi_write_read_common).
    fn spi_transfer(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        st: &Rc<Spi>,
        function: &str,
        [tx, rx]: [Option<Value>; 2],
        [count, width]: [Value; 2],
    ) -> R<f64> {
        let bits = number(&width) + 1.0;
        let missing = |v: &Option<Value>| v.as_ref().is_some_and(|v| !v.truthy());
        let given = |v: Option<Value>| v.filter(Value::truthy);
        if st.rspi {
            if tx.is_some() && rx.is_some() && (missing(&tx) || missing(&rx)) {
                return Ok(ASSERTION);
            }
            if !st.open.get() {
                return Ok(NOT_OPEN);
            }
            let fits = (8.0..=16.0).contains(&bits) || [20.0, 24.0, 32.0].contains(&bits);
            if given(tx.clone()).is_none() && given(rx.clone()).is_none()
                || !count.truthy()
                || !fits
            {
                return Ok(ASSERTION);
            }
        } else {
            if number(&width) != 7.0 {
                return Ok(UNSUPPORTED);
            }
            if missing(&tx) || missing(&rx) {
                return Ok(ASSERTION);
            }
            if !st.open.get() {
                return Ok(NOT_OPEN);
            }
            if !count.truthy() {
                return Ok(ASSERTION);
            }
        }
        if st.busy.get() != 0 {
            return Ok(IN_USE);
        }
        let label = format!("{function} 길이(내장 해석기는 한 번에 4096프레임까지)");
        let count = int(&count, 1.0, 4096.0, &label)? as usize;
        let bits = bits as u32;
        let frames = |v: Option<Value>| given(v).map(|v| Frames::new(m, &v, count, bits));
        let source = frames(tx).transpose()?;
        let dest = frames(rx).transpose()?;
        let start = m.micro_time.get();
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let v = match &source {
                Some(source) => source.read(m, i)?,
                None => 0,
            };
            out.push(num((v & ((1 << bits) - 1)) as f64));
        }
        if self.active_spi.get() != Some((st.rspi, st.channel)) {
            self.active_spi.set(Some((st.rspi, st.channel)));
            let miso = st.miso.borrow();
            let args = [
                text(&st.id()),
                text(&st.mosi.borrow()),
                miso.as_deref().map_or(Value::Null, text),
                text(&st.sck.borrow()),
            ];
            abi::host_fn(m, "spi.pins", &args)?;
        }
        if let Some(ssl) = &*st.ssl.borrow() {
            ports::pin_write(m, ssl, st.ssl_active.get())?;
        }
        let args = [
            num(st.hz.get()),
            num(f64::from(st.cpol.get())),
            num(f64::from(st.cpha.get())),
            Value::Bool(st.lsb_first.get()),
            num(f64::from(bits)),
            Value::Init(Rc::new(out)),
        ];
        let got: Vec<u64> = match abi::host_fn(m, "spi.exchange", &args)? {
            Value::Init(list) => list.iter().map(|v| number(v) as u64).collect(),
            _ => Vec::new(),
        };
        let id = self.irq.number();
        st.busy.set(id);
        let (fsp, st) = (self.clone(), st.clone());
        let end = start + count as f64 * (f64::from(bits) * 1e6 / st.hz.get());
        let done = move |m: &Rc<Machine>| {
            if st.busy.get() != id {
                return Ok(());
            }
            st.busy.set(0);
            if let Some(dest) = &dest {
                for (i, v) in got.iter().enumerate() {
                    dest.write(m, i, *v)?;
                }
            }
            if let Some(ssl) = &*st.ssl.borrow() {
                ports::pin_write(m, ssl, 1.0 - st.ssl_active.get())?;
            }
            if !st.open.get() {
                return Ok(());
            }
            let mut fields = vec![("channel", num(f64::from(st.channel))), ("event", num(1.0))];
            if let Some(context) = st.context.borrow().clone() {
                fields.push(("p_context", context));
            }
            fsp.queue_callback(
                m,
                &format!("{}_TEI", st.id()),
                st.ipl.get(),
                if st.rspi {
                    "spi_tei_isr"
                } else {
                    "sci_spi_tei_isr"
                },
                &format!("{}:spi:{id}", st.id()),
                st.callback.borrow().clone(),
                "spi_callback_args_t",
                fields,
            )
        };
        m.native_event(end / 1000.0, Rc::new(done))?;
        Ok(SUCCESS)
    }
    /// r_spi and r_sci_spi share spi_api_t: Open, Write (ctrl, src, length, width), Read (ctrl, dest, …), WriteRead
    /// (ctrl, src, dest, length, width), CallbackSet and Close.
    pub fn spi_call(
        self: &Rc<Self>,
        m: &Rc<Machine>,
        name: &str,
        args: &[Value],
    ) -> R<Option<Value>> {
        let (rspi, action) = match name.strip_prefix("R_SPI_") {
            Some(action) => (true, action),
            None => (false, name.strip_prefix("R_SCI_SPI_").unwrap_or("")),
        };
        if !["Open", "Write", "Read", "WriteRead", "CallbackSet", "Close"].contains(&action) {
            return Ok(None);
        }
        let a = |i: usize| arg(args, i);
        let kind = if rspi { &SPI } else { &SCI_SPI };
        let channel = self.instance(m, &a(0), name, kind)?;
        let st = self.spi(rspi, channel);
        let answer = match action {
            "Open" => self.spi_open(m, &st, &a(1), name)?,
            "Write" => self.spi_transfer(m, &st, name, [Some(a(1)), None], [a(2), a(3)])?,
            "Read" => self.spi_transfer(m, &st, name, [None, Some(a(1))], [a(2), a(3)])?,
            "WriteRead" => {
                self.spi_transfer(m, &st, name, [Some(a(1)), Some(a(2))], [a(3), a(4)])?
            }
            // CallbackSet asserts the callback before the open state (r_spi.c, r_sci_spi.c).
            "CallbackSet" if !a(1).truthy() => ASSERTION,
            _ if !st.open.get() => NOT_OPEN,
            "CallbackSet" => {
                *st.callback.borrow_mut() = callback_name(m, &a(1))?;
                *st.context.borrow_mut() = Some(a(2)).filter(Value::is_pointer);
                SUCCESS
            }
            _ => {
                // A transfer under way stops (its buffer is not filled, no callback), SSL0 goes inactive.
                st.busy.set(0);
                self.irq.drop_jobs(&format!("{}:spi:", st.id()));
                if let Some(ssl) = &*st.ssl.borrow() {
                    ports::pin_write(m, ssl, 1.0 - st.ssl_active.get())?;
                }
                st.open.set(false);
                if self.active_spi.get() == Some((rspi, channel)) {
                    self.active_spi.set(None);
                }
                SUCCESS
            }
        };
        Ok(Some(num(answer)))
    }
}
impl Spi {
    fn id(&self) -> String {
        format!("{}{}", if self.rspi { "SPI" } else { "SCI" }, self.channel)
    }
}
