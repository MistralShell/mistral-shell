//! Drawing core: Direct2D content on a composition swap chain, with real blurred glass behind it.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::*;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Matrix3x2, Vector2, Vector3};

// ---------------------------------------------------------------- basics
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Col { pub r: f32, pub g: f32, pub b: f32, pub a: f32 }
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Col { Col { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a } }
pub const WHITE: Col = rgba(255, 255, 255, 1.0);
pub const GREEN: Col = rgba(92, 224, 140, 1.0);
pub const RED: Col = rgba(255, 84, 96, 1.0);
impl Col {
    pub fn a(self, a: f32) -> Col { Col { a, ..self } }
    pub fn hex(s: &str) -> Option<Col> {
        let v = u32::from_str_radix(s.trim_start_matches('#'), 16).ok()?;
        Some(rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 1.0))
    }
    pub fn mix(self, o: Col, t: f32) -> Col {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Col { r: f(self.r, o.r), g: f(self.g, o.g), b: f(self.b, o.b), a: f(self.a, o.a) }
    }
    /// The same hue at another brightness.
    pub fn tone(self, l: f32) -> Col {
        let k = l / self.luma().max(0.02); let c = Col { r: self.r * k, g: self.g * k, b: self.b * k, a: 1.0 }; let m = c.r.max(c.g).max(c.b); if m <= 1.0 { return c; }
        let c = Col { r: c.r / m, g: c.g / m, b: c.b / m, a: 1.0 }; let y = c.luma(); c.mix(WHITE, ((l - y) / (1.0 - y).max(0.01)).clamp(0.0, 1.0))
    }
    pub fn luma(self) -> f32 { 0.299 * self.r + 0.587 * self.g + 0.114 * self.b }
    fn d2d(self) -> D2D1_COLOR_F { D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a.clamp(0.0, 1.0) } }
    fn key(self) -> u32 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
        q(self.r) << 24 | q(self.g) << 16 | q(self.b) << 8 | q(self.a)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rc4 { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn rc(x: f32, y: f32, w: f32, h: f32) -> Rc4 { Rc4 { x, y, w, h } }
impl Rc4 {
    pub fn r(&self) -> f32 { self.x + self.w }
    pub fn b(&self) -> f32 { self.y + self.h }
    pub fn cx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn cy(&self) -> f32 { self.y + self.h / 2.0 }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.r() && y >= self.y && y < self.b() }
    pub fn grow(&self, d: f32) -> Rc4 { rc(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d) }
    fn f(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.r(), bottom: self.b() } }
}
fn v2(x: f32, y: f32) -> Vector2 { Vector2 { x, y } }

pub fn mscale(sx: f32, sy: f32, cx: f32, cy: f32) -> Matrix3x2 { Matrix3x2 { m11: sx, m12: 0.0, m21: 0.0, m22: sy, m31: cx - cx * sx, m32: cy - cy * sy } }
pub fn mmove(x: f32, y: f32) -> Matrix3x2 { Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: x, m32: y } }
pub fn mmul(a: Matrix3x2, b: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        m11: a.m11 * b.m11 + a.m12 * b.m21, m12: a.m11 * b.m12 + a.m12 * b.m22,
        m21: a.m21 * b.m11 + a.m22 * b.m21, m22: a.m21 * b.m12 + a.m22 * b.m22,
        m31: a.m31 * b.m11 + a.m32 * b.m21 + b.m31, m32: a.m31 * b.m12 + a.m32 * b.m22 + b.m32,
    }
}

