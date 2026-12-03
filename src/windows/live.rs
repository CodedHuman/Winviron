mod present;

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    mem::size_of,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SetLastError, WPARAM},
    Graphics::{
        Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Gdi::*,
    },
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext,
        },
        WindowsAndMessaging::*,
    },
};
use windows_sys::core::BOOL;
use winviron::art::{Animation, Canvas, Moment, Settings, Viewport, WIDTH, WorldState};

use super::wallpaper::wide;
pub(super) use present::Backend;
use present::Presenter;

const CLASS: &str = "WinvironWallpaperSurface";
const RAISE_DESKTOP: u32 = 0x052c;

#[derive(Clone, Copy)]
struct Host {
    parent: HWND,
    after: HWND,
    backdrop: HWND,
    layered: bool,
}

pub struct LiveWallpaper {
    window: HWND,
    host: Host,
    animation: Box<Animation>,
    view: Viewport,
    presenter: Option<Presenter>,
    progress: FrameProgress,
    backend: Backend,
    bounds: RECT,
}

struct DpiContext(DPI_AWARENESS_CONTEXT);

impl DpiContext {
    fn match_parent(parent: HWND) -> Self {
        unsafe {
            let context = GetWindowDpiAwarenessContext(parent);
            Self(if context.is_null() {
                null_mut()
            } else {
                SetThreadDpiAwarenessContext(context)
            })
        }
    }
}

impl Drop for DpiContext {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

#[derive(Default)]
struct FrameProgress {
    first_signature: Option<u64>,
    running: bool,
    frames_without_progress: u8,
}

impl FrameProgress {
    fn observe(&mut self, canvas: &Canvas, accepted: bool) -> io::Result<bool> {
        if accepted && self.running {
            self.frames_without_progress = 0;
            return Ok(false);
        }
        if accepted {
            let mut hash = DefaultHasher::new();
            canvas.pixels.hash(&mut hash);
            let signature = hash.finish();
            match self.first_signature {
                None => self.first_signature = Some(signature),
                Some(first) if first != signature => {
                    self.running = true;
                    self.frames_without_progress = 0;
                    return Ok(true);
                }
                Some(_) => {}
            }
        }
        self.frames_without_progress += 1;
        if self.frames_without_progress >= 90 {
            return Err(io::Error::other(
                "Windows stopped accepting changing wallpaper frames",
            ));
        }
        Ok(false)
    }
}

impl LiveWallpaper {
    pub fn attach(
        instance: HINSTANCE,
        settings: Settings,
        now: Moment,
        time: f64,
        force_layered: bool,
        state: &WorldState,
    ) -> io::Result<Self> {
        let hosts = find_hosts()?;
        let mut error = io::Error::other("Explorer has not created a wallpaper layer");
        let backends = [
            (!force_layered).then_some(Backend::DirectComposition),
            Some(Backend::LayeredWindow),
        ];
        for host in hosts.into_iter().flatten() {
            if unsafe { IsWindowVisible(host.parent) } == 0 {
                error = io::Error::other("Explorer's wallpaper layer is hidden");
                continue;
            }
            for backend in backends.into_iter().flatten() {
                match Self::attach_to(host, backend, instance, settings, now, time, state) {
                    Ok(live) => return Ok(live),
                    Err(reason) => error = reason,
                }
            }
        }
        Err(error)
    }

