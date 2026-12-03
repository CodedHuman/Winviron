mod backdrop;
mod clock;
mod lamps;
mod layouts;
mod life;
mod lighting;
mod objects;
mod people;
mod surfaces;
mod water;
mod weather;
mod world;

pub const WIDTH: i32 = 640;
pub const HEIGHT: i32 = 360;

pub type Color = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    #[default]
    Town,
    Forest,
    Meadow,
    Snow,
}

impl Scene {
    pub const ALL: [Self; 4] = [Self::Town, Self::Forest, Self::Meadow, Self::Snow];

    pub fn name(self) -> &'static str {
        match self {
            Self::Town => "Lantern Town",
            Self::Forest => "Fernwood Trail",
            Self::Meadow => "Bramble Meadow",
            Self::Snow => "Snowfall Hollow",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Town => "Take the footbridge to the canal market.",
            Self::Forest => "Follow the boardwalk through a quiet woodland.",
            Self::Meadow => "Follow the orchard tracks to the mill.",
            Self::Snow => "Lodge lights overlook a frozen skating pond.",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Town => "town",
            Self::Forest => "forest",
            Self::Meadow => "meadow",
            Self::Snow => "snow",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Light {
    #[default]
    Local,
    Day,
    Dusk,
    Night,
}

impl Light {
    pub const ALL: [Self; 4] = [Self::Local, Self::Day, Self::Dusk, Self::Night];

    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "Follow local time",
            Self::Day => "Day",
            Self::Dusk => "Dusk",
            Self::Night => "Night",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Day => "day",
            Self::Dusk => "dusk",
            Self::Night => "night",
        }
    }

    pub fn at(self, hour: u16) -> Self {
        match (self, hour) {
            (Self::Local, 7..=17) => Self::Day,
            (Self::Local, 5..=6 | 18..=19) => Self::Dusk,
            (Self::Local, _) => Self::Night,
            _ => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub scene: Scene,
    pub light: Light,
    pub clock: bool,
    pub weather: bool,
    pub refresh: bool,
    pub animate: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scene: Scene::Town,
            light: Light::Local,
            clock: false,
            weather: true,
            refresh: true,
            animate: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub hour: u16,
    pub minute: u16,
    pub weekday: u16,
    pub month: u16,
    pub day: u16,
}

impl Moment {
    pub const SAMPLE: Self = Self {
        hour: 18,
        minute: 42,
        weekday: 5,
        month: 12,
        day: 11,
    };

    pub fn phase(self) -> u32 {
        (u32::from(self.day) * 24 + u32::from(self.hour)) * 60 + u32::from(self.minute)
    }
}

#[derive(Clone, Copy)]
pub struct Viewport {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Viewport {
    pub const FULL: Self = Self {
        x: 0,
        y: 0,
        w: WIDTH,
        h: HEIGHT,
    };

    pub fn cover(width: u32, height: u32) -> Self {
        let width = i64::from(width.max(1));
        let height = i64::from(height.max(1));
        let w = (i64::from(HEIGHT) * width / height).clamp(1, i64::from(WIDTH)) as i32;
        let h = (i64::from(WIDTH) * height / width).clamp(1, i64::from(HEIGHT)) as i32;
        Self {
            x: (WIDTH - w) / 2,
            y: (HEIGHT - h) / 2,
            w,
            h,
        }
    }
}

pub struct Canvas {
    pub pixels: Vec<Color>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            pixels: vec![0; (WIDTH * HEIGHT) as usize],
        }
    }

    fn raster_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        let left = x.clamp(0, WIDTH) as usize;
        let right = (x + w).clamp(0, WIDTH) as usize;
        if left < right {
            for row in y.max(0)..(y + h).min(HEIGHT) {
                let start = row as usize * WIDTH as usize;
                self.pixels[start + left..start + right].fill(color);
            }
        }
    }

    fn blend(&mut self, at: world::Point, color: Color, alpha: u32) {
        if let Some(i) = backdrop::pixel(at) {
            self.pixels[i] = mix(self.pixels[i], color, alpha);
        }
    }
}

