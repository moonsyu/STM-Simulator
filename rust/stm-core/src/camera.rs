//! The OV2640 camera module as a sensor: the size and format its registers select, the picture it sees at a moment (a
//! test pattern or the user's image) and the bytes it puts on the DVP bus; and the plain RGB565 camera an ELF without
//! that part captures from.
//!
//! Moved here from `src/camera.js` and the `Camera` of `src/emu/stm32f446/dcmi.js` (feature 62 stage 8). The pictures are
//! read from this side's memory: read an answer before the next call.

use crate::mcu::js_number;
use crate::raconfig::js_round;
use std::cell::RefCell;

const BARS: [[u8; 3]; 8] = [
    [255, 255, 255],
    [255, 255, 0],
    [0, 255, 255],
    [0, 255, 0],
    [255, 0, 255],
    [255, 0, 0],
    [0, 0, 255],
    [0, 0, 0],
];

/// A picture of the user: RGBA, `width * height * 4` bytes.
pub struct Image {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}
impl Image {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 4;
        [0, 1, 2].map(|k| self.rgba.get(i + k).copied().unwrap_or(0))
    }
}

/// What the DSP registers select: (width, height, format, swapped bytes). 0xDA IMAGE_MODE: bit 4 JPEG, bits 3:2 0 =
/// YUV422, 1 = RAW10, 2 = RGB565, bit 0 byte swap; 0x5A/0x5B/0x5C ZMOW/ZMOH/ZMHH: the size in units of 4 pixels.
fn config(mode: u32, zmow: u32, zmoh: u32, zmhh: u32) -> (u32, u32, u32, bool) {
    let mut width = (zmow + ((zmhh & 3) << 8)) * 4;
    let mut height = (zmoh + (((zmhh >> 2) & 1) << 8)) * 4;
    if width == 0 || height == 0 {
        (width, height) = (160, 120);
    }
    let format = if mode & 0x10 != 0 {
        3
    } else {
        match (mode >> 2) & 3 {
            2 => 1,
            1 => 2,
            _ => 0,
        }
    };
    (width, height, format, mode & 1 != 0)
}

/// The RGBA picture of frame `n`: `pattern` 0 color bars, 1 gradient, 2 a moving ball; the image when there is one.
fn frame(pattern: u32, width: usize, height: usize, n: f64, image: Option<&Image>) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    let mut paint = |at: &dyn Fn(usize, usize) -> [u8; 3]| {
        for y in 0..height {
            for x in 0..width {
                let [r, g, b] = at(x, y);
                out.extend([r, g, b, 255]);
            }
        }
    };
    let (w, h) = (width as f64, height as f64);
    if let Some(image) = image {
        let scaled = |v: usize, from: usize, to: f64| {
            ((v as f64 * from as f64 / to).floor() as usize).min(from.saturating_sub(1))
        };
        paint(&|x, y| image.at(scaled(x, image.width, w), scaled(y, image.height, h)));
        return out;
    }
    match pattern {
        1 => paint(&|x, y| {
            let v = ((x as f64 * 256.0 / w + n * 8.0) as i64 & 255) as u8;
            [v, ((y as f64 * 256.0 / h) as i64 & 255) as u8, 255 - v]
        }),
        2 => {
            let r = js_round(w.min(h) / 8.0).max(4.0);
            let span = |length: f64, k: f64| {
                let range = length - 2.0 * r;
                let p = k % (2.0 * range);
                r + if p < range { p } else { 2.0 * range - p }
            };
            let (cx, cy) = (span(w, n * 3.0), span(h, n * 2.0));
            paint(&|x, y| {
                let d = (x as f64 - cx).powi(2) + (y as f64 - cy).powi(2);
                if d <= r * r {
                    [
                        255,
                        (96.0 + js_round(100.0 * (1.0 - d / (r * r)))) as u8,
                        32,
                    ]
                } else {
                    [16, 24 + (((x >> 3) + (y >> 3)) & 1) as u8 * 16, 48]
                }
            });
        }
        _ => paint(&|x, _| BARS[((x as f64 * 8.0 / w).floor() as usize).min(7)]),
    }
    out
}

fn rgb565([r, g, b]: [u8; 3]) -> u16 {
    (u16::from(r & 0xf8) << 8) | (u16::from(g & 0xfc) << 3) | u16::from(b >> 3)
}

