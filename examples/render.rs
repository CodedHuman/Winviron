use std::{
    env,
    error::Error,
    fs::File,
    io::{self, BufWriter},
    process::ExitCode,
};

use winviron::{
    art::{Light, Moment, Scene, Settings, Viewport, render},
    image::write_png,
};

const USAGE: &str = "Usage: cargo run --release --example render -- SCENE LIGHT SEED OUTPUT [WIDTH HEIGHT] [--clock] [--no-weather]
SCENE: town, forest, meadow, snow
LIGHT: day, dusk, night
Default size: 1024 x 576. The clock uses a fixed sample date for reproducible exports.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let scene = args.next().ok_or("Select a scene.")?;
    if scene == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let scene = Scene::ALL
        .into_iter()
        .find(|item| scene == item.key())
        .ok_or("Unknown scene.")?;
    let light = args.next().ok_or("Select a lighting preset.")?;
    let light = [Light::Day, Light::Dusk, Light::Night]
        .into_iter()
        .find(|item| light == item.key())
        .ok_or("Unknown lighting preset.")?;
    let seed = number(args.next(), "Enter a numeric seed.")?;
    let path = args.next().ok_or("Choose an output path.")?;
    let mut settings = Settings {
        scene,
        light,
        seed,
        ..Settings::default()
    };
    let mut dimensions = Vec::new();
    for arg in args {
        match arg.to_str() {
            Some("--clock") => settings.clock = true,
            Some("--no-weather") => settings.weather = false,
            _ => dimensions.push(number(Some(arg), "Invalid dimension or option.")?),
        }
    }
    let (width, height) = match dimensions.as_slice() {
        [] => (1024, 576),
        &[width, height] => (width, height),
        _ => return Err("Specify both width and height.".into()),
    };
    let view = Viewport::cover(width, height);
    let canvas = render(settings, Moment::SAMPLE, Moment::SAMPLE.phase(), view);
    write_png(
        &canvas,
        view,
        width,
        height,
        BufWriter::new(File::create(path)?),
    )?;
    Ok(())
}

fn number<T: std::str::FromStr>(value: Option<std::ffi::OsString>, message: &str) -> io::Result<T> {
    value
        .and_then(|text| text.to_str()?.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, message))
}
