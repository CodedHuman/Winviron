use super::{
    Canvas, HEIGHT, Light, Scene, WIDTH,
    backdrop::{View, lit, pixel},
    grain,
    life::Pose,
    mix,
    world::{Nav, place, point},
};

#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Weather {
    pub rain: f32,
    pub snow: f32,
    pub cloud: f32,
    pub wet: f32,
}

fn ramp(x: f32) -> f32 {
    let u = x.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Weather {
    pub fn at(scene: Scene, enabled: bool, seconds: f64) -> Self {
        if !enabled {
            return Self::default();
        }
        // Each front has its own arrival, strength, duration and drying time.
        // Its entire tail fits in the interval so seeking needs no weather history.
        let period = 165.0;
        let seed = grain((seconds / period) as i32, scene as i32 + 23);
        let start = 20.0 + (seed % 26) as f32;
        let age = seconds.rem_euclid(period) as f32 - start;
        let duration = 41.0 + ((seed >> 8) % 27) as f32;
        let strength = 0.76 + ((seed >> 16) % 25) as f32 * 0.01;
        let cloud = ramp((age + 12.0) / 17.0) * ramp((duration + 16.0 - age) / 24.0);
        let fall = ramp(age / 10.0)
            * ramp((duration - age) / 13.0)
            * strength
            * (0.93 + 0.07 * (age * 0.41).sin());
        if scene == Scene::Snow {
            Self {
                snow: 0.16 + 0.84 * fall,
                cloud,
                ..Self::default()
            }
        } else {
            let wet = ramp(age / 23.0) * ramp((duration + 46.0 - age) / 49.0);
            Self {
                rain: fall,
                cloud,
                wet,
                snow: 0.0,
            }
        }
    }

    pub fn severe(self) -> bool {
        self.rain > 0.48 || self.snow > 0.61
    }

    pub fn shade(self, c: &mut Canvas) {
        if self.cloud <= 0.0 {
            return;
        }
        // A small lookup table keeps grading independent of the number of lights
        // and applies the same skylight to moving objects and terrain.
        let mut channels = [[0u32; 256]; 3];
        for (i, channel) in channels.iter_mut().enumerate() {
            let amount = self.cloud * [0.065, 0.19, 0.30][i];
            for (v, out) in channel.iter_mut().enumerate() {
                *out = ((v as f32 * (1.0 - amount) + [11.0, 3.0, 0.0][i] * self.cloud).min(255.0)
                    as u32)
                    << (8 * i);
            }
        }
        for p in &mut c.pixels {
            *p = channels[0][(*p & 255) as usize]
                | channels[1][((*p >> 8) & 255) as usize]
                | channels[2][((*p >> 16) & 255) as usize];
        }
    }
}

#[derive(Default)]
pub(super) struct Ground {
    road: Vec<(usize, f32)>,
    basins: Vec<(usize, f32)>,
    depth: Vec<u8>,
}

impl Ground {
    pub fn prepare(&mut self, scene: Scene, view: &View) {
        self.road.clear();
        self.basins.clear();
        self.depth.clear();
        if scene == Scene::Snow {
            return;
        }
        self.depth.resize((WIDTH * HEIGHT) as usize, 0);
        let nav = Nav::new(place(scene));
        let hollows: &[(i32, i32, i32, i32)] = match scene {
            Scene::Town => &[
                (276, 189, 23, 6),
                (320, 219, 16, 4),
                (437, 239, 21, 4),
                (543, 254, 17, 5),
                (570, 87, 10, 5),
                (530, 299, 10, 4),
            ],
            Scene::Forest => &[
                (222, 194, 11, 4),
                (200, 227, 14, 4),
                (155, 257, 12, 4),
                (93, 296, 13, 4),
                (248, 119, 8, 3),
            ],
            Scene::Meadow => &[
                (187, 214, 12, 5),
                (251, 187, 16, 4),
                (390, 164, 15, 4),
                (442, 195, 10, 4),
                (260, 275, 14, 4),
                (458, 87, 7, 3),
            ],
            Scene::Snow => &[],
        };
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let at = (x, y);
                if view.occludes(at, y) || view.is_water(at) {
                    continue;
                }
                let i = pixel(at).unwrap();
                // Feather damp ground into the original verge. Navigation cells
                // are deliberately conservative and have square corners.
                let color = view.source(i);
                let red = (color >> 16) & 255;
                let green = (color >> 8) & 255;
                if green > red + 5 || red < 65 {
                    continue;
                }
                let mut nearby = 0;
                for dy in [-6, -3, 0, 3, 6] {
                    for dx in [-6, -3, 0, 3, 6] {
                        nearby += u32::from(nav.contains((x + dx, y + dy)));
                    }
                }
                if nearby == 0 {
                    continue;
                }
                self.road
                    .push((i, nearby as f32 * (1.5 + (grain(x, y) % 13) as f32 * 0.06)));
                for &(u, v, w, h) in hollows {
                    if (x - u).abs() > w || (y - v).abs() > h {
                        continue;
                    }
                    let edge = ((x - u) as f32 / w as f32).powi(2)
                        + ((y - v) as f32 / h as f32).powi(2)
                        + (grain(x / 4, y / 2) % 43) as f32 / 100.0
                        + (grain(x, y) % 18) as f32 / 100.0;
                    if edge < 1.0 {
                        self.basins.push((i, edge));
                    }
                }
            }
        }
    }

    pub fn paint(
        &mut self,
        c: &mut Canvas,
        view: &View,
        light: Light,
        sky: Weather,
        people: &[Pose],
        t: f64,
    ) {
        if sky.wet <= 0.0 {
            return;
        }
        let dark = lit(0x384457, light);
        for &(i, absorption) in &self.road {
            c.pixels[i] = mix(c.pixels[i], dark, (sky.wet * absorption) as u32);
        }
        let reflection = lit(0x99b6c2, light);
        for &(i, edge) in &self.basins {
            let depth = ramp((sky.wet - edge) * 5.0);
            self.depth[i] = (depth * 255.0) as u8;
            if depth == 0.0 {
                continue;
            }
            let x = i as i32 % WIDTH;
            let y = i as i32 / WIDTH;
            let shimmer = (t * 2.1 + f64::from(y) * 1.74 + f64::from(x) * 0.17).sin();
            let surface = if shimmer > 0.74 && grain(x / 3, y) % 5 < 3 {
                reflection
            } else {
                lit(0x547589, light)
            };
            c.pixels[i] = mix(c.pixels[i], surface, (depth * 146.0) as u32);
        }
        for person in people.iter().filter(|p| p.visible) {
            let (x, y) = point(person.at);
            for dy in 1..=9 {
                for dx in -2..=2 {
                    if let Some(i) = pixel((x + dx, y + dy))
                        && self.depth[i] > 0
                    {
                        c.pixels[i] = mix(c.pixels[i], dark, u32::from(self.depth[i]) / 2);
                    }
                }
            }
            if pixel((x, y)).is_some_and(|i| self.depth[i] > 0)
                && person.action == super::world::Action::Walk
            {
                let r = 1 + (person.stride as i32 % 6);
                for sign in [-1, 1] {
                    c.blend((x + sign * r, y + 1), reflection, 142);
                }
            }
        }
        // Short, bright impacts break up the packed earth between puddles.
        if !self.road.is_empty() {
            for i in 0..(110.0 * sky.rain) as i32 {
                let age = t * 3.2 + f64::from(grain(i, 91) % 100) / 100.0;
                let (index, _) = self.road[grain(i, age as i32) as usize % self.road.len()];
                let x = index as i32 % WIDTH;
                let y = index as i32 / WIDTH;
                let fade = ((1.0 - age.fract()) * 140.0) as u32;
                c.blend((x, y), reflection, fade);
                if age.fract() > 0.18 {
                    c.blend((x - 1, y - 1), reflection, fade);
                    c.blend((x + 1, y - 1), reflection, fade);
                }
            }
        }
        for i in 0..(650.0 * sky.rain) as i32 {
            let seed = grain(i, 42);
            let cycle = t * 1.6 + f64::from(seed % 100) / 100.0;
            let loc = grain(i, cycle as i32);
            let x = (loc % WIDTH as u32) as i32;
            let y = ((loc >> 12) % HEIGHT as u32) as i32;
            let radius = 1 + (cycle.fract() * 6.0) as i32;
            for dx in -radius..=radius {
                let dy = if dx.abs() * 2 < radius + 1 { 1 } else { 0 };
                for at in [(x + dx, y - dy), (x + dx, y + dy)] {
                    if view.is_water(at)
                        || pixel(at).is_some_and(|j| self.depth.get(j).is_some_and(|d| *d > 0))
                    {
                        c.blend(at, reflection, ((1.0 - cycle.fract()) * 116.0) as u32);
                    }
                }
            }
        }
    }
}

