use std::f64::consts::TAU;

use super::{
    Canvas, Color, HEIGHT, Light, Random, SCALE, Scene, WIDTH, mix,
    scenes::{Palette, Props, palette},
};

struct Cloud {
    x: i32,
    y: i32,
    width: i32,
    speed: f64,
}

struct Particle {
    x: f64,
    y: f64,
    speed: f64,
    phase: f64,
}

pub(super) struct Motion {
    scene: Scene,
    light: Light,
    p: Palette,
    props: Props,
    clouds: [Cloud; 5],
    particles: Vec<Particle>,
    offset: f64,
}

impl Motion {
    pub fn new(scene: Scene, seed: u64, light: Light, props: Props) -> Self {
        let mut rng = Random(seed ^ 0x6ee1492a37);
        let clouds = [(18, 24), (79, 45), (140, 13), (218, 37), (265, 52)].map(|(x, y)| Cloud {
            x: (x + rng.range(-8, 9)) * SCALE,
            y: (y + rng.range(-4, 5)) * SCALE,
            width: rng.range(14, 32) * SCALE,
            speed: f64::from(rng.range(8, 28)) / 16.0,
        });
        let count = if scene == Scene::Snow { 156 } else { 55 };
        let particles = (0..count)
            .map(|_| Particle {
                x: f64::from(rng.range(0, WIDTH)),
                y: f64::from(rng.range(0, HEIGHT)),
                speed: f64::from(rng.range(8, 25)) / 10.0,
                phase: f64::from(rng.range(0, 628)) / 100.0,
            })
            .collect();
        Self {
            scene,
            light,
            p: palette(scene, light),
            props,
            clouds,
            particles,
            offset: f64::from(rng.range(0, 180)),
        }
    }

    pub fn draw(&self, c: &mut Canvas, sky: &[bool], time: f64, weather: bool) {
        if weather {
            for cloud in &self.clouds {
                self.cloud(c, sky, cloud, time);
            }
        }
        if self.light == Light::Night {
            for (i, star) in self.particles.iter().take(17).enumerate() {
                let x = star.x as i32 + 1;
                let y = (star.y * 0.36 + 5.0) as i32;
                if x < WIDTH - 1 && sky[(y * WIDTH + x) as usize] {
                    let pulse = ((time * 1.15 + i as f64 * 2.34).sin() + 1.0) * 68.0;
                    c.shade_pixel(x, y, 0xffe3bc, 41 + pulse as u32);
                    if pulse > 110.0 {
                        c.shade_pixel(x - 1, y, 0xffe3bc, 52);
                        c.shade_pixel(x + 1, y, 0xffe3bc, 52);
                        c.shade_pixel(x, y - 1, 0xffe3bc, 52);
                    }
                }
            }
        }
        match self.scene {
            Scene::Town => self.town(c, time),
            Scene::Forest => {
                self.pool(c, time);
                butterflies(
                    c,
                    time + self.offset,
                    &[(143, 99), (83, 121)],
                    self.p,
                    self.light,
                );
            }
            Scene::Meadow => self.meadow(c, time, weather),
            Scene::Snow => self.lantern(c, time, 145, 112),
        }
        for (index, &(x, y)) in self.props.chimneys.iter().enumerate() {
            if self.scene == Scene::Town && index % 2 == 0 {
                continue;
            }
            self.smoke(c, x, y, time + index as f64 * 1.7, weather);
        }
        if weather {
            self.weather(c, time);
        }
    }

    fn cloud(&self, c: &mut Canvas, sky: &[bool], cloud: &Cloud, time: f64) {
        let base = wrapped(cloud.x as f64 + time * cloud.speed, WIDTH + 170) - 85;
        let shade = mix(self.p.cloud, self.p.horizon, 86);
        for (dx, dy, radius, height, color) in [
            (-15, 5, cloud.width + 3, 4i32, shade),
            (0, 1, cloud.width, 6, shade),
            (12, -2, cloud.width * 2 / 3, 7, self.p.cloud),
            (-8, -5, cloud.width / 2, 9, self.p.cloud),
            (
                -6,
                -9,
                cloud.width / 3,
                3,
                mix(self.p.cloud, self.p.light, 38),
            ),
        ] {
            for row in -height..=height {
                let r = (f64::from(radius)
                    * (1.0 - (f64::from(row) / f64::from(height)).powi(2)).sqrt())
                    as i32;
                let y = cloud.y + dy + row;
                let left = (base + dx - r).max(0);
                let right = (base + dx + r + 1).min(WIDTH);
                if y < 0 || left >= right {
                    continue;
                }
                let start = (y * WIDTH + left) as usize;
                let end = (y * WIDTH + right) as usize;
                for (pixel, &open) in c.pixels[start..end].iter_mut().zip(&sky[start..end]) {
                    if open {
                        *pixel = color;
                    }
                }
            }
        }
    }

