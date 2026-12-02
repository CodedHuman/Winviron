use super::{
    Canvas, HEIGHT, Light, SCALE, Scene, WIDTH, WORLD_HEIGHT, WORLD_WIDTH,
    buildings::House,
    grain,
    lighting::{field, sun},
    mix,
    scenes::{Palette, Point, canal_center},
};

const W: i32 = WORLD_WIDTH;
const H: i32 = WORLD_HEIGHT;
const CELLS: usize = (W * H) as usize;

/// A cross section of the water surface. The painter and elevation map share this shoreline.
pub(super) fn shore(scene: Scene, y: f32) -> Option<(f32, f32)> {
    let span = |center, half| (center - half, center + half);
    match scene {
        Scene::Town => {
            let bend = canal_center(f64::from(y)) as f32;
            let fan = mound(0.0, (y - 113.0) / 25.0) * 5.0;
            let neck = mound(0.0, (y - 78.0) / 15.0) * 1.6;
            let r = 16.0 + (y / 13.0).sin() * 1.7 + fan - neck;
            Some(span(bend, r))
        }
        Scene::Forest | Scene::Snow => {
            let (center, middle, rx, ry) = if scene == Scene::Forest {
                (155.0, 66.0, 59.0, 45.0)
            } else {
                (171.0, 91.0, 55.0, 36.0)
            };
            let t = (y - middle) / ry;
            let outlet = (scene == Scene::Snow && y > 119.0).then(|| {
                let center = 179.0 + (y - 119.0) * 1.28 + (y * 0.27).sin() * 1.4;
                let r = ((y - 119.0) * 0.9).clamp(0.0, 4.5);
                span(center, r)
            });
            if t.abs() >= 1.0 {
                return outlet;
            }
            let w = (1.0 - t * t).sqrt() * rx;
            let center = center + t * 5.0 + (t * 5.5).sin() * 3.0;
            let west = 1.0 + (t * 5.7 + 0.4).sin() * 0.12 + (t * 13.0).sin() * 0.034;
            let east = 1.0 + (t * 7.4 + 1.7).sin() * 0.12 + (t * 15.0 + 0.4).sin() * 0.035;
            let spit = if scene == Scene::Forest {
                8.0 * mound(0.0, (y - 76.0) / 13.0)
            } else {
                0.0
            };
            let left = center - w * west;
            let right = center + w * east - spit;
            Some(outlet.map_or((left, right), |(a, b)| (left.min(a), right.max(b))))
        }
        Scene::Meadow => {
            let t = y - 116.0;
            if t < -7.0 {
                return None;
            }
            let pool = (1.0 - (t / 8.0).powi(2)).max(0.0).sqrt() * 8.8;
            let stream = (4.3 + (t * 0.27).sin() * 1.2) * ((t + 5.0) / 9.0).clamp(0.0, 1.0);
            let center = 25.0 - t.max(0.0) * 0.84 + (t * 0.22).sin() * 2.0;
            Some(span(center, pool.max(stream)))
        }
    }
}

fn mound(x: f32, y: f32) -> f32 {
    let t = (1.0 - x * x - y * y).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) struct Land {
    height: Vec<f32>,
    light: LightMap,
}

#[derive(Default)]
pub(super) struct LightMap {
    shade: Vec<u8>,
}

impl LightMap {
    pub fn shadow_at(&self, (x, y): Point) -> u32 {
        if self.shade.is_empty() {
            return 0;
        }
        let x = x.div_euclid(SCALE).clamp(0, W - 1);
        let y = y.div_euclid(SCALE).clamp(0, H - 1);
        u32::from(self.shade[index(x, y)])
    }
}

