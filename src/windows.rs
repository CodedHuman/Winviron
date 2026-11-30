mod live;
mod wallpaper;

use std::{
    cell::RefCell,
    ffi::OsString,
    io,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread::{self, JoinHandle},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use wallpaper::{local_time, screen_size, wide};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
        RECT, WPARAM,
    },
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::{Dialogs::*, EM_SETLIMITTEXT},
        HiDpi::GetDpiForSystem,
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        Shell::*,
        WindowsAndMessaging::*,
    },
};
use winviron::art::{Animation, Light, Moment, Scene, Settings, Viewport};

const TITLE: &str = "Winviron";
const CLASS: &str = "WinvironDesktopWindow";
const PREVIEW: (i32, i32, i32, i32) = (24, 85, 640, 360);
const CONTENT: (i32, i32) = (930, 552);
const SCENE: usize = 100;
const LIGHT: usize = 101;
const SEED: usize = 102;
const SHUFFLE: usize = 103;
const CLOCK: usize = 104;
const WEATHER: usize = 105;
const REFRESH: usize = 106;
const APPLY: usize = 107;
const EXPORT: usize = 108;
const HIDE: usize = 109;
const TRAY_OPEN: usize = 110;
const TRAY_QUIT: usize = 111;
const ANIMATE: usize = 112;

const TIMER: usize = 1;
const FRAME_TIMER: usize = 2;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const SHOW_MESSAGE: u32 = WM_APP + 2;
const COMPLETE_MESSAGE: u32 = WM_APP + 3;
const CHECKED: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
struct FrameKey {
    light: Light,
    clock: Option<Moment>,
    weather: Option<u32>,
}

impl FrameKey {
    fn new(settings: Settings, now: Moment) -> Self {
        Self {
            light: settings.light.at(now.hour),
            clock: settings.clock.then_some(now),
            weather: settings.weather.then_some(now.phase()),
        }
    }
}

#[derive(Clone, Copy)]
struct Applied {
    settings: Settings,
    frame: FrameKey,
    size: (u32, u32),
}

struct Job {
    request: Applied,
    explicit: bool,
    result: Receiver<Result<Option<String>, String>>,
    thread: JoinHandle<()>,
}

struct App {
    window: HWND,
    scale: f64,
    instance: HINSTANCE,
    icon: HICON,
    taskbar_created: u32,
    font: HFONT,
    heading: HFONT,
    scene: HWND,
    light: HWND,
    seed: HWND,
    clock: HWND,
    weather: HWND,
    refresh: HWND,
    animate: HWND,
    apply: HWND,
    status: HWND,
    settings: Settings,
    preview: Animation,
    start_time: Instant,
    now: Moment,
    live: Option<live::LiveWallpaper>,
    live_covered: bool,
    live_force_layered: bool,
    live_attempts: u8,
    frame_timer: bool,
    applied: Option<Applied>,
    job: Option<Job>,
    tray: bool,
    timer: bool,
}

pub fn run() {
    if let Err(error) = unsafe { run_window() } {
        unsafe {
            MessageBoxW(
                null_mut(),
                wide(error.to_string()).as_ptr(),
                wide(TITLE).as_ptr(),
                MB_ICONERROR,
            )
        };
    }
}