/// Reuses the image buffers and caches the daylight scenery between frames.
pub struct Animation {
    key: Option<Scene>,
    water: water::Water,
    lights: lamps::Lights,
    background: Canvas,
    view: backdrop::View,
    life: life::Life,
    ground: weather::Ground,
    frame: Canvas,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            key: None,
            water: water::Water::default(),
            lights: lamps::Lights::default(),
            background: Canvas::new(),
            view: backdrop::View::default(),
            life: life::Life::default(),
            ground: weather::Ground::default(),
            frame: Canvas::new(),
        }
    }
}

/// The running world without any display buffers. Each output can draw its
/// own crop and clock while keeping errands, tracks and supplies intact.
#[derive(Clone, Default)]
pub struct WorldState(life::Life);

impl Animation {
    pub fn snapshot(&self) -> WorldState {
        WorldState(self.life.clone())
    }

    pub fn resume(state: WorldState) -> Self {
        Self {
            life: state.0,
            ..Self::default()
        }
    }

    /// Ask a resident to tend a lantern at a point in the full scene.
    pub fn request_lamp(&mut self, scene: Scene, x: i32, y: i32) -> Option<bool> {
        self.life.request_lamp(scene, (x, y))
    }

    pub fn current_frame(&self) -> &Canvas {
        &self.frame
    }

    pub fn draw(
        &mut self,
        settings: Settings,
        moment: Moment,
        seconds: f64,
        viewport: Viewport,
    ) -> &Canvas {
        let activity_light = settings.light.at(moment.hour);
        // Compose in daylight, then illuminate the whole world in one pass.
        if self.key != Some(settings.scene) {
            self.view.prepare(settings.scene, &mut self.background);
            self.water.prepare(settings.scene, &self.view);
            self.ground.prepare(settings.scene, &self.view);
            self.key = Some(settings.scene);
        }
        self.frame.pixels.copy_from_slice(&self.background.pixels);
        self.view.scenery(&mut self.frame);
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let sky = weather::Weather::at(settings.scene, settings.weather, seconds);
        let life = self
            .life
            .sample(settings.scene, activity_light, settings.weather, seconds);
        self.water.draw(
            &mut self.frame,
            &self.view,
            settings.scene,
            seconds,
            sky.cloud,
        );
        objects::paint(&mut self.frame, &mut self.view, settings.scene, &life);
        surfaces::paint(&mut self.frame, &self.view, settings.scene, &life, seconds);
        if settings.scene == Scene::Snow {
            surfaces::tracks(&mut self.frame, &self.view, self.life.prints());
        }
        self.ground
            .paint(&mut self.frame, &self.view, sky, &life.people, seconds);
        self.view
            .atmosphere(&mut self.frame, settings.scene, &life, seconds, sky.cloud);
        let illumination = lighting::SkyLight::new(settings.light, moment, sky.cloud);
        self.lights
            .update(&self.view, illumination, settings.scene, &life, seconds);
        illumination.shadows(&mut self.frame, &self.view, &self.lights, &life);
        people::draw(
            &mut self.frame,
            &self.view,
            &life.people,
            seconds,
            settings.scene == Scene::Snow,
            sky.rain,
        );
        if sky.rain > 0.0 {
            weather::rain(&mut self.frame, seconds, sky.rain);
        } else if settings.weather {
            backdrop::weather_particles(&mut self.frame, settings.scene, seconds, sky.snow);
        }
        illumination.paint(&mut self.frame, seconds);
        self.lights
            .paint(&mut self.frame, &self.view, &life, seconds);
        if settings.clock {
            clock::paint(&mut self.frame, moment, viewport);
        }
        &self.frame
    }
}

pub fn render(settings: Settings, moment: Moment, phase: u32, viewport: Viewport) -> Canvas {
    let mut animation = Animation::default();
    animation.draw(settings, moment, f64::from(phase) * 0.83, viewport);
    animation.frame
}

/// A coordinate pattern used for fine surface texture and activity timing.
fn grain(x: i32, y: i32) -> u32 {
    let mut n = (x as u32).wrapping_mul(0x1f123bb5) ^ (y as u32).wrapping_mul(0x9e3779b9);
    n ^= n >> 16;
    n = n.wrapping_mul(0x85ebca6b);
    n ^ (n >> 13)
}