pub(super) fn rain(c: &mut Canvas, light: Light, t: f64, strength: f32) {
    let color = lit(0xdcecf6, light);
    let gust = (t * 0.48).sin() * 0.7 + (t * 1.23).sin() * 0.3;
    for i in 0..(strength * 1350.0) as i32 {
        let seed = grain(i, 76);
        let speed = 155.0 + f64::from(seed % 125);
        let y = (f64::from(seed % 367) + t * speed).rem_euclid(367.0);
        let x = (f64::from((seed >> 10) % 645) + t * speed * 0.25 + gust * 17.0).rem_euclid(645.0);
        let length = 4 + (seed % 6) as i32;
        for k in 0..length {
            let dx = (f64::from(k) * (0.25 + gust * 0.09)).round() as i32;
            c.blend(
                (x as i32 - dx, y as i32 - k),
                color,
                (57 + seed % 88) * (length - k) as u32 / length as u32,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fronts_arrive_gradually_and_leave_wet_ground_after_rain() {
        for scene in Scene::ALL {
            let mut previous = Weather::default();
            let mut severe = false;
            let mut drying = false;
            for tick in 0..3300 {
                let time = f64::from(tick) / 10.0;
                let sky = Weather::at(scene, true, time);
                severe |= sky.severe();
                drying |= sky.wet > 0.3 && sky.rain == 0.0;
                assert!((sky.rain - previous.rain).abs() < 0.04);
                assert!(sky.snow == 0.0 || sky.rain == 0.0);
                let off = Weather::at(scene, false, time);
                assert_eq!(off.rain + off.snow + off.cloud + off.wet, 0.0);
                previous = sky;
            }
            assert!(severe);
            assert_eq!(drying, scene != Scene::Snow);
        }
    }
}