unsafe fn run_window() -> io::Result<()> {
    // All HWND and GDI operations belong to this UI thread. The worker sends an
    // owned result through a channel and posts a wake-up with no pointer payload.
    unsafe {
        let mutex = CreateMutexW(null(), 0, wide("Local\\Winviron.Desktop").as_ptr());
        let duplicate = GetLastError() == ERROR_ALREADY_EXISTS;
        if mutex.is_null() {
            return Err(io::Error::last_os_error());
        }
        struct Mutex(windows_sys::Win32::Foundation::HANDLE);
        impl Drop for Mutex {
            fn drop(&mut self) {
                unsafe { CloseHandle(self.0) };
            }
        }
        let _mutex = Mutex(mutex);
        let class_name = wide(CLASS);
        if duplicate {
            let previous = FindWindowW(class_name.as_ptr(), null());
            if !previous.is_null() {
                PostMessageW(previous, SHOW_MESSAGE, 0, 0);
            }
            return Ok(());
        }

        SetProcessDPIAware();
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let dpi_scale = f64::from(GetDpiForSystem()) / 96.0;
        let scale = dpi_scale
            .min(f64::from(work.right - work.left - 40) / f64::from(CONTENT.0))
            .min(f64::from(work.bottom - work.top - 75) / f64::from(CONTENT.1))
            .clamp(0.5, 4.0);
        let length = |value: i32| (f64::from(value) * scale).round() as i32;

        let instance = GetModuleHandleW(null());
        let icon = LoadIconW(null_mut(), IDI_APPLICATION);
        let class = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(window_proc),
            lpszClassName: class_name.as_ptr(),
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: icon,
            ..WNDCLASSW::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(io::Error::last_os_error());
        }
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut area = RECT {
            left: 0,
            top: 0,
            right: length(CONTENT.0),
            bottom: length(CONTENT.1),
        };
        AdjustWindowRectEx(&mut area, style, 0, WS_EX_CONTROLPARENT);
        let w = area.right - area.left;
        let h = area.bottom - area.top;
        let window = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class_name.as_ptr(),
            wide(TITLE).as_ptr(),
            style,
            work.left + (work.right - work.left - w) / 2,
            work.top + (work.bottom - work.top - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }

        let state = RefCell::new(App::new(window, instance, icon, scale));
        SetWindowLongPtrW(window, GWLP_USERDATA, std::ptr::from_ref(&state) as isize);
        ShowWindow(window, SW_SHOW);
        state.borrow_mut().wake_timer();
        let scene = state.borrow().scene;
        SetFocus(scene);
        let mut message = MSG::default();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 => return Ok(()),
                _ => {
                    if IsDialogMessageW(window, &message) == 0 {
                        TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
            }
        }
    }
}

impl App {
    unsafe fn new(window: HWND, instance: HINSTANCE, icon: HICON, scale: f64) -> Self {
        let settings = wallpaper::folder().map_or_else(
            |_| Settings::default(),
            |path| wallpaper::load_settings(&path),
        );
        let now = local_time();
        let mut app = Self {
            window,
            instance,
            icon,
            scale,
            taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
            font: null_mut(),
            heading: null_mut(),
            scene: null_mut(),
            light: null_mut(),
            seed: null_mut(),
            clock: null_mut(),
            weather: null_mut(),
            refresh: null_mut(),
            animate: null_mut(),
            apply: null_mut(),
            status: null_mut(),
            settings,
            preview: Animation::default(),
            start_time: Instant::now(),
            now,
            live: None,
            live_covered: false,
            live_force_layered: false,
            live_attempts: 0,
            frame_timer: false,
            applied: None,
            job: None,
            tray: false,
            timer: false,
        };
        app.build_form();
        app.update_preview();
        app
    }

    fn px(&self, value: i32) -> i32 {
        (f64::from(value) * self.scale).round() as i32
    }