/// A picture (icon, cover art): premultiplied BGRA pixels + lazily created GPU bitmap.
pub struct Img { pub w: u32, pub h: u32, px: RefCell<Vec<u8>>, bmp: RefCell<Option<ID2D1Bitmap1>>, pub avg: Col }
pub type Pic = Rc<Img>;
/// Raw pixels that may cross threads.
#[derive(Clone)]
pub struct Raw { pub w: u32, pub h: u32, pub px: Vec<u8> }
impl Raw {
    /// Three colours that stand for the picture: the main one, a second one and the most vivid one.
    pub fn palette(&self) -> [Col; 3] {
        const N: usize = 24; let mut b = [[0f32; 4]; N]; let mut all = [0f32; 4]; let mut best = (0.0f32, WHITE);
        for p in self.px.chunks_exact(4).step_by(5) {
            let c = Col { r: p[2] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[0] as f32 / 255.0, a: 1.0 }; let (hi, lo) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b)); let d = hi - lo;
            for (n, v) in [c.r, c.g, c.b, 1.0].into_iter().enumerate() { all[n] += v; } if d < 0.09 || hi < 0.12 { continue; }
            let h = if hi == c.r { ((c.g - c.b) / d).rem_euclid(6.0) } else if hi == c.g { (c.b - c.r) / d + 2.0 } else { (c.r - c.g) / d + 4.0 }; let i = (h / 6.0 * N as f32) as usize % N; let w = d * (0.4 + 0.6 * hi);
            b[i][0] += c.r * w; b[i][1] += c.g * w; b[i][2] += c.b * w; b[i][3] += w; let v = d * hi; if v > best.0 { best = (v, c); }
        }
        let col = |v: &[f32; 4]| Col { r: v[0] / v[3], g: v[1] / v[3], b: v[2] / v[3], a: 1.0 }; let sum: f32 = b.iter().map(|v| v[3]).sum(); let mean = if all[3] > 0.0 { col(&all) } else { WHITE };
        if sum < all[3] * 0.012 { return [mean, mean, mean]; } // black and white cover
        // neighbouring hues belong together
        let near = |i: usize| b[i][3] + 0.6 * (b[(i + 1) % N][3] + b[(i + N - 1) % N][3]); let top = |skip: Option<usize>| (0..N).filter(|i| skip.is_none_or(|s| { let d = (*i as i32 - s as i32).rem_euclid(N as i32); d.min(N as i32 - d) >= 3 })).max_by(|x, y| near(*x).total_cmp(&near(*y))).filter(|i| b[*i][3] > 0.0);
        let Some(a) = top(None) else { return [mean, mean, mean] }; let z = top(Some(a)).filter(|z| near(*z) > near(a) * 0.12); let c1 = col(&b[a]); let c2 = z.map_or(c1, |z| col(&b[z]));
        let vivid = if z.is_some() { let s = |c: Col| c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b); if s(c2) * 1.15 > s(c1) { c2 } else { c1 } } else { best.1 }; [c1, c2, vivid]
    }
}
impl Img {
    pub fn new(r: Raw) -> Pic {
        // average of the more colourful pixels: used to tint things with the cover art
        let (mut s, mut n) = ([0f32; 3], 0.001f32);
        for p in r.px.chunks_exact(4).step_by(7) {
            let (b, g, rr) = (p[0] as f32, p[1] as f32, p[2] as f32);
            let w = (rr.max(g).max(b) - rr.min(g).min(b)) / 255.0 + 0.03;
            s[0] += rr * w; s[1] += g * w; s[2] += b * w; n += w;
        }
        let avg = Col { r: s[0] / n / 255.0, g: s[1] / n / 255.0, b: s[2] / n / 255.0, a: 1.0 };
        Rc::new(Img { w: r.w, h: r.h, px: RefCell::new(r.px), bmp: RefCell::new(None), avg })
    }
    fn get(&self) -> Option<ID2D1Bitmap1> {
        let mut b = self.bmp.borrow_mut();
        if b.is_none() {
            let px = self.px.borrow();
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            *b = unsafe { g().dc.CreateBitmap(D2D_SIZE_U { width: self.w, height: self.h }, Some(px.as_ptr() as _), self.w * 4, &p).ok() };
            drop(px);
            if b.is_some() { *self.px.borrow_mut() = Vec::new(); } // the GPU copy is enough
        }
        b.clone()
    }
}
const PF: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

// ---------------------------------------------------------------- devices (one per process, UI thread only)
pub struct Gfx {
    d3d: ID3D11Device, dxgi: IDXGIFactory2, pub f: ID2D1Factory1, pub dc: ID2D1DeviceContext, dw: IDWriteFactory,
    comp: Compositor, ci: ICompositorInterop, _dq: DispatcherQueueController,
    solid: ID2D1SolidColorBrush, round: ID2D1StrokeStyle,
    fmts: RefCell<HashMap<(u8, u32, u32, u8, u8), IDWriteTextFormat>>, stops: RefCell<HashMap<Vec<u32>, ID2D1GradientStopCollection>>,
    widths: RefCell<HashMap<(String, u8, u32, u32), f32>>, ui_font: HSTRING, disp_font: HSTRING,
}
static mut GP: *const Gfx = std::ptr::null();
pub fn g() -> &'static Gfx { unsafe { &*GP } }

