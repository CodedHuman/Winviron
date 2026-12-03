use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, RECT},
    Graphics::Gdi::*,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
        WindowsAndMessaging::*,
    },
};
use winviron::art::{Canvas, Light, Moment, Scene, Settings, Viewport, render};

use super::{live, wallpaper::wide};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;

pub const SIZE: (i32, i32) = (1120, 716);
pub const SCENE: usize = 100;
pub const LIGHT: usize = 110;
const SCENE_LAST: usize = SCENE + Scene::ALL.len() - 1;
const LIGHT_LAST: usize = LIGHT + Light::ALL.len() - 1;
pub const WEATHER: usize = 120;
pub const CLOCK: usize = 121;
pub const ANIMATE: usize = 122;
pub const REFRESH: usize = 123;
pub const APPLY: usize = 130;
pub const EXPORT: usize = 131;
pub const HIDE: usize = 132;

const BG: u32 = 0x141a21;
const PANEL: u32 = 0x1c252d;
const SURFACE: u32 = 0x242f37;
const BORDER: u32 = 0x3a4952;
const PICKED: u32 = 0x314c46;
const TEXT: u32 = 0xf6f1e7;
const MUTED: u32 = 0xafbdc3;
const ACCENT: u32 = 0xc4e3bb;
const DARK: u32 = 0x1b3228;
const GUTTER: i32 = 24;
const INSPECTOR: i32 = 258;
const MIN_CONTENT: (i32, i32) = (900, 590);
const TOGGLES: [(usize, &str, &str); 4] = [
    (WEATHER, "Weather", "Weather effects"),
    (CLOCK, "Clock", "Show the time and date"),
    (ANIMATE, "Live wallpaper", "Animate on the desktop"),
    (REFRESH, "Refresh still", "Keep still images up to date"),
];

type Area = (i32, i32, i32, i32);

struct Layout {
    preview: Area,
    panel: Area,
    scenes: Area,
    status: Area,
    stacked: bool,
}

impl Layout {
    fn new(width: i32, height: i32) -> Self {
        let stacked = height >= width;
        let panel_h = 228;
        let below = if stacked { panel_h + 16 } else { 0 };
        let side = if stacked { 0 } else { INSPECTOR + GUTTER };
        let available = width - 2 * GUTTER - side;
        let cards_h = (height - below - available * 9 / 16 - 172).clamp(81, 134);
        let max_h = height - 157 - cards_h - GUTTER - below;
        let w = available.min(max_h * 16 / 9);
        let h = w * 9 / 16;
        let x = (width - w - side) / 2;
        // Keep the controls together in the centre on ultrawide monitors.
        // In a tall window the inspector spans the gallery below the cards.
        let gallery = if stacked { available } else { w };
        let left = if stacked { GUTTER } else { x };
        let panel = if stacked {
            (left, 157 + h + cards_h + 16, gallery, panel_h)
        } else {
            (
                x + w + GUTTER,
                GUTTER,
                INSPECTOR,
                (height - 2 * GUTTER)
                    .min(157 + h + cards_h - GUTTER)
                    .max(542),
            )
        };
        let (px, py, pw, ph) = panel;
        let status = if stacked {
            (px + 16, py + 138, pw / 3 - 22, 74)
        } else {
            (px + 16, py + ph - 162, pw - 32, 58)
        };
        Self {
            preview: (x, 111, w, h),
            panel,
            scenes: (left, 157 + h, gallery, cards_h),
            status,
            stacked,
        }
    }

