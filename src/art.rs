mod buildings;
mod motion;
mod people;
mod props;
mod scenes;

const SCALE: i32 = 3;
const WORLD_WIDTH: i32 = 256;
const WORLD_HEIGHT: i32 = 144;
const DESIGN_WIDTH: i32 = WORLD_WIDTH * SCALE;
const DESIGN_HEIGHT: i32 = WORLD_HEIGHT * SCALE;
pub const WIDTH: i32 = DESIGN_WIDTH * 5 / 6;
pub const HEIGHT: i32 = DESIGN_HEIGHT * 5 / 6;

fn raster(n: i32) -> i32 {
    (n * 5).div_euclid(6)
}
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
            Self::Meadow => "Watch the farm settle into its daily routine.",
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

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        self.pixel_rect(x * SCALE, y * SCALE, w * SCALE, h * SCALE, color);
    }

    fn pixel_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        self.raster_rect(
            raster(x),
            raster(y),
            raster(x + w) - raster(x),
            raster(y + h) - raster(y),
            color,
        );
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

    fn ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        self.pixel_ellipse(x * SCALE, y * SCALE, rx * SCALE, ry * SCALE, color);
    }

    fn pixel_ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: Color) {
        let (x, y, rx, ry) = (raster(x), raster(y), raster(rx), raster(ry).max(1));
        for dy in -ry..=ry {
            let span = (rx as f64 * (1.0 - (dy as f64 / ry as f64).powi(2)).sqrt()) as i32;
            self.raster_rect(x - span, y + dy, 2 * span + 1, 1, color);
        }
    }

    fn polygon<const N: usize>(&mut self, vertices: [(i32, i32); N], color: Color) {
        self.pixel_polygon(vertices.map(|(x, y)| (x * SCALE, y * SCALE)), color);
    }

    fn pixel_polygon<const N: usize>(&mut self, vertices: [(i32, i32); N], color: Color) {
        let vertices = vertices.map(|(x, y)| (raster(x), raster(y)));
        let top = vertices.iter().map(|&(_, y)| y).min().unwrap_or(0).max(0);
        let bottom = vertices
            .iter()
            .map(|&(_, y)| y)
            .max()
            .unwrap_or(0)
            .min(HEIGHT);
        for row in top..bottom {
            let mut crossings = [0; N];
            let mut count = 0;
            for (index, &(x, y)) in vertices.iter().enumerate() {
                let (next_x, next_y) = vertices[(index + 1) % N];
                if (y <= row && row < next_y) || (next_y <= row && row < y) {
                    crossings[count] = x + (next_x - x) * (row - y) / (next_y - y);
                    count += 1;
                }
            }
            crossings[..count].sort_unstable();
            for &[left, right] in crossings[..count].as_chunks::<2>().0 {
                self.raster_rect(left, row, right - left + 1, 1, color);
            }
        }
    }

    fn pixel_index(x: i32, y: i32) -> Option<usize> {
        if (0..DESIGN_WIDTH).contains(&x) && (0..DESIGN_HEIGHT).contains(&y) {
            Some((raster(y) * WIDTH + raster(x)) as usize)
        } else {
            None
        }
    }

    fn sample(&self, x: i32, y: i32) -> Option<Color> {
        Self::pixel_index(x, y).map(|index| self.pixels[index])
    }

    fn shade_pixel(&mut self, x: i32, y: i32, color: Color, alpha: u32) {
        if let Some(index) = Self::pixel_index(x, y) {
            self.pixels[index] = mix(self.pixels[index], color, alpha);
        }
    }

    fn line(&mut self, x: i32, y: i32, to_x: i32, to_y: i32, color: Color) {
        self.stroke(
            x * SCALE,
            y * SCALE,
            to_x * SCALE,
            to_y * SCALE,
            SCALE,
            color,
        );
    }

    fn stroke(&mut self, mut x: i32, mut y: i32, to_x: i32, to_y: i32, width: i32, color: Color) {
        let dx = (to_x - x).abs();
        let dy = -(to_y - y).abs();
        let step_x = if x < to_x { 1 } else { -1 };
        let step_y = if y < to_y { 1 } else { -1 };
        let mut error = dx + dy;
        loop {
            self.pixel_rect(x - width / 2, y - width / 2, width, width, color);
            if (x, y) == (to_x, to_y) {
                break;
            }
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x += step_x;
            }
            if twice <= dx {
                error += dx;
                y += step_y;
            }
        }
    }
}