impl Land {
    pub fn new(scene: Scene) -> Self {
        let spans: Vec<_> = (-8..H + 8).map(|y| shore(scene, y as f32)).collect();
        let mut height = vec![0.0; CELLS];
        for y in 0..H {
            for x in 0..W {
                let f =
                    |cx, cy, rx: f32, ry: f32| mound((x as f32 - cx) / rx, (y as f32 - cy) / ry);
                let swell = match scene {
                    Scene::Town => {
                        10.0 + 14.0 * f(25.0, 19.0, 91.0, 66.0)
                            + 12.0 * f(233.0, 1.0, 56.0, 57.0)
                            + 9.0 * f(89.0, 157.0, 79.0, 46.0)
                    }
                    Scene::Forest => {
                        11.0 + 25.0 * f(161.0, 8.0, 91.0, 43.0)
                            + 16.0 * f(242.0, 89.0, 59.0, 72.0)
                            + 13.0 * f(17.0, 48.0, 62.0, 82.0)
                    }
                    Scene::Meadow => {
                        10.0 + 15.0 * f(40.0, 32.0, 97.0, 83.0)
                            + 12.0 * f(191.0, 28.0, 83.0, 51.0)
                            + 11.0 * f(133.0, 157.0, 100.0, 57.0)
                    }
                    Scene::Snow => {
                        9.0 + 17.0 * f(19.0, 40.0, 71.0, 78.0)
                            + 19.0 * f(221.0, 14.0, 69.0, 63.0)
                            + 12.0 * f(58.0, 151.0, 94.0, 46.0)
                    }
                };
                // These shelves step down from the same local heights used for sunlight.
                let warp = (field(x + 6, y + 11, 23) - 119) as f32 / 14.0;
                let (edge, weight, step) = match scene {
                    Scene::Town if x < 147 => (45.0 + (x as f32 * 0.061).sin() * 9.0, 6.0, y),
                    Scene::Town => (212.0 + (y as f32 * 0.081).sin() * 9.0, 5.0, x),
                    Scene::Forest if y < 53 => (32.0 + (x as f32 * 0.093).sin() * 7.5, 7.0, y),
                    Scene::Forest => (213.0 + (y as f32 * 0.073).sin() * 12.0, -6.0, x),
                    Scene::Meadow => (56.0 + (x as f32 * 0.055).sin() * 18.0, 5.0, y),
                    Scene::Snow => (57.0 + (x as f32 * 0.080 + 0.8).sin() * 10.0, 7.0, y),
                };
                let bank = bank_distance(x as f32, y, &spans);
                if bank <= 0.0 {
                    continue;
                }
                let knoll =
                    (field(x, y, 28) - 128) as f32 / if scene == Scene::Snow { 24.0 } else { 32.0 };
                let shore_grade =
                    (bank / if scene == Scene::Forest { 20.0 } else { 17.0 }).min(1.0);
                let bank_profile = shore_grade * (1.50 - 0.50 * shore_grade);
                let shelf = ((edge - step as f32 + warp) / 5.0 + 0.5).clamp(0.0, 1.0);
                height[index(x, y)] = (swell + knoll + shelf * weight) * bank_profile;
            }
        }
        Self {
            height,
            light: LightMap::default(),
        }
    }

    pub fn ground(&self, c: &mut Canvas, scene: Scene, p: Palette) {
        for py in 0..HEIGHT {
            for px in 0..WIDTH {
                let x = px as f32 * W as f32 / WIDTH as f32;
                let y = py as f32 * H as f32 / HEIGHT as f32;
                let height = sample(&self.height, x, y);
                let dx = sample(&self.height, x + 2.0, y) - sample(&self.height, x - 2.0, y);
                let dy = sample(&self.height, x, y + 2.0) - sample(&self.height, x, y - 2.0);
                let slope = dx.abs() + dy.abs();
                let patch = field(px * 2 + py, py, 78);
                let tuft = field(px + 257, py + px / 6, 16);
                let grit = grain(px, py);
                let vegetation = (patch * 2 + tuft - 210).clamp(0, 380) as u32 / 15 * 8;
                let base = mix(p.ground, p.grass, vegetation);
                let lichen = field(px * 2 - py, py * 2, 17);
                let edge = dy < -1.8 || dx < -2.6;
                let color = if scene == Scene::Snow {
                    let drift = ((px + py * 4 + tuft / 12) / 2).rem_euclid(19);
                    if edge && slope > 3.8 {
                        let shade = (slope * 13.0).min(147.0) as u32;
                        let bank = mix(p.ground, p.tone(0x7c9eb6), shade);
                        mix(bank, p.grass, (lichen as u32 / 29) * 11)
                    } else if drift < 3 && patch > 128 {
                        mix(base, p.grass, 80)
                    } else {
                        base
                    }
                } else if slope > 2.8 && height > 2.2 && (edge || lichen > 132) {
                    let rock = p.tone(match scene {
                        Scene::Town => 0x958675,
                        Scene::Forest => 0x8f835f,
                        _ => 0x9a8156,
                    });
                    let crack = (height * 3.2 + (lichen / 23) as f32) as i32;
                    let sediment = crack.rem_euclid(11);
                    let material = if sediment < 2 {
                        mix(rock, p.shadow, 139)
                    } else if sediment == 3 {
                        mix(rock, p.light, 84)
                    } else {
                        mix(rock, p.shadow, (lichen as u32 / 34) * 12)
                    };
                    let face = ((slope - 2.7) * 61.0).clamp(0.0, 240.0) as u32;
                    let moss = if lichen > 159 && sediment > 6 { 103 } else { 0 };
                    mix(base, mix(material, p.leaf, moss), face)
                } else if tuft > 127 && grit % 13 < 3 {
                    mix(
                        base,
                        if (grit >> 9) & 1 == 0 {
                            p.grass
                        } else {
                            p.leaf
                        },
                        48 + grit % 79,
                    )
                } else {
                    base
                };
                c.pixels[(py * WIDTH + px) as usize] = color;
            }
        }
    }

