//! Ghost's look, drawn with Direct2D: colours, the font, the mark and its line.

use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

/// The mark, as in the app: see app/ui/src/parts/Mark.svelte.
const MARK: &str = "M 250 296 C 240 262 268 236 302 248 L 724 402 C 806 432 842 514 812 590 C 802 616 776 616 754 604 C 722 586 692 600 688 636 C 684 672 656 694 624 684 C 590 674 566 696 566 730 C 566 760 540 786 512 772 C 454 752 414 724 392 664 Z";
const FONT: &[u8] = include_bytes!("../assets/hanken-grotesk.woff2");

#[derive(Clone, Copy, PartialEq)]
pub struct Colours {
    pub back: u32,
    pub text: u32,
    pub soft: u32,
    pub line: u32,
    pub raised: u32,
    pub hover: u32,
    pub light: u32,
    pub eyes: u32,
    pub act: u32,
    pub act_hover: u32,
    pub on_act: u32,
    pub plain: bool,
}

impl Colours {
    /// Ghost's dark colours, or those of the user's contrast theme.
    pub fn now() -> Self {
        unsafe {
            let mut h = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
            let _ = SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as *mut _), Default::default());
            if h.dwFlags.contains(HCF_HIGHCONTRASTON) {
                let c = |i| {
                    let c = GetSysColor(i);
                    (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff
                };
                let (back, text, face, on_face, high, on_high) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_3DFACE), c(COLOR_BTNTEXT), c(COLOR_HIGHLIGHT), c(COLOR_HIGHLIGHTTEXT));
                let _ = on_face;
                return Self { back, text, soft: text, line: text, raised: face, hover: face, light: high, eyes: on_high, act: high, act_hover: high, on_act: on_high, plain: true };
            }
        }
        Self { back: 0x161616, text: 0xebeae7, soft: 0xb0aea9, line: 0x3a3a38, raised: 0x262625, hover: 0x30302e, light: 0x96eccd, eyes: 0x10201b, act: 0xebeae7, act_hover: 0xffffff, on_act: 0x161616, plain: false }
    }
}

pub fn colour(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Type {
    Title,
    Body,
    Small,
    Button,
}

pub struct Paint {
    factory: ID2D1Factory,
    pub to: ID2D1DCRenderTarget,
    write: IDWriteFactory,
    types: Vec<IDWriteTextFormat>,
    mark: ID2D1PathGeometry,
    pub c: Colours,
}

impl Paint {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let to = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                ..Default::default()
            })?;
            to.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let own = own_font(&write).ok();
            let (name, set) = match &own {
                Some((n, c)) => (n.clone(), Some(c)),
                None => (HSTRING::from("Segoe UI"), None),
            };
            let types = [(28.0, 600, 36.0), (15.0, 400, 23.0), (13.0, 400, 19.0), (14.0, 550, 20.0)]
                .iter()
                .map(|(size, weight, high)| {
                    let f = write.CreateTextFormat(&name, set, DWRITE_FONT_WEIGHT(*weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, *size, w!("en"))?;
                    f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, *high, *high * 0.5 + *size * 0.35)?;
                    Ok(f)
                })
                .collect::<windows::core::Result<Vec<_>>>()?;
            let mark = path(&factory, MARK)?;
            Ok(Self { factory, to, write, types, mark, c: Colours::now() })
        }
    }

    pub fn brush(&self, c: u32, a: f32) -> windows::core::Result<ID2D1SolidColorBrush> {
        unsafe { self.to.CreateSolidColorBrush(&colour(c, a), None) }
    }

    /// Draws into a device context at this scale. Sizes are in 1/96 inch, as on the web.
    pub fn on(&self, dc: HDC, r: &RECT, scale: f32, draw: impl FnOnce(&Self, f32, f32) -> windows::core::Result<()>) {
        unsafe {
            if self.to.BindDC(dc, r).is_err() {
                return;
            }
            self.to.SetDpi(96.0 * scale, 96.0 * scale);
            self.to.BeginDraw();
            self.to.SetTransform(&Matrix3x2::identity());
            let _ = draw(self, (r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale);
            let _ = self.to.EndDraw(None, None);
        }
    }

    fn layout(&self, s: &str, t: Type, w: f32, h: f32, wrap: bool) -> windows::core::Result<IDWriteTextLayout> {
        unsafe {
            let l = self.write.CreateTextLayout(&s.encode_utf16().collect::<Vec<_>>(), &self.types[t as usize], w, h)?;
            if !wrap {
                l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let cut = self.write.CreateEllipsisTrimmingSign(&self.types[t as usize])?;
                // A path keeps its end, which is what tells it from others.
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: b'\\' as u32, delimiterCount: 1 }, &cut)?;
            }
            Ok(l)
        }
    }

    pub fn measure(&self, s: &str, t: Type, w: f32) -> (f32, f32) {
        unsafe {
            let mut m = Default::default();
            match self.layout(s, t, w, 1000.0, true) {
                Ok(l) if l.GetMetrics(&mut m).is_ok() => (m.width.ceil(), m.height),
                _ => (w, 20.0),
            }
        }
    }

    pub fn text(&self, s: &str, t: Type, r: D2D_RECT_F, c: u32, centre: bool, wrap: bool) -> windows::core::Result<()> {
        unsafe {
            let l = self.layout(s, t, r.right - r.left, r.bottom - r.top, wrap)?;
            if centre {
                l.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            }
            if !wrap {
                l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            }
            self.to.DrawTextLayout(Vector2 { X: r.left, Y: r.top }, &l, &self.brush(c, 1.0)?, D2D1_DRAW_TEXT_OPTIONS_CLIP);
            Ok(())
        }
    }

    /// The mark in a square of this size.
    pub fn mark(&self, x: f32, y: f32, size: f32, light: u32) -> windows::core::Result<()> {
        unsafe {
            let k = size / 610.0;
            let place = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x - 230.0 * k, M32: y - 220.0 * k };
            self.to.SetTransform(&place);
            self.to.FillGeometry(&self.mark, &self.brush(light, 1.0)?, None);
            let eyes = self.brush(self.c.eyes, 1.0)?;
            for (ex, ey) in [(462.0, 452.0), (582.0, 478.0)] {
                self.to.SetTransform(&(Matrix3x2::rotation_around(-32.0, Vector2 { X: ex, Y: ey }) * place));
                self.to.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: ex, Y: ey }, radiusX: 34.0, radiusY: 46.0 }, &eyes);
            }
            self.to.SetTransform(&Matrix3x2::identity());
            Ok(())
        }
    }

    /// The soft light around the mark.
    pub fn glow(&self, x: f32, y: f32, radius: f32, strength: f32) -> windows::core::Result<()> {
        if self.c.plain {
            return Ok(());
        }
        unsafe {
            let stops = [(0.0, strength), (0.45, strength * 0.35), (1.0, 0.0)].map(|(at, a)| D2D1_GRADIENT_STOP { position: at, color: colour(self.c.light, a) });
            let stops = self.to.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let c = Vector2 { X: x, Y: y };
            let b = self.to.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: c, radiusX: radius, radiusY: radius, ..Default::default() }, None, &stops)?;
            self.to.FillEllipse(&D2D1_ELLIPSE { point: c, radiusX: radius, radiusY: radius }, &b);
            Ok(())
        }
    }

    pub fn tick(&self, r: D2D_RECT_F, c: u32) -> windows::core::Result<()> {
        unsafe {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let p = |x: f32, y: f32| Vector2 { X: r.left + w * x, Y: r.top + h * y };
            let round = self.factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, ..Default::default() }, None)?;
            let b = self.brush(c, 1.0)?;
            self.to.DrawLine(p(0.27, 0.52), p(0.43, 0.68), &b, 1.8, &round);
            self.to.DrawLine(p(0.43, 0.68), p(0.74, 0.34), &b, 1.8, &round);
            Ok(())
        }
    }
}