/// The bytes of a picture as they appear on the DVP bus (and so in memory after the DCMI's DMA). `format`: 0 YUV422,
/// 1 RGB565, 2 RAW10 (as RGB565), 3 JPEG (a comment that names the frame).
fn bus_bytes(format: u32, swap: bool, width: usize, height: usize, n: f64, rgba: &[u8]) -> Vec<u8> {
    let pixel = |p: usize| [0, 1, 2].map(|k| rgba.get(p * 4 + k).copied().unwrap_or(0));
    match format {
        3 => {
            let text = format!("STM-Simulator {width}x{height} frame {}", js_number(n));
            let mut out = vec![
                0xff, 0xd8, 0xff, 0xe0, 0, 16, 0x4a, 0x46, 0x49, 0x46, 0, 1, 1, 0, 0, 1, 0, 1, 0,
                0, 0xff, 0xfe, 0,
            ];
            out.push((text.len() + 2) as u8);
            out.extend(text.bytes());
            out.extend([0xff, 0xd9]);
            out
        }
        1 | 2 => (0..width * height)
            .flat_map(|p| {
                let [high, low] = rgb565(pixel(p)).to_be_bytes();
                if swap {
                    [low, high]
                } else {
                    [high, low]
                }
            })
            .collect(),
        _ => {
            let yuv = |p: usize| {
                let [r, g, b] = pixel(p).map(f64::from);
                [
                    js_round(0.299 * r + 0.587 * g + 0.114 * b),
                    js_round(128.0 - 0.169 * r - 0.331 * g + 0.5 * b),
                    js_round(128.0 + 0.5 * r - 0.419 * g - 0.081 * b),
                ]
            };
            let byte = |v: f64| v as i64 as u8;
            (0..width * height)
                .step_by(2)
                .flat_map(|p| {
                    let (a, b) = (yuv(p), yuv(p + 1));
                    [
                        byte(a[0]),
                        byte(js_round((a[1] + b[1]) / 2.0)),
                        byte(b[0]),
                        byte(js_round((a[2] + b[2]) / 2.0)),
                    ]
                })
                .collect()
        }
    }
}

/// A line of the plain camera: RGB565, high byte first; color bars that move with the frames and darken upwards, or the
/// image.
fn line(width: usize, height: usize, n: f64, y: usize, image: Option<&Image>) -> Vec<u8> {
    let w = width as f64;
    let shift = (n * 4.0) % w;
    let shade = y as f64 * 255.0 / (height as f64 - 1.0).max(1.0);
    let pixel = |x: usize| {
        if let Some(image) = image {
            let scaled = |v: usize, from: usize, to: f64| (v as f64 * from as f64 / to) as usize;
            return image.at(
                scaled(x, image.width, w),
                scaled(y, image.height, height as f64),
            );
        }
        let bar = BARS[((((x as f64 + shift) % w) * 8.0 / w).floor() as usize).min(7)];
        bar.map(|c| (f64::from(c) * 0.75 + shade * 0.25).min(255.0) as u8)
    };
    (0..width)
        .flat_map(|x| rgb565(pixel(x)).to_be_bytes())
        .collect()
}

/// An uncompressed 24- or 32-bit BMP, of at most 2^20 pixels.
fn bitmap(bytes: &[u8]) -> Option<Image> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if !bytes.starts_with(b"BM") {
        return None;
    }
    let offset = word(10)? as usize;
    let (width, h) = (word(18)? as i32, word(22)? as i32);
    let depth = usize::from(u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?));
    let height = i64::from(h).abs();
    if !(depth == 24 || depth == 32)
        || width < 1
        || height < 1
        || i64::from(width) * height > 1 << 20
    {
        return None;
    }
    let (width, height) = (width as usize, height as usize);
    let stride = (width * depth).div_ceil(32) * 4;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        let row = if h > 0 { height - 1 - y } else { y };
        for x in 0..width {
            let s = offset + row * stride + x * depth / 8;
            let at = |k: usize| bytes.get(s + k).copied().unwrap_or(0);
            rgba.extend([at(2), at(1), at(0), 255]);
        }
    }
    Some(Image {
        width,
        height,
        rgba,
    })
}

// ---------- the exports (src/camera.js) ----------