    pub fn understory(&self, c: &mut Canvas, p: Palette, scene: Scene) {
        if scene == Scene::Snow {
            return;
        }
        for row in (2..H * SCALE).step_by(5) {
            for col in (2..W * SCALE).step_by(6) {
                let g = grain(col, row);
                let x = col + (g % 5) as i32;
                let y = row + (g / 7 % 4) as i32;
                let here = sample(
                    &self.height,
                    x as f32 / SCALE as f32,
                    y as f32 / SCALE as f32,
                );
                let meadow = field(x + 167, y, 31) + field(x + y / 3, y + 791, 13) / 3;
                if here < 1.5 || meadow < 137 || g % 7 < 4 {
                    continue;
                }
                let root = mix(p.ground, p.shadow, 112);
                let tip = mix(p.leaf, p.grass, 55 + g % 117);
                c.pixel_rect(x - 2, y, 6, 1, root);
                c.pixel_rect(x - 1, y - 2, 2, 2, mix(root, tip, 172));
                c.pixel_rect(x + 2, y - 3, 1, 4, tip);
                if here > 9.0 && g.is_multiple_of(11) {
                    c.pixel_rect(x + 3, y - 1, 2, 1, mix(tip, p.light, 70));
                }
            }
        }
    }

    pub fn illuminate(
        &mut self,
        c: &mut Canvas,
        p: Palette,
        trees: &[(i32, i32, i32)],
        houses: &[House],
        structures: &[(Point, Point, i32)],
    ) {
        let mut opaque = self.height.clone();
        let mut stamp = |(cx, cy): Point, (rx, ry): Point, shape: &dyn Fn(i32, i32) -> f32| {
            let ground = sample(&self.height, cx as f32, cy as f32);
            for y in (cy - ry).max(0)..=(cy + ry).min(H - 1) {
                for x in (cx - rx).max(0)..=(cx + rx).min(W - 1) {
                    let h = shape(x - cx, y - cy);
                    if h > 0.0 {
                        let i = index(x, y);
                        opaque[i] = opaque[i].max(ground + h);
                    }
                }
            }
        };
        for &(x, y, r) in trees {
            let ry = (r * 2 / 3).max(1);
            stamp((x, y), (r, ry), &|dx, dy| {
                let d = (dx as f32 / r as f32).powi(2) + (dy as f32 / ry as f32).powi(2);
                if d < 0.69 + field(x + dx, y + dy, 4) as f32 / 590.0 {
                    r as f32 * (0.48 + 1.25 * (1.0 - d).max(0.0).sqrt())
                } else {
                    0.0
                }
            });
        }
        for house in houses {
            let ((x, y), (w, d)) = (house.at, house.size);
            let ry = d / 2 - 1;
            stamp((x + w / 2, y + d / 2 + 5), (w / 2, ry), &|_, dy| {
                11.0 + 9.0 * (1.0 - dy.abs() as f32 / ry as f32)
            });
        }
        for &(at, size, height) in structures {
            stamp(at, size, &|_, _| height as f32);
        }
        let (sx, sy, rise) = sun(p.lighting);
        let mut illumination = vec![0.0; CELLS];
        let mut shade = vec![0; CELLS];
        for y in 0..H {
            for x in 0..W {
                let i = index(x, y);
                let ground = self.height[i];
                let horizon = ray_occlusion(&opaque, (x as f32, y as f32), ground, (sx, sy, rise));
                let slope_x = (sample(&self.height, x as f32 + 1.0, y as f32)
                    - sample(&self.height, x as f32 - 1.0, y as f32))
                    * 0.5;
                let slope_y = (sample(&self.height, x as f32, y as f32 + 1.0)
                    - sample(&self.height, x as f32, y as f32 - 1.0))
                    * 0.5;
                let normal = (rise - slope_x * sx - slope_y * sy)
                    / (1.0 + slope_x * slope_x + slope_y * slope_y).sqrt();
                illumination[i] = ((normal - rise * 0.32) / (rise * 0.68 + 0.18)).clamp(0.0, 1.0)
                    * (1.0 - horizon);
                shade[i] = (horizon * 96.0) as u8;
            }
        }
        let (sky, key, dark, bright) = match p.lighting {
            Light::Night => (0x152845, 0x9daec5, 87.0, 22.0),
            Light::Dusk => (0x23334e, 0xf3bf81, 118.0, 47.0),
            _ => (0x26474d, 0xf8e4a3, 103.0, 46.0),
        };
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let direct = sample(
                    &illumination,
                    x as f32 * W as f32 / WIDTH as f32,
                    y as f32 * H as f32 / HEIGHT as f32,
                );
                let to = &mut c.pixels[(y * WIDTH + x) as usize];
                let shadow = ((1.0 - direct) * dark) as u32 / 5 * 5;
                let warm = (direct * bright) as u32 / 5 * 5;
                *to = mix(mix(*to, sky, shadow), key, warm);
            }
        }
        self.light.shade = shade;
    }

    pub fn into_light(self) -> LightMap {
        self.light
    }
}