    fn town(&self, c: &mut Canvas, time: f64) {
        for (index, (left, width, y, coat)) in [
            (22, 77, 116, 0xbd6f65),
            (83, 99, 115, 0x707da4),
            (154, 74, 114, 0x89a078),
        ]
        .into_iter()
        .enumerate()
        {
            let cycle = (time * (1.35 + index as f64 * 0.18) + self.offset + index as f64 * 6.1)
                / f64::from(width)
                * TAU;
            let x = f64::from(left) + f64::from(width) * (cycle.sin() + 1.0) * 0.5;
            let direction = if cycle.cos() >= 0.0 { 1 } else { -1 };
            pedestrian(
                c,
                (x * SCALE as f64).round() as i32,
                y * SCALE,
                direction,
                time + index as f64,
                coat,
                self.p,
            );
        }
        if self.light != Light::Day {
            for x in [33, 78, 153, 200, 232] {
                self.lantern(c, time, x, 112);
            }
            for x in (84..154).step_by(7) {
                let y = 97 + ((x - 80) * (154 - x) / 185);
                let pulse = ((time * 1.8 + f64::from(x)).sin() + 1.0) as u32 * 25;
                c.shade_pixel(x * SCALE + 2, y * SCALE, 0xffdda5, 126 + pulse);
            }
        }
    }

    fn lantern(&self, c: &mut Canvas, time: f64, x: i32, y: i32) {
        if self.light == Light::Day {
            return;
        }
        let glow = ((time * 3.3 + f64::from(x)).sin() + 1.0) * 34.0;
        let y = y - if self.scene == Scene::Snow { 9 } else { 8 };
        for dy in 0..4 {
            for dx in -2..3 {
                c.shade_pixel(x * SCALE + dx, y * SCALE + dy, 0xffe5ad, 75 + glow as u32);
            }
        }
    }

    fn pool(&self, c: &mut Canvas, time: f64) {
        let tint = mix(self.p.near, self.p.horizon, 117);
        for (i, x) in [176, 186, 197, 210, 218].into_iter().enumerate() {
            let pos = i as f64 * 3.1 + time * 1.4;
            let y = (128 + i as i32 % 3 * 3) * SCALE;
            let x = x * SCALE + (pos.sin() * 5.0) as i32;
            c.pixel_rect(x - 4, y, 5 + ((pos.cos() + 1.0) * 4.0) as i32, 1, tint);
        }
        let bob = (time * 2.7).sin() as i32;
        let x = 395 + ((time * 0.48 + self.offset).sin() * 23.0) as i32;
        let direction = if (time * 0.48 + self.offset).cos() < 0.0 {
            -1
        } else {
            1
        };
        c.pixel_rect(x - 9, 269 + bob, 18, 1, tint);
        c.pixel_rect(x - 5, 266 + bob, 10, 3, 0xca9f66);
        c.pixel_rect(x - 3, 265 + bob, 7, 2, 0xefd19b);
        c.pixel_rect(x + 3 * direction - 2, 262 + bob, 5, 5, 0xeee1b1);
        c.pixel_rect(x + 4 * direction, 263 + bob, 1, 1, 0x735f55);
        c.pixel_rect(x + 6 * direction, 264 + bob, 2, 1, 0xf1a46c);
    }