/// Reuses the two image buffers and redraws the preset only when its lighting changes.
pub struct Animation {
    key: Option<(Scene, Light)>,
    background: Canvas,
    frame: Canvas,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            key: None,
            background: Canvas::new(),
            frame: Canvas::new(),
        }
    }
}

impl Animation {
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
        let light = settings.light.at(moment.hour);
        let key = (settings.scene, light);
        let palette = scenes::palette(settings.scene, light);
        if self.key != Some(key) {
            scenes::paint(&mut self.background, settings.scene, palette);
            self.key = Some(key);
        }
        self.frame.pixels.copy_from_slice(&self.background.pixels);
        motion::paint(
            &mut self.frame,
            settings.scene,
            palette,
            seconds,
            settings.weather,
        );
        if settings.clock {
            clock(&mut self.frame, moment, viewport);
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

fn clock(canvas: &mut Canvas, time: Moment, view: Viewport) {
    const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    const MONTHS: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    let left = (view.x * WORLD_WIDTH + WIDTH - 1) / WIDTH;
    let top = (view.y * WORLD_HEIGHT + HEIGHT - 1) / HEIGHT;
    let view = Viewport {
        x: left,
        y: top,
        w: (view.x + view.w) * WORLD_WIDTH / WIDTH - left,
        h: (view.y + view.h) * WORLD_HEIGHT / HEIGHT - top,
    };
    let day = DAYS[usize::from(time.weekday) % DAYS.len()];
    let month = MONTHS[usize::from(time.month.saturating_sub(1)) % MONTHS.len()];
    let date = format!("{day} {:02} {month}", time.day);
    let hour = format!("{:02}:{:02}", time.hour, time.minute);
    if view.w < 49 || view.h < 23 {
        return;
    }
    let margin = 8.min((view.w - 49) / 2).min((view.h - 22) / 2);
    let x = view.x + view.w - 49 - margin;
    let y = view.y + margin;
    canvas.rect(x + 1, y + 22, 47, 1, 0x171c30);
    canvas.rect(x, y, 49, 22, 0x222943);
    canvas.rect(x + 2, y + 1, 45, 1, 0x735969);
    label(canvas, &hour, x + 5, y + 4, 2, 0xffe4ad);
    label(canvas, &date, x + 5, y + 15, 1, 0xd2bccb);
}

fn label(canvas: &mut Canvas, text: &str, x: i32, y: i32, scale: i32, color: Color) {
    for (index, letter) in text.chars().enumerate() {
        let rows = match letter {
            '0' => [7, 5, 5, 5, 7],
            '1' => [2, 6, 2, 2, 7],
            '2' => [7, 1, 7, 4, 7],
            '3' => [7, 1, 7, 1, 7],
            '4' => [5, 5, 7, 1, 1],
            '5' => [7, 4, 7, 1, 7],
            '6' => [7, 4, 7, 5, 7],
            '7' => [7, 1, 2, 2, 2],
            '8' => [7, 5, 7, 5, 7],
            '9' => [7, 5, 7, 1, 7],
            ':' => [0, 2, 0, 2, 0],
            'A' => [2, 5, 7, 5, 5],
            'B' => [6, 5, 6, 5, 6],
            'C' => [7, 4, 4, 4, 7],
            'D' => [6, 5, 5, 5, 6],
            'E' => [7, 4, 6, 4, 7],
            'F' => [7, 4, 6, 4, 4],
            'G' => [7, 4, 5, 5, 7],
            'H' => [5, 5, 7, 5, 5],
            'I' => [7, 2, 2, 2, 7],
            'J' => [1, 1, 1, 5, 7],
            'L' => [4, 4, 4, 4, 7],
            'M' => [5, 7, 7, 5, 5],
            'N' => [5, 7, 7, 7, 5],
            'O' => [7, 5, 5, 5, 7],
            'P' => [7, 5, 7, 4, 4],
            'R' => [6, 5, 6, 5, 5],
            'S' => [7, 4, 7, 1, 7],
            'T' => [7, 2, 2, 2, 2],
            'U' => [5, 5, 5, 5, 7],
            'V' => [5, 5, 5, 5, 2],
            'W' => [5, 5, 7, 7, 5],
            'Y' => [5, 5, 2, 2, 2],
            _ => [0; 5],
        };
        for (row, bits) in rows.into_iter().enumerate() {
            for column in 0..3 {
                if bits & (4 >> column) != 0 {
                    canvas.rect(
                        x + (index as i32 * 4 + column) * scale,
                        y + row as i32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
