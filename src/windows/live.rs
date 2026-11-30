use std::{
    cell::RefCell,
    io,
    mem::size_of,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};
use windows_sys::core::BOOL;
use winviron::art::{Animation, Canvas, Moment, Settings, Viewport, WIDTH};

use super::wallpaper::wide;

const CLASS: &str = "WinvironWallpaperSurface";
const RAISE_DESKTOP: u32 = 0x052c;

struct Host {
    parent: HWND,
    icons: HWND,
    worker: HWND,
}

pub struct LiveWallpaper {
    window: HWND,
    host: Host,
    surface: Box<RefCell<Surface>>,
    bounds: RECT,
}

struct Surface {
    animation: Animation,
    view: Viewport,
}

impl LiveWallpaper {
    pub fn attach(
        instance: HINSTANCE,
        settings: Settings,
        now: Moment,
        time: f64,
    ) -> io::Result<Self> {
        let host = find_host()
            .ok_or_else(|| io::Error::other("Windows did not expose a compatible desktop layer"))?;
        let bounds = primary_bounds();
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let view = Viewport::cover(width as u32, height as u32);
        let mut animation = Animation::default();
        animation.draw(settings, now, time, view);
        let surface = Box::new(RefCell::new(Surface { animation, view }));
        unsafe {
            let class_name = wide(CLASS);
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(surface_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..WNDCLASSW::default()
            });
            let layered = !host.icons.is_null();
            let styles = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
            let window = CreateWindowExW(
                styles | if layered { WS_EX_LAYERED } else { 0 },
                class_name.as_ptr(),
                null(),
                WS_CHILD | WS_DISABLED,
                0,
                0,
                width,
                height,
                host.parent,
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error());
            }
            let live = Self {
                window,
                host,
                surface,
                bounds,
            };
            SetWindowLongPtrW(
                window,
                GWLP_USERDATA,
                std::ptr::from_ref(live.surface.as_ref()) as isize,
            );
            if layered && SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut origin = POINT {
                x: bounds.left,
                y: bounds.top,
            };
            MapWindowPoints(null_mut(), live.host.parent, &mut origin, 1);
            let after = if layered {
                live.host.icons
            } else {
                HWND_BOTTOM
            };
            if SetWindowPos(
                window,
                after,
                origin.x,
                origin.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            InvalidateRect(window, null(), 0);
            if !live.usable() {
                return Err(io::Error::other(
                    "The desktop layer could not be kept behind the icons",
                ));
            }
            Ok(live)
        }
    }

    pub fn usable(&self) -> bool {
        let bounds = primary_bounds();
        unsafe {
            IsWindow(self.window) != 0
                && GetParent(self.window) == self.host.parent
                && IsWindowVisible(self.window) != 0
                && (self.host.icons.is_null()
                    || (above(self.host.icons, self.window)
                        && above(self.window, self.host.worker)))
                && (bounds.left, bounds.top, bounds.right, bounds.bottom)
                    == (
                        self.bounds.left,
                        self.bounds.top,
                        self.bounds.right,
                        self.bounds.bottom,
                    )
        }
    }

    pub fn covered(&self) -> bool {
        unsafe {
            let foreground = GetForegroundWindow();
            if foreground.is_null()
                || foreground == self.host.parent
                || foreground == GetShellWindow()
                || IsIconic(foreground) != 0
            {
                return false;
            }
            let mut name = [0_u16; 32];
            let count = GetClassNameW(foreground, name.as_mut_ptr(), name.len() as i32);
            let name = String::from_utf16_lossy(&name[..count.max(0) as usize]);
            if matches!(
                name.as_str(),
                "WorkerW" | "Progman" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
            let mut rect = RECT::default();
            if GetWindowRect(foreground, &mut rect) == 0 {
                return false;
            }
            // Maximized windows can leave the taskbar visible, so compare them
            // with the work area. Borderless full-screen apps use monitor bounds.
            let bounds = if IsZoomed(foreground) != 0 {
                primary_work_area()
            } else {
                self.bounds
            };
            rect.left <= bounds.left
                && rect.top <= bounds.top
                && rect.right >= bounds.right
                && rect.bottom >= bounds.bottom
        }
    }

    pub fn draw(&self, settings: Settings, now: Moment, time: f64) {
        let mut surface = self.surface.borrow_mut();
        let view = surface.view;
        surface.animation.draw(settings, now, time, view);
        unsafe {
            InvalidateRect(self.window, null(), 0);
        }
    }
}

impl Drop for LiveWallpaper {
    fn drop(&mut self) {
        unsafe {
            if GetWindowLongPtrW(self.window, GWLP_USERDATA)
                == std::ptr::from_ref(self.surface.as_ref()) as isize
            {
                SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
                DestroyWindow(self.window);
            }
        }
    }
}

fn primary_info() -> MONITORINFO {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            info.rcMonitor.right = GetSystemMetrics(SM_CXSCREEN).max(1);
            info.rcMonitor.bottom = GetSystemMetrics(SM_CYSCREEN).max(1);
            info.rcWork = info.rcMonitor;
        }
    }
    info
}

fn primary_bounds() -> RECT {
    primary_info().rcMonitor
}

fn primary_work_area() -> RECT {
    primary_info().rcWork
}

fn find_host() -> Option<Host> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        let mut explorer = 0;
        let mut progman_process = 0;
        GetWindowThreadProcessId(GetShellWindow(), &mut explorer);
        GetWindowThreadProcessId(progman, &mut progman_process);
        if explorer == 0 || explorer != progman_process {
            return None;
        }
        let raised =
            GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
        if let Some(host) = identify_host(progman, raised) {
            return Some(host);
        }

        // Explorer has no public live-background API. Request its wallpaper
        // layer with a bounded call, then validate the window hierarchy again.
        let request = |wparam, lparam| {
            SendMessageTimeoutW(
                progman,
                RAISE_DESKTOP,
                wparam,
                lparam,
                SMTO_ABORTIFHUNG,
                200,
                null_mut(),
            );
        };
        if raised {
            request(0x0d, 0);
            request(0x0d, 1);
        } else {
            request(0, 0);
        }
        identify_host(progman, raised)
    }
}

