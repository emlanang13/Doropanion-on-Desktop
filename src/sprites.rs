use image::{
    RgbaImage,
    imageops::{self, FilterType},
};
use std::{io, ptr, thread};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
};

pub const NATIVE_WIDTH: i32 = 320;
const FRAME_W: u32 = NATIVE_WIDTH as u32;
const FRAME_H: u32 = FRAME_W * 9 / 10;

pub struct Sprites {
    pub size: SIZE,
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    poses: Vec<RgbaImage>,
    pose: Option<(i32, bool)>,
}

fn prepare_pose(sheet: &RgbaImage, frame: u32, width: u32, height: u32) -> RgbaImage {
    let columns = sheet.width() / FRAME_W;
    let x = frame % columns * FRAME_W;
    let y = frame / columns * FRAME_H;
    let mut pose = imageops::crop_imm(sheet, x, y, FRAME_W, FRAME_H).to_image();
    // Layered windows use premultiplied BGRA. Premultiply before filtering so
    // transparent pixels never bleed into the edges of the artwork.
    for p in pose.pixels_mut() {
        let [r, g, b, a] = p.0;
        let mul = |v: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
        p.0 = [mul(b), mul(g), mul(r), a];
    }
    if width == FRAME_W {
        return pose;
    }
    let mut scaled = imageops::resize(&pose, width, height, FilterType::Lanczos3);
    // Filtering can overshoot alpha along high-contrast outlines.
    for pixel in scaled.pixels_mut() {
        let alpha = pixel[3];
        for color in &mut pixel.0[..3] {
            *color = (*color).min(alpha);
        }
    }
    scaled
}

impl Sprites {
    pub fn new(width: i32) -> io::Result<Self> {
        let sheet = image::load_from_memory(include_bytes!("../assets/doro.png"))
            .map_err(io::Error::other)?
            .into_rgba8();
        let height = width * FRAME_H as i32 / NATIVE_WIDTH;
        let count = (sheet.width() / FRAME_W) * (sheet.height() / FRAME_H);
        let mut poses = vec![RgbaImage::default(); count as usize];
        let workers = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(8);
        let batch = poses.len().div_ceil(workers);
        // Isolate each frame's edges and bound scratch memory during resizing.
        let prepare = |frame| prepare_pose(&sheet, frame, width as u32, height as u32);
        thread::scope(|scope| {
            for (group, chunk) in poses.chunks_mut(batch).enumerate() {
                scope.spawn(move || {
                    for (index, pose) in chunk.iter_mut().enumerate() {
                        *pose = prepare((group * batch + index) as u32);
                    }
                });
            }
        });
        // Only the visible pose needs a Windows bitmap, even at native resolution.
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut bits = ptr::null_mut();
            let bitmap = CreateDIBSection(
                ptr::null_mut(),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                ptr::null_mut(),
                0,
            );
            if bitmap.is_null() {
                return Err(io::Error::last_os_error());
            }
            let dc = CreateCompatibleDC(ptr::null_mut());
            let previous = SelectObject(dc, bitmap);
            if previous.is_null() {
                let error = io::Error::last_os_error();
                DeleteDC(dc);
                DeleteObject(bitmap);
                return Err(error);
            }
            Ok(Self {
                size: SIZE {
                    cx: width,
                    cy: height,
                },
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                poses,
                pose: None,
            })
        }
    }

    fn select_pose(&mut self, frame: i32, right: bool) {
        let stride = self.size.cx as usize * 4;
        // The 32-bit top-down DIB owns exactly one frame with no row padding.
        let pixels = unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, stride * self.size.cy as usize)
        };
        pixels.copy_from_slice(self.poses[frame as usize].as_raw());
        if right {
            for row in pixels.chunks_exact_mut(stride) {
                row.as_chunks_mut::<4>().0.reverse();
            }
        }
        self.pose = Some((frame, right));
    }

    pub fn draw(&mut self, hwnd: HWND, at: POINT, frame: i32, right: bool) -> io::Result<()> {
        if self.pose != Some((frame, right)) {
            self.select_pose(frame, right);
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            if UpdateLayeredWindow(
                hwnd,
                ptr::null_mut(),
                &at,
                &self.size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}

impl Drop for Sprites {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