    fn meadow(&self, c: &mut Canvas, time: f64, weather: bool) {
        for (index, (x, y)) in [(169, 116), (203, 120), (187, 128)].into_iter().enumerate() {
            let phase = time * 0.52 + index as f64 * 2.7 + self.offset;
            let x = x * SCALE + (phase.sin() * 14.0) as i32;
            let y = y * SCALE + ((phase * 0.5).sin() * 3.0) as i32;
            let facing = if phase.cos() >= 0.0 { 1 } else { -1 };
            let head_y = y - if (time * 0.75 + index as f64).sin() > 0.4 {
                8
            } else {
                4
            };
            let wool = mix(self.p.light, self.p.grass, 60);
            let legs = (time * 5.0 + index as f64).sin().round() as i32;
            c.pixel_rect(x - 10, y, 20, 2, self.p.shadow);
            c.pixel_rect(x - 6 + legs, y - 3, 2, 4, self.p.edge);
            c.pixel_rect(x + 3 - legs, y - 3, 2, 4, self.p.edge);
            c.pixel_rect(x - 7, y - 7, 14, 5, wool);
            c.pixel_rect(x - 5, y - 9, 10, 3, mix(wool, self.p.light, 93));
            c.pixel_rect(
                x + 6 * facing - 2,
                head_y,
                5,
                4,
                mix(self.p.edge, self.p.shadow, 123),
            );
            c.pixel_rect(x + 7 * facing, head_y + 1, 1, 1, self.p.light);
        }
        self.windmill(c, if weather { time } else { 0.0 });
        butterflies(
            c,
            time + self.offset,
            &[(75, 124), (217, 118), (150, 100)],
            self.p,
            self.light,
        );
        for (index, grain) in self.particles.iter().take(34).enumerate() {
            let x = 8 + grain.x as i32 % 495;
            if (235..329).contains(&x) {
                continue;
            }
            let y = 254 + grain.y as i32 % 38;
            let sway = if weather {
                ((time * 2.2 + index as f64 * 0.63).sin() * 3.0) as i32
            } else {
                0
            };
            let height = 5 + index as i32 % 8;
            for row in 0..height {
                c.pixel_rect(x + sway * row / height, y - row, 1, 1, self.p.shadow);
            }
            c.pixel_rect(
                x + sway - 1,
                y - height,
                3,
                2,
                mix(self.p.grass, 0xf7cf8c, 94),
            );
            c.pixel_rect(x + sway, y - height - 2, 1, 2, self.p.light);
        }
    }

    fn windmill(&self, c: &mut Canvas, time: f64) {
        let x = 86 * SCALE;
        let y = 83 * SCALE;
        let metal = mix(self.p.edge, self.p.light, 104);
        let angle = time * 0.95 + 0.28;
        for i in 0..4 {
            let axis = angle + f64::from(i) * TAU / 4.0;
            let (sine, cosine) = axis.sin_cos();
            for radius in 3..15 {
                for feather in -1..=1 + i32::from(radius > 7) * 2 {
                    let px = f64::from(radius) * cosine - f64::from(feather) * sine;
                    let py = f64::from(radius) * sine + f64::from(feather) * cosine;
                    let color = if feather <= 0 {
                        metal
                    } else {
                        mix(metal, self.p.light, 74)
                    };
                    c.pixel_rect(x + px.round() as i32, y + py.round() as i32, 1, 1, color);
                }
            }
        }
        c.pixel_rect(x - 2, y - 2, 5, 5, self.p.shadow);
        c.pixel_rect(x - 1, y - 1, 3, 3, self.p.light);
    }

    fn smoke(&self, c: &mut Canvas, x: i32, y: i32, time: f64, weather: bool) {
        let steam = mix(self.p.cloud, 0xd9cbd0, 94);
        for i in 0..9 {
            let age = (time * 0.91 + i as f64 * 0.59).rem_euclid(5.3);
            let drift = if weather {
                age * 2.7 + (time + age).sin() * age * 0.7
            } else {
                age * 0.8
            };
            let x = x * SCALE + drift.round() as i32;
            let y = y * SCALE - 2 - (age * 5.9).round() as i32;
            let radius = (1.0 + age * 0.88) as i32;
            let alpha = (102.0 * (1.0 - age / 5.3)) as u32;
            for row in -radius..=radius {
                let span = (radius - row.abs() / 2).max(1);
                for col in -span..=span {
                    c.shade_pixel(
                        x + col,
                        y + row,
                        steam,
                        if row < 0 { alpha } else { alpha / 2 },
                    );
                }
            }
        }
    }