pub fn init() -> Result<()> {
    unsafe {
        let dq = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        let mut dev = None;
        let fl = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED;
        for t in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            if D3D11CreateDevice(None, t, HMODULE::default(), fl, None, D3D11_SDK_VERSION, Some(&mut dev), None, None).is_ok() { break; }
        }
        let d3d = dev.ok_or_else(|| Error::from(E_FAIL))?;
        let dxd: IDXGIDevice = d3d.cast()?;
        let dxgi: IDXGIFactory2 = dxd.GetAdapter()?.GetParent()?;
        let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dc = f.CreateDevice(&dxd)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let comp = Compositor::new()?;
        let ci: ICompositorInterop = comp.cast()?;
        let solid = dc.CreateSolidColorBrush(&WHITE.d2d(), None)?;
        let sp = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() };
        let f0: ID2D1Factory = f.cast()?;
        let round = f0.CreateStrokeStyle(&sp, None)?;
        let mut fonts = None;
        dw.GetSystemFontCollection(&mut fonts, false)?;
        let pick = |n: &HSTRING| {
            let (mut i, mut ok) = (0u32, BOOL(0));
            if let Some(c) = &fonts { let _ = c.FindFamilyName(n, &mut i, &mut ok); }
            if ok.as_bool() { n.clone() } else { HSTRING::from("Segoe UI") }
        };
        let (ui_font, disp_font) = (pick(&"Segoe UI Variable Text".into()), pick(&"Segoe UI Variable Display".into()));
        GP = Box::leak(Box::new(Gfx { d3d, dxgi, f, dc, dw, comp, ci, _dq: dq, solid, round, fmts: Default::default(), stops: Default::default(), widths: Default::default(), ui_font, disp_font }));
    }
    Ok(())
}

// ---------------------------------------------------------------- composition helper: a D2D shape as clip geometry
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct GeoSrc(ID2D1Geometry);
impl IGeometrySource2D_Impl for GeoSrc_Impl {}
impl IGeometrySource2DInterop_Impl for GeoSrc_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> { Ok(self.0.clone()) }
    fn TryGetGeometryUsingFactory(&self, _f: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> { Err(E_NOTIMPL.into()) }
}

// ---------------------------------------------------------------- windows
pub const CLS: PCWSTR = w!("MistralShellWindow");
pub struct Win {
    pub hwnd: HWND, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub scale: f32,
    swap: IDXGISwapChain1, tgt: RefCell<Option<ID2D1Bitmap1>>, _dt: DesktopWindowTarget, root: ContainerVisual, glass: SpriteVisual, content: SpriteVisual,
    path: CompositionPathGeometry, rr: CompositionRoundedRectangleGeometry, clip: CompositionGeometricClip, clip_is_path: Cell<u8>, pub shown: Cell<bool>, rgn: Cell<[i32; 4]>, rgx: RefCell<Vec<[i32; 4]>>,
}
pub struct WinOpts { pub activate: bool, pub topmost: bool, pub taskbar: bool, pub visual_top: bool }
impl Default for WinOpts { fn default() -> Self { WinOpts { activate: false, topmost: true, taskbar: false, visual_top: true } } }

