use std::io::Cursor;

use super::life::Frame;
use super::{
    Canvas, Color, HEIGHT, Scene, WIDTH, grain, mix,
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
    base: Vec<Color>,
    depth: Vec<u16>,
    scenery: Vec<Layer>,
    props: Vec<(usize, u16)>,
    water: Vec<bool>,
    glints: Vec<Point>,
    branches: Vec<Branch>,
}

// Rows of the original material assigned to one raised object silhouette.
struct Layer {
    spans: Vec<(usize, usize)>,
}

struct Branch {
    phase: f64,
    pixels: Vec<(usize, u32)>,
}

impl View {
    pub fn prepare(&mut self, scene: Scene, background: &mut Canvas) {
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
        // Soften isolated high-contrast speckles while retaining shaped
        // clusters and edges.
        let original = self.base.clone();
        let stride = WIDTH as usize;
        for y in 1..HEIGHT - 1 {
            for x in 1..WIDTH - 1 {
                let i = (y * WIDTH + x) as usize;
                let [north, west, east, south] =
                    [i - stride, i - 1, i + 1, i + stride].map(|j| original[j]);
                let around = mix(mix(north, south, 128), mix(west, east, 128), 128);
                let compatible = [north, west, east, south]
                    .into_iter()
                    .filter(|&color| distance(color, around) < 34)
                    .count();
                if compatible >= 3 && distance(original[i], around) > 74 {
                    self.base[i] = mix(original[i], around, 109);
                }
            }
        }
        self.depth.clear();
        self.depth.resize(PIXELS, NO_COVER);
        self.water.clear();
        self.water.resize(PIXELS, false);
        self.glints.clear();
        self.scenery.clear();
        self.props.clear();
        let place = world::place(scene);
        for cutout in place.cover {
            let mut layer = Layer { spans: Vec::new() };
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
                let mut start = None;
                for x in left..=right + 1 {
                    if x <= right && world::inside((x, y), cutout.outline) {
                        let i = pixel((x, y)).expect("cutout within scene");
                        self.depth[i] = self.depth[i].max(cutout.depth(x) as u16);
                        start.get_or_insert(i);
                    } else if let Some(first) = start.take() {
                        layer
                            .spans
                            .push((first, first + (x - first as i32 % WIDTH) as usize));
                    }
                }
            }
            self.scenery.push(layer);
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
            *out = if self.depth[i] == NO_COVER {
                *source
            } else {
                0
            };
        }
        self.prepare_branches(scene);
    }

    pub fn scenery(&mut self, c: &mut Canvas) {
        self.props.clear();
        for layer in &self.scenery {
            for &(start, end) in &layer.spans {
                c.pixels[start..end].copy_from_slice(&self.base[start..end]);
            }
        }
    }

    pub fn register_prop(&mut self, (x, y): Point, width: i32, height: i32) {
        for v in y - height..=y {
            for u in x - width / 2..=x + width / 2 {
                if let Some(i) = pixel((u, v)) {
                    self.props.push((i, y as u16));
                }
            }
        }
        self.props.sort_unstable();
    }

    fn depth_at(&self, i: usize) -> i32 {
        let at = self.props.partition_point(|p| p.0 < i);
        let prop = self
            .props
            .get(at..)
            .unwrap_or(&[])
            .iter()
            .take_while(|p| p.0 == i)
            .map(|p| p.1)
            .max()
            .unwrap_or(0);
        i32::from(self.depth[i].max(prop))
    }

    pub fn occludes(&self, at: Point, foot: i32) -> bool {
        pixel(at).is_some_and(|i| self.depth_at(i) > foot)
    }

    pub fn is_water(&self, at: Point) -> bool {
        pixel(at).is_some_and(|i| self.water[i])
    }

    pub fn footline(&self, at: Point) -> i32 {
        pixel(at).map_or(at.1, |i| self.depth_at(i).max(at.1))
    }

    pub fn blocks_light(&self, at: Point) -> bool {
        self.footline(at) > at.1 + 10 && !self.is_water(at)
    }

    pub fn source_rgb(&self, i: usize) -> (u32, u32, u32) {
        rgb(self.base[i])
    }

    pub fn source(&self, i: usize) -> Color {
        self.base[i]
    }

    pub fn illuminance(&self, at: Point) -> u32 {
        pixel(at).map_or(128, |i| {
            let (r, g, b) = rgb(self.base[i]);
            (r * 54 + g * 182 + b * 20) >> 8
        })
    }

    pub fn atmosphere(&self, c: &mut Canvas, scene: Scene, life: &Frame, t: f64, cloud: f32) {
        let place = world::place(scene);
        self.wind(c, t, cloud, life);
        for &(x, y) in &self.glints {
            let seed = grain(x, y);
            let phase =
                (t * (0.9 + f64::from(seed % 19) / 40.0) + f64::from(seed % 115) * 0.17).sin();
            if phase > 0.62 {
                let alpha = ((phase - 0.61) * (1.0 - 0.8 * f64::from(cloud)) * 123.0) as u32;
                let drift = ((t * 0.6 + f64::from(y) * 0.23).sin() * 3.0) as i32;
                for dx in 0..=3 + (seed % 4) as i32 {
                    let at = (x + drift + dx, y);
                    if self.is_water(at) {
                        c.blend(at, 0xcce4c6, alpha);
                    }
                }
            }
        }
        for &(head, foot, width) in place.cascades {
            self.cascade(c, head, foot, width, t);
            for particle in 0..24 {
                let seed = grain(head.0 + particle, head.1);
                let phase = (t * (0.89 + f64::from(seed % 9) * 0.05)
                    + f64::from(seed % 997) / 997.0)
                    .fract();
                let x = head.0 + ((foot.0 - head.0) as f64 * phase) as i32;
                let y = head.1 + ((foot.1 - head.1) as f64 * phase) as i32;
                let x = x + (seed % width as u32) as i32 - width / 2;
                let foam = 0xdfeee3;
                let alpha = (33.0 + phase * 90.0) as u32;
                for dy in 0..=2 {
                    if self.is_water((x, y + dy)) {
                        c.blend((x, y + dy), foam, alpha / (dy as u32 + 1));
                    }
                }
            }
        }
        for &at in place.chimneys {
            smoke(c, at, t);
        }
        if let Some(at) = place.fire
            && life.fuel > 0
        {
            fire(c, at, life.fuel, t);
        }
    }

    fn prepare_branches(&mut self, scene: Scene) {
        let crowns: &[(Point, i32, i32)] = match scene {
            Scene::Town => &[
                ((92, 20), 38, 13),
                ((328, 263), 29, 13),
                ((612, 315), 21, 15),
            ],
            Scene::Forest => &[
                ((55, 29), 39, 20),
                ((237, 315), 39, 22),
                ((524, 64), 19, 12),
            ],
            Scene::Meadow => &[
                ((219, 56), 28, 19),
                ((388, 63), 26, 16),
                ((518, 294), 35, 14),
            ],
            Scene::Snow => &[
                ((222, 79), 20, 11),
                ((261, 203), 21, 12),
                ((551, 283), 15, 10),
            ],
        };
        self.branches.clear();
        for &((x, y), w, h) in crowns {
            let mut pixels = Vec::new();
            for dy in -h..=h {
                for dx in -w..=w {
                    let falloff = 1.0
                        - (f64::from(dx) / f64::from(w)).powi(2)
                        - (f64::from(dy) / f64::from(h)).powi(2);
                    let Some(i) = pixel((x + dx, y + dy)) else {
                        continue;
                    };
                    let (r, g, b) = rgb(self.base[i]);
                    let catches_light = if scene == Scene::Snow {
                        r + g + b > 320 && r < b + 50
                    } else {
                        g > b + 16 && r + g > b * 2 + 66
                    };
                    if falloff > 0.0 && catches_light {
                        pixels.push((i, (falloff * 135.0) as u32));
                    }
                }
            }
            self.branches.push(Branch {
                phase: f64::from(grain(x, y) % 37) * 0.26,
                pixels,
            });
        }
    }

    fn wind(&self, c: &mut Canvas, t: f64, cloud: f32, life: &Frame) {
        let gust = (t * 0.37).sin() * 0.35 + (t * 0.16 + 1.2).sin() * 0.65;
        for branch in &self.branches {
            let brush = life
                .people
                .iter()
                .filter(|p| p.visible)
                .map(|p| {
                    let (x, y) = world::point(p.at);
                    if let Some(&(i, _)) = branch.pixels.get(branch.pixels.len() / 2) {
                        let at = (i as i32 % WIDTH, i as i32 / WIDTH + 10);
                        let d = f64::from(x - at.0).hypot(f64::from(y - at.1));
                        (1.0 - d / 22.0).max(0.0) * (p.stride as f64 * 0.7).sin()
                    } else {
                        0.0
                    }
                })
                .sum::<f64>();
            let sway =
                ((t * 1.75 + branch.phase).sin() * 0.6 + gust * 0.4 + brush * 0.6).clamp(-1.0, 1.0);
            let amount = (sway.abs() * (100.0 + f64::from(cloud) * 156.0)) as u32;
            let delta = if sway > 0.0 { 1 } else { -1 };
            for &(i, strength) in &branch.pixels {
                let color = self.base[i.saturating_add_signed(delta)];
                c.pixels[i] = mix(c.pixels[i], color, amount * strength / 256);
            }
        }
    }

    fn cascade(&self, c: &mut Canvas, head: Point, foot: Point, width: i32, t: f64) {
        let spread = width / 2;
        for y in head.1..foot.1 {
            let x = head.0 + (foot.0 - head.0) * (y - head.1) / (foot.1 - head.1);
            for dx in -spread..=spread {
                let at = (x + dx, y);
                let i = pixel(at).unwrap();
                let (r, g, b) = rgb(self.base[i]);
                if b < 60 || b + 6 < r || g + 6 < r {
                    continue;
                }
                // Individual streams accelerate down the rock face. Sample
                // neighbouring streaks vertically, never pulling rock into foam.
                let seed = grain(dx, head.0);
                let fall = f64::from(y - head.1 + 3).sqrt();
                let streak = (fall * 2.4 - t * (6.0 + f64::from(seed % 17) * 0.1)
                    + f64::from(seed % 67))
                .sin();
                let source_y = (y + (streak * 4.0).round() as i32).clamp(head.1, foot.1 - 1);
                let source = self.base[pixel((at.0, source_y)).unwrap()];
                let (sr, sg, sb) = rgb(source);
                if sb > 60 && sb + 6 >= sr && sg + 6 >= sr {
                    c.pixels[i] = mix(c.pixels[i], source, 161);
                }
                let wet = if streak > 0.0 { 0xe6faf6 } else { 0x226880 };
                c.blend(at, wet, (streak.abs() * 89.0) as u32);
            }
        }
    }
}