    fn control(
        &self,
        class: &str,
        label: &str,
        id: usize,
        style: u32,
        area: (i32, i32, i32, i32),
    ) -> HWND {
        let (x, y, w, h) = area;
        unsafe {
            let control = CreateWindowExW(
                if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 },
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                self.px(x),
                self.px(y),
                self.px(w),
                self.px(h),
                self.window,
                id as HMENU,
                self.instance,
                null(),
            );
            SendMessageW(control, WM_SETFONT, self.font as usize, 1);
            control
        }
    }

    fn build_form(&mut self) {
        const TAB: u32 = WS_TABSTOP;
        const DROP: u32 = WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32;
        const CHECK: u32 = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
        let scale = self.scale;
        let make_font = |height, weight| unsafe {
            CreateFontW(
                -(f64::from(height) * scale).round() as i32,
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
                wide("Segoe UI").as_ptr(),
            )
        };
        self.font = make_font(15, 400);
        self.heading = make_font(32, 650);
        let title = self.control("STATIC", TITLE, 0, 0, (24, 12, 450, 43));
        unsafe {
            SendMessageW(title, WM_SETFONT, self.heading as usize, 1);
        }
        self.control(
            "STATIC",
            "Procedural pixel-art wallpapers",
            0,
            0,
            (25, 55, 600, 20),
        );

        self.control("STATIC", "&Scene", 0, 0, (688, 85, 213, 20));
        self.scene = self.control("COMBOBOX", "", SCENE, DROP, (688, 106, 218, 180));
        self.control("STATIC", "&Lighting", 0, 0, (688, 148, 213, 20));
        self.light = self.control("COMBOBOX", "", LIGHT, DROP, (688, 169, 218, 180));
        self.clock = self.control(
            "BUTTON",
            "Show &clock and date",
            CLOCK,
            CHECK,
            (688, 218, 218, 24),
        );
        self.weather = self.control(
            "BUTTON",
            "Show &weather",
            WEATHER,
            CHECK,
            (688, 247, 218, 24),
        );
        self.animate = self.control(
            "BUTTON",
            "Animate &wallpaper",
            ANIMATE,
            CHECK,
            (688, 276, 218, 24),
        );
        self.refresh = self.control(
            "BUTTON",
            "Refresh &still wallpaper",
            REFRESH,
            CHECK,
            (688, 302, 218, 24),
        );
        self.apply = self.control(
            "BUTTON",
            "&Apply wallpaper",
            APPLY,
            TAB,
            (688, 343, 218, 35),
        );
        self.control("BUTTON", "Save &PNG…", EXPORT, TAB, (688, 385, 218, 33));
        self.control("BUTTON", "&Hide to tray", HIDE, TAB, (688, 426, 218, 33));
        self.control("STATIC", "&Seed", 0, 0, (24, 464, 45, 24));
        self.seed = self.control(
            "EDIT",
            &self.settings.seed.to_string(),
            SEED,
            TAB | ES_NUMBER as u32 | ES_AUTOHSCROLL as u32,
            (67, 460, 169, 27),
        );
        self.control("BUTTON", "Sh&uffle seed", SHUFFLE, TAB, (247, 460, 121, 28));
        self.status = self.control(
            "STATIC",
            "Choose a scene, then apply it to your desktop.",
            0,
            0,
            (24, 496, 882, 48),
        );

        unsafe {
            for (index, scene) in Scene::ALL.into_iter().enumerate() {
                SendMessageW(
                    self.scene,
                    CB_ADDSTRING,
                    0,
                    wide(scene.name()).as_ptr() as isize,
                );
                if scene == self.settings.scene {
                    SendMessageW(self.scene, CB_SETCURSEL, index, 0);
                }
            }
            for (index, light) in Light::ALL.into_iter().enumerate() {
                SendMessageW(
                    self.light,
                    CB_ADDSTRING,
                    0,
                    wide(light.name()).as_ptr() as isize,
                );
                if light == self.settings.light {
                    SendMessageW(self.light, CB_SETCURSEL, index, 0);
                }
            }
            SendMessageW(self.seed, EM_SETLIMITTEXT, 20, 0);
            for (control, checked) in [
                (self.clock, self.settings.clock),
                (self.weather, self.settings.weather),
                (self.refresh, self.settings.refresh),
                (self.animate, self.settings.animate),
            ] {
                SendMessageW(control, BM_SETCHECK, usize::from(checked), 0);
            }
        }
    }

    fn read_settings(&self) -> Result<Settings, &'static str> {
        let selected = |control| unsafe { SendMessageW(control, CB_GETCURSEL, 0, 0) as usize };
        let checked =
            |control| unsafe { SendMessageW(control, BM_GETCHECK, 0, 0) as usize == CHECKED };
        let mut text = [0_u16; 21];
        let size = unsafe { GetWindowTextW(self.seed, text.as_mut_ptr(), text.len() as i32) };
        let seed = String::from_utf16_lossy(&text[..size.max(0) as usize])
            .parse()
            .map_err(|_| "Enter a seed from 0 to 18446744073709551615.")?;
        Ok(Settings {
            scene: Scene::ALL
                .get(selected(self.scene))
                .copied()
                .unwrap_or_default(),
            light: Light::ALL
                .get(selected(self.light))
                .copied()
                .unwrap_or_default(),
            seed,
            clock: checked(self.clock),
            weather: checked(self.weather),
            refresh: checked(self.refresh),
            animate: checked(self.animate),
        })
    }

    fn preview_area(&self) -> RECT {
        let (x, y, w, h) = PREVIEW;
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }

    fn preview_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.window) != 0 && IsIconic(self.window) == 0 }
    }

    fn update_preview(&mut self) {
        self.preview.draw(
            self.settings,
            self.now,
            self.start_time.elapsed().as_secs_f64(),
            Viewport::FULL,
        );
        unsafe {
            InvalidateRect(self.window, &self.preview_area(), 0);
        }
    }

    fn frame(&mut self) {
        if self.preview_visible() {
            self.update_preview();
        }
        if let (Some(live), Some(applied)) = (&mut self.live, self.applied)
            && !self.live_covered
        {
            match live.draw(
                applied.settings,
                self.now,
                self.start_time.elapsed().as_secs_f64(),
            ) {
                Ok(true) => self.status(
                    "Live frames accepted for the primary display. Hide to tray to keep them running.",
                ),
                Ok(false) => {}
                Err(error) => {
                    let try_layered = live.backend() == live::Backend::DirectComposition;
                    self.live = None;
                    self.live_force_layered = try_layered;
                    self.live_attempts = if try_layered { 3 } else { 0 };
                    let detail = error.to_string();
                    self.status(&format!(
                        "Live wallpaper stopped. {}. Still wallpaper available.",
                        detail.trim_end_matches('.')
                    ));
                    self.wake_timer();
                }
            }
        }
    }

    fn attach_live(&mut self) -> String {
        let Some(item) = self.applied.filter(|item| item.settings.animate) else {
            self.live = None;
            self.live_covered = false;
            self.live_attempts = 0;
            return "Wallpaper applied as a still image.".into();
        };
        if self.live.as_ref().is_none_or(|live| !live.usable()) {
            self.live = None;
            self.live_covered = false;
            match live::LiveWallpaper::attach(
                self.instance,
                item.settings,
                self.now,
                self.start_time.elapsed().as_secs_f64(),
                self.live_force_layered,
            ) {
                Ok(live) => self.live = Some(live),
                Err(error) => {
                    let detail = error.to_string();
                    return format!(
                        "Live wallpaper unavailable. {}. Still wallpaper applied.",
                        detail.trim_end_matches('.')
                    );
                }
            }
        }
        self.live_attempts = 0;
        self.live_covered = self
            .live
            .as_ref()
            .is_some_and(|live| live.covered(self.window));
        self.live_status().into()
    }

    fn live_status(&self) -> &'static str {
        if self.live_covered {
            "Live wallpaper paused while another window covers the primary display."
        } else if self.live.as_ref().is_some_and(live::LiveWallpaper::running) {
            "Live frames accepted for the primary display. Hide to tray to keep them running."
        } else {
            "Waiting for Windows to accept animated frames…"
        }
    }

    fn read_preview(&mut self) {
        match self.read_settings() {
            Ok(settings) => {
                self.settings = settings;
                self.now = local_time();
                self.update_preview();
                self.status(if self.applied.is_some() {
                    "Preview changed. Apply wallpaper to update your desktop."
                } else {
                    "Apply wallpaper to use this scene on your desktop."
                });
            }
            Err(error) => self.status(error),
        }
    }

    fn status(&self, message: &str) {
        unsafe {
            SetWindowTextW(self.status, wide(message).as_ptr());
        }
    }

    fn wake_timer(&mut self) {
        let frames = self.preview_visible() || (self.live.is_some() && !self.live_covered);
        let track = self.job.is_some()
            || self.preview_visible()
            || self.live.is_some()
            || self.live_attempts > 0
            || self.applied.is_some_and(|item| {
                let settings = item.settings;
                settings.refresh
                    && (settings.weather || settings.clock || settings.light == Light::Local)
            });
        unsafe {
            if self.frame_timer != frames {
                if frames {
                    self.frame_timer = SetTimer(self.window, FRAME_TIMER, 33, None) != 0;
                } else {
                    KillTimer(self.window, FRAME_TIMER);
                    self.frame_timer = false;
                }
            }
            if self.timer != track {
                if track {
                    self.timer = SetTimer(self.window, TIMER, 1000, None) != 0;
                } else {
                    KillTimer(self.window, TIMER);
                    self.timer = false;
                }
            }
        }
    }

    fn tick(&mut self) {
        if self
            .job
            .as_ref()
            .is_some_and(|job| job.thread.is_finished())
        {
            self.finish();
        }
        self.now = local_time();
        if self.live.as_ref().is_some_and(|live| !live.usable()) {
            self.live = None;
            self.live_attempts = 3;
        }
        if self.live_attempts > 0 {
            self.live_attempts -= 1;
            let message = self.attach_live();
            self.status(&message);
        }
        let covered = self
            .live
            .as_ref()
            .is_some_and(|live| live.covered(self.window));
        if covered != self.live_covered {
            self.live_covered = covered;
            if self.live.is_some() {
                self.status(self.live_status());
            }
        }
        if self.live.is_none()
            && self.live_attempts == 0
            && let Some(last) = self.applied.filter(|item| item.settings.refresh)
        {
            let next = Applied {
                frame: FrameKey::new(last.settings, self.now),
                size: screen_size(),
                ..last
            };
            if next.frame != last.frame || next.size != last.size {
                self.start(next, self.now, false);
            }
        }
        self.wake_timer();
    }

    fn start(&mut self, request: Applied, now: Moment, explicit: bool) {
        if self.job.is_some() {
            return;
        }
        let window = self.window as usize;
        let (send, result) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("winviron-wallpaper".into())
            .spawn(move || {
                let output = wallpaper::folder()
                    .map_err(|error| error.to_string())
                    .and_then(|folder| {
                        wallpaper::apply(&folder, request.settings, now, request.size)?;
                        let settings_error = if explicit {
                            wallpaper::store_settings(&folder, request.settings)
                                .err()
                                .map(|error| error.to_string())
                        } else {
                            None
                        };
                        Ok(settings_error)
                    });
                let _ = send.send(output);
                unsafe {
                    PostMessageW(window as HWND, COMPLETE_MESSAGE, 0, 0);
                }
            });
        match thread {
            Ok(thread) => {
                self.job = Some(Job {
                    request,
                    explicit,
                    result,
                    thread,
                });
                self.wake_timer();
                unsafe {
                    EnableWindow(self.apply, 0);
                }
                if explicit {
                    self.status("Applying wallpaper…");
                }
            }
            Err(error) => self.status(&format!("Could not start wallpaper update. {error}")),
        }
    }

    fn finish(&mut self) {
        let Some(job) = self.job.as_ref() else {
            return;
        };
        let result = match job.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            ready => ready,
        };
        let job = self.job.take().expect("wallpaper job was just checked");
        let _ = job.thread.join();
        unsafe {
            EnableWindow(self.apply, 1);
        }
        match result {
            Ok(Ok(warning)) => {
                self.applied = Some(job.request);
                if job.explicit {
                    self.now = local_time();
                    self.live = None;
                    self.live_force_layered = false;
                    self.live_attempts = 3;
                    let message = self.attach_live();
                    if let Some(warning) = warning {
                        self.status(&format!("{message} Could not save preferences. {warning}"));
                    } else {
                        self.status(&message);
                    }
                }
            }
            Ok(Err(error)) => {
                if !job.explicit {
                    // Pause after a failed automatic refresh. An explicit Apply
                    // can retry once the user has resolved the error.
                    self.applied = None;
                }
                self.status(&format!("Could not apply wallpaper. {error}"));
            }
            Err(error) => self.status(&format!("Wallpaper update did not finish. {error}")),
        }
        self.wake_timer();
    }

    fn apply(&mut self) {
        match self.read_settings() {
            Ok(settings) => {
                let now = local_time();
                self.start(
                    Applied {
                        settings,
                        frame: FrameKey::new(settings, now),
                        size: screen_size(),
                    },
                    now,
                    true,
                );
            }
            Err(error) => self.status(error),
        }
    }

    fn export(&self) {
        let settings = match self.read_settings() {
            Ok(settings) => settings,
            Err(error) => {
                self.status(error);
                return;
            }
        };
        let filename = format!("winviron-{}-{}.png", settings.scene.key(), settings.seed);
        let name = wide(filename);
        let mut buffer = vec![0_u16; 32768];
        buffer[..name.len()].copy_from_slice(&name);
        let filter = wide("PNG image (*.png)\0*.png\0");
        let extension = wide("png");
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.window,
            lpstrFilter: filter.as_ptr(),
            lpstrFile: buffer.as_mut_ptr(),
            nMaxFile: buffer.len() as u32,
            lpstrDefExt: extension.as_ptr(),
            Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
            ..OPENFILENAMEW::default()
        };
        if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
            if unsafe { CommDlgExtendedError() } != 0 {
                self.status("Could not open the Save PNG dialog.");
            }
            return;
        }
        let end = buffer
            .iter()
            .position(|&ch| ch == 0)
            .unwrap_or(buffer.len());
        let path = PathBuf::from(OsString::from_wide(&buffer[..end]));
        match wallpaper::export(&path, settings, local_time(), screen_size()) {
            Ok(()) => self.status("PNG saved."),
            Err(error) => self.status(&format!("Could not save PNG. {error}")),
        }
    }

    fn tray_icon(&self, operation: u32) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: self.icon,
            ..NOTIFYICONDATAW::default()
        };
        let title = wide(TITLE);
        data.szTip[..title.len()].copy_from_slice(&title);
        unsafe { Shell_NotifyIconW(operation, &data) != 0 }
    }

    fn hide(&mut self) {
        if self.tray_icon(NIM_ADD) {
            self.tray = true;
            unsafe {
                ShowWindow(self.window, SW_HIDE);
            }
            self.wake_timer();
        } else {
            self.status("Could not add Winviron to the notification area.");
        }
    }

    fn show(&mut self) {
        if self.tray {
            self.tray_icon(NIM_DELETE);
            self.tray = false;
        }
        unsafe {
            ShowWindow(self.window, SW_RESTORE);
            SetForegroundWindow(self.window);
        }
        self.now = local_time();
        self.update_preview();
        self.tick();
        self.wake_timer();
    }

    fn tray_menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            AppendMenuW(menu, MF_STRING, TRAY_OPEN, wide("Open Winviron").as_ptr());
            AppendMenuW(menu, MF_STRING, TRAY_QUIT, wide("Quit").as_ptr());
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.window);
            let action = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.window,
                null(),
            ) as usize;
            DestroyMenu(menu);
            PostMessageW(self.window, WM_NULL, 0, 0);
            match action {
                TRAY_OPEN => self.show(),
                TRAY_QUIT => {
                    PostMessageW(self.window, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
        }
    }

    fn paint(&self) {
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(self.window, &mut paint);
            live::blit(
                dc,
                self.preview.current_frame(),
                self.preview_area(),
                Viewport::FULL,
            );
            EndPaint(self.window, &paint);
        }
    }

    fn command(&mut self, code: WPARAM) {
        let id = code & 0xffff;
        let notification = (code >> 16) as u32;
        match (id, notification) {
            (SCENE | LIGHT, CBN_SELCHANGE)
            | (SEED, EN_CHANGE)
            | (CLOCK | WEATHER | REFRESH | ANIMATE, BN_CLICKED) => {
                self.read_preview();
                self.wake_timer();
            }
            (SHUFFLE, BN_CLICKED) => {
                let new = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64
                    % 1_000_000_000;
                unsafe {
                    SetWindowTextW(self.seed, wide(new.to_string()).as_ptr());
                }
                self.read_preview();
                self.wake_timer();
            }
            (APPLY, BN_CLICKED) => self.apply(),
            (EXPORT, BN_CLICKED) => self.export(),
            (HIDE, BN_CLICKED) => self.hide(),
            _ => {}
        }
    }

    fn close(&mut self) {
        if self.tray {
            self.tray_icon(NIM_DELETE);
        }
        if let Some(job) = self.job.take() {
            let _ = job.thread.join();
        }
        self.live = None;
        unsafe {
            KillTimer(self.window, TIMER);
            KillTimer(self.window, FRAME_TIMER);
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            DestroyWindow(self.window);
            DeleteObject(self.font);
            DeleteObject(self.heading);
            PostQuitMessage(0);
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let state = GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<App>;
        // Some Win32 calls synchronously send child notifications and size
        // messages. A nested callback must not borrow the same state.
        if let Some(state) = state.as_ref()
            && let Ok(mut app) = state.try_borrow_mut()
        {
            match message {
                WM_COMMAND => app.command(wparam),
                WM_PAINT => app.paint(),
                WM_TIMER if wparam == TIMER => app.tick(),
                WM_TIMER if wparam == FRAME_TIMER => app.frame(),
                WM_DISPLAYCHANGE | WM_TIMECHANGE => app.tick(),
                WM_SIZE => {
                    app.wake_timer();
                    if wparam != SIZE_MINIMIZED as usize {
                        app.tick();
                    }
                }
                WM_CLOSE => app.close(),
                SHOW_MESSAGE => app.show(),
                COMPLETE_MESSAGE => app.finish(),
                TRAY_MESSAGE => match lparam as u32 {
                    WM_LBUTTONDBLCLK => app.show(),
                    WM_RBUTTONUP => app.tray_menu(),
                    _ => {}
                },
                other if other == app.taskbar_created => {
                    if app.tray && !app.tray_icon(NIM_ADD) {
                        app.show();
                    }
                    if app.applied.is_some_and(|item| item.settings.animate) {
                        app.live_attempts = 3;
                        let status = app.attach_live();
                        app.status(&status);
                        app.wake_timer();
                    }
                }
                _ => return DefWindowProcW(window, message, wparam, lparam),
            }
            return 0;
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}