impl Win {
    pub fn new(title: &str, x: i32, y: i32, w: i32, h: i32, scale: f32, o: WinOpts) -> Result<Win> {
        unsafe {
            let mut ex = WS_EX_NOREDIRECTIONBITMAP;
            if o.topmost { ex |= WS_EX_TOPMOST; }
            ex |= if o.taskbar { WS_EX_APPWINDOW } else { WS_EX_TOOLWINDOW };
            if !o.activate { ex |= WS_EX_NOACTIVATE; }
            let (w, h) = (w.max(8), h.max(8));
            let hwnd = CreateWindowExW(ex, CLS, &HSTRING::from(title), WS_POPUP, x, y, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let gx = g();
            let sd = DXGI_SWAP_CHAIN_DESC1 {
                Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
            };
            let swap = gx.dxgi.CreateSwapChainForComposition(&gx.d3d, &sd, None)?;
            let di: ICompositorDesktopInterop = gx.comp.cast()?;
            let dt = di.CreateDesktopWindowTarget(hwnd, o.visual_top)?;
            let root = gx.comp.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(v2(1.0, 1.0))?;
            dt.SetRoot(&root)?;
            let glass = gx.comp.CreateSpriteVisual()?;
            glass.SetRelativeSizeAdjustment(v2(1.0, 1.0))?;
            glass.SetBrush(&gx.comp.CreateHostBackdropBrush()?)?;
            glass.SetOpacity(0.0)?;
            let content = gx.comp.CreateSpriteVisual()?;
            content.SetRelativeSizeAdjustment(v2(1.0, 1.0))?;
            let sf = gx.ci.CreateCompositionSurfaceForSwapChain(&swap)?;
            let sb = gx.comp.CreateSurfaceBrushWithSurface(&sf)?;
            sb.SetStretch(CompositionStretch::None)?;
            sb.SetHorizontalAlignmentRatio(0.0)?; sb.SetVerticalAlignmentRatio(0.0)?;
            content.SetBrush(&sb)?;
            let ch = root.Children()?;
            ch.InsertAtBottom(&glass)?; ch.InsertAtTop(&content)?;
            let path = gx.comp.CreatePathGeometry()?;
            let rr = gx.comp.CreateRoundedRectangleGeometry()?;
            let clip = gx.comp.CreateGeometricClip()?;
            glass.SetClip(&clip)?;
            Ok(Win { hwnd, x, y, w, h, scale, swap, tgt: RefCell::new(None), _dt: dt, root, glass, content, path, rr, clip, clip_is_path: Cell::new(0), shown: Cell::new(false), rgx: RefCell::new(vec![]), rgn: Cell::new([-1; 4]) })
        }
    }
    pub fn dw(&self) -> f32 { self.w as f32 / self.scale }
    pub fn dh(&self) -> f32 { self.h as f32 / self.scale }
    pub fn show(&self, activate: bool) {
        self.shown.set(true);
        unsafe { let _ = ShowWindow(self.hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE }); }
    }
    pub fn hide(&self) { self.shown.set(false); unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } }
    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (w, h) = (w.max(8), h.max(8));
        if (x, y, w, h) == (self.x, self.y, self.w, self.h) { return; }
        if (w, h) != (self.w, self.h) {
            *self.tgt.borrow_mut() = None;
            unsafe { g().dc.SetTarget(None); let _ = self.swap.ResizeBuffers(0, w as u32, h as u32, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)); }
        }
        (self.x, self.y, self.w, self.h) = (x, y, w, h);
        unsafe { let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER); }
    }
    pub fn opacity(&self, a: f32) { let _ = self.root.SetOpacity(a.clamp(0.0, 1.0)); }
    /// Blurred backdrop as a rounded rectangle (DIP), already transformed by the caller.
    pub fn glass_rect(&self, r: Rc4, rad: f32, op: f32) {
        let s = self.scale;
        if self.clip_is_path.get() != 1 { let _ = self.clip.SetGeometry(&self.rr); self.clip_is_path.set(1); }
        let _ = self.rr.SetOffset(v2(r.x * s, r.y * s));
        let _ = self.rr.SetSize(v2(r.w.max(1.0) * s, r.h.max(1.0) * s));
        let _ = self.rr.SetCornerRadius(v2(rad * s, rad * s));
        let _ = self.glass.SetOpacity(op);
    }
    /// Blurred backdrop in any shape (DIP geometry).
    pub fn glass_path(&self, geo: &ID2D1PathGeometry, op: f32) {
        unsafe {
            let s = self.scale;
            let base: ID2D1Geometry = geo.cast().unwrap();
            let f0: ID2D1Factory = g().f.cast().unwrap();
            let Ok(t) = f0.CreateTransformedGeometry(&base, &mscale(s, s, 0.0, 0.0)) else { return };
            let src: IGeometrySource2D = GeoSrc(t.cast().unwrap()).into();
            if let Ok(p) = CompositionPath::Create(&src) { let _ = self.path.SetPath(&p); }
            if self.clip_is_path.get() != 2 { let _ = self.clip.SetGeometry(&self.path); self.clip_is_path.set(2); }
            let _ = self.glass.SetOpacity(op);
        }
    }
    /// Only this part of the window reacts to the mouse (DIP); everything else is click-through.
    pub fn hit_area(&self, r: Rc4) { self.hit_areas(r, &[]); }
    pub fn hit_areas(&self, r: Rc4, more: &[Rc4]) {
        use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, RGN_OR};
        let s = self.scale;
        let q = |r: Rc4| [((r.x * s) as i32 / 8) * 8 - 8, ((r.y * s) as i32 / 8) * 8 - 8, ((r.r() * s) as i32 / 8 + 2) * 8, ((r.b() * s) as i32 / 8 + 2) * 8];
        let k = q(r); let x: Vec<[i32; 4]> = more.iter().map(|r| q(*r)).collect();
        if k == self.rgn.get() && x == *self.rgx.borrow() { return; }
        self.rgn.set(k);
        unsafe {
            let h = CreateRectRgn(k[0], k[1], k[2], k[3]);
            for e in &x { let o = CreateRectRgn(e[0], e[1], e[2], e[3]); CombineRgn(Some(h), Some(h), Some(o), RGN_OR); let _ = DeleteObject(o.into()); }
            *self.rgx.borrow_mut() = x;
            let _ = windows::Win32::Graphics::Gdi::SetWindowRgn(self.hwnd, Some(h), false);
        }
    }
    pub fn draw(&self, f: impl FnOnce(&Cv)) {
        unsafe {
            let gx = g();
            if self.tgt.borrow().is_none() {
                let Ok(sf) = self.swap.GetBuffer::<IDXGISurface>(0) else { return };
                let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
                *self.tgt.borrow_mut() = gx.dc.CreateBitmapFromDxgiSurface(&sf, Some(&p)).ok();
            }
            let t = self.tgt.borrow().clone();
            let Some(t) = t else { return };
            gx.dc.SetTarget(&t);
            gx.dc.BeginDraw();
            let base = mscale(self.scale, self.scale, 0.0, 0.0);
            gx.dc.SetTransform(&base);
            gx.dc.Clear(Some(&D2D1_COLOR_F::default()));
            f(&Cv { m: RefCell::new(vec![base]), scale: self.scale });
            let r1 = gx.dc.EndDraw(None, None);
            gx.dc.SetTarget(None);
            let r2 = self.swap.Present(0, DXGI_PRESENT(0));
            for e in [r1.err(), r2.ok().err()].into_iter().flatten() {
                // device removed / hung / reset, or "recreate target" → start over; anything else is our own drawing bug
                if matches!(e.code().0 as u32, 0x887A0005 | 0x887A0006 | 0x887A0007 | 0x8899000C) { DEVICE_LOST.with(|d| d.set(true)); }
                else { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 5 { crate::base::log(&format!("draw: {e}")); } }
            }
        }
    }
}
thread_local! { pub static DEVICE_LOST: Cell<bool> = const { Cell::new(false) }; }
impl Drop for Win { fn drop(&mut self) { let _ = self.content.SetBrush(None); unsafe { let _ = DestroyWindow(self.hwnd); } } }

