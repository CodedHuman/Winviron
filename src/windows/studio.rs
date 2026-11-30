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

pub const SIZE: (i32, i32) = (1120, 716);
const PREVIEW: (i32, i32, i32, i32) = (292, 94, 800, 450);
const FOOTER: (i32, i32, i32, i32) = (292, 675, 800, 36);
pub const SCENE: usize = 100;
pub const LIGHT: usize = 110;
pub const WEATHER: usize = 120;
pub const CLOCK: usize = 121;
pub const ANIMATE: usize = 122;
pub const REFRESH: usize = 123;
pub const APPLY: usize = 130;
pub const EXPORT: usize = 131;
pub const HIDE: usize = 132;

const BG: u32 = 0x171e23;
const RAIL: u32 = 0x1d2629;
const PANEL: u32 = 0x253136;
const BORDER: u32 = 0x354448;
const PICKED: u32 = 0x344842;
const TEXT: u32 = 0xf2efe7;
const MUTED: u32 = 0xb6c2bc;
const ACCENT: u32 = 0xd4e5ad;
const DARK: u32 = 0x213425;

type Area = (i32, i32, i32, i32);

struct Control {
    id: usize,
    window: HWND,
    area: Area,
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
    scale: f64,
    x: i32,
    y: i32,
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
            scale,
            x: 0,
            y: 0,
        };
        studio.make_fonts();
        let mut add = |id, label, area| {
            let rect = studio.rect(area);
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
                area,
                label,
            });
        };
        for (i, scene) in Scene::ALL.into_iter().enumerate() {
            add(SCENE + i, scene.name(), (16, 128 + i as i32 * 78, 234, 66));
        }
        for (i, label) in ["Local", "Day", "Dusk", "Night"].into_iter().enumerate() {
            add(LIGHT + i, label, (292 + i as i32 * 65, 584, 61, 34));
        }
        for (id, label, x, width) in [
            (WEATHER, "Weather", 574, 105),
            (CLOCK, "Clock", 687, 92),
            (ANIMATE, "Live wallpaper", 787, 151),
            (REFRESH, "Refresh still", 946, 146),
        ] {
            add(id, label, (x, 584, width, 34));
        }
        add(EXPORT, "Save PNG…", (695, 629, 104, 36));
        add(HIDE, "Hide to tray", (807, 629, 112, 36));
        add(APPLY, "Apply wallpaper", (927, 629, 165, 36));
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
        let scale =
            (f64::from(width) / f64::from(SIZE.0)).min(f64::from(height) / f64::from(SIZE.1));
        if (self.scale - scale).abs() > 0.002 {
            self.scale = scale;
            self.make_fonts();
        }
        self.x = (width - self.px(SIZE.0)) / 2;
        self.y = (height - self.px(SIZE.1)) / 2;
        for control in &self.controls {
            let rect = self.rect(control.area);
            unsafe {
                MoveWindow(
                    control.window,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    0,
                );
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
        self.rect(PREVIEW)
    }

    pub fn status(&self, window: HWND, message: &str) {
        let mut status = self.status.borrow_mut();
        if *status != message {
            *status = message.to_owned();
            unsafe {
                InvalidateRect(window, &self.rect(FOOTER), 0);
            }
        }
    }

    fn px(&self, n: i32) -> i32 {
        (f64::from(n) * self.scale).round() as i32
    }

    fn rect(&self, (x, y, w, h): Area) -> RECT {
        RECT {
            left: self.x + self.px(x),
            top: self.y + self.px(y),
            right: self.x + self.px(x + w),
            bottom: self.y + self.px(y + h),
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
        self.heading = make(32, 650, "Segoe UI");
        self.brand = make(25, 650, "Segoe UI");
    }

    pub fn paint(&self, dc: HDC, invalid: RECT, settings: Settings, frame: &Canvas) {
        let preview = self.preview();
        let preview_only = invalid.left >= preview.left
            && invalid.right <= preview.right
            && invalid.top >= preview.top
            && invalid.bottom <= preview.bottom;
        if !preview_only {
            fill(dc, &invalid, BG);
            fill(dc, &self.rect((0, 0, 267, SIZE.1)), RAIL);
            fill(dc, &self.rect((266, 0, 1, SIZE.1)), BORDER);
            fill(dc, &self.rect((20, 25, 38, 38)), PICKED);
            for (x, y, w, h) in [(28, 45, 22, 4), (33, 37, 12, 9), (37, 33, 5, 5)] {
                fill(dc, &self.rect((x, y, w, h)), ACCENT);
            }
            text(
                dc,
                self.brand,
                TEXT,
                "Winviron",
                self.rect((69, 26, 166, 34)),
                DT_LEFT,
            );
            text(
                dc,
                self.small,
                MUTED,
                "SCENE LIBRARY",
                self.rect((22, 100, 190, 20)),
                DT_LEFT,
            );

            text(
                dc,
                self.heading,
                TEXT,
                settings.scene.name(),
                self.rect((292, 17, 760, 47)),
                DT_LEFT,
            );
            text(
                dc,
                self.body,
                MUTED,
                settings.scene.description(),
                self.rect((293, 65, 780, 20)),
                DT_LEFT,
            );
            fill(dc, &self.rect((290, 92, 804, 454)), BORDER);
            text(
                dc,
                self.strong,
                TEXT,
                "Lighting",
                self.rect((292, 558, 255, 20)),
                DT_LEFT,
            );
            text(
                dc,
                self.strong,
                TEXT,
                "Wallpaper settings",
                self.rect((574, 558, 400, 20)),
                DT_LEFT,
            );
            fill(dc, &self.rect((292, 672, 800, 1)), BORDER);
            text(
                dc,
                self.body,
                MUTED,
                self.status.borrow().as_str(),
                self.rect(FOOTER),
                DT_LEFT | DT_WORDBREAK,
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
        let outline = if focused || selected { ACCENT } else { BORDER };
        let body = match (disabled, primary, selected, pressed) {
            (true, _, _, _) => RAIL,
            (_, true, _, true) => 0xbacb95,
            (_, true, _, _) => ACCENT,
            (_, _, true, _) => PICKED,
            (_, _, _, true) => BORDER,
            _ => PANEL,
        };
        fill(dc, &r, outline);
        let inset = self.px(1).max(1);
        fill(
            dc,
            &RECT {
                left: r.left + inset,
                top: r.top + inset,
                right: r.right - inset,
                bottom: r.bottom - inset,
            },
            body,
        );
        let local = |(x, y, w, h): Area| RECT {
            left: r.left + self.px(x),
            top: r.top + self.px(y),
            right: r.left + self.px(x + w),
            bottom: r.top + self.px(y + h),
        };
        if let Some(scene) = scene {
            let index = id - SCENE;
            let tag = [
                "Canal market",
                "Woodland pond",
                "Working farm",
                "Frozen lodge",
            ][index];
            live::blit(
                dc,
                &self.thumbnails[index],
                local((8, 11, 78, 44)),
                Viewport::FULL,
            );
            text(
                dc,
                self.strong,
                TEXT,
                scene.name(),
                local((97, 14, 132, 23)),
                DT_LEFT,
            );
            text(
                dc,
                self.small,
                MUTED,
                tag,
                local((97, 37, 132, 18)),
                DT_LEFT,
            );
        } else if let Some(on) = Self::checked(settings, id) {
            let track = local((8, 10, 26, 14));
            fill(dc, &track, if on { ACCENT } else { BORDER });
            fill(
                dc,
                &local((if on { 23 } else { 10 }, 12, 9, 10)),
                if on { DARK } else { MUTED },
            );
            let content = RECT {
                left: self.px(43),
                right: r.right - self.px(5),
                ..r
            };
            text(dc, self.body, TEXT, control.label, content, DT_LEFT);
        } else {
            text(
                dc,
                if primary { self.strong } else { self.body },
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
            let client = RECT {
                left: 0,
                top: 0,
                right: 840,
                bottom: 540,
            };
            studio.resize(client);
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
                assert!(bounds.right <= client.right && bounds.bottom <= client.bottom);
            }
            DestroyWindow(parent);
        }
    }
}