/// Windows itself unpacks the font, since version 1709.
fn own_font(write: &IDWriteFactory) -> windows::core::Result<(HSTRING, IDWriteFontCollection)> {
    unsafe {
        let f: IDWriteFactory5 = write.cast()?;
        let s = f.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, FONT.as_ptr() as *const _, FONT.len() as u32)?;
        let size = s.GetFileSize()?;
        let (mut at, mut keep) = (std::ptr::null_mut(), std::ptr::null_mut());
        s.ReadFileFragment(&mut at, 0, size, &mut keep)?;
        let data = std::slice::from_raw_parts(at as *const u8, size as usize).to_vec();
        s.ReleaseFileFragment(keep);
        let loader = f.CreateInMemoryFontFileLoader()?;
        f.RegisterFontFileLoader(&loader)?;
        // Without an owner it makes its own copy of the data.
        let file = loader.CreateInMemoryFontFileReference(&f, data.as_ptr() as *const _, data.len() as u32, None)?;
        let b = f.CreateFontSetBuilder()?;
        b.AddFontFile(&file)?;
        let c = f.CreateFontCollectionFromFontSet(&b.CreateFontSet()?)?;
        let names = c.GetFontFamily(0)?.GetFamilyNames()?;
        let mut name = vec![0u16; names.GetStringLength(0)? as usize + 1];
        names.GetString(0, &mut name)?;
        name.pop();
        Ok((HSTRING::from_wide(&name), c.cast()?))
    }
}

fn path(f: &ID2D1Factory, d: &str) -> windows::core::Result<ID2D1PathGeometry> {
    unsafe {
        let g = f.CreatePathGeometry()?;
        let s = g.Open()?;
        let mut words = d.split(' ').peekable();
        while let Some(what) = words.next() {
            let mut p = || Vector2 { X: words.next().unwrap().parse().unwrap(), Y: words.next().unwrap().parse().unwrap() };
            match what {
                "M" => s.BeginFigure(p(), D2D1_FIGURE_BEGIN_FILLED),
                "L" => s.AddLine(p()),
                "C" => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(), point2: p(), point3: p() }),
                _ => s.EndFigure(D2D1_FIGURE_END_CLOSED),
            }
        }
        s.Close()?;
        Ok(g)
    }
}