// ---------------------------------------------------------------- canvas
#[derive(Clone, Copy, PartialEq)]
pub enum Al { L, C, R }
#[derive(Clone, Copy)]
pub struct Ts { pub fam: u8, pub sz: f32, pub wt: u32, pub al: Al, pub wrap: bool }
pub const fn ts(sz: f32) -> Ts { Ts { fam: 0, sz, wt: 400, al: Al::L, wrap: false } }
impl Ts {
    pub const fn semi(self) -> Ts { Ts { wt: 600, ..self } }
    pub const fn bold(self) -> Ts { Ts { wt: 700, ..self } }
    pub const fn disp(self) -> Ts { Ts { fam: 1, ..self } }
    pub const fn c(self) -> Ts { Ts { al: Al::C, ..self } }
    pub const fn r(self) -> Ts { Ts { al: Al::R, ..self } }
    pub const fn wrap(self) -> Ts { Ts { wrap: true, ..self } }
}
fn fmt(t: Ts) -> Option<IDWriteTextFormat> {
    let gx = g();
    let key = (t.fam, (t.sz * 10.0) as u32, t.wt, t.al as u8, t.wrap as u8);
    if let Some(f) = gx.fmts.borrow().get(&key) { return Some(f.clone()); }
    unsafe {
        let icon = HSTRING::from("Segoe Fluent Icons"); let emoji = HSTRING::from("Segoe UI Emoji");
        let fam = match t.fam { 1 => &gx.disp_font, 2 => &icon, 3 => &emoji, _ => &gx.ui_font };
        let f = gx.dw.CreateTextFormat(fam, None, DWRITE_FONT_WEIGHT(t.wt as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, t.sz, w!("")).ok()?;
        let _ = f.SetTextAlignment(match t.al { Al::L => DWRITE_TEXT_ALIGNMENT_LEADING, Al::C => DWRITE_TEXT_ALIGNMENT_CENTER, Al::R => DWRITE_TEXT_ALIGNMENT_TRAILING });
        let _ = f.SetParagraphAlignment(if t.wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER });
        if t.fam < 2 {
            let _ = f.SetWordWrapping(if t.wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if let Ok(e) = gx.dw.CreateEllipsisTrimmingSign(&f) { let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &e); }
        } else { let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP); }
        gx.fmts.borrow_mut().insert(key, f.clone());
        Some(f)
    }
}
/// Text size: width of one line, or height when wrapped into `maxw`.
pub fn measure(s: &str, t: Ts, maxw: f32) -> (f32, f32) {
    let Some(f) = fmt(t) else { return (0.0, 0.0) };
    unsafe {
        let ws: Vec<u16> = s.encode_utf16().collect();
        let Ok(l) = g().dw.CreateTextLayout(&ws, &f, maxw, 10000.0) else { return (0.0, 0.0) };
        let mut m = DWRITE_TEXT_METRICS::default();
        let _ = l.GetMetrics(&mut m);
        (m.widthIncludingTrailingWhitespace, m.height)
    }
}
pub fn text_w(s: &str, t: Ts) -> f32 {
    let gx = g(); let k = (s.to_string(), t.fam, (t.sz * 10.0) as u32, t.wt);
    if let Some(w) = gx.widths.borrow().get(&k) { return *w; }
    let w = measure(s, t, 10000.0).0;
    let mut c = gx.widths.borrow_mut(); if c.len() > 1500 { c.clear(); } c.insert(k, w); w
}