unsafe fn identify_host(progman: HWND, raised: bool) -> Option<Host> {
    unsafe {
        if raised {
            let icons = FindWindowExW(
                progman,
                null_mut(),
                wide("SHELLDLL_DefView").as_ptr(),
                null(),
            );
            if icons.is_null() || GetWindowLongPtrW(icons, GWL_EXSTYLE) as u32 & WS_EX_LAYERED == 0
            {
                return None;
            }
            let worker = FindWindowExW(progman, icons, wide("WorkerW").as_ptr(), null());
            return (!worker.is_null() && spans_primary(progman)).then_some(Host {
                parent: progman,
                icons,
                worker,
            });
        }
        let mut worker: HWND = null_mut();
        EnumWindows(
            Some(classic_worker),
            std::ptr::from_mut(&mut worker) as LPARAM,
        );
        (!worker.is_null()).then_some(Host {
            parent: worker,
            icons: null_mut(),
            worker,
        })
    }
}

unsafe extern "system" fn classic_worker(window: HWND, result: LPARAM) -> BOOL {
    unsafe {
        let icon_class = wide("SHELLDLL_DefView");
        let icons = FindWindowExW(window, null_mut(), icon_class.as_ptr(), null());
        if icons.is_null() {
            return 1;
        }
        let worker = FindWindowExW(null_mut(), window, wide("WorkerW").as_ptr(), null());
        if worker.is_null()
            || !spans_primary(worker)
            || !FindWindowExW(worker, null_mut(), icon_class.as_ptr(), null()).is_null()
        {
            return 1;
        }
        let mut explorer = 0;
        let mut worker_process = 0;
        GetWindowThreadProcessId(GetShellWindow(), &mut explorer);
        GetWindowThreadProcessId(worker, &mut worker_process);
        if explorer == 0 || worker_process != explorer {
            return 1;
        }
        *(result as *mut HWND) = worker;
        0
    }
}

fn above(mut window: HWND, lower: HWND) -> bool {
    for _ in 0..256 {
        window = unsafe { GetWindow(window, GW_HWNDNEXT) };
        if window.is_null() {
            break;
        }
        if window == lower {
            return true;
        }
    }
    false
}

fn spans_primary(window: HWND) -> bool {
    let bounds = primary_bounds();
    let mut area = RECT::default();
    unsafe {
        if GetClientRect(window, &mut area) == 0 {
            return false;
        }
        MapWindowPoints(window, null_mut(), std::ptr::from_mut(&mut area).cast(), 2);
    }
    area.left <= bounds.left
        && area.top <= bounds.top
        && area.right >= bounds.right
        && area.bottom >= bounds.bottom
}

pub fn blit(dc: HDC, canvas: &Canvas, to: RECT, source: Viewport) {
    // Pass the full height of a cropped top-down DIB so GDI does not need
    // to interpret a source Y offset.
    let rows = &canvas.pixels[(source.y * WIDTH) as usize..];
    let bitmap = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: WIDTH,
            biHeight: -source.h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    unsafe {
        SetStretchBltMode(dc, COLORONCOLOR);
        StretchDIBits(
            dc,
            to.left,
            to.top,
            to.right - to.left,
            to.bottom - to.top,
            source.x,
            0,
            source.w,
            source.h,
            rows.as_ptr().cast(),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}

unsafe extern "system" fn surface_proc(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<Surface>;
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(window, &mut paint);
                if let Some(state) = state.as_ref()
                    && let Ok(surface) = state.try_borrow()
                {
                    let mut target = RECT::default();
                    GetClientRect(window, &mut target);
                    blit(dc, surface.animation.current_frame(), target, surface.view);
                }
                EndPaint(window, &paint);
                0
            }
            _ => DefWindowProcW(window, message, wp, lp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gdi_blit_uses_top_down_viewport_and_nearest_pixels() {
        let mut canvas = Canvas {
            pixels: vec![0; (winviron::art::HEIGHT * WIDTH) as usize],
        };
        canvas.pixels[34 * WIDTH as usize + 17] = 0x123456;
        canvas.pixels[34 * WIDTH as usize + 18] = 0xabcdef;
        canvas.pixels[35 * WIDTH as usize + 17] = 0x834522;
        canvas.pixels[35 * WIDTH as usize + 18] = 0x228345;
        let bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 4,
                biHeight: -2,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        unsafe {
            let target = CreateCompatibleDC(null_mut());
            assert!(!target.is_null());
            let mut bits = null_mut();
            let dib = CreateDIBSection(target, &bitmap, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!dib.is_null());
            let previous = SelectObject(target, dib);
            blit(
                target,
                &canvas,
                RECT {
                    left: 0,
                    top: 0,
                    right: 4,
                    bottom: 2,
                },
                Viewport {
                    x: 17,
                    y: 34,
                    w: 2,
                    h: 2,
                },
            );
            GdiFlush();
            let colors: Vec<_> = std::slice::from_raw_parts(bits.cast::<u32>(), 8)
                .iter()
                .map(|pixel| pixel & 0xffffff)
                .collect();
            SelectObject(target, previous);
            DeleteObject(dib);
            DeleteDC(target);
            assert_eq!(
                colors,
                [
                    0x123456, 0x123456, 0xabcdef, 0xabcdef, 0x834522, 0x834522, 0x228345, 0x228345
                ]
            );
        }
    }
}
