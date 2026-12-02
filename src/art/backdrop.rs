use std::io::Cursor;

use super::life::Frame;
use super::{
    Canvas, Color, HEIGHT, Light, Scene, WIDTH, grain,
    world::{self, Point},
};

const TOWN: &[u8] = include_bytes!("../../assets/town.png");
const FOREST: &[u8] = include_bytes!("../../assets/forest.png");
const MEADOW: &[u8] = include_bytes!("../../assets/meadow.png");
const SNOW: &[u8] = include_bytes!("../../assets/snow.png");
const PIXELS: usize = (WIDTH * HEIGHT) as usize;
const NO_COVER: u16 = 0;

#[derive(Default)]
pub(super) struct View {
    pub base: Vec<Color>,
    depth: Vec<u16>,
    water: Vec<bool>,
    glints: Vec<Point>,
}

impl View {
    pub fn prepare(&mut self, scene: Scene, light: Light, background: &mut Canvas) {
        let bytes = match scene {
            Scene::Town => TOWN,
            Scene::Forest => FOREST,
            Scene::Meadow => MEADOW,
            Scene::Snow => SNOW,
        };
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().expect("embedded scenery is valid PNG");
        let mut image = vec![0; reader.output_buffer_size().expect("scenery fits memory")];
        let info = reader
            .next_frame(&mut image)
            .expect("embedded scenery decodes");
        assert_eq!((info.width, info.height), (WIDTH as u32, HEIGHT as u32));
        let channels = info.color_type.samples();
        let colors = image[..info.buffer_size()]
            .chunks_exact(channels)
            .map(|pixel| {
                (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2])
            });

        self.base.clear();
        self.base.extend(colors);
        self.depth.clear();
        self.depth.resize(PIXELS, NO_COVER);
        self.water.clear();
        self.water.resize(PIXELS, false);
        self.glints.clear();
        let place = world::place(scene);
        for cutout in place.cover {
            let left = cutout.outline.iter().map(|p| p.0).min().unwrap_or(0).max(0);
            let right = cutout
                .outline
                .iter()
                .map(|p| p.0)
                .max()
                .unwrap_or(0)
                .min(WIDTH - 1);
            let top = cutout.outline.iter().map(|p| p.1).min().unwrap_or(0).max(0);
            let bottom = cutout
                .outline
                .iter()
                .map(|p| p.1)
                .max()
                .unwrap_or(0)
                .min(HEIGHT - 1);
            for y in top..=bottom {
                for x in left..=right {
                    if world::inside((x, y), cutout.outline) {
                        let i = pixel((x, y)).expect("cutout within scene");
                        self.depth[i] = self.depth[i].max(cutout.foot as u16);
                    }
                }
            }
        }
        for (i, (out, source)) in background.pixels.iter_mut().zip(&self.base).enumerate() {
            let at = (i as i32 % WIDTH, i as i32 / WIDTH);
            let (r, g, b) = rgb(*source);
            let is_water = b + 13 > r
                && g + b > r * 2 + 4
                && place.water.iter().any(|shape| world::inside(at, shape));
            self.water[i] = is_water;
            if is_water && grain(at.0, at.1).is_multiple_of(79) {
                self.glints.push(at);
            }
            *out = lit(*source, light);
        }
        if light != Light::Day {
            for &at in place.windows {
                window(background, &self.base, at, light);
            }
        }
    }

    pub fn occludes(&self, at: Point, foot: i32) -> bool {
        pixel(at).is_some_and(|i| i32::from(self.depth[i]) > foot)
    }

    pub fn is_water(&self, at: Point) -> bool {
        pixel(at).is_some_and(|i| self.water[i])
    }

    pub fn illuminance(&self, at: Point) -> u32 {
        pixel(at).map_or(128, |i| {
            let (r, g, b) = rgb(self.base[i]);
            (r * 54 + g * 182 + b * 20) >> 8
        })
    }

    pub fn atmosphere(
        &self,
        c: &mut Canvas,
        scene: Scene,
        light: Light,
        life: &Frame,
        t: f64,
        weather: bool,
    ) {
        let place = world::place(scene);
        for &(x, y) in &self.glints {
            let seed = grain(x, y);
            let phase =
                (t * (0.9 + f64::from(seed % 19) / 40.0) + f64::from(seed % 115) * 0.17).sin();
            if phase > 0.62 {
                let alpha =
                    ((phase - 0.61) * if light == Light::Night { 61.0 } else { 123.0 }) as u32;
                let drift = ((t * 0.6 + f64::from(y) * 0.23).sin() * 3.0) as i32;
                for dx in 0..=3 + (seed % 4) as i32 {
                    let at = (x + drift + dx, y);
                    if self.is_water(at) {
                        c.blend(
                            at,
                            if light == Light::Day {
                                0xcce4c6
                            } else {
                                0x86a7b9
                            },
                            alpha,
                        );
                    }
                }
            }
        }
        for &(head, foot, width) in place.cascades {
            for particle in 0..24 {
                let seed = grain(head.0 + particle, head.1);
                let phase = (t * (0.89 + f64::from(seed % 9) * 0.05)
                    + f64::from(seed % 997) / 997.0)
                    .fract();
                let x = head.0 + ((foot.0 - head.0) as f64 * phase) as i32;
                let y = head.1 + ((foot.1 - head.1) as f64 * phase) as i32;
                let x = x + (seed % width as u32) as i32 - width / 2;
                let foam = lit(0xdfeee3, light);
                let alpha = (33.0 + phase * 90.0) as u32;
                for dy in 0..=2 {
                    if self.is_water((x, y + dy)) {
                        c.blend((x, y + dy), foam, alpha / (dy as u32 + 1));
                    }
                }
            }
        }
        for &at in place.chimneys {
            smoke(c, at, light, t);
        }
        if let Some(at) = place.fire
            && (light != Light::Day || scene == Scene::Snow || life.fuel != 0)
        {
            fire(c, at, light, life.fuel, t);
        }
        if weather {
            weather_particles(c, scene, light, t);
        }
    }
}

