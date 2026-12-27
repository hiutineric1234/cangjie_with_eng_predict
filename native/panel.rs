//! Non-activating, per-thread window. Rendering is local and double buffered.
//! A mode toast and the next candidate list reuse the same window.
use crate::{
    engine::{Engine, NO_TOOLS, OPAQUE, PAGE},
    lexicon,
    service::Session,
    setup,
    tools::Tool,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Registry::*,
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
};

const EXPIRE: usize = 0x43;
const READ_CLIPS: usize = 0x44;
fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}
fn color(rgb: u32) -> COLORREF {
    COLORREF(((rgb & 255) << 16) | (rgb & 0xff00) | (rgb >> 16))
}
fn system_dark() -> bool {
    let mut light = 1u32;
    let mut bytes = 4;
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light as *mut u32).cast()),
            Some(&mut bytes),
        );
    }
    light == 0
}
fn fallback() -> RECT {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as _,
        ..Default::default()
    };
    let mut pt = POINT::default();
    unsafe {
        if GetGUIThreadInfo(0, &mut info).is_ok() && !info.hwndCaret.is_invalid() {
            pt = POINT {
                x: info.rcCaret.left,
                y: info.rcCaret.top,
            };
            if ClientToScreen(info.hwndCaret, &mut pt).as_bool() {
                return rect(
                    pt.x,
                    pt.y,
                    pt.x + 1,
                    pt.y + (info.rcCaret.bottom - info.rcCaret.top).max(14),
                );
            }
        }
        let _ = GetCursorPos(&mut pt);
    }
    rect(pt.x, pt.y, pt.x + 1, pt.y + 14)
}
fn position(a: RECT, work: RECT, width: i32, height: i32, gap: i32) -> (i32, i32) {
    let x = a.left.clamp(work.left, (work.right - width).max(work.left));
    let below = a.bottom + gap;
    let y = if below + height <= work.bottom {
        below
    } else {
        a.top - height - gap
    };
    (x, y.clamp(work.top, (work.bottom - height).max(work.top)))
}
pub struct Snapshot {
    badge: &'static str,
    title: String,
    page: String,
    rows: Vec<(String, String)>,
    index: usize,
    start: usize,
    flash: bool,
    options: u32,
    tool: Option<Tool>,
    footer: &'static str,
    pub show_button: bool,
}
impl Snapshot {
    pub fn capture(e: &Engine, flash: bool) -> Self {
        let title = if flash {
            if e.english() {
                "English".into()
            } else if e.simple() {
                "简体中文".into()
            } else {
                "繁體中文".into()
            }
        } else if let Some(title) = e.tool_header() {
            title
        } else if e.raw.is_empty() {
            if e.english() {
                "Next word".into()
            } else if e.simple() {
                "联想字".into()
            } else {
                "聯想字".into()
            }
        } else if e.english() || e.table() == 't' || e.raw.starts_with('`') {
            e.raw.trim_start_matches('`').to_owned()
        } else {
            format!("{}    {}", lexicon::radicals(&e.raw), e.raw)
        };
        let rows = e
            .menu
            .iter()
            .skip(e.page_start())
            .take(PAGE)
            .map(|c| (c.text.clone(), e.detail(c)))
            .collect();
        let page = if e.menu.len() > PAGE {
            format!("{}/{}", e.selected / PAGE + 1, e.menu.len().div_ceil(PAGE))
        } else {
            String::new()
        };
        Self {
            badge: e.badge(),
            title,
            page,
            rows,
            index: e.selected,
            start: e.page_start(),
            flash,
            options: e.options,
            tool: e.tool(),
            footer: e
                .picker
                .as_ref()
                .map(|p| p.footer(e.english(), e.menu.is_empty()))
                .unwrap_or(""),
            show_button: !flash && e.options & NO_TOOLS == 0,
        }
    }
}
struct Scene {
    badge: &'static str,
    title: String,
    page: String,
    rows: Vec<(String, String)>,
    index: usize,
    start: usize,
    dark: bool,
    glass: bool,
    flash: bool,
    scale: i32,
    width: i32,
    height: i32,
    top: i32,
    row: i32,
    tool: Option<Tool>,
    footer: &'static str,
    show_button: bool,
}
impl Scene {
    fn layout(snapshot: Snapshot, dpi: i32, system: bool, allow_glass: bool) -> Self {
        let Snapshot {
            badge,
            title,
            page,
            rows,
            index,
            start,
            flash,
            options,
            tool,
            footer,
            show_button,
        } = snapshot;
        let scale = dpi.clamp(96, 384)
            * match (options >> 12) & 3 {
                1 => 87,
                2 => 119,
                _ => 100,
            }
            / 100;
        let px = |n| (n * scale + 48) / 96;
        let dark = match (options >> 10) & 3 {
            1 => false,
            2 => true,
            _ => system,
        };
        let glass = allow_glass && options & OPAQUE == 0;
        let row = px(36);
        let top = px(42);
        let width = px(if flash {
            150
        } else if tool.is_some() {
            376
        } else {
            332
        });
        let height = top
            + row * rows.len() as i32
            + if flash {
                0
            } else if tool.is_some() {
                px(36)
            } else {
                px(6)
            };
        Self {
            badge,
            title,
            page,
            rows,
            index,
            start,
            dark,
            glass,
            flash,
            scale,
            width,
            height,
            top,
            row,
            tool,
            footer,
            show_button,
        }
    }
    fn px(&self, x: i32) -> i32 {
        (self.scale * x + 48) / 96
    }
    fn hit(&self, y: i32) -> Option<usize> {
        if self.flash || y < self.top {
            return None;
        }
        let r = ((y - self.top) / self.row) as usize;
        if r < self.rows.len() {
            Some(self.start + r)
        } else {
            None
        }
    }
    fn tool_button(&self, x: i32, y: i32) -> bool {
        self.show_button
            && y >= 0
            && y < self.top
            && x >= self.width - self.px(43)
            && x < self.width
    }
}
struct Font(HFONT);
impl Font {
    fn new(size: i32, weight: i32) -> Self {
        Self::named(size, weight, w!("Microsoft JhengHei UI"))
    }
    fn named(size: i32, weight: i32, name: PCWSTR) -> Self {
        unsafe {
            Self(CreateFontW(
                -size,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                name,
            ))
        }
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}
unsafe fn fill(dc: HDC, r: RECT, rgb: u32) {
    SetDCBrushColor(dc, color(rgb));
    FillRect(dc, &r, HBRUSH(GetStockObject(DC_BRUSH).0));
}
unsafe fn round(dc: HDC, r: RECT, radius: i32, rgb: u32) {
    SetDCBrushColor(dc, color(rgb));
    let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
}
unsafe fn label(
    dc: HDC,
    text: &str,
    mut area: RECT,
    ink: u32,
    font: &Font,
    style: DRAW_TEXT_FORMAT,
) {
    let mut chars: Vec<_> = text.encode_utf16().collect();
    if chars.is_empty() {
        return;
    }
    let old = SelectObject(dc, font.0.into());
    SetTextColor(dc, color(ink));
    DrawTextW(
        dc,
        &mut chars,
        &mut area,
        DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | style,
    );
    SelectObject(dc, old);
}
// Six gradient triangles approximate frosted glass on the double-buffered
// surface. No desktop readback, background blur or graphics device creation.
unsafe fn frost(dc: HDC, s: &Scene) {
    let vertex = |x, y, c: u32| TRIVERTEX {
        x,
        y,
        Red: ((c >> 16) as u8 as u16) << 8,
        Green: ((c >> 8) as u8 as u16) << 8,
        Blue: (c as u8 as u16) << 8,
        Alpha: 0xff00,
    };
    let (w, h) = (s.width, s.height);
    let c = if s.dark {
        [0x22453e, 0x192a34, 0x294443, 0x162727, 0x223638, 0x1d3747]
    } else {
        [0xdcf8ec, 0xf1f6ff, 0xe1f1fb, 0xf7fffd, 0xf9faff, 0xd7f5ed]
    };
    let points = [
        vertex(0, 0, c[0]),
        vertex(w / 2, 0, c[1]),
        vertex(w, 0, c[2]),
        vertex(0, h, c[3]),
        vertex(w / 2, h, c[4]),
        vertex(w, h, c[5]),
        vertex(w * 2 / 3, h / 3, if s.dark { 0x1c292e } else { 0xffffff }),
    ];
    let faces = [(0, 1), (1, 2), (2, 5), (5, 4), (4, 3), (3, 0)].map(|(i, j)| GRADIENT_TRIANGLE {
        Vertex1: i,
        Vertex2: j,
        Vertex3: 6,
    });
    let _ = GdiGradientFill(
        dc,
        &points,
        faces.as_ptr().cast(),
        faces.len() as u32,
        GRADIENT_FILL_TRIANGLE,
    );
    fill(
        dc,
        rect(0, 0, w, 1),
        if s.dark { 0x55736f } else { 0xffffff },
    );
    fill(
        dc,
        rect(0, h - 1, w, h),
        if s.dark { 0x36504c } else { 0xb2cec6 },
    );
}
// Only the emoji picker creates a software Direct2D target. Use Windows'
// own colour emoji font. Any failure leaves the ordinary GDI fallback.
unsafe fn color_emoji(dc: HDC, s: &Scene) -> Result<()> {
    use windows::Win32::Graphics::{
        Direct2D::{Common::*, *},
        DirectWrite::*,
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    };
    if s.rows.is_empty() {
        return Ok(());
    }
    let d2: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
    let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
    let target = d2.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_IGNORE,
        },
        dpiX: 96.,
        dpiY: 96.,
        ..Default::default()
    })?;
    let column = rect(
        s.px(38),
        s.top,
        s.px(90),
        s.top + s.row * s.rows.len() as i32,
    );
    target.BindDC(dc, &column)?;
    let format = dw.CreateTextFormat(
        w!("Segoe UI Emoji"),
        None,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        s.px(22) as f32,
        w!("en-US"),
    )?;
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
    let gray = if s.dark { 0.93 } else { 0.14 };
    let brush = target.CreateSolidColorBrush(
        &D2D1_COLOR_F {
            r: gray,
            g: gray,
            b: gray,
            a: 1.,
        },
        None,
    )?;
    target.BeginDraw();
    for (n, (word, _)) in s.rows.iter().enumerate() {
        let y = s.row * n as i32;
        let area = D2D_RECT_F {
            left: 0.,
            top: y as f32,
            right: (column.right - column.left) as f32,
            bottom: (y + s.row) as f32,
        };
        target.DrawText(
            &word.encode_utf16().collect::<Vec<_>>(),
            &format,
            &area,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP,
            DWRITE_MEASURING_MODE_NATURAL,
        );
    }
    target.EndDraw(None, None)
}
unsafe fn render(dc: HDC, s: &Scene) {
    let p = |x| s.px(x);
    let (w, h) = (s.width, s.height);
    let (bg, ink, muted, accent, highlight, line) = if s.dark {
        (0x18211f, 0xf5f8f7, 0xb4c6be, 0x6ce2bf, 0x224b40, 0x32403c)
    } else {
        (0xffffff, 0x182d28, 0x546f66, 0x006a52, 0xdff6ec, 0xe5ece9)
    };
    let small = Font::new(p(13), 500);
    let normal = Font::new(p(16), 500);
    let strong = Font::new(p(18), 600);
    let emoji =
        (s.tool == Some(Tool::Emoji)).then(|| Font::named(p(23), 400, w!("Segoe UI Emoji")));
    let backup = SaveDC(dc);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SelectObject(dc, GetStockObject(DC_BRUSH));
    SetBkMode(dc, TRANSPARENT);
    fill(dc, rect(0, 0, w, h), line);
    round(dc, rect(1, 1, w, h), p(16), bg);
    if s.glass {
        frost(dc, s);
    }
    let tag = if s.badge == "EN" {
        if s.dark {
            0xa0bcff
        } else {
            0x295fbd
        }
    } else {
        accent
    };
    let tag_text = if s.dark { 0x142621 } else { 0xffffff };
    let area = rect(p(9), p(7), p(45), s.top - p(7));
    round(dc, area, p(12), tag);
    label(dc, s.badge, area, tag_text, &normal, DT_CENTER);
    let end = if s.show_button { w - p(36) } else { w };
    if s.show_button {
        let button = rect(w - p(38), p(7), w - p(9), s.top - p(7));
        round(dc, button, p(12), highlight);
        if s.tool == Some(Tool::Home) {
            label(dc, "×", button, accent, &strong, DT_CENTER);
        } else {
            for dx in [30, 22] {
                for dy in [14, 22] {
                    let (x, y) = (w - p(dx), p(dy));
                    round(dc, rect(x, y, x + p(6), y + p(6)), p(3), accent);
                }
            }
        }
    }
    label(
        dc,
        &s.title,
        rect(
            p(55),
            0,
            end - p(if s.page.is_empty() { 8 } else { 62 }),
            s.top,
        ),
        ink,
        &normal,
        DT_LEFT,
    );
    if !s.page.is_empty() {
        label(
            dc,
            &s.page,
            rect(end - p(62), 0, end - p(12), s.top),
            muted,
            &small,
            DT_RIGHT,
        );
    }
    if !s.flash {
        fill(dc, rect(p(10), s.top - 1, w - p(10), s.top), line);
        for (n, (word, hint)) in s.rows.iter().enumerate() {
            let y = s.top + n as i32 * s.row;
            let active = n + s.start == s.index;
            if active {
                if s.glass {
                    round(
                        dc,
                        rect(p(6), y + p(2), w - p(6), y + s.row - p(1)),
                        p(14),
                        if s.dark { 0x427063 } else { 0xffffff },
                    );
                    round(
                        dc,
                        rect(p(6) + 1, y + p(2) + 1, w - p(6) - 1, y + s.row - p(1) - 1),
                        p(14),
                        if s.dark { 0x235343 } else { 0xc7efe0 },
                    );
                } else {
                    round(
                        dc,
                        rect(p(6), y + p(2), w - p(6), y + s.row - p(1)),
                        p(12),
                        highlight,
                    );
                }
            }
            label(
                dc,
                &(n + 1).to_string(),
                rect(p(8), y, p(37), y + s.row),
                if active { accent } else { muted },
                &small,
                DT_CENTER,
            );
            let boundary = if emoji.is_some() {
                p(92)
            } else if hint.is_empty() {
                w - p(14)
            } else {
                (p(48 + word.chars().count() as i32 * 19)).clamp(p(112), w - p(94))
            };
            if emoji.is_none() {
                label(
                    dc,
                    word,
                    rect(p(40), y, boundary, y + s.row),
                    if active { accent } else { ink },
                    if matches!(s.tool, Some(Tool::Phrases | Tool::Clipboard | Tool::Date)) {
                        &normal
                    } else {
                        &strong
                    },
                    DT_LEFT,
                );
            }
            if !hint.is_empty() {
                label(
                    dc,
                    hint,
                    rect(boundary + p(3), y, w - p(16), y + s.row),
                    muted,
                    &small,
                    if emoji.is_some() { DT_LEFT } else { DT_RIGHT },
                );
            }
        }
    }
    if let Some(font) = emoji {
        if color_emoji(dc, s).is_err() {
            for (n, (word, _)) in s.rows.iter().enumerate() {
                let y = s.top + n as i32 * s.row;
                label(
                    dc,
                    word,
                    rect(p(38), y, p(90), y + s.row),
                    ink,
                    &font,
                    DT_CENTER,
                );
            }
        }
    }
    if !s.footer.is_empty() {
        let y = h - p(34);
        fill(dc, rect(p(10), y, w - p(10), y + 1), line);
        label(
            dc,
            s.footer,
            rect(p(14), y, w - p(14), h - p(1)),
            muted,
            &small,
            DT_CENTER,
        );
    }
    let _ = RestoreDC(dc, backup);
}
pub struct Panel {
    hwnd: Cell<HWND>,
    class: Vec<u16>,
    instance: HINSTANCE,
    parent: Weak<Session>,
    scene: RefCell<Option<Scene>>,
    dark: bool,
    glass: bool,
    _live: setup::Live,
}
impl Panel {
    pub fn new(parent: Weak<Session>) -> Result<Rc<Self>> {
        let class: Vec<_> = format!("CangjieFlow_{:p}\0", parent.as_ptr())
            .encode_utf16()
            .collect();
        let instance: HINSTANCE = setup::module()?.into();
        let mut transparency = 1u32;
        let mut size = 4;
        unsafe {
            let _ = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("EnableTransparency"),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut transparency as *mut u32).cast()),
                Some(&mut size),
            );
        }
        let panel = Rc::new(Self {
            hwnd: Cell::new(HWND::default()),
            class,
            instance,
            parent,
            scene: RefCell::new(None),
            dark: system_dark(),
            glass: transparency != 0,
            _live: setup::Live::new(),
        });
        unsafe {
            let name = PCWSTR(panel.class.as_ptr());
            let wc = WNDCLASSW {
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(proc_window),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                lpszClassName: name,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(Error::from_thread());
            }
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                name,
                w!("Cangjie Flow"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )?;
            panel.hwnd.set(window);
            SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(&panel) as _);
        }
        Ok(panel)
    }
    pub fn visible(&self) -> bool {
        let hwnd = self.hwnd.get();
        !hwnd.is_invalid() && unsafe { IsWindowVisible(hwnd).as_bool() }
    }
    pub fn hide(&self) {
        let h = self.hwnd.get();
        if !h.is_invalid() {
            unsafe {
                let _ = KillTimer(Some(h), EXPIRE);
                let _ = KillTimer(Some(h), READ_CLIPS);
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
        self.scene.take();
    }
    pub fn clip_timer(&self, enabled: bool) -> bool {
        let h = self.hwnd.get();
        if h.is_invalid() {
            return false;
        }
        unsafe {
            if enabled {
                return SetTimer(Some(h), READ_CLIPS, 20, None) != 0;
            }
            let _ = KillTimer(Some(h), READ_CLIPS);
        }
        true
    }
    pub fn show(&self, page_snapshot: Snapshot, caret: Option<RECT>) {
        let h = self.hwnd.get();
        if h.is_invalid() {
            return;
        }
        let a = caret.unwrap_or_else(fallback);
        let pt = POINT {
            x: a.left,
            y: a.bottom,
        };
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        unsafe {
            let _ = KillTimer(Some(h), EXPIRE);
            if !GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
                return;
            }
            let scene = Scene::layout(
                page_snapshot,
                GetDpiForWindow(h) as i32,
                self.dark,
                self.glass,
            );
            let (width, height, flash, dpi) = (scene.width, scene.height, scene.flash, scene.scale);
            let px = |n| (n * dpi + 48) / 96;
            let resize = self
                .scene
                .borrow()
                .as_ref()
                .is_none_or(|s| s.width != width || s.height != height);
            self.scene.replace(Some(scene));
            let (x, y) = position(a, m.rcWork, width, height, px(5));
            if resize {
                let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, px(18), px(18));
                if SetWindowRgn(h, Some(region), false) == 0 {
                    let _ = DeleteObject(region.into());
                }
            }
            let _ = SetWindowPos(
                h,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(h), None, false);
            let _ = UpdateWindow(h);
            if flash {
                SetTimer(Some(h), EXPIRE, 650, None);
            }
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let hwnd = self.hwnd.take();
            if !hwnd.is_invalid() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(hwnd);
            }
            let _ = UnregisterClassW(PCWSTR(self.class.as_ptr()), Some(self.instance));
        }
    }
}
unsafe extern "system" fn proc_window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Panel;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    // Hold the panel alive across calls back into TSF.
    Rc::increment_strong_count(ptr);
    let p = Rc::from_raw(ptr);
    match msg {
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            p.hwnd.set(HWND::default());
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER if w.0 == READ_CLIPS => {
            if let Some(s) = p.parent.upgrade() {
                s.poll_clipboard();
            }
            return LRESULT(0);
        }
        WM_TIMER if w.0 == EXPIRE => {
            let flash = p.scene.borrow().as_ref().is_some_and(|s| s.flash);
            if flash {
                p.hide()
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let y = (l.0 >> 16) as i16 as i32;
            let x = l.0 as i16 as i32;
            let tools = p
                .scene
                .borrow()
                .as_ref()
                .is_some_and(|s| s.tool_button(x, y));
            if tools {
                if let Some(s) = p.parent.upgrade() {
                    s.tools_button();
                }
                return LRESULT(0);
            }
            let index = p.scene.borrow().as_ref().and_then(|s| s.hit(y));
            if let (Some(i), Some(s)) = (index, p.parent.upgrade()) {
                s.select(i);
            }
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            if let Some(s) = p.parent.upgrade() {
                let ctx = s.ctx.borrow().clone();
                if let Some(c) = ctx {
                    let up = ((w.0 >> 16) as i16) > 0;
                    s.key(&c, if up { 33 } else { 34 }, 0, false);
                }
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            if let Some(scene) = p.scene.borrow().as_ref() {
                let mem = CreateCompatibleDC(Some(dc));
                let bmp = CreateCompatibleBitmap(dc, scene.width, scene.height);
                if !bmp.is_invalid() && !mem.is_invalid() {
                    let old = SelectObject(mem, bmp.into());
                    render(mem, scene);
                    let _ = BitBlt(
                        dc,
                        0,
                        0,
                        scene.width,
                        scene.height,
                        Some(mem),
                        0,
                        0,
                        SRCCOPY,
                    );
                    SelectObject(mem, old);
                } else {
                    render(dc, scene)
                }
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(mem);
            }
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, w, l)
}
#[test]
fn popup_stays_on_work_area() {
    let work = rect(-1920, 0, 0, 1040);
    assert_eq!(
        position(rect(-18, 980, -18, 999), work, 320, 340, 5),
        (-320, 635)
    );
    assert_eq!(
        position(rect(-2050, 0, -2050, 23), work, 320, 340, 5),
        (-1920, 28)
    );
}
#[test]
#[ignore = "opens a real non-activating badge for 650 ms"]
fn flash_timer() {
    let owner = Rc::new(Session::new());
    let panel = Panel::new(Rc::downgrade(&owner)).unwrap();
    let start = std::time::Instant::now();
    let sample = Engine::new(0, 1);
    panel.show(Snapshot::capture(&sample, true), Some(rect(48, 48, 48, 75)));
    assert!(panel.visible());
    while panel.visible() && start.elapsed().as_millis() < 1600 {
        let mut message = MSG::default();
        unsafe {
            for _ in 0..64 {
                if !PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
                if message.message == WM_TIMER {
                    println!("private timer {}", message.wParam.0);
                }
                DispatchMessageW(&message);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    println!("Standalone badge lifetime {:?}", start.elapsed());
    assert!(!panel.visible());
}
#[test]
fn paint_private_surfaces() {
    use std::time::Instant;
    let mut timings = vec![];
    for (name, mode, keys, dark) in [
        ("cangjie", 0, "ON", false),
        ("simple", 2, "OIAR", true),
        ("english", 1, "SIMLAR", false),
        ("correction", 0, "ONR", false),
        ("tools", 0, "#", false),
        ("emoji", 1, "#E", true),
        ("emoji-search", 0, "#ELOVE", false),
        ("phrases", 0, "#P", true),
        ("clipboard", 1, "#V", false),
        ("associations", 0, "ONF ", true),
        ("flash-en", 1, "", true),
        ("flash-zh", 0, "", false),
    ] {
        let mut e = Engine::new(0, mode);
        for k in keys.bytes() {
            if k == b'#' {
                e.step(0xba, crate::engine::CTRL);
            } else {
                e.step(k as u32, 0);
            }
        }
        if e.tool() == Some(Tool::Clipboard) {
            e.provide_clips(
                vec![
                    "Cangjie Flow".into(),
                    "Hello, Hong Kong!".into(),
                    "一行\r\n兩行".into(),
                ],
                crate::tools::ClipState::Sample,
            );
        }
        let scene = Scene::layout(Snapshot::capture(&e, keys.is_empty()), 120, dark, true);
        let (w, h) = (scene.width, scene.height);
        assert_eq!(
            scene.hit(scene.top + 1),
            if scene.flash { None } else { Some(0) }
        );
        assert_eq!(scene.hit(1), None);
        assert_eq!(scene.tool_button(w - 12, 12), !scene.flash);
        assert!(!scene.tool_button(w - 12, scene.top + 1));
        assert_eq!(scene.hit(h + 1), None);
        unsafe {
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid());
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = std::ptr::null_mut();
            let bmp =
                CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0).unwrap();
            let old = SelectObject(dc, bmp.into());
            for _ in 0..if scene.flash { 100 } else { 2 } {
                let t = Instant::now();
                render(dc, &scene);
                let _ = GdiFlush();
                if scene.flash {
                    timings.push(t.elapsed().as_micros());
                }
            }
            let rgb = std::slice::from_raw_parts(pixels.cast::<u8>(), (w * h * 4) as usize);
            assert!(rgb.iter().any(|&v| v > 200));
            if std::env::var_os("FLOW_SCREENSHOTS").is_some() {
                let mut bitmap = vec![0; 54];
                bitmap[..2].copy_from_slice(b"BM");
                for (offset, n) in [
                    (2, 54 + rgb.len() as i32),
                    (10, 54),
                    (14, 40),
                    (18, w),
                    (22, h),
                    (26, 1 + 32 * 65536),
                ] {
                    bitmap[offset..offset + 4].copy_from_slice(&n.to_le_bytes());
                }
                bitmap.extend(rgb);
                std::fs::create_dir_all("work/screens").unwrap();
                std::fs::write(format!("work/screens/{name}.bmp"), bitmap).unwrap();
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
        }
    }
    timings.sort_unstable();
    println!(
        "Badge paint (offscreen at 125% DPI, 200 samples) p50 / p95 / p99 = {} / {} / {} us",
        timings[100], timings[190], timings[198]
    );
}