    fn attach_to(
        host: Host,
        backend: Backend,
        instance: HINSTANCE,
        settings: Settings,
        now: Moment,
        time: f64,
        state: &WorldState,
    ) -> io::Result<Self> {
        // Keep the attachment in Explorer's DPI mode without changing the preview.
        let _desktop_dpi = DpiContext::match_parent(host.parent);
        let bounds = primary_bounds();
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let view = Viewport::cover(width as u32, height as u32);
        let mut animation = Box::new(Animation::resume(state.clone()));
        animation.draw(settings, now, time, view);
        unsafe {
            let class_name = wide(CLASS);
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(surface_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..WNDCLASSW::default()
            });
            let layered = host.layered || backend == Backend::LayeredWindow;
            let styles = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
            let window = CreateWindowExW(
                styles
                    | if layered {
                        WS_EX_LAYERED
                    } else {
                        WS_EX_NOREDIRECTIONBITMAP
                    },
                class_name.as_ptr(),
                null(),
                WS_POPUP | WS_DISABLED,
                0,
                0,
                width,
                height,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return Err(window_error("Create window"));
            }
            let mut live = Self {
                window,
                host,
                animation,
                view,
                presenter: None,
                progress: FrameProgress::default(),
                backend,
                bounds,
            };
            SetWindowLongPtrW(
                window,
                GWLP_USERDATA,
                std::ptr::from_ref(live.animation.as_ref()) as isize,
            );
            if host.layered
                && backend == Backend::DirectComposition
                && SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0
            {
                return Err(window_error("Set transparency"));
            }
            SetWindowLongPtrW(window, GWL_STYLE, (WS_CHILD | WS_DISABLED) as isize);
            SetLastError(0);
            SetParent(window, live.host.parent);
            let attachment_error = io::Error::last_os_error();
            if GetParent(window) != live.host.parent {
                return Err(io::Error::other(format!(
                    "Attach to Explorer: {attachment_error}"
                )));
            }
            let mut origin = POINT {
                x: bounds.left,
                y: bounds.top,
            };
            MapWindowPoints(null_mut(), live.host.parent, &mut origin, 1);
            let after = if live.host.after.is_null() {
                HWND_BOTTOM
            } else {
                live.host.after
            };
            if SetWindowPos(
                window,
                after,
                origin.x,
                origin.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            ) == 0
            {
                return Err(window_error("Position behind icons"));
            }
            if !live.in_order() {
                return Err(io::Error::other("Explorer reordered the wallpaper window"));
            }
            let mut client = RECT::default();
            if GetClientRect(window, &mut client) == 0 {
                return Err(window_error("Measure wallpaper frame"));
            }
            let mut presenter = Presenter::new(backend, window, client, view)?;
            let frame = live.animation.current_frame();
            let accepted = presenter.present(window, frame, view)?;
            live.progress.observe(frame, accepted)?;
            live.presenter = Some(presenter);
            Ok(live)
        }
    }

    fn in_order(&self) -> bool {
        self.host.after.is_null()
            || (above(self.host.after, self.window)
                && (self.host.backdrop.is_null() || above(self.window, self.host.backdrop)))
    }

    pub fn usable(&self) -> bool {
        let _desktop_dpi = DpiContext::match_parent(self.host.parent);
        let bounds = primary_bounds();
        unsafe {
            IsWindowVisible(self.window) != 0
                && GetParent(self.window) == self.host.parent
                && self.in_order()
                && (bounds.left, bounds.top, bounds.right, bounds.bottom)
                    == (
                        self.bounds.left,
                        self.bounds.top,
                        self.bounds.right,
                        self.bounds.bottom,
                    )
        }
    }

