mod live;
mod studio;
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
    time::Instant,
};

use studio::{ANIMATE, APPLY, CLOCK, EXPORT, HIDE, REFRESH, SCENE, Studio, WEATHER};
use wallpaper::{local_time, screen_size, wide};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
        RECT, WPARAM,
    },
    Graphics::{
        Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
        Gdi::*,
    },
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::{DRAWITEMSTRUCT, Dialogs::*},
        HiDpi::GetDpiForSystem,
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        Shell::*,
        WindowsAndMessaging::*,
    },
};
use winviron::art::{Animation, Light, Moment, Scene, Settings, Viewport, WorldState};

const TITLE: &str = "Winviron";
const CLASS: &str = "WinvironDesktopWindow";
const CONTENT: (i32, i32) = studio::SIZE;
const TRAY_OPEN: usize = 201;
const TRAY_QUIT: usize = 202;

const TIMER: usize = 1;
const FRAME_TIMER: usize = 2;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const SHOW_MESSAGE: u32 = WM_APP + 2;
const COMPLETE_MESSAGE: u32 = WM_APP + 3;

#[derive(Clone, Copy, PartialEq, Eq)]
struct FrameKey {
    light: Light,
    clock: Option<Moment>,
    minute: Option<u32>,
}

impl FrameKey {
    fn new(settings: Settings, now: Moment) -> Self {
        Self {
            light: settings.light.at(now.hour),
            clock: settings.clock.then_some(now),
            minute: (settings.weather || settings.light == Light::Local).then_some(now.phase()),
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
    result: Receiver<Result<(WorldState, Option<String>), String>>,
    thread: JoinHandle<()>,
}

struct App {
    window: HWND,
    instance: HINSTANCE,
    icon: HICON,
    taskbar_created: u32,
    studio: Studio,
    settings: Settings,
    preview: Animation,
    applied_state: WorldState,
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

            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: icon,
            ..WNDCLASSW::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(io::Error::last_os_error());
        }
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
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

        let dark_title = 1_i32;
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            std::ptr::from_ref(&dark_title).cast(),
            size_of::<i32>() as u32,
        );
        let state = RefCell::new(App::new(window, instance, icon, scale));
        SetWindowLongPtrW(window, GWLP_USERDATA, std::ptr::from_ref(&state) as isize);
        ShowWindow(window, SW_SHOW);
        state.borrow_mut().wake_timer();
        let focus = {
            let app = state.borrow();
            let index = Scene::ALL
                .iter()
                .position(|&scene| scene == app.settings.scene)
                .unwrap_or_default();
            app.studio.handle(SCENE + index)
        };
        SetFocus(focus);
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
            taskbar_created: unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) },
            studio: Studio::new(window, instance, scale),
            settings,
            preview: Animation::default(),
            applied_state: WorldState::default(),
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
        app.studio.update_controls(settings);
        app.update_preview();
        app
    }

    fn resize(&mut self) {
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(self.window, &mut rect);
            self.studio.resize(rect);
            RedrawWindow(
                self.window,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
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
            InvalidateRect(self.window, &self.studio.preview(), 0);
        }
    }

    fn preview_click(&mut self, packed: LPARAM) {
        let x = i32::from(packed as i16);
        let y = i32::from((packed >> 16) as i16);
        let r = self.studio.preview();
        if !(r.left..r.right).contains(&x) || !(r.top..r.bottom).contains(&y) {
            return;
        }
        let x = (x - r.left) * winviron::art::WIDTH / (r.right - r.left);
        let y = (y - r.top) * winviron::art::HEIGHT / (r.bottom - r.top);
        if let Some(on) = self.preview.request_lamp(self.settings.scene, x, y) {
            self.status(if on {
                "Asked a resident to light this lantern."
            } else {
                "Asked a resident to put out this lantern."
            });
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
                &self.applied_state,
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

    fn settings_changed(&mut self) {
        self.now = local_time();
        self.studio.update_controls(self.settings);
        self.update_preview();
        unsafe {
            InvalidateRect(self.window, null(), 0);
        }
        if let Some(applied) = self.applied {
            self.status(
                if applied.settings == self.settings && self.live.is_some() {
                    self.live_status()
                } else if applied.settings != self.settings {
                    "Preview has unapplied changes."
                } else {
                    "Still wallpaper applied."
                },
            );
        }
    }

    fn status(&self, message: &str) {
        self.studio.status(self.window, message);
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
        let seconds = self.start_time.elapsed().as_secs_f64();
        let state = if explicit {
            self.preview.snapshot()
        } else {
            self.applied_state.clone()
        };
        let (send, result) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("winviron-wallpaper".into())
            .spawn(move || {
                let output = wallpaper::folder()
                    .map_err(|error| error.to_string())
                    .and_then(|folder| {
                        let state = wallpaper::apply(
                            &folder,
                            request.settings,
                            now,
                            request.size,
                            state,
                            seconds,
                        )?;
                        let settings_error = if explicit {
                            wallpaper::store_settings(&folder, request.settings)
                                .err()
                                .map(|error| error.to_string())
                        } else {
                            None
                        };
                        Ok((state, settings_error))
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
                    let button = self.studio.handle(APPLY);
                    EnableWindow(button, 0);
                    InvalidateRect(button, null(), 0);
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
            let button = self.studio.handle(APPLY);
            EnableWindow(button, 1);
            InvalidateRect(button, null(), 0);
        }
        match result {
            Ok(Ok((state, warning))) => {
                self.applied = Some(job.request);
                self.applied_state = state;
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
        let settings = self.settings;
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

    fn export(&self) {
        let settings = self.settings;
        let seconds = self.start_time.elapsed().as_secs_f64();
        let state = self.preview.snapshot();
        let now = self.now;
        let filename = format!("winviron-{}.png", settings.scene.key());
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
        match wallpaper::export(&path, settings, now, screen_size(), state, seconds) {
            Ok(_) => self.status("PNG saved."),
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
        self.resize();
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
            self.studio.paint(
                dc,
                paint.rcPaint,
                self.settings,
                self.preview.current_frame(),
            );
            EndPaint(self.window, &paint);
        }
    }

    fn command(&mut self, code: WPARAM) {
        let id = code & 0xffff;
        if (code >> 16) as u32 != BN_CLICKED {
            return;
        }
        match id {
            APPLY => return self.apply(),
            EXPORT => return self.export(),
            HIDE => return self.hide(),
            CLOCK => self.settings.clock = !self.settings.clock,
            WEATHER => self.settings.weather = !self.settings.weather,
            REFRESH => self.settings.refresh = !self.settings.refresh,
            ANIMATE => self.settings.animate = !self.settings.animate,
            _ => {
                if let Some(scene) = studio::scene_for(id) {
                    self.settings.scene = scene;
                } else if let Some(light) = studio::light_for(id) {
                    self.settings.light = light;
                } else {
                    return;
                }
            }
        }
        self.settings_changed();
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
                WM_LBUTTONUP => app.preview_click(lparam),
                WM_PAINT => app.paint(),
                WM_ERASEBKGND => return 1,
                WM_DRAWITEM => {
                    if let Some(draw) = (lparam as *const DRAWITEMSTRUCT).as_ref() {
                        app.studio.draw_control(draw, app.settings);
                        return 1;
                    }
                }
                WM_GETMINMAXINFO => {
                    if let Some(bounds) = (lparam as *mut MINMAXINFO).as_mut() {
                        bounds.ptMinTrackSize = POINT { x: 680, y: 453 };
                    }
                }
                WM_TIMER if wparam == TIMER => app.tick(),
                WM_TIMER if wparam == FRAME_TIMER => app.frame(),
                WM_DISPLAYCHANGE | WM_TIMECHANGE => app.tick(),
                WM_SIZE => {
                    if wparam != SIZE_MINIMIZED as usize {
                        app.resize();
                    }
                    app.wake_timer();
                    // Flush the new layout before Windows stretches the previous
                    // client pixels on the next drag. Painting re-enters this proc.
                    drop(app);
                    if wparam != SIZE_MINIMIZED as usize {
                        RedrawWindow(window, null(), null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN);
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
                _ => {
                    // DefWindowProc runs the interactive sizing loop and dispatches
                    // WM_SIZE from WM_WINDOWPOSCHANGED on this very same stack.
                    // Let those callbacks borrow the app before entering Windows.
                    drop(app);
                    return DefWindowProcW(window, message, wparam, lparam);
                }
            }
            return 0;
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_resize_reaches_the_layout_through_default_window_processing() {
        // Calling Studio::resize directly would miss a nested WM_SIZE that
        // was dropped while DefWindowProc held the application's RefCell.
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = wide("WinvironResizeRegression");
            assert_ne!(
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(window_proc),
                    hInstance: instance,
                    lpszClassName: class.as_ptr(),
                    ..WNDCLASSW::default()
                }),
                0
            );
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                0,
                0,
                1120,
                716,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!window.is_null());
            let app = RefCell::new(App::new(window, instance, null_mut(), 1.0));
            SetWindowLongPtrW(window, GWLP_USERDATA, std::ptr::from_ref(&app) as isize);
            let width = || {
                let r = app.borrow().studio.preview();
                r.right - r.left
            };
            let original = width();
            for (w, h) in [(1900, 1050), (720, 1100), (1900, 1050), (1120, 716)] {
                assert_ne!(
                    SetWindowPos(
                        window,
                        null_mut(),
                        0,
                        0,
                        w,
                        h,
                        SWP_NOZORDER | SWP_NOACTIVATE
                    ),
                    0
                );
                if w == 1900 {
                    assert!(width() > original);
                }
                if w == 720 {
                    assert!(width() < 720);
                }
            }
            assert_eq!(width(), original);
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            DestroyWindow(window);
            UnregisterClassW(class.as_ptr(), instance);
        }
    }
}
