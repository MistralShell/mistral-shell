//! Small panels of icons that grow out of the dock: folders with apps and the shelf where files wait to be dragged somewhere else.
use std::sync::atomic::{AtomicBool, Ordering};
use crate::base::*;
use crate::dock::K;
use crate::gfx::*;
use crate::panels::{scroll, sspring};
use crate::sys::*;
use crate::ui::*;
use crate::App;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Of { Folder(u32), Shelf }
struct Cell { name: String, icon: String, run: bool }
pub struct Grid { pub pop: Popup, pub of: Of, name: String, cells: Vec<Cell>, scr: Spring }
const CW: f32 = 92.0; const CH: f32 = 92.0; const HEAD: f32 = 50.0;
pub fn base(p: &str) -> String { std::path::Path::new(p).file_name().map_or(p.into(), |s| s.to_string_lossy().into()) }
pub fn thumb(p: &str) -> String { let e = p.rsplit('.').next().unwrap_or("").to_lowercase(); if ["png", "jpg", "jpeg", "gif", "webp", "bmp", "mp4", "mov", "mkv", "avif", "heic"].contains(&e.as_str()) { format!("thumb:{p}|{p}") } else { p.into() } }

impl App {
    pub fn open_grid(&mut self, of: Of) {
        self.preview_hide(); if let Some(g) = &mut self.grid { if !g.pop.closing { g.pop.close(); if g.of == of { return; } } } if self.shut.is_some_and(|c| c.1 == of && c.0.elapsed().as_millis() < 300) { return; }
        let (name, cells) = self.grid_cells(of); if cells.is_empty() { return; } let Some((x, y)) = self.grid_at(of) else { return }; let s = self.dock.scale(); let bottom = y - (12.0 * s) as i32;
        let cols = cells.len().clamp(3, 5) as f32; let rows = (cells.len() as f32 / cols).ceil().min(4.0); let (w, h) = (cols * CW + 24.0, rows * CH + HEAD + 12.0); let m = mon_at(x, y); let px = (x - (w * s / 2.0) as i32).clamp(m.full.left + 10, m.full.right - (w * s) as i32 - 10);
        let Some(mut pop) = Popup::new("Mistral Shell Folder", w, h, px, bottom - (h * s) as i32, s, ((x - px) as f32 / s / w).clamp(0.0, 1.0), 1.0, WinOpts { activate: true, ..Default::default() }) else { return }; pop.rad = rad(22.0); pop.attach((x - px) as f32 / s, 12.0, true); pop.win.show(true); activate(pop.h());
        self.grid = Some(Grid { pop, of, name, cells, scr: sspring() });
    }
    fn grid_at(&self, of: Of) -> Option<(i32, i32)> { match of { Of::Folder(u) => self.dock.idx(u).map(|_| self.dock.anchor_of(u)), Of::Shelf => Some(self.dock.anchor(K::Shelf)) } }
    fn grid_cells(&self, of: Of) -> (String, Vec<Cell>) {
        match of {
            Of::Folder(u) => { let Some(i) = self.dock.idx(u) else { return Default::default() }; let it = &self.dock.items[i]; (it.name.clone(), it.kids.iter().map(|k| Cell { name: k.name.clone(), icon: k.icon.clone(), run: !k.wins.is_empty() }).collect()) }
            Of::Shelf => (t("sh.title").into(), cfg().shelf.iter().map(|p| Cell { name: base(p), icon: thumb(p), run: false }).collect()),
        }
    }
    /// Contents changed: show the new ones or close when nothing is left.
    pub fn grid_refresh(&mut self) { let Some(of) = self.grid.as_ref().filter(|g| !g.pop.closing).map(|g| g.of) else { return }; let (n, c) = self.grid_cells(of); let g = self.grid.as_mut().unwrap(); if c.is_empty() { g.pop.close(); } else { g.name = n; g.cells = c; g.pop.dirty = true; } }
    fn grid_click(&mut self, of: Of, i: usize) {
        match of { Of::Folder(u) => self.dock.kid_open(u, i), Of::Shelf => if let Some(p) = cfg().shelf.get(i) { open(p, None); } }
        if let Some(g) = &mut self.grid { g.pop.close(); }
    }
    fn grid_menu(&mut self, of: Of, i: usize) {
        let mut v = vec![];
        match of {
            Of::Folder(u) => { v.push(mi(t("menu.open"), "\u{E8A7}", move |a| a.grid_click(of, i))); v.push(mi(t("f.out"), "\u{E8A0}", move |a| a.folder_out(u, i, true))); v.push(Mi::Sep); v.push(danger(mi(t("menu.unpin"), "\u{E77A}", move |a| a.folder_out(u, i, false)))); }
            Of::Shelf => { let Some(p) = cfg().shelf.get(i).cloned() else { return }; let q = p.clone(); v.push(Mi::Head(base(&p))); v.push(Mi::Sep); v.push(mi(t("menu.open"), "\u{E8A7}", move |a| a.grid_click(of, i))); v.push(mi(t("sh.where"), "\u{E838}", move |_| open("explorer.exe", Some(&format!("/select,\"{q}\""))))); v.push(Mi::Sep); v.push(danger(mi(t("sh.remove"), "\u{E711}", move |a| a.shelf_remove(&[p])))); }
        }
        let (x, y) = cursor(); self.menu = Menu::new(v, x, y);
    }
    pub fn folder_menu(&mut self, u: u32) {
        let Some(i) = self.dock.idx(u) else { return }; let name = self.dock.items[i].name.clone();
        let v = if self.dock.items[i].kind == K::Shelf { vec![Mi::Head(t("sh.title").into()), Mi::Sep, mi(t("menu.open"), "\u{E8A7}", |a| a.open_grid(Of::Shelf)), Mi::Sep, danger(mi(t("sh.clear"), "\u{E74D}", |a| { let l = cfg().shelf.clone(); a.shelf_remove(&l) }))] }
            else { vec![Mi::Head(name), Mi::Sep, mi(t("menu.open"), "\u{E8A7}", move |a| a.open_grid(Of::Folder(u))), mi(t("p.rename"), "\u{E70F}", move |a| a.folder_rename(u)), Mi::Sep, mi(t("f.split"), "\u{E8A9}", move |a| a.folder_split(u))] };
        let (x, y) = cursor(); self.menu = Menu::new(v, x, y);
    }
    fn folder_rename(&mut self, u: u32) { let Some(i) = self.dock.idx(u) else { return }; let n = self.dock.items[i].name.clone(); self.ask(t("f.name"), &n, false, Box::new(move |a, s| { let s = s.trim().to_string(); if !s.is_empty() { a.dock.folder_set(u, |p| p.name = Some(s)); a.grid_refresh(); } })); }
    fn folder_split(&mut self, u: u32) { if let Some(g) = &mut self.grid { g.pop.close(); } self.dock.folder_out(u, None, true); self.tracker.poke(); }
    fn folder_out(&mut self, u: u32, i: usize, keep: bool) { if let Some(g) = &mut self.grid { g.pop.close(); } self.dock.folder_out(u, Some(i), keep); self.tracker.poke(); }

