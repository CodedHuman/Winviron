use std::{
    env,
    ffi::OsStr,
    fs::{self, File},
    io::{self, BufWriter},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::SystemTime,
};

use windows::{
    Win32::{
        System::Com::{
            CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        },
        UI::Shell::{DesktopWallpaper, IDesktopWallpaper},
    },
    core::PCWSTR,
};
use windows_sys::Win32::{
    System::SystemInformation::GetLocalTime,
    UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN},
};
use winviron::{
    art::{Animation, Light, Moment, Scene, Settings, Viewport, WorldState},
    image::write_png,
};

pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

pub fn local_time() -> Moment {
    let mut time = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    Moment {
        hour: time.wHour,
        minute: time.wMinute,
        weekday: time.wDayOfWeek,
        month: time.wMonth,
        day: time.wDay,
    }
}

pub fn screen_size() -> (u32, u32) {
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let width = width.max(1) as u32;
    let height = height.max(1) as u32;
    let divisor = (f64::from(width) / 3840.0)
        .max(f64::from(height) / 2160.0)
        .max(1.0);
    (
        ((f64::from(width) / divisor) as u32).max(1),
        ((f64::from(height) / divisor) as u32).max(1),
    )
}

pub fn folder() -> io::Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(|path| PathBuf::from(path).join("Winviron"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Windows did not provide a local app data folder.",
            )
        })
}

pub fn load_settings(folder: &Path) -> Settings {
    let mut settings = Settings::default();
    if let Ok(text) = fs::read_to_string(folder.join("settings.ini")) {
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "scene" => {
                    if let Some(scene) = Scene::ALL.into_iter().find(|scene| scene.key() == value) {
                        settings.scene = scene;
                    }
                }
                "light" => {
                    if let Some(light) = Light::ALL.into_iter().find(|light| light.key() == value) {
                        settings.light = light;
                    }
                }
                "clock" => settings.clock = value == "true",
                "weather" => settings.weather = value == "true",
                "refresh" => settings.refresh = value == "true",
                "animate" => settings.animate = value == "true",
                _ => {}
            }
        }
    }
    settings
}

pub fn store_settings(folder: &Path, settings: Settings) -> io::Result<()> {
    let temp = folder.join("settings.tmp");
    fs::write(
        &temp,
        format!(
            "scene={}\nlight={}\nclock={}\nweather={}\nrefresh={}\nanimate={}\n",
            settings.scene.key(),
            settings.light.key(),
            settings.clock,
            settings.weather,
            settings.refresh,
            settings.animate,
        ),
    )?;
    fs::rename(temp, folder.join("settings.ini"))
}

pub fn export(
    path: &Path,
    settings: Settings,
    time: Moment,
    size: (u32, u32),
    state: WorldState,
    seconds: f64,
) -> io::Result<WorldState> {
    let (width, height) = size;
    let view = Viewport::cover(width, height);
    let mut animation = Animation::resume(state);
    let canvas = animation.draw(settings, time, seconds, view);
    write_png(
        canvas,
        view,
        width,
        height,
        BufWriter::new(File::create(path)?),
    )?;
    Ok(animation.snapshot())
}

pub fn apply(
    folder: &Path,
    settings: Settings,
    time: Moment,
    size: (u32, u32),
    state: WorldState,
    seconds: f64,
) -> Result<WorldState, String> {
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let images = [
        folder.join("wallpaper-a.png"),
        folder.join("wallpaper-b.png"),
    ];
    let modified = |path: &Path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    let next = &images[usize::from(modified(&images[0]) > modified(&images[1]))];
    let temp = folder.join("wallpaper.tmp");
    let state = export(&temp, settings, time, size, state, seconds)
        .and_then(|state| fs::rename(&temp, next).map(|()| state))
        .map_err(|error| {
            let _ = fs::remove_file(&temp);
            error.to_string()
        })?;
    if let Err(error) = set_desktop(next) {
        let _ = fs::remove_file(next);
        return Err(error);
    }
    Ok(state)
}

fn set_desktop(path: &Path) -> Result<(), String> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|error| error.to_string())?;
        let _apartment = Apartment;
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
            .map_err(|error| format!("Could not open Windows wallpaper settings. {error}"))?;
        desktop
            .SetWallpaper(PCWSTR::null(), PCWSTR(wide(path).as_ptr()))
            .map_err(|error| format!("Windows could not set the wallpaper. {error}"))
    }
}