    fn control(&self, id: usize) -> Area {
        let (x, y, w, h) = self.panel;
        let inside = if self.stacked { w / 3 - 20 } else { w - 28 };
        let bottom = y + h;
        if self.stacked {
            let right = x + 2 * w / 3 + 12;
            let size = x + w - 16 - right;
            match id {
                WEATHER..=REFRESH => {
                    return (
                        x + w / 3 + 6,
                        y + 21 + (id - WEATHER) as i32 * 47,
                        w / 3 - 12,
                        44,
                    );
                }
                APPLY => return (right, y + 40, size, 43),
                EXPORT => return (right, y + 95, size, 36),
                HIDE => return (right, y + 143, size, 36),
                _ => {}
            }
        }
        match id {
            SCENE..=SCENE_LAST => {
                let (x, y, w, h) = self.scenes;
                let i = (id - SCENE) as i32;
                let size = (w - 3 * 8) / 4;
                (x + i * (size + 8), y, size, h)
            }
            LIGHT..=LIGHT_LAST => (
                x + 14 + (id - LIGHT) as i32 * (inside / 4),
                y + 93,
                inside / 4,
                34,
            ),
            WEATHER..=REFRESH => (x + 14, 202 + (id - WEATHER) as i32 * 47, inside, 44),
            APPLY => (x + 14, bottom - 101, inside, 43),
            EXPORT => (x + 14, bottom - 48, (inside - 8) / 2, 34),
            HIDE => (x + 14 + (inside + 8) / 2, bottom - 48, (inside - 8) / 2, 34),
            _ => unreachable!("only defined buttons have a layout"),
        }
    }
}

struct Control {
    id: usize,
    window: HWND,
    label: &'static str,
}

pub struct Studio {
    controls: Vec<Control>,
    thumbnails: [Canvas; 4],
    small: HFONT,
    body: HFONT,
    strong: HFONT,
    heading: HFONT,
    brand: HFONT,
    status: RefCell<String>,
    layout: Layout,
    dpi: f64,
    scale: f64,
}

pub fn scene_for(id: usize) -> Option<Scene> {
    Scene::ALL.get(id.wrapping_sub(SCENE)).copied()
}

pub fn light_for(id: usize) -> Option<Light> {
    Light::ALL.get(id.wrapping_sub(LIGHT)).copied()
}