    // ---------------- the shelf
    pub fn shelf_add(&mut self, v: Vec<String>) { let l = &mut cfg().shelf; for p in v { if l.len() < 60 && !l.iter().any(|x| x.eq_ignore_ascii_case(&p)) { l.push(p); } } cfg().save(); self.dock.shelf_sync(false); self.dock.shelf_hop(); if let Some(p) = &mut self.pill { p.offer(false); } self.grid_refresh(); }
    pub fn shelf_remove(&mut self, v: &[String]) { cfg().shelf.retain(|p| !v.contains(p)); cfg().save(); self.dock.shelf_sync(false); if let Some(p) = &mut self.pill { p.dirty = true; } self.grid_refresh(); }
    /// Hand files over to whatever is under the mouse when the button is let go. The drag has its own thread: the program that takes the files may think for a minute and the dock must not wait for it.
    pub fn drag_out(&mut self, files: Vec<String>) {
        if TEST_CURSOR.load(Ordering::Relaxed) != 0 { log(&format!("drag out: {}", files.iter().map(|f| base(f)).collect::<Vec<_>>().join(", "))); }
        self.grid = None; self.preview_hide(); if DRAGGING.load(Ordering::Relaxed) || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0 { return; } // already released: Windows would drop at once
        let files: Vec<String> = files.into_iter().filter(|f| std::path::Path::new(f).exists()).collect(); if files.is_empty() { return; }
        DRAGGING.store(true, Ordering::Relaxed); let ui = unsafe { let _ = ReleaseCapture(); windows::Win32::System::Threading::GetCurrentThreadId() };
        std::thread::spawn(move || unsafe {
            use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId}; let me = GetCurrentThreadId();
            let ole = OleInitialize(None).is_ok(); let _ = AttachThreadInput(me, ui, true); // the button went down on the UI thread; shared input lets this one see the mouse
            // only copies leave: the original stays in its folder and the entry stays here until it is taken off
            let r = data(&files).and_then(|d| SHDoDragDrop(None, &d, None::<&IDropSource>, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0)));
            let _ = AttachThreadInput(me, ui, false); if ole { OleUninitialize(); }
            if cfg!(debug_assertions) || r.is_err() { log(&format!("drag: {r:?}")); } DRAGGING.store(false, Ordering::Relaxed); on_ui(|a| if let Some(p) = &mut a.pill { p.dirty = true; });
        });
        let h = hi(self.dock.win.hwnd); self.dock.input(&Ev::Lost(h)); self.dock.input(&Ev::Leave(h)); if let Some(p) = &mut self.pill { let h = hi(p.win.hwnd); p.input(&Ev::Lost(h)); p.input(&Ev::Leave(h)); }
    }
}
/// Our own files are on their way out.
pub static DRAGGING: AtomicBool = AtomicBool::new(false);
fn t_(k: &str) -> &'static str { crate::base::t(k) }
fn danger(mut m: Mi) -> Mi { if let Mi::Item { danger, .. } = &mut m { *danger = true; } m }
fn data(files: &[String]) -> Result<IDataObject> {
    unsafe {
        let ids: Vec<*mut Common::ITEMIDLIST> = files.iter().map(|f| ILCreateFromPathW(&HSTRING::from(f))).filter(|p| !p.is_null()).collect(); let c: Vec<*const Common::ITEMIDLIST> = ids.iter().map(|p| *p as *const _).collect();
        let r = SHCreateShellItemArrayFromIDLists(&c).and_then(|a| a.BindToHandler::<_, IDataObject>(None::<&IBindCtx>, &BHID_DataObject)); for p in ids { ILFree(Some(p)); } r
    }
}
impl Grid {
    pub fn frame(&mut self, dt: f64) -> bool {
        let Grid { pop, of, name, cells, scr } = self; let (w, h, of) = (pop.cw, pop.ch, *of); let (mut close, mut act) = (false, None); let cols = ((w - 24.0) / CW).round() as usize;
        let r = pop.frame(dt, |c, u| {
            let t = th(); if u.keys.contains(&VK_ESCAPE.0) { close = true; }
            c.text(name, rc(20.0, 10.0, w - 110.0, 34.0), ts(16.0).semi().disp(), t.text);
            if of == Of::Shelf {
                c.text(t_("sh.hint"), rc(20.0, 34.0, w - 100.0, 14.0), ts(10.0), t.faint);
                if icon_btn(c, u, id("gclr", 0), w - 30.0, 27.0, 32.0, "\u{E74D}", 14.0, t.sub) { later(|a| { let l = cfg().shelf.clone(); a.shelf_remove(&l) }); }
                let a = rc(w - 84.0, 11.0, 32.0, 32.0); let g = u.hit(id("gall", 0), a); if g.over { u.cursor(3); } squish(c, a, g.k(), || { c.rr(a, ri(16.0), t.ov(0.13 * g.hov)); c.glyph("\u{E7C2}", a.cx(), a.cy(), 15.0, t.sub); }); if g.held && (u.mx - u.grab.0).hypot(u.my - u.grab.1) > 6.0 { act = Some(usize::MAX); }
            } else if let Of::Folder(f) = of { if icon_btn(c, u, id("gren", 0), w - 30.0, 27.0, 32.0, "\u{E70F}", 14.0, t.sub) { later(move |a| a.folder_rename(f)); } }
            let area = rc(0.0, HEAD, w, h - HEAD - 6.0); c.clip(area); u.set_clip(Some(area)); let rows = cells.len().div_ceil(cols); let off = scroll(c, u, area, rows as f32 * CH + 4.0, scr);
            for (i, e) in cells.iter().enumerate() {
                let v = rc(12.0 + (i % cols) as f32 * CW + 2.0, area.y + (i / cols) as f32 * CH - off, CW - 4.0, CH - 4.0); if v.b() < area.y || v.y > area.b() { continue; } let xr = rc(v.r() - 22.0, v.y + 3.0, 19.0, 19.0); let xh = if of == Of::Shelf { u.hit(id("gx", i), xr) } else { Rs::default() }; let k = u.hit(id("gc", i), v);
                squish(c, v, k.k(), || { c.rr(v, ri(14.0), t.ov(0.09 * k.hov)); let z = 44.0 + 3.0 * k.hov; let b = rc(v.cx() - z / 2.0, v.y + 33.0 - z / 2.0, z, z); if let Some(p) = icon(&e.icon, 96) { let (iw, ih) = (p.w as f32, p.h as f32); let q = z / iw.max(ih).max(1.0); c.img(&p, rc(b.cx() - iw * q / 2.0, b.cy() - ih * q / 2.0, iw * q, ih * q), 1.0); } else { c.rr(b, ri(12.0), t.ov(0.07)); } if e.run { c.rr(rc(v.cx() - 3.0, v.y + 59.0, 6.0, 3.0), 1.5, t.accent); } c.text(&e.name, rc(v.x + 5.0, v.y + 64.0, v.w - 10.0, 18.0), ts(11.5).c(), t.text.a(0.92)); });
                // files start a real drag; an app pulled out of the panel goes back to the dock
                if of == Of::Shelf && k.hov > 0.05 { let x = xr; c.circle(x.cx(), x.cy(), 9.0, RED.a(k.hov * (0.65 + 0.35 * xh.hov))); c.glyph("\u{E8BB}", x.cx(), x.cy(), 7.5, WHITE.a(k.hov)); if xh.click { let p = cfg().shelf.get(i).cloned(); later(move |a| if let Some(p) = p { a.shelf_remove(&[p]) }); continue; } }
                let far = (u.mx - u.grab.0).hypot(u.my - u.grab.1) > 8.0; if k.held && u.held && far { match of { Of::Shelf => act = Some(i), Of::Folder(_) => { u.cursor(3); if u.my > h + 4.0 || u.my < -6.0 { act = Some(i); } } } }
                               if k.click && !far { later(move |a| a.grid_click(of, i)); } if k.rclick { later(move |a| a.grid_menu(of, i)); }
            }
            c.unclip(); u.set_clip(None);
        });
        if let Some(i) = act { match of { Of::Shelf => { let l = if i == usize::MAX { cfg().shelf.clone() } else { cfg().shelf.get(i).cloned().into_iter().collect() }; later(move |a| a.drag_out(l)); } Of::Folder(f) => later(move |a| a.folder_out(f, i, true)) } self.pop.close(); }
        if close { self.pop.close(); } r
    }
}