/// A shape to fill: rounded rectangle or any path.
#[derive(Clone, Copy)]
pub enum Sh<'a> { Rr(Rc4, f32), Path(&'a ID2D1PathGeometry) }
pub struct Cv { m: RefCell<Vec<Matrix3x2>>, pub scale: f32 }
impl Cv {
    fn br(&self, c: Col) -> &'static ID2D1SolidColorBrush { let b = &g().solid; unsafe { b.SetColor(&c.d2d()) }; b }
    fn grad(&self, x0: f32, y0: f32, x1: f32, y1: f32, st: &[(f32, Col)]) -> Option<ID2D1LinearGradientBrush> {
        let gx = g();
        let key: Vec<u32> = st.iter().flat_map(|(p, c)| [(p * 1000.0) as u32, c.key()]).collect();
        let mut cache = gx.stops.borrow_mut();
        if cache.len() > 400 { cache.clear(); }
        unsafe {
            if !cache.contains_key(&key) {
                let v: Vec<D2D1_GRADIENT_STOP> = st.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: c.d2d() }).collect();
                let rt: &ID2D1RenderTarget = &gx.dc;
                cache.insert(key.clone(), rt.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?);
            }
            gx.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(x0, y0), endPoint: v2(x1, y1) }, None, &cache[&key]).ok()
        }
    }
    pub fn push(&self, m: Matrix3x2) { let n = mmul(m, *self.m.borrow().last().unwrap()); unsafe { g().dc.SetTransform(&n) }; self.m.borrow_mut().push(n); }
    pub fn pop(&self) { let mut v = self.m.borrow_mut(); v.pop(); unsafe { g().dc.SetTransform(v.last().unwrap()) } }
    pub fn clip(&self, r: Rc4) { unsafe { g().dc.PushAxisAlignedClip(&r.f(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) } }
    pub fn unclip(&self) { unsafe { g().dc.PopAxisAlignedClip() } }
    /// Group opacity (fades a whole block at once).
    pub fn layer(&self, op: f32) {
        let p = D2D1_LAYER_PARAMETERS1 { contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 }, maskTransform: mmove(0.0, 0.0), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, opacity: op.clamp(0.0, 1.0), ..Default::default() };
        unsafe { g().dc.PushLayer(&p, None) }
    }
    pub fn unlayer(&self) { unsafe { g().dc.PopLayer() } }
    pub fn rr(&self, r: Rc4, rad: f32, c: Col) {
        if c.a <= 0.002 || r.w <= 0.0 || r.h <= 0.0 { return; }
        let q = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        unsafe { g().dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, self.br(c)) }
    }
    pub fn rr_grad(&self, r: Rc4, rad: f32, st: &[(f32, Col)], horiz: bool) {
        let q = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        let b = if horiz { self.grad(r.x, 0.0, r.r(), 0.0, st) } else { self.grad(0.0, r.y, 0.0, r.b(), st) };
        if let Some(b) = b { unsafe { g().dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, &b) } }
    }
    pub fn rr_diag(&self, r: Rc4, rad: f32, a: Col, z: Col) {
        let q = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        if let Some(b) = self.grad(r.x, r.y, r.r(), r.b(), &[(0.0, a), (1.0, z)]) { unsafe { g().dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, &b) } }
    }
    pub fn stroke(&self, r: Rc4, rad: f32, c: Col, w: f32) {
        if c.a <= 0.002 { return; }
        let r = r.grow(-w / 2.0); let q = (rad - w / 2.0).min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        unsafe { g().dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, self.br(c), w, None) }
    }
    pub fn stroke_grad(&self, r: Rc4, rad: f32, st: &[(f32, Col)], w: f32) {
        let r = r.grow(-w / 2.0); let q = (rad - w / 2.0).min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        if let Some(b) = self.grad(0.0, r.y, 0.0, r.b(), st) { unsafe { g().dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, &b, w, None) } }
    }
    pub fn circle(&self, x: f32, y: f32, r: f32, c: Col) { unsafe { g().dc.FillEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: r, radiusY: r }, self.br(c)) } }
    pub fn ring(&self, x: f32, y: f32, r: f32, c: Col, w: f32) { unsafe { g().dc.DrawEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: r, radiusY: r }, self.br(c), w, None) } }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: Col, w: f32) { unsafe { g().dc.DrawLine(v2(x0, y0), v2(x1, y1), self.br(c), w, &g().round) } }
    /// Part of a circle, clockwise from the top (progress rings).
    pub fn arc(&self, x: f32, y: f32, r: f32, frac: f32, c: Col, w: f32) {
        let fr = frac.clamp(0.0, 1.0);
        if fr > 0.995 { return self.ring(x, y, r, c, w); }
        if fr < 0.004 { return; }
        let n = (40.0 * fr).ceil().max(2.0) as usize;
        let pts: Vec<(f32, f32)> = (0..=n).map(|i| { let a = fr * std::f32::consts::TAU * i as f32 / n as f32; (x + r * a.sin(), y - r * a.cos()) }).collect();
        if let Some(p) = path(&pts, false) { unsafe { g().dc.DrawGeometry(&p, self.br(c), w, &g().round) } }
    }
    pub fn fill_path(&self, p: &ID2D1PathGeometry, y0: f32, y1: f32, st: &[(f32, Col)]) { if let Some(b) = self.grad(0.0, y0, 0.0, y1, st) { unsafe { g().dc.FillGeometry(p, &b, None) } } }
    pub fn stroke_path(&self, p: &ID2D1PathGeometry, y0: f32, y1: f32, st: &[(f32, Col)], w: f32) { if let Some(b) = self.grad(0.0, y0, 0.0, y1, st) { unsafe { g().dc.DrawGeometry(p, &b, w, None) } } }
    /// Soft drop shadow around (not under) a rounded rectangle.
    pub fn shadow(&self, r: Rc4, rad: f32, size: f32, dy: f32, a: f32, punch: Option<&ID2D1PathGeometry>) {
        let n = 14;
        for i in 0..n {
            let t = 1.0 - i as f32 / n as f32;
            let d = size * t;
            self.rr(rc(r.x - d, r.y - d + dy, r.w + 2.0 * d, r.h + 2.0 * d), rad + d, rgba(0, 0, 0, a / n as f32 * (1.6 - t)));
        }
        unsafe {
            let dc = &g().dc;
            dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            let b = self.br(Col::default());
            match punch {
                Some(p) => dc.FillGeometry(p, b, None),
                None => { let q = rad.min(r.w / 2.0).min(r.h / 2.0); dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, b) }
            }
            dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
    }
    pub fn text(&self, s: &str, r: Rc4, t: Ts, c: Col) {
        if s.is_empty() || c.a <= 0.002 { return; }
        let Some(f) = fmt(t) else { return };
        let ws: Vec<u16> = s.encode_utf16().collect();
        let o = if t.wrap { D2D1_DRAW_TEXT_OPTIONS_CLIP } else { D2D1_DRAW_TEXT_OPTIONS_NONE } | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        unsafe { g().dc.DrawText(&ws, &f, &r.f(), self.br(c), o, DWRITE_MEASURING_MODE_NATURAL) }
    }
    /// Icon-font glyph centred on a point.
    pub fn glyph(&self, s: &str, cx: f32, cy: f32, sz: f32, c: Col) { self.text(s, rc(cx - 40.0, cy - 40.0, 80.0, 80.0), Ts { fam: 2, sz, wt: 400, al: Al::C, wrap: false }, c) }
    pub fn emoji(&self, s: &str, cx: f32, cy: f32, sz: f32, c: Col) { self.text(s, rc(cx - 60.0, cy - 60.0, 120.0, 120.0), Ts { fam: 3, sz, wt: 400, al: Al::C, wrap: false }, c) }
    /// The best filter needs huge buffers when something is almost scaled away, so tiny pictures use the simple one.
    fn im(&self, p: &Pic, r: Rc4) -> Option<D2D1_INTERPOLATION_MODE> { let m = *self.m.borrow().last()?; let k = (r.w * m.m11.abs()).min(r.h * m.m22.abs()) / p.w.max(p.h).max(1) as f32; if k < 0.01 { None } else if k < 0.25 { Some(D2D1_INTERPOLATION_MODE_LINEAR) } else { Some(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC) } }
    pub fn img(&self, p: &Pic, r: Rc4, op: f32) {
        let Some(im) = self.im(p, r) else { return };
        if let Some(b) = p.get() { unsafe { g().dc.DrawBitmap(&b, Some(&r.f()), op.clamp(0.0, 1.0), im, None, None) } }
    }
    /// Coarse BGRA pixels stretched smoothly over `r` (one pixel = `st` DIP), cut to a shape.
    pub fn field(&self, px: &[u8], w: u32, h: u32, r: Rc4, st: f32, sh: Sh, op: f32) {
        unsafe {
            let p = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, ..Default::default() }; let Ok(b) = g().dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &p) else { return };
            let ip = D2D1_IMAGE_BRUSH_PROPERTIES { sourceRectangle: D2D_RECT_F { left: 0.0, top: 0.0, right: w as f32, bottom: h as f32 }, extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_CUBIC };
            let bp = D2D1_BRUSH_PROPERTIES { opacity: op.clamp(0.0, 1.0), transform: Matrix3x2 { m11: st, m12: 0.0, m21: 0.0, m22: st, m31: r.x - st / 2.0, m32: r.y - st / 2.0 } };
            let Ok(br) = g().dc.CreateImageBrush(&b, &ip, Some(&bp)) else { return };
            match sh { Sh::Rr(r, q) => { let q = q.min(r.w / 2.0).min(r.h / 2.0).max(0.0); g().dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, &br) } Sh::Path(p) => g().dc.FillGeometry(p, &br, None) }
        }
    }
    /// Picture cropped to fill a rounded rectangle.
    pub fn img_round(&self, p: &Pic, r: Rc4, rad: f32, op: f32) {
        let (Some(im), Some(b)) = (self.im(p, r), p.get()) else { return };
        unsafe {
            let k = (r.w / p.w as f32).max(r.h / p.h as f32);
            let m = Matrix3x2 { m11: k, m12: 0.0, m21: 0.0, m22: k, m31: r.cx() - p.w as f32 * k / 2.0, m32: r.cy() - p.h as f32 * k / 2.0 };
            let ip = D2D1_IMAGE_BRUSH_PROPERTIES { sourceRectangle: D2D_RECT_F { left: 0.0, top: 0.0, right: p.w as f32, bottom: p.h as f32 }, extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: im };
            let bp = D2D1_BRUSH_PROPERTIES { opacity: op.clamp(0.0, 1.0), transform: m };
            if let Ok(br) = g().dc.CreateImageBrush(&b, &ip, Some(&bp)) {
                let q = rad.min(r.w / 2.0);
                g().dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.f(), radiusX: q, radiusY: q }, &br);
            }
        }
    }
}
pub fn path(pts: &[(f32, f32)], closed: bool) -> Option<ID2D1PathGeometry> {
    unsafe {
        let f0: ID2D1Factory = g().f.cast().ok()?;
        let p = f0.CreatePathGeometry().ok()?;
        let s = p.Open().ok()?;
        s.BeginFigure(v2(pts[0].0, pts[0].1), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
        let v: Vec<Vector2> = pts[1..].iter().map(|p| v2(p.0, p.1)).collect();
        s.AddLines(&v);
        s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
        s.Close().ok()?;
        Some(p)
    }
}
#[allow(dead_code)] fn _v3() -> Vector3 { Vector3::default() }

// ---------------------------------------------------------------- text editing helpers
fn layout(s: &[u16], t: Ts, w: f32) -> Option<IDWriteTextLayout> { unsafe { g().dw.CreateTextLayout(s, &fmt(t)?, w, 10000.0).ok() } }
/// Caret position (x, y, height) before the n-th UTF-16 unit.
pub fn caret_at(s: &[u16], t: Ts, w: f32, n: usize) -> (f32, f32, f32) {
    let t = Ts { wrap: true, ..t };
    let Some(l) = layout(s, t, w) else { return (0.0, 0.0, t.sz * 1.3) };
    let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
    unsafe { let _ = l.HitTestTextPosition(n as u32, false, &mut x, &mut y, &mut m); }
    (x, y, m.height)
}
pub fn pos_at(s: &[u16], t: Ts, w: f32, x: f32, y: f32) -> usize {
    let t = Ts { wrap: true, ..t };
    let Some(l) = layout(s, t, w) else { return 0 };
    let (mut tr, mut ins, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
    unsafe { let _ = l.HitTestPoint(x, y, &mut tr, &mut ins, &mut m); }
    m.textPosition as usize + if tr.as_bool() { m.length as usize } else { 0 }
}