pub(super) fn pixel((x, y): Point) -> Option<usize> {
    ((0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)).then(|| (y * WIDTH + x) as usize)
}

fn rgb(color: Color) -> (u32, u32, u32) {
    ((color >> 16) & 255, (color >> 8) & 255, color & 255)
}

fn distance(a: Color, other: Color) -> u32 {
    let (r, g, b) = rgb(a);
    let (u, v, w) = rgb(other);
    r.abs_diff(u) + g.abs_diff(v) + b.abs_diff(w)
}

fn smoke(c: &mut Canvas, (x, y): Point, t: f64) {
    let cloud = 0xcdc6b3;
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

fn fire(c: &mut Canvas, (x, y): Point, fuel: u8, t: f64) {
    let pulse = ((t * 8.1).sin() * 1.6 + (t * 13.2).sin()) as i32;
    let reach = 12 + i32::from(fuel) + pulse.max(0);
    for dy in -reach / 2..=reach / 2 {
        for dx in -reach..=reach {
            let gain = (reach * reach - dx * dx - dy * dy * 4).max(0);
            let alpha = 34;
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
    let bend = (t * 7.8).sin().round() as i32;
    c.raster_rect(x - 3, y - 2, 7, 2, 0xb75430);
    c.raster_rect(x - 2, y - 5, 5, 4, 0xf18a45);
    c.raster_rect(x + bend - 1, tip + 1, 3, y - tip - 3, 0xf18a45);
    c.raster_rect(x + bend, tip, 1, y - tip - 3, 0xffc469);
    c.raster_rect(x - 3 + bend, y - 5 - pulse.max(0), 1, 3, 0xe1743d);
    c.raster_rect(x - 1, y - 4, 3, 3, 0xffdf96);
    c.blend((x + 2, y - 2), 0xffb553, 160);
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

pub(super) fn weather_particles(c: &mut Canvas, scene: Scene, t: f64, snowfall: f32) {
    let snow = scene == Scene::Snow;
    if snow {
        for (id, &(x, y)) in [(220, 90), (271, 212), (568, 282)].iter().enumerate() {
            let age = (t + 5.3 * id as f64).rem_euclid(19.0 + 4.0 * id as f64);
            if age >= 1.3 {
                continue;
            }
            for i in 0..29 {
                let seed = grain(i, x);
                let dx = (seed % 21) as i32 - 10 + (age * (3.0 + f64::from(seed % 4))) as i32;
                let dy = ((age * age + age * 0.28) * (11.0 + f64::from(seed % 8))) as i32;
                c.blend(
                    (x + dx, y + dy + (seed % 5) as i32),
                    0xe8e2d7,
                    ((1.0 - age / 1.3) * 154.0) as u32,
                );
            }
        }
    }
    let color = if snow { 0xfff1d9 } else { 0xe6c575 };
    for i in 0..if snow { (snowfall * 650.0) as i32 } else { 24 } {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raised_edges_have_depth_without_masking_the_walkable_deck() {
        let mut view = View::default();
        let mut canvas = Canvas::new();
        for (scene, raised, deck, foot) in [
            (Scene::Town, (238, 202), (225, 200), 199),
            (Scene::Forest, (326, 196), (308, 182), 188),
        ] {
            view.prepare(scene, &mut canvas);
            assert!(view.occludes(raised, foot), "{scene:?}: {raised:?}");
            assert!(!view.occludes(raised, 250), "{scene:?}: {raised:?}");
            assert!(!view.occludes(deck, foot), "{scene:?}: {deck:?}");
        }
    }
}