fn mix(a: Color, b: Color, amount: u32) -> Color {
    [0, 8, 16].into_iter().fold(0, |color, shift| {
        let from = (a >> shift) & 255;
        let to = (b >> shift) & 255;
        color | (((from * (256 - amount) + to * amount) / 256) << shift)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applying_mid_storm_preserves_the_running_world() {
        let mut preview = Animation::default();
        let mut settings = Settings {
            scene: Scene::Meadow,
            weather: false,
            ..Settings::default()
        };
        preview.draw(settings, Moment::SAMPLE, 48.0, Viewport::FULL);
        settings.weather = true;
        preview.draw(settings, Moment::SAMPLE, 50.0, Viewport::FULL);
        let mut desktop = Animation::resume(preview.snapshot());
        for t in [50.0, 54.75, 60.0] {
            let a = preview.draw(settings, Moment::SAMPLE, t, Viewport::FULL);
            let b = desktop.draw(settings, Moment::SAMPLE, t, Viewport::FULL);
            assert!(a.pixels == b.pixels);
        }
    }

    #[test]
    fn presets_are_repeatable_and_distinct() {
        let settings = Settings::default();
        let draw = |settings| render(settings, Moment::SAMPLE, 4, Viewport::FULL).pixels;
        assert_eq!(draw(settings), draw(settings));
        for a in Scene::ALL {
            for b in Scene::ALL {
                assert_eq!(
                    draw(Settings {
                        scene: a,
                        ..settings
                    }) == draw(Settings {
                        scene: b,
                        ..settings
                    }),
                    a == b
                );
            }
        }
    }

    #[test]
    fn portrait_crops_are_centered_and_keep_the_clock_visible() {
        let size = Viewport::cover(1080, 1920);
        assert_eq!((size.x, size.y, size.w, size.h), (219, 0, 202, 360));
        let settings = Settings::default();
        let base = render(settings, Moment::SAMPLE, 0, size);
        let overlay = render(
            Settings {
                clock: true,
                ..settings
            },
            Moment::SAMPLE,
            0,
            size,
        );
        assert_ne!(base.pixels, overlay.pixels);
        for (i, (a, b)) in base.pixels.iter().zip(&overlay.pixels).enumerate() {
            if a != b {
                let x = i as i32 % WIDTH;
                let y = i as i32 / WIDTH;
                assert!((size.x..size.x + size.w).contains(&x));
                assert!((size.y..size.y + size.h).contains(&y));
            }
        }
    }

    #[test]
    fn lighting_and_weather_are_independent() {
        let settings = Settings {
            scene: Scene::Snow,
            ..Settings::default()
        };
        let draw = |settings, phase| render(settings, Moment::SAMPLE, phase, Viewport::FULL).pixels;
        assert_ne!(draw(settings, 0), draw(settings, 1));
        let still = Settings {
            weather: false,
            ..settings
        };
        assert_ne!(draw(still, 0), draw(settings, 0));
        assert_ne!(
            draw(still, 1),
            draw(
                Settings {
                    light: Light::Day,
                    ..still
                },
                1
            )
        );
        assert_eq!(Light::Local.at(5), Light::Dusk);
        assert_eq!(Light::Local.at(7), Light::Day);
        assert_eq!(Light::Local.at(20), Light::Night);
    }
    #[test]
    fn animation_reuses_buffers_and_moves_every_scene_within_a_second() {
        let mut animation = Animation::default();
        for scene in Scene::ALL {
            let settings = Settings {
                scene,
                ..Settings::default()
            };
            let first = animation.draw(settings, Moment::SAMPLE, 1.0, Viewport::FULL);
            let pointer = first.pixels.as_ptr();
            let pixels = first.pixels.clone();
            let later = animation.draw(settings, Moment::SAMPLE, 1.25, Viewport::FULL);
            assert_eq!(pointer, later.pixels.as_ptr());
            assert_ne!(pixels, later.pixels);
            assert_eq!(
                pixels,
                animation
                    .draw(settings, Moment::SAMPLE, 1.0, Viewport::FULL)
                    .pixels
            );
        }
    }
}