    pub fn covered(&self, control_window: HWND) -> bool {
        let _desktop_dpi = DpiContext::match_parent(self.host.parent);
        unsafe {
            let foreground = GetForegroundWindow();
            if foreground.is_null()
                || foreground == self.host.parent
                || foreground == GetShellWindow()
                || foreground == control_window
                || IsIconic(foreground) != 0
                || IsWindowVisible(foreground) == 0
            {
                return false;
            }
            let mut name = [0_u16; 32];
            let count = GetClassNameW(foreground, name.as_mut_ptr(), name.len() as i32);
            let name = String::from_utf16_lossy(&name[..count.max(0) as usize]);
            if matches!(
                name.as_str(),
                "WorkerW"
                    | "Progman"
                    | "SHELLDLL_DefView"
                    | "SysListView32"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
            let mut cloaked = 0_u32;
            if DwmGetWindowAttribute(
                foreground,
                DWMWA_CLOAKED as u32,
                std::ptr::from_mut(&mut cloaked).cast(),
                size_of::<u32>() as u32,
            ) >= 0
                && cloaked != 0
            {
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

    pub fn running(&self) -> bool {
        self.progress.running
    }

    pub fn backend(&self) -> Backend {
        self.backend
    }

    pub fn draw(&mut self, settings: Settings, now: Moment, time: f64) -> io::Result<bool> {
        let frame = self.animation.draw(settings, now, time, self.view);
        let accepted = self
            .presenter
            .as_mut()
            .expect("mounted presenter")
            .present(self.window, frame, self.view)?;
        self.progress.observe(frame, accepted)
    }
}

impl Drop for LiveWallpaper {
    fn drop(&mut self) {
        self.presenter.take();
        unsafe {
            if GetWindowLongPtrW(self.window, GWLP_USERDATA)
                == std::ptr::from_ref(self.animation.as_ref()) as isize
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

fn window_error(action: &str) -> io::Error {
    let error = io::Error::last_os_error();
    io::Error::other(format!("{action}: {error}"))
}

fn find_hosts() -> io::Result<[Option<Host>; 2]> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if progman.is_null() {
            return Err(io::Error::other("Explorer's desktop window is missing"));
        }
        let mut explorer = 0;
        GetWindowThreadProcessId(progman, &mut explorer);
        let hosts = identify_hosts(progman, explorer, false);
        if hosts.iter().any(Option::is_some) {
            return Ok(hosts);
        }

        // Explorer creates this layer on demand. Probe again on the next timer
        // tick if the shell has not finished constructing its window tree.
        let request = |wparam, lparam| {
            SendMessageTimeoutW(
                progman,
                RAISE_DESKTOP,
                wparam,
                lparam,
                SMTO_ABORTIFHUNG,
                300,
                null_mut(),
            );
        };
        request(0x0d, 1);
        let hosts = identify_hosts(progman, explorer, true);
        if hosts.iter().any(Option::is_some) {
            return Ok(hosts);
        }
        if GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP == 0 {
            request(0, 0);
        }
        Ok(identify_hosts(progman, explorer, true))
    }
}

fn identify_hosts(progman: HWND, explorer: u32, allow_raised_root: bool) -> [Option<Host>; 2] {
    unsafe {
        let icons = FindWindowExW(
            progman,
            null_mut(),
            wide("SHELLDLL_DefView").as_ptr(),
            null(),
        );
        if !icons.is_null() {
            let worker = FindWindowExW(progman, null_mut(), wide("WorkerW").as_ptr(), null());
            let layered_icons = GetWindowLongPtrW(icons, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0;
            let raised =
                GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
            if allow_raised_root
                && raised
                && layered_icons
                && worker.is_null()
                && covers_primary(progman)
            {
                return [
                    Some(Host {
                        parent: progman,
                        after: icons,
                        backdrop: null_mut(),
                        layered: true,
                    }),
                    None,
                ];
            }
            if !worker.is_null() && above(icons, worker) && covers_primary(worker) {
                let nested = Host {
                    parent: worker,
                    after: null_mut(),
                    backdrop: null_mut(),
                    layered: false,
                };
                if layered_icons {
                    return [
                        Some(Host {
                            parent: progman,
                            after: icons,
                            backdrop: worker,
                            layered: true,
                        }),
                        Some(nested),
                    ];
                }
                return [Some(nested), None];
            }
        }
        let mut search = ClassicSearch {
            explorer,
            worker: null_mut(),
        };
        EnumWindows(
            Some(classic_worker),
            std::ptr::from_mut(&mut search) as LPARAM,
        );
        let host = (!search.worker.is_null()).then_some(Host {
            parent: search.worker,
            after: null_mut(),
            backdrop: null_mut(),
            layered: false,
        });
        [host, None]
    }
}

struct ClassicSearch {
    explorer: u32,
    worker: HWND,
}

unsafe extern "system" fn classic_worker(window: HWND, state: LPARAM) -> BOOL {
    unsafe {
        let search = &mut *(state as *mut ClassicSearch);
        let icon_class = wide("SHELLDLL_DefView");
        let mut owner = 0;
        GetWindowThreadProcessId(window, &mut owner);
        if owner != search.explorer
            || FindWindowExW(window, null_mut(), icon_class.as_ptr(), null()).is_null()
        {
            return 1;
        }
        let kind = wide("WorkerW");
        let mut previous = window;
        loop {
            let worker = FindWindowExW(null_mut(), previous, kind.as_ptr(), null());
            if worker.is_null() {
                return 1;
            }
            previous = worker;
            GetWindowThreadProcessId(worker, &mut owner);
            if owner == search.explorer
                && IsWindowVisible(worker) != 0
                && covers_primary(worker)
                && FindWindowExW(worker, null_mut(), icon_class.as_ptr(), null()).is_null()
            {
                search.worker = worker;
                return 0;
            }
        }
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

fn covers_primary(window: HWND) -> bool {
    let bounds = primary_bounds();
    let mut area = RECT::default();
    unsafe {
        if GetClientRect(window, &mut area) == 0 {
            return false;
        }
        MapWindowPoints(window, null_mut(), std::ptr::from_mut(&mut area).cast(), 2);
    }
    // Explorer and the app may round the virtual desktop differently at mixed DPI.
    let center_x = bounds.left + (bounds.right - bounds.left) / 2;
    let center_y = bounds.top + (bounds.bottom - bounds.top) / 2;
    area.left <= center_x && area.right > center_x && area.top <= center_y && area.bottom > center_y
}

pub fn blit(dc: HDC, canvas: &Canvas, to: RECT, source: Viewport) -> bool {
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
        ) > 0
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
            _ => DefWindowProcW(window, message, wp, lp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_surface_can_be_mounted_between_icons_and_backdrop() {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

        // Use a hidden window tree so the test never modifies the desktop.
        unsafe {
            let instance = GetModuleHandleW(null());
            let create = |parent: HWND, style, ex| {
                CreateWindowExW(
                    ex,
                    wide("STATIC").as_ptr(),
                    null(),
                    style,
                    0,
                    0,
                    1024,
                    768,
                    parent,
                    null_mut(),
                    instance,
                    null(),
                )
            };
            let parent = create(null_mut(), WS_POPUP, 0);
            let backdrop = create(parent, WS_CHILD, 0);
            let icons = create(parent, WS_CHILD, WS_EX_LAYERED);
            assert!(!parent.is_null() && !backdrop.is_null() && !icons.is_null());
            assert_ne!(
                SetWindowPos(
                    icons,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE
                ),
                0
            );
            assert!(above(icons, backdrop));
            let host = Host {
                parent,
                after: icons,
                backdrop,
                layered: true,
            };
            let settings = Settings::default();
            let result = LiveWallpaper::attach_to(
                host,
                Backend::LayeredWindow,
                instance,
                settings,
                Moment::SAMPLE,
                0.0,
                &WorldState::default(),
            );
            if let Ok(mut live) = result {
                assert_eq!(GetParent(live.window), parent);
                assert_ne!(
                    GetWindowLongPtrW(live.window, GWL_EXSTYLE) as u32 & WS_EX_LAYERED,
                    0
                );
                assert!(live.in_order());
                assert!(!live.running());
                assert!(live.draw(settings, Moment::SAMPLE, 1.0).unwrap());
                assert!(live.running());
                assert!(!live.draw(settings, Moment::SAMPLE, 2.0).unwrap());
                drop(live);
            } else {
                DestroyWindow(parent);
                panic!(
                    "Could not present to the layered wallpaper child: {}",
                    result.err().unwrap()
                );
            }
            DestroyWindow(parent);
        }
    }

    #[test]
    fn unchanged_or_deferred_frames_do_not_report_live_wallpaper() {
        let mut canvas = Canvas { pixels: vec![0, 1] };
        let mut progress = FrameProgress::default();
        assert!(!progress.observe(&canvas, true).unwrap());
        assert!(!progress.observe(&canvas, true).unwrap());
        canvas.pixels[1] = 2;
        assert!(!progress.observe(&canvas, false).unwrap());
        assert!(progress.observe(&canvas, true).unwrap());
        for _ in 0..89 {
            assert!(!progress.observe(&canvas, false).unwrap());
        }
        assert!(progress.observe(&canvas, false).is_err());
    }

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