thread_local! {
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}
fn give(bytes: Vec<u8>) -> *const u8 {
    ANSWER.with(|a| {
        *a.borrow_mut() = bytes;
        a.borrow().as_ptr()
    })
}
/// How many bytes the last answer has.
#[no_mangle]
pub extern "C" fn stm_camera_length() -> usize {
    ANSWER.with(|a| a.borrow().len())
}
/// The size and format of the registers, as a list: width, height, format, swapped.
#[no_mangle]
pub extern "C" fn stm_camera_config(mode: u32, zmow: u32, zmoh: u32, zmhh: u32) {
    let (width, height, format, swap) = config(mode, zmow, zmoh, zmhh);
    crate::wave::answer(|out| out.extend([width, height, format, u32::from(swap)].map(f64::from)));
}
/// Keeps a picture; its bytes are copied in by the caller at `stm_camera_image_data`.
#[no_mangle]
pub extern "C" fn stm_camera_image_new(width: usize, height: usize) -> *mut Image {
    Box::into_raw(Box::new(Image {
        width,
        height,
        rgba: vec![0; width * height * 4],
    }))
}
/// # Safety
/// `image` is one of `stm_camera_image_new` or `stm_camera_bmp`.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_image_data(image: *mut Image) -> *mut u8 {
    (*image).rgba.as_mut_ptr()
}
/// The width (`what` 0) or the height of a picture.
/// # Safety
/// `image` is one of `stm_camera_image_new` or `stm_camera_bmp`.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_image_size(image: *const Image, what: u32) -> usize {
    if what == 0 {
        (*image).width
    } else {
        (*image).height
    }
}
/// # Safety
/// `image` is one of `stm_camera_image_new` or `stm_camera_bmp`, freed once.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_image_free(image: *mut Image) {
    drop(Box::from_raw(image));
}
/// A BMP file as a picture; null when it is not one this reads.
/// # Safety
/// `bytes` holds `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_bmp(bytes: *const u8, len: usize) -> *mut Image {
    bitmap(std::slice::from_raw_parts(bytes, len))
        .map_or(std::ptr::null_mut(), |i| Box::into_raw(Box::new(i)))
}
/// # Safety
/// `image` is null or a picture kept here.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_frame(
    pattern: u32,
    width: usize,
    height: usize,
    n: f64,
    image: *const Image,
) -> *const u8 {
    give(frame(pattern, width, height, n, image.as_ref()))
}
/// # Safety
/// `rgba` holds `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_bytes(
    format: u32,
    swap: u32,
    width: usize,
    height: usize,
    n: f64,
    rgba: *const u8,
    len: usize,
) -> *const u8 {
    let rgba = std::slice::from_raw_parts(rgba, len);
    give(bus_bytes(format, swap != 0, width, height, n, rgba))
}
/// # Safety
/// `image` is null or a picture kept here.
#[no_mangle]
pub unsafe extern "C" fn stm_camera_line(
    width: usize,
    height: usize,
    n: f64,
    y: usize,
    image: *const Image,
) -> *const u8 {
    give(line(width, height, n, y, image.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_select_size_and_format() {
        assert_eq!(config(0, 0, 0, 0), (160, 120, 0, false));
        assert_eq!(config(0x09, 80, 60, 0), (320, 240, 1, true));
        assert_eq!(config(0x10, 80, 60, 0).2, 3);
    }

    #[test]
    fn color_bars_reach_the_bus_high_byte_first() {
        let bars = frame(0, 160, 120, 0.0, None);
        assert_eq!(bars.len(), 160 * 120 * 4);
        assert_eq!(&bars[25 * 4..25 * 4 + 4], [255, 255, 0, 255]);
        let bytes = bus_bytes(1, false, 160, 120, 0.0, &bars);
        assert_eq!(bytes[50..52], 0xffe0u16.to_be_bytes());
        assert_eq!(
            bus_bytes(1, true, 160, 120, 0.0, &bars)[50..52],
            0xffe0u16.to_le_bytes()
        );
    }

    #[test]
    fn a_bitmap_is_read_bottom_up() {
        let mut file = vec![0u8; 54];
        file[..2].copy_from_slice(b"BM");
        file[10] = 54;
        file[18] = 1;
        file[22] = 2;
        file[28] = 24;
        file.extend([255, 0, 0, 0, 0, 0, 255, 0]);
        let image = bitmap(&file).unwrap();
        assert_eq!((image.width, image.height), (1, 2));
        assert_eq!((image.at(0, 0), image.at(0, 1)), ([255, 0, 0], [0, 0, 255]));
        assert!(bitmap(&file[..20]).is_none());
        assert!(bitmap(b"PNG").is_none());
    }
}