// ================================================================ files dropped on the dock
#[implement(IDropTarget)]
struct Target { pill: bool }
const HDROP_FMT: FORMATETC = FORMATETC { cfFormat: 15, ptd: std::ptr::null_mut(), dwAspect: 1, lindex: -1, tymed: 1 };
fn has_files(d: &Ref<IDataObject>) -> bool { d.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&HDROP_FMT) }.is_ok()) }
fn files(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&HDROP_FMT) else { return vec![] }; let h = HDROP(m.u.hGlobal.0); let n = DragQueryFileW(h, u32::MAX, None); let mut v = vec![];
        for i in 0..n { let l = DragQueryFileW(h, i, None) as usize; let mut b = vec![0u16; l + 1]; DragQueryFileW(h, i, Some(&mut b)); v.push(String::from_utf16_lossy(&b[..l])); } ReleaseStgMedium(&mut m); v
    }
}
/// The files stay where they are, so never answer "moved".
fn effect(p: *mut DROPEFFECT, ok: bool) { unsafe { let can = *p; *p = if !ok { DROPEFFECT_NONE } else if can.0 & DROPEFFECT_LINK.0 != 0 { DROPEFFECT_LINK } else if can.0 & DROPEFFECT_COPY.0 != 0 { DROPEFFECT_COPY } else { DROPEFFECT_NONE }; } }
thread_local! { static OK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let ok = has_files(&d); OK.with(|o| o.set(ok)); effect(e, ok); let p = self.pill; if ok { on_ui(move |a| if !p { a.dock.shelf_sync(true) } else if let Some(p) = &mut a.pill { p.offer(true) }); } Ok(()) }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> { effect(e, OK.with(|o| o.get())); Ok(()) }
    fn DragLeave(&self) -> Result<()> { let p = self.pill; on_ui(move |a| if !p { a.dock.shelf_sync(false) } else if let Some(p) = &mut a.pill { p.offer(false) }); Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> { let v = d.as_ref().map(files).unwrap_or_default(); effect(e, !v.is_empty()); on_ui(move |a| a.shelf_add(v)); Ok(()) }
}
pub fn accept(h: HWND, pill: bool) { let t: IDropTarget = Target { pill }.into(); if let Err(e) = unsafe { RegisterDragDrop(h, &t) } { log(&format!("drop target: {e}")); } }
pub fn refuse(h: HWND) { unsafe { let _ = RevokeDragDrop(h); } }
/// Tests: the same way in as a real drop, without a mouse.
pub fn fake_drop(f: Vec<String>) { let t: IDropTarget = Target { pill: true }.into(); let Ok(d) = data(&f) else { log("fake drop: no data"); return }; unsafe { let mut e = DROPEFFECT(7); let _ = t.DragEnter(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e); let r = t.Drop(&d, MODIFIERKEYS_FLAGS(0), POINTL::default(), &mut e); log(&format!("fake drop {r:?} effect {}", e.0)); } }