    fn weather(&self, c: &mut Canvas, time: f64) {
        for (i, particle) in self.particles.iter().enumerate() {
            match self.scene {
                Scene::Snow => {
                    let sway = (time * 1.15 + particle.phase).sin() * 7.0;
                    let x =
                        wrapped(particle.x + time * particle.speed * 3.7 + sway, WIDTH + 12) - 6;
                    let y = wrapped(particle.y + time * particle.speed * 7.0, HEIGHT + 8) - 4;
                    let foreground = i % 5 == 0;
                    let strength = if foreground {
                        191
                    } else {
                        85 + (i % 4) as u32 * 22
                    };
                    c.shade_pixel(x, y, self.p.grass, strength);
                    if foreground {
                        c.shade_pixel(x + 1, y, self.p.grass, strength / 2);
                        c.shade_pixel(x, y + 1, self.p.grass, strength / 2);
                        if i % 3 == 0 {
                            c.shade_pixel(x - 1, y, self.p.grass, strength / 3);
                            c.shade_pixel(x, y - 1, self.p.grass, strength / 3);
                        }
                    }
                }
                Scene::Forest | Scene::Meadow => {
                    let pulse = (time * 2.1 + particle.phase).sin();
                    let sway = ((time * 1.33 + particle.phase).sin() * 9.0).round() as i32;
                    let x = wrapped(particle.x + time * particle.speed * 5.0, WIDTH);
                    let y = 143 + (particle.y * 0.44) as i32 + sway;
                    let glow = if self.light == Light::Night {
                        0xf8d98a
                    } else {
                        0xf8e3ae
                    };
                    c.shade_pixel(x, y, glow, (75.0 + 58.0 * pulse) as u32);
                    if i % 8 == 0 {
                        c.shade_pixel(x + 1, y, glow, (62.0 + 58.0 * pulse) as u32);
                    }
                }
                Scene::Town => {
                    if i % 5 != 0 {
                        continue;
                    }
                    let x = wrapped(particle.x + time * particle.speed * 4.7, WIDTH);
                    let y = 237
                        + (particle.y / 5.8) as i32
                        + ((time + particle.phase).sin() * 4.0) as i32;
                    c.shade_pixel(x, y, 0xe2bd80, 141);
                    c.shade_pixel(x - 1, y + 1, 0xe2bd80, 86);
                }
            }
        }
    }
}

fn wrapped(value: f64, span: i32) -> i32 {
    value.rem_euclid(f64::from(span)).floor() as i32
}

fn butterflies(c: &mut Canvas, time: f64, anchors: &[(i32, i32)], p: Palette, light: Light) {
    for (i, &(anchor_x, anchor_y)) in anchors.iter().enumerate() {
        let phase = time * (1.1 + i as f64 * 0.12) + i as f64 * 1.2;
        let x = anchor_x * SCALE + (phase.sin() * 25.0) as i32;
        let y = anchor_y * SCALE + (phase.cos() * 8.0 + (phase * 2.1).sin() * 5.0) as i32;
        if light == Light::Night {
            let glow = (phase.cos() + 1.0) * 67.0;
            c.shade_pixel(x, y, 0xffe4a4, 111 + glow as u32);
            c.shade_pixel(x + 1, y, 0xffe4a4, 50);
            continue;
        }
        let width = 1 + ((phase * 7.0).sin().abs() * 3.0) as i32;
        let wing = mix(p.light, if i % 2 == 0 { 0xe78b78 } else { 0xf3be61 }, 138);
        c.pixel_rect(x - width, y - 2, width * 2 + 1, 2, wing);
        c.pixel_rect(x - 1, y - 3, 3, 1, p.light);
        c.pixel_rect(x, y - 1, 1, 3, p.shadow);
    }
}

fn pedestrian(c: &mut Canvas, x: i32, y: i32, direction: i32, time: f64, coat: Color, p: Palette) {
    let step = (time * 7.4).sin().round() as i32;
    let offset = step.abs();
    let trim = mix(coat, p.light, 64);
    c.pixel_rect(x - 6, y + 1, 12, 1, mix(p.path, p.shadow, 146));
    c.pixel_rect(x - 3 - step, y - 3, 3, 4 - step, p.shadow);
    c.pixel_rect(x + 1 + step, y - 3, 3, 4 + step, p.shadow);
    c.pixel_rect(x - 3, y - 12 + offset, 7, 10, coat);
    c.pixel_rect(x - 3, y - 11 + offset, 7, 2, trim);
    c.pixel_rect(x - 3, y - 18 + offset, 7, 6, 0xd8a08a);
    c.pixel_rect(x - 4, y - 19 + offset, 9, 3, p.shadow);
    c.pixel_rect(x + 2 * direction, y - 15 + offset, 1, 1, p.shadow);
    c.pixel_rect(x - 4 + step, y - 8 + offset, 2, 4, trim);
}