pub(super) fn pixel((x, y): Point) -> Option<usize> {
    ((0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)).then(|| (y * WIDTH + x) as usize)
}

fn rgb(color: Color) -> (u32, u32, u32) {
    ((color >> 16) & 255, (color >> 8) & 255, color & 255)
}

pub(super) fn lit(color: Color, light: Light) -> Color {
    let (r, g, b) = rgb(color);
    let (r, g, b) = match light {
        Light::Dusk => (r * 72 / 100 + 8, g * 72 / 100 + 9, b * 92 / 100 + 17),
        Light::Night => (r * 39 / 100 + 8, g * 47 / 100 + 11, b * 66 / 100 + 20),
        _ => return color,
    };
    (r << 16) | (g << 8) | b
}

fn window(c: &mut Canvas, base: &[Color], (x, y): Point, light: Light) {
    for dy in -9..15 {
        for dx in -12..=12 {
            let at = (x + dx, y + dy);
            let Some(i) = pixel(at) else { continue };
            let (r, g, b) = rgb(base[i]);
            let falloff = 140 - (dx * dx + dy * dy * 2);
            if falloff <= 0 {
                continue;
            }
            let emission = dx.abs() <= 4 && dy.abs() <= 4 && r > 127 && r > g + 13 && g > b + 16;
            let intensity = if emission {
                falloff as u32 + 43
            } else {
                falloff as u32 / 8
            };
            let opacity = if light == Light::Night {
                intensity
            } else {
                intensity * 2 / 3
            };
            c.blend(at, 0xffc674, opacity);
        }
    }
}

fn smoke(c: &mut Canvas, (x, y): Point, light: Light, t: f64) {
    let cloud = lit(0xcdc6b3, light);
    for i in 0..6 {
        let age = (t * 6.0 + f64::from(i * 7)).rem_euclid(42.0);
        let x = x + (age * 0.41 + (age * 0.18 + t).sin() * (1.0 + age / 9.0)) as i32;
        let y = y - age as i32 / 2;
        let alpha = (56.0 * (1.0 - age / 42.0)) as u32;
        let wide = (age as i32 / 11).max(1);
        for dy in -1i32..=1 {
            for dx in -wide..=wide {
                if dx.abs() + dy.abs() <= wide + 1 {
                    c.blend((x + dx, y + dy), cloud, alpha);
                }
            }
        }
    }
}

fn fire(c: &mut Canvas, (x, y): Point, light: Light, fuel: u8, t: f64) {
    let pulse = ((t * 8.1).sin() * 1.6 + (t * 13.2).sin()) as i32;
    let reach = 12 + i32::from(fuel) + pulse.max(0);
    for dy in -reach / 2..=reach / 2 {
        for dx in -reach..=reach {
            let gain = (reach * reach - dx * dx - dy * dy * 4).max(0);
            let alpha = if light == Light::Day { 34 } else { 103 };
            if gain != 0 {
                c.blend(
                    (x + dx, y + dy),
                    0xe9a452,
                    (gain * alpha / (reach * reach)) as u32,
                );
            }
        }
    }
    let tip = y - (7 + pulse + i32::from(fuel / 2));
    c.raster_rect(x - 3, y - 4, 7, 4, 0xb75430);
    c.raster_rect(x - 2, tip + 2, 5, y - tip - 2, 0xf18a45);
    c.raster_rect(x, tip, 2, y - tip - 2, 0xffce70);
    c.raster_rect(x - 1, y - 4, 3, 3, 0xffe5a1);
    for i in 0..5 {
        let age = (t * 12.0 + f64::from(i * 7)).rem_euclid(26.0);
        let dx = ((t * 1.7 + f64::from(i)).sin() * age / 4.0) as i32;
        c.blend(
            (x + dx, tip - (age * 0.7) as i32),
            0xffc373,
            152 - age as u32 * 5,
        );
    }
}

fn weather_particles(c: &mut Canvas, scene: Scene, light: Light, t: f64) {
    let snow = scene == Scene::Snow;
    let color = if snow {
        lit(0xfff1d9, light)
    } else {
        lit(0xe6c575, light)
    };
    for i in 0..if snow { 169 } else { 24 } {
        let seed = grain(i, 94);
        let speed = 0.7 + f64::from(seed % 11) * 0.1;
        let drift = (t * 0.54 + f64::from(i)).sin();
        let x = (f64::from(seed % WIDTH as u32) + t * (3.1 + speed) + drift * 7.0)
            .rem_euclid(f64::from(WIDTH)) as i32;
        let y = (f64::from((seed >> 14) % HEIGHT as u32)
            + t * if snow { speed * 12.0 } else { speed * 1.2 })
        .rem_euclid(f64::from(HEIGHT)) as i32;
        let strength = if snow {
            105 + seed % 99
        } else {
            (41.0 + drift * 39.0) as u32
        };
        c.blend((x, y), color, strength);
        if snow && seed % 7 < 2 {
            c.blend((x + 1, y), color, strength / 2);
        }
    }
}
