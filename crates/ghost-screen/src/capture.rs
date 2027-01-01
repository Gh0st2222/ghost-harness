//! Pictures of single windows. There is deliberately no way to capture a whole screen.

use crate::win::{family, frame, outer, Rect, Win};
use image::RgbaImage;
use windows::core::Interface;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

pub struct Shot {
    pub image: RgbaImage,
    /// The part of the desktop the picture covers.
    pub area: Rect,
}

/// The window with its open menus and dialogs, as one picture.
pub fn shoot(main: Win) -> anyhow::Result<Shot> {
    let parts: Vec<(Rect, RgbaImage)> = family(main).into_iter().filter_map(|w| one(w).ok()).collect();
    let Some(area) = parts.iter().map(|p| p.0).reduce(|a, b| a.union(&b)) else {
        anyhow::bail!("Windows gave no picture of this window.");
    };
    if let [(area, image)] = &parts[..] {
        return Ok(Shot { image: image.clone(), area: *area });
    }
    anyhow::ensure!(area.w < 12_000 && area.h < 12_000, "The window is too large to capture.");
    let mut canvas = RgbaImage::from_pixel(area.w as u32, area.h as u32, image::Rgba([90, 90, 90, 255]));
    for (r, img) in &parts {
        image::imageops::overlay(&mut canvas, img, (r.x - area.x) as i64, (r.y - area.y) as i64);
    }
    Ok(Shot { image: canvas, area })
}

fn one(w: Win) -> anyhow::Result<(Rect, RgbaImage)> {
    let (out, vis) = (outer(w), frame(w));
    anyhow::ensure!(vis.w > 0 && vis.h > 0 && vis.w < 12_000 && vis.h < 12_000, "no size");
    let printed = print(w, out).map(|img| crop(img, out, vis));
    if let Ok(img) = printed {
        if !blank(&img) {
            return Ok((vis, img));
        }
        // Really blank, or drawn in a way PrintWindow can't see. The compositor knows.
        return Ok((vis, wgc(w).unwrap_or(img)));
    }
    Ok((vis, wgc(w)?))
}

fn crop(img: RgbaImage, out: Rect, vis: Rect) -> RgbaImage {
    let (x, y) = ((vis.x - out.x).max(0) as u32, (vis.y - out.y).max(0) as u32);
    let (w, h) = ((vis.w as u32).min(img.width().saturating_sub(x)).max(1), (vis.h as u32).min(img.height().saturating_sub(y)).max(1));
    image::imageops::crop_imm(&img, x, y, w, h).to_image()
}

fn blank(img: &RgbaImage) -> bool {
    let first = img.get_pixel(img.width() / 2, img.height() / 2);
    let step = (img.width() * img.height() / 4000).max(1) as usize;
    img.pixels().step_by(step).all(|p| p == first)
}

fn print(w: Win, r: Rect) -> anyhow::Result<RgbaImage> {
    anyhow::ensure!(r.w > 0 && r.h > 0, "no size");
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: r.w, biHeight: -r.h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let made = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let result = made.map_err(anyhow::Error::from).and_then(|bmp| {
            let old = SelectObject(dc, bmp.into());
            // 2 = PW_RENDERFULLCONTENT, which includes content drawn by the graphics card.
            let ok = PrintWindow(w.h(), dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let _ = GdiFlush();
            let mut data = std::slice::from_raw_parts(bits as *const u8, (r.w * r.h * 4) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            anyhow::ensure!(ok, "PrintWindow failed");
            opaque(&mut data);
            RgbaImage::from_raw(r.w as u32, r.h as u32, data).ok_or_else(|| anyhow::anyhow!("size"))
        });
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        result
    }
}

/// BGRA to RGBA, without transparency.
fn opaque(data: &mut [u8]) {
    for p in data.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
}

/// Windows Graphics Capture: the window's own picture from the compositor, even when it's covered.
fn wgc(w: Win) -> anyhow::Result<RgbaImage> {
    unsafe {
        let (mut dev, mut ctx) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
        let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
        let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = interop.CreateForWindow(w.h())?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture()?;
        let start = std::time::Instant::now();
        let got = loop {
            if let Ok(f) = pool.TryGetNextFrame() {
                break Ok(f);
            }
            if start.elapsed().as_millis() > 900 {
                break Err(anyhow::anyhow!("no frame"));
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        };
        let result = got.and_then(|f| {
            let tex: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING;
            d.BindFlags = 0;
            d.MiscFlags = 0;
            d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut copy = None;
            dev.CreateTexture2D(&d, None, Some(&mut copy))?;
            let copy = copy.unwrap();
            ctx.CopyResource(&copy, &tex);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let row = d.Width as usize * 4;
            let mut data = Vec::with_capacity(row * d.Height as usize);
            for y in 0..d.Height as usize {
                data.extend_from_slice(std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), row));
            }
            ctx.Unmap(&copy, 0);
            opaque(&mut data);
            RgbaImage::from_raw(d.Width, d.Height, data).ok_or_else(|| anyhow::anyhow!("size"))
        });
        let _ = session.Close();
        let _ = pool.Close();
        result
    }
}

/// Scales so the model gets every pixel it can use and no more.
pub fn fit(img: &RgbaImage, max_pixels: f64) -> (RgbaImage, f64) {
    let scale = (max_pixels / (img.width() as f64 * img.height() as f64)).sqrt().min(1.0);
    if scale > 0.999 {
        return (img.clone(), 1.0);
    }
    let (w, h) = ((img.width() as f64 * scale).round().max(1.0), (img.height() as f64 * scale).round().max(1.0));
    (image::imageops::resize(img, w as u32, h as u32, image::imageops::FilterType::Triangle), scale)
}

pub fn jpeg(img: &RgbaImage, quality: u8) -> Vec<u8> {
    let rgb = image::DynamicImage::ImageRgba8(img.clone()).into_rgb8();
    let mut out = vec![];
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&rgb);
    out
}

/// The picture for a live view, unless it is the one with the number `known`. Making a JPEG of it costs far more than comparing.
pub fn live(img: &RgbaImage, max: f64, known: u64) -> (u64, Option<Vec<u8>>) {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    h.write_u32(img.width());
    h.write(img.as_raw());
    let n = h.finish().max(1);
    (n, (n != known).then(|| jpeg(&fit(img, max).0, 74)))
}

/// How much two pictures differ, from 0 to 1. Small changes count, but noise in single pixels doesn't.
pub fn difference(a: &RgbaImage, b: &RgbaImage) -> f64 {
    if a.dimensions() != b.dimensions() {
        return 1.0;
    }
    let (mut n, mut changed) = (0u64, 0u64);
    for (p, q) in a.pixels().zip(b.pixels()).step_by(3) {
        n += 1;
        changed += (0..3).any(|i| p[i].abs_diff(q[i]) > 14) as u64;
    }
    changed as f64 / n.max(1) as f64
}