impl Studio {
    pub fn new(window: HWND, instance: HINSTANCE, scale: f64) -> Self {
        let thumbnails = std::array::from_fn(|i| {
            let scene = Scene::ALL[i];
            let light = [Light::Dusk, Light::Day, Light::Day, Light::Dusk][i];
            render(
                Settings {
                    scene,
                    light,
                    ..Settings::default()
                },
                Moment::SAMPLE,
                7,
                Viewport::FULL,
            )
        });
        let mut studio = Self {
            controls: Vec::new(),
            thumbnails,
            small: null_mut(),
            body: null_mut(),
            strong: null_mut(),
            heading: null_mut(),
            brand: null_mut(),
            status: RefCell::new(String::new()),
            layout: Layout::new(SIZE.0, SIZE.1),
            dpi: f64::from(unsafe { GetDpiForWindow(window) }.max(96)) / 96.0,
            scale,
        };
        studio.make_fonts();
        let mut add = |id, label| {
            let rect = studio.rect(studio.layout.control(id));
            let control = unsafe {
                CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide(label).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    window,
                    id as HMENU,
                    instance,
                    null(),
                )
            };
            studio.controls.push(Control {
                id,
                window: control,
                label,
            });
        };
        for (i, scene) in Scene::ALL.into_iter().enumerate() {
            add(SCENE + i, scene.name());
        }
        for (i, label) in ["Local", "Day", "Dusk", "Night"].into_iter().enumerate() {
            add(LIGHT + i, label);
        }
        for (id, label, _) in TOGGLES {
            add(id, label);
        }
        add(APPLY, "Apply wallpaper");
        add(EXPORT, "Save PNG…");
        add(HIDE, "Hide to tray");
        let mut client = RECT::default();
        unsafe { GetClientRect(window, &mut client) };
        studio.resize(client);
        studio
    }

    pub fn handle(&self, id: usize) -> HWND {
        self.controls
            .iter()
            .find(|control| control.id == id)
            .map_or(null_mut(), |control| control.window)
    }

    pub fn resize(&mut self, client: RECT) {
        let width = client.right.max(1);
        let height = client.bottom.max(1);
        let minimum = if height >= width {
            (740, 840)
        } else {
            MIN_CONTENT
        };
        let scale = self
            .dpi
            .min(f64::from(width) / f64::from(minimum.0))
            .min(f64::from(height) / f64::from(minimum.1));
        if (self.scale - scale).abs() > 0.002 {
            self.scale = scale;
            self.make_fonts();
        }
        let logical = |pixels| (f64::from(pixels) / self.scale).round() as i32;
        self.layout = Layout::new(logical(width), logical(height));
        // Move all child HWNDs together. The parent invalidates the entire
        // client and children once the final positions are known.
        unsafe {
            let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOCOPYBITS;
            let mut batch = BeginDeferWindowPos(self.controls.len() as i32);
            for control in &self.controls {
                if batch.is_null() {
                    break;
                }
                let r = self.rect(self.layout.control(control.id));
                batch = DeferWindowPos(
                    batch,
                    control.window,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    flags,
                );
            }
            if batch.is_null() || EndDeferWindowPos(batch) == 0 {
                for control in &self.controls {
                    let r = self.rect(self.layout.control(control.id));
                    MoveWindow(
                        control.window,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        0,
                    );
                }
            }
        }
    }

    pub fn update_controls(&self, settings: Settings) {
        for control in &self.controls {
            let state = Self::checked(settings, control.id);
            let selected = scene_for(control.id).is_some_and(|scene| scene == settings.scene)
                || light_for(control.id).is_some_and(|light| light == settings.light);
            let label = match state {
                Some(on) => format!("{}, {}", control.label, if on { "on" } else { "off" }),
                None if selected => format!("{}, selected", control.label),
                None => control.label.to_owned(),
            };
            unsafe {
                SetWindowTextW(control.window, wide(label).as_ptr());
                InvalidateRect(control.window, null(), 0);
            }
        }
    }

    pub fn preview(&self) -> RECT {
        self.rect(self.layout.preview)
    }

    pub fn status(&self, window: HWND, message: &str) {
        let mut status = self.status.borrow_mut();
        if *status != message {
            *status = message.to_owned();
            unsafe {
                InvalidateRect(window, &self.rect(self.layout.status), 0);
            }
        }
    }

    fn px(&self, n: i32) -> i32 {
        (f64::from(n) * self.scale).round() as i32
    }

    fn rect(&self, (x, y, w, h): Area) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }

    fn make_fonts(&mut self) {
        for font in [self.small, self.body, self.strong, self.heading, self.brand] {
            if !font.is_null() {
                unsafe {
                    DeleteObject(font);
                }
            }
        }
        let scale = self.scale;
        let make = |height, weight, face| unsafe {
            CreateFontW(
                -((f64::from(height) * scale).round() as i32).max(1),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                OUT_DEFAULT_PRECIS.into(),
                CLIP_DEFAULT_PRECIS.into(),
                CLEARTYPE_QUALITY.into(),
                DEFAULT_PITCH.into(),
                wide(face).as_ptr(),
            )
        };
        self.small = make(12, 450, "Segoe UI");
        self.body = make(14, 400, "Segoe UI");
        self.strong = make(14, 650, "Segoe UI");
        self.heading = make(35, 650, "Segoe UI");
        self.brand = make(19, 650, "Segoe UI");
    }

    pub fn paint(&self, dc: HDC, invalid: RECT, settings: Settings, frame: &Canvas) {
        let preview = self.preview();
        let preview_only = invalid.left >= preview.left
            && invalid.right <= preview.right
            && invalid.top >= preview.top
            && invalid.bottom <= preview.bottom;
        if preview_only {
            // Normal animation already arrives as a complete bitmap.
            live::blit(dc, frame, preview, Viewport::FULL);
            return;
        }
        // Paint a layout change offscreen, then present it in one copy.
        // The destination DC clips out the child buttons (WS_CLIPCHILDREN).
        unsafe {
            let (w, h) = (invalid.right - invalid.left, invalid.bottom - invalid.top);
            if w <= 0 || h <= 0 {
                return;
            }
            let buffer = CreateCompatibleDC(dc);
            let bitmap = CreateCompatibleBitmap(dc, w, h);
            let mut copied = false;
            if !buffer.is_null() && !bitmap.is_null() {
                let previous = SelectObject(buffer, bitmap);
                SetViewportOrgEx(buffer, -invalid.left, -invalid.top, null_mut());
                self.paint_layout(buffer, invalid, settings, frame);
                copied = BitBlt(
                    dc,
                    invalid.left,
                    invalid.top,
                    w,
                    h,
                    buffer,
                    invalid.left,
                    invalid.top,
                    SRCCOPY,
                ) != 0;
                SelectObject(buffer, previous);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            if !buffer.is_null() {
                DeleteDC(buffer);
            }
            if !copied {
                self.paint_layout(dc, invalid, settings, frame);
            }
        }
    }

    fn paint_layout(&self, dc: HDC, invalid: RECT, settings: Settings, frame: &Canvas) {
        let preview = self.preview();
        fill(dc, &invalid, BG);
        let (panel_x, panel_y, panel_w, _) = self.layout.panel;
        let (left, _, gallery, _) = self.layout.scenes;
        let header_w = if self.layout.stacked {
            panel_w / 3
        } else {
            panel_w
        };
        rounded(dc, self.rect(self.layout.panel), PANEL, BORDER, self.px(16));
        rounded(
            dc,
            self.rect((left, 19, 29, 29)),
            PICKED,
            PICKED,
            self.px(8),
        );
        for (x, y, w, h) in [(30, 37, 16, 3), (34, 31, 9, 6), (36, 26, 4, 6)] {
            fill(dc, &self.rect((left + x - 24, y, w, h)), ACCENT);
        }
        text(
            dc,
            self.brand,
            TEXT,
            "Winviron",
            self.rect((left + 39, 17, 230, 32)),
            DT_LEFT,
        );
        text(
            dc,
            self.heading,
            TEXT,
            settings.scene.name(),
            self.rect((left, 52, gallery, 37)),
            DT_LEFT,
        );
        text(
            dc,
            self.body,
            MUTED,
            settings.scene.description(),
            self.rect((left + 2, 90, gallery - 2, 16)),
            DT_LEFT,
        );
        let (x, y, w, h) = self.layout.preview;
        fill(dc, &self.rect((x - 1, y - 1, w + 2, h + 2)), BORDER);
        let (_, cards_y, _, _) = self.layout.scenes;
        text(
            dc,
            self.strong,
            TEXT,
            "Scenes",
            self.rect((left, cards_y - 32, 180, 23)),
            DT_LEFT,
        );
        text(
            dc,
            self.brand,
            TEXT,
            "Wallpaper",
            self.rect((panel_x + 15, panel_y + 19, header_w - 30, 28)),
            DT_LEFT,
        );
        text(
            dc,
            self.strong,
            TEXT,
            "Lighting",
            self.rect((panel_x + 15, panel_y + 66, header_w - 30, 21)),
            DT_LEFT,
        );
        let group = self.layout.control(LIGHT);
        rounded(
            dc,
            self.rect((group.0, group.1, group.2 * 4, group.3)),
            BG,
            BORDER,
            self.px(8),
        );
        if !self.layout.stacked {
            fill(dc, &self.rect((panel_x + 15, 168, panel_w - 30, 1)), BORDER);
            text(
                dc,
                self.strong,
                TEXT,
                "Options",
                self.rect((panel_x + 15, 177, panel_w - 30, 20)),
                DT_LEFT,
            );
        }
        let status = self.status.borrow();
        if !status.is_empty() {
            text(
                dc,
                self.small,
                MUTED,
                &status,
                self.rect(self.layout.status),
                DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL,
            );
        }
        live::blit(dc, frame, preview, Viewport::FULL);
    }

    pub fn draw_control(&self, draw: &DRAWITEMSTRUCT, settings: Settings) {
        let id = draw.CtlID as usize;
        let Some(control) = self.controls.iter().find(|item| item.id == id) else {
            return;
        };
        let r = draw.rcItem;
        let dc = draw.hDC;
        let disabled = draw.itemState & ODS_DISABLED != 0;
        let focused = draw.itemState & ODS_FOCUS != 0;
        let pressed = draw.itemState & ODS_SELECTED != 0;
        let scene = scene_for(id);
        let selected = scene.is_some_and(|s| s == settings.scene)
            || light_for(id).is_some_and(|l| l == settings.light);
        let primary = id == APPLY;
        let light = light_for(id).is_some();
        let toggle = Self::checked(settings, id);
        let radius = self.px(9).max(2);
        let local = |(x, y, w, h): Area| RECT {
            left: r.left + self.px(x),
            top: r.top + self.px(y),
            right: r.left + self.px(x + w),
            bottom: r.top + self.px(y + h),
        };
        fill(dc, &r, if scene.is_some() { BG } else { PANEL });
        if let Some(scene) = scene {
            let index = id - SCENE;
            rounded(
                dc,
                r,
                if selected { PICKED } else { PANEL },
                if selected || focused { ACCENT } else { BORDER },
                radius,
            );
            let (_, _, sw, sh) = self.layout.control(id);
            let thumbnail = local((4, 4, sw - 8, sh - 32));
            live::blit(
                dc,
                &self.thumbnails[index],
                thumbnail,
                Viewport::cover((sw - 8) as u32, (sh - 32) as u32),
            );
            if selected {
                fill(dc, &local((4, sh - 27, 2, 20)), ACCENT);
            }
            text(
                dc,
                self.strong,
                TEXT,
                scene.name(),
                local((12, sh - 25, sw - 22, 18)),
                DT_LEFT,
            );
        } else if let Some(on) = toggle {
            let hint = match (id, settings.scene) {
                (WEATHER, Scene::Snow) => "Flurries and snow squalls",
                (WEATHER, _) => "Passing showers and wind",
                _ => TOGGLES[id - WEATHER].2,
            };
            let w = self.layout.control(id).2;
            if focused || pressed {
                rounded(
                    dc,
                    r,
                    SURFACE,
                    if focused { ACCENT } else { BORDER },
                    radius,
                );
            }
            text(
                dc,
                self.strong,
                TEXT,
                control.label,
                local((7, 6, w - 65, 17)),
                DT_LEFT,
            );
            text(
                dc,
                self.small,
                MUTED,
                hint,
                local((7, 24, w - 14, 15)),
                DT_LEFT,
            );
            let track = local((w - 44, 9, 35, 18));
            rounded(
                dc,
                track,
                if on { PICKED } else { BG },
                if on { ACCENT } else { BORDER },
                self.px(18),
            );
            let thumb = local((w - if on { 25 } else { 40 }, 12, 12, 12));
            rounded(
                dc,
                thumb,
                if on { ACCENT } else { MUTED },
                if on { ACCENT } else { MUTED },
                self.px(12),
            );
        } else {
            let body = match (disabled, primary, selected, pressed) {
                (true, _, _, _) => SURFACE,
                (_, true, _, true) => 0xa6c7a1,
                (_, true, _, _) => ACCENT,
                (_, _, true, _) => PICKED,
                (_, _, _, true) => BORDER,
                (_, _, _, _) if light => BG,
                _ => SURFACE,
            };
            rounded(
                dc,
                r,
                body,
                if focused {
                    if primary { 0x63876f } else { ACCENT }
                } else if primary || light && !selected {
                    body
                } else {
                    BORDER
                },
                radius,
            );
            text(
                dc,
                if primary || selected {
                    self.strong
                } else {
                    self.body
                },
                if disabled {
                    MUTED
                } else if primary {
                    DARK
                } else {
                    TEXT
                },
                control.label,
                r,
                DT_CENTER,
            );
        }
    }

    fn checked(settings: Settings, id: usize) -> Option<bool> {
        match id {
            WEATHER => Some(settings.weather),
            CLOCK => Some(settings.clock),
            ANIMATE => Some(settings.animate),
            REFRESH => Some(settings.refresh),
            _ => None,
        }
    }
}