fn ray_occlusion(
    height: &[f32],
    (x, y): (f32, f32),
    ground: f32,
    (dx, dy, rise): (f32, f32, f32),
) -> f32 {
    let mut cover: f32 = 0.0;
    for step in 2..42 {
        let distance = step as f32 * 1.35;
        let (px, py) = (x + dx * distance, y + dy * distance);
        if px < 0.0 || py < 0.0 || px > (W - 1) as f32 || py > (H - 1) as f32 {
            break;
        }
        let gap = sample(height, px, py) - (ground + distance * rise);
        let softness = 1.0 + 0.12 * distance;
        cover = cover.max(((gap + softness) / (2.0 * softness)).clamp(0.0, 1.0));
        if cover >= 1.0 {
            break;
        }
    }
    cover
}

fn bank_distance(x: f32, y: i32, rows: &[Option<(f32, f32)>]) -> f32 {
    let center = (y + 8) as usize;
    if rows[center].is_some_and(|(l, r)| (l..=r).contains(&x)) {
        return 0.0;
    }
    let mut nearest: f32 = 100.0;
    for (i, &(left, right)) in rows[center - 8..=center + 8]
        .iter()
        .enumerate()
        .filter_map(|(i, span)| span.as_ref().map(|s| (i, s)))
    {
        let dx = (left - x).max(x - right).max(0.0);
        nearest = nearest.min(dx.hypot(i as f32 - 8.0));
    }
    nearest
}

fn index(x: i32, y: i32) -> usize {
    (y * W + x) as usize
}

fn sample(map: &[f32], x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (W - 1) as f32);
    let y = y.clamp(0.0, (H - 1) as f32);
    let (ix, iy) = (x as i32, y as i32);
    let (nx, ny) = ((ix + 1).min(W - 1), (iy + 1).min(H - 1));
    let between = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let top = between(map[index(ix, iy)], map[index(nx, iy)], x.fract());
    let bottom = between(map[index(ix, ny)], map[index(nx, ny)], x.fract());
    between(top, bottom, y.fract())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rise_casts_a_shadow_away_from_the_sun() {
        let mut height = vec![0.0; CELLS];
        for y in 30..60 {
            for x in 30..40 {
                height[index(x, y)] = 15.0;
            }
        }
        let light = (-1.0, 0.0, 0.6);
        assert!(ray_occlusion(&height, (46.0, 44.0), 0.0, light) > 0.9);
        assert_eq!(ray_occlusion(&height, (27.0, 44.0), 0.0, light), 0.0);
    }
}
