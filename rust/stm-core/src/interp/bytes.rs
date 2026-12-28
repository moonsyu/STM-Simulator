//! A buffer of a running program seen as bytes (`src/hal-memory.js` before the move; feature 62 stage 6): what DMA,
//! the camera interface and the SD card use, so a uint32_t frame buffer can be filled byte by byte like real SRAM
//! (little-endian, the element size from the declared type).

use super::{fail, CellRef, Machine, Pointer, Value, R};
use crate::cparse::to_int32;

fn num(n: f64) -> Value {
    Value::Num(n)
}
/// `Math.trunc(v) >>> 0` of a value (0 for what is not a number).
fn word(v: &Value) -> u32 {
    match v {
        Value::Num(n) => to_int32(n.trunc()) as u32,
        _ => 0,
    }
}
impl Machine {
    fn buffer(&self, ptr: &Value) -> R<Pointer> {
        match ptr {
            Value::Array(array) => Ok(Pointer {
                array: Some(array.clone()),
                index: 0.0,
                cell: None,
            }),
            Value::Pointer(p) => Ok(p.clone()),
            _ => fail("DMA/버퍼 주소에는 배열 또는 포인터가 필요합니다."),
        }
    }
    fn buffer_cell(&self, p: &Pointer, index: f64) -> R<CellRef> {
        self.pointer_cell(Value::Pointer(p.clone()), &num(index))
    }
    fn width_of(&self, p: &Pointer) -> R<f64> {
        let cell = match &p.array {
            Some(array) => array.at(0),
            None => p.cell.clone(),
        };
        match cell
            .and_then(|c| c.ty())
            .filter(|t| !t.is_empty() && &**t != "pointer")
        {
            Some(t) => self.type_size(&t),
            None => Ok(4.0),
        }
    }
    /// The bytes one element of a buffer takes (1 for a text).
    pub fn buffer_element_size(&self, ptr: &Value) -> R<f64> {
        if matches!(ptr, Value::Str(_)) {
            return Ok(1.0);
        }
        self.width_of(&self.buffer(ptr)?)
    }
    /// The bytes from where a pointer points to the end of its array (a text: its characters and the 0).
    pub fn buffer_byte_length(&self, ptr: &Value) -> R<f64> {
        if let Value::Str(text) = ptr {
            return Ok(text.encode_utf16().count() as f64 + 1.0);
        }
        let p = self.buffer(ptr)?;
        let size = self.width_of(&p)?;
        Ok(match &p.array {
            Some(array) => (array.len() as f64 - p.index) * size,
            None => size,
        })
    }
    pub fn buffer_read(&self, ptr: &Value, offset: f64, count: usize) -> R<Vec<f64>> {
        if let Value::Str(text) = ptr {
            let units: Vec<u16> = text.encode_utf16().collect();
            return Ok((0..count)
                .map(|i| {
                    let at = offset + i as f64;
                    if at >= 0.0 && at.fract() == 0.0 {
                        units.get(at as usize).map_or(0.0, |u| f64::from(*u))
                    } else {
                        0.0
                    }
                })
                .collect());
        }
        let p = self.buffer(ptr)?;
        let size = self.width_of(&p)?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let a = offset + i as f64;
            let v = self.get(&self.buffer_cell(&p, (a / size).floor())?)?;
            let shift = to_int32((a % size) * 8.0) as u32 & 31;
            out.push(f64::from((word(&v) >> shift) & 255));
        }
        Ok(out)
    }
    pub fn buffer_write(&self, ptr: &Value, offset: f64, bytes: &[f64]) -> R<()> {
        let p = self.buffer(ptr)?;
        let size = self.width_of(&p)?;
        let width = size as usize;
        let mut i = 0usize;
        while i < bytes.len() {
            let a = offset + i as f64;
            let (index, lane) = ((a / size).floor(), a % size);
            let cell = self.buffer_cell(&p, index)?;
            if lane == 0.0 && i + width <= bytes.len() {
                let mut v = 0.0;
                for k in (0..width).rev() {
                    v = v * 256.0 + bytes[i + k];
                }
                self.set(&cell, num(v))?;
                i += width;
                continue;
            }
            let old = word(&self.get(&cell)?);
            let shift = to_int32(lane * 8.0) as u32 & 31;
            let byte = to_int32(bytes[i]) as u32 & 255;
            let v = (old & !(255u32.wrapping_shl(shift))) | byte.wrapping_shl(shift);
            let kept = if size == 4.0 {
                v
            } else {
                // `(1 << (size * 8)) - 1` as JavaScript computes it (the shift count wraps at 32).
                let mask = 1i32
                    .wrapping_shl(to_int32(size * 8.0) as u32 & 31)
                    .wrapping_sub(1);
                (v as i32 & mask) as u32
            };
            // `v & mask` is a signed 32-bit value in JavaScript.
            let stored = if size == 4.0 {
                f64::from(kept)
            } else {
                f64::from(kept as i32)
            };
            self.set(&cell, num(stored))?;
            i += 1;
        }
        Ok(())
    }
    /// An element in a DMA data width (1 / 2 / 4 bytes): the cell itself when the width is the array's.
    pub fn buffer_read_element(&self, ptr: &Value, index: f64, width: f64) -> R<f64> {
        if !matches!(ptr, Value::Str(_)) {
            let p = self.buffer(ptr)?;
            if self.width_of(&p)? == width {
                return Ok(f64::from(word(&self.get(&self.buffer_cell(&p, index)?)?)));
            }
        }
        let bytes = self.buffer_read(ptr, index * width, width.max(0.0) as usize)?;
        Ok(bytes.iter().rev().fold(0.0, |v, b| v * 256.0 + b))
    }
    pub fn buffer_write_element(
        &self,
        ptr: &Value,
        index: f64,
        width: f64,
        value: &Value,
    ) -> R<()> {
        let p = self.buffer(ptr)?;
        if self.width_of(&p)? == width {
            self.set(&self.buffer_cell(&p, index)?, value.clone())?;
            return Ok(());
        }
        let raw = match value {
            Value::Num(n) => to_int32(*n) as u32,
            _ => 0,
        };
        let bytes: Vec<f64> = (0..width.max(0.0) as u32)
            .map(|k| f64::from((raw >> ((k * 8) & 31)) & 255))
            .collect();
        self.buffer_write(&Value::Pointer(p), index * width, &bytes)
    }
    pub fn buffer_check_range(&self, ptr: &Value, bytes: f64, label: &str) -> R<()> {
        if self.buffer_byte_length(ptr)? < bytes {
            return fail(format!(
                "{label}: 버퍼가 전송 길이({}바이트)보다 작습니다.",
                crate::jsval::js_number(bytes)
            ));
        }
        Ok(())
    }
}