impl Drop for Studio {
    fn drop(&mut self) {
        for font in [self.small, self.body, self.strong, self.heading, self.brand] {
            if !font.is_null() {
                unsafe {
                    DeleteObject(font);
                }
            }
        }
    }
}

fn bgr(rgb: u32) -> u32 {
    (rgb & 0xff00) | ((rgb >> 16) & 0xff) | ((rgb & 0xff) << 16)
}

fn fill(dc: HDC, rect: &RECT, color: u32) {
    unsafe {
        SetDCBrushColor(dc, bgr(color));
        FillRect(dc, rect, GetStockObject(DC_BRUSH));
    }
}

fn rounded(dc: HDC, r: RECT, color: u32, border: u32, radius: i32) {
    unsafe {
        let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
        let pen = SelectObject(dc, GetStockObject(DC_PEN));
        SetDCBrushColor(dc, bgr(color));
        SetDCPenColor(dc, bgr(border));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, pen);
        SelectObject(dc, brush);
    }
}

fn text(dc: HDC, font: HFONT, color: u32, value: &str, mut rect: RECT, flags: u32) {
    let value = wide(value);
    unsafe {
        let previous = SelectObject(dc, font);
        SetTextColor(dc, bgr(color));
        SetBkMode(dc, TRANSPARENT as i32);
        let layout = if flags & DT_WORDBREAK == 0 {
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS
        } else {
            0
        };
        DrawTextW(
            dc,
            value.as_ptr(),
            (value.len() - 1) as i32,
            &mut rect,
            flags | layout | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn resizing_keeps_preset_and_wallpaper_controls_in_the_client_area() {
        unsafe {
            let instance = GetModuleHandleW(null());
            let parent = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                SIZE.0,
                SIZE.1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!parent.is_null());
            let mut studio = Studio::new(parent, instance, 1.0);
            let settings = Settings {
                scene: Scene::Snow,
                light: Light::Dusk,
                clock: true,
                ..Settings::default()
            };
            studio.update_controls(settings);
            let read_name = |id| {
                let mut text = [0_u16; 64];
                let size = GetWindowTextW(studio.handle(id), text.as_mut_ptr(), text.len() as i32);
                String::from_utf16_lossy(&text[..size as usize])
            };
            assert_eq!(read_name(SCENE + 3), "Snowfall Hollow, selected");
            assert_eq!(read_name(LIGHT + 2), "Dusk, selected");
            assert_eq!(read_name(CLOCK), "Clock, on");
            for (width, height) in [
                (680, 420),
                (840, 540),
                SIZE,
                (1420, 840),
                (2400, 1190),
                (760, 1150),
                (900, 900),
                (680, 420),
            ] {
                let client = RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                };
                studio.resize(client);
                let preview = studio.preview();
                let error = (9 * (preview.right - preview.left)
                    - 16 * (preview.bottom - preview.top))
                    .abs();
                assert!(error <= 38, "preview aspect ratio at {width}×{height}");
                // Start with the white pixels seen in an unpainted resize.
                // Both the newly exposed margin and the preview must be painted.
                let screen = GetDC(parent);
                let dc = CreateCompatibleDC(screen);
                let bitmap = CreateCompatibleBitmap(screen, width, height);
                ReleaseDC(parent, screen);
                assert!(!dc.is_null() && !bitmap.is_null());
                let old = SelectObject(dc, bitmap);
                fill(dc, &client, 0xffffff);
                studio.paint(dc, client, settings, &studio.thumbnails[0]);
                assert_eq!(GetPixel(dc, width - 2, height - 2), bgr(BG));
                let center = GetPixel(
                    dc,
                    (preview.left + preview.right) / 2,
                    (preview.top + preview.bottom) / 2,
                );
                assert!(![0xffffff, bgr(BG), u32::MAX].contains(&center));
                SelectObject(dc, old);
                DeleteObject(bitmap);
                DeleteDC(dc);
                let mut areas = vec![preview];
                for control in &studio.controls {
                    let mut bounds = RECT::default();
                    assert_ne!(GetWindowRect(control.window, &mut bounds), 0);
                    MapWindowPoints(
                        null_mut(),
                        parent,
                        std::ptr::from_mut(&mut bounds).cast(),
                        2,
                    );
                    assert!(bounds.left >= 0 && bounds.top >= 0);
                    assert!(bounds.right <= width && bounds.bottom <= height);
                    for area in &areas {
                        assert!(
                            bounds.right <= area.left
                                || area.right <= bounds.left
                                || bounds.bottom <= area.top
                                || area.bottom <= bounds.top,
                            "control {} overlaps at {width}×{height}",
                            control.id
                        );
                    }
                    areas.push(bounds);
                }
            }
            DestroyWindow(parent);
        }
    }
}
