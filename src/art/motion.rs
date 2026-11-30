use std::f64::consts::TAU;

use super::{
    Canvas, HEIGHT, Light, Random, SCALE, Scene, WIDTH, mix,
    people::Person,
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
    people: [Person; 3],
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
        let count = if scene == Scene::Snow { 230 } else { 80 };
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
            people: Person::cast(&mut rng),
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
            Scene::Town => {
                self.walkers(c, time, false);
                self.water(c, time, true);
            }
            Scene::Forest => {
                self.water(c, time, false);
                if let Some((x, y, span, _)) = self.props.water {
                    butterflies(
                        c,
                        time + self.offset,
                        &[(x - span - 3, y - 22), (x + span + 11, y - 16)],
                        self.p,
                        self.light,
                    );
                }
            }
            Scene::Meadow => self.meadow(c, time, weather),
            Scene::Snow => self.walkers(c, time, true),
        }
        if self.light != Light::Day {
            for &(x, y) in &self.props.lamps {
                self.lantern(c, time, x, y);
            }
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

    fn walkers(&self, c: &mut Canvas, time: f64, skating: bool) {
        for (index, &(left, right, y)) in self.props.walks.iter().enumerate().rev() {
            let span = f64::from(right - left);
            let speed = if skating {
                12.0
            } else {
                5.3 + index as f64 * 0.7
            };
            let phase = (time * speed + self.offset + index as f64 * 19.0).rem_euclid(span * 2.0);
            let direction = if phase < span { 1 } else { -1 };
            let x = f64::from(left) + phase.min(span * 2.0 - phase);
            let gait = if skating {
                time * 6.9
            } else {
                time * 10.2 + index as f64
            };
            let y = y * SCALE
                + if skating {
                    (time.sin() * 4.0) as i32
                } else {
                    0
                };
            self.people[index % self.people.len()].paint(
                c,
                ((x * f64::from(SCALE)).round() as i32, y),
                direction,
                gait,
                self.p,
                skating,
            );
        }
    }

    fn lantern(&self, c: &mut Canvas, time: f64, x: i32, y: i32) {
        let glow = ((time * 3.3 + f64::from(x)).sin() + 1.0) * 34.0;
        for dy in -2..3 {
            for dx in -3..4 {
                c.shade_pixel(x * SCALE + dx, y * SCALE + dy, 0xffe5ad, 75 + glow as u32);
            }
        }
    }

    fn water(&self, c: &mut Canvas, time: f64, boat: bool) {
        let Some((x, y, rx, ry)) = self.props.water else {
            return;
        };
        let tint = mix(self.p.near, self.p.horizon, 138);
        let phase = time * if boat { 0.15 } else { 0.39 } + self.offset;
        let bob = (time * 2.7).sin().round() as i32;
        for i in 0..16 {
            let drift = i as f64 * 1.9 + time * 1.58;
            let row = y * SCALE + ((i * 7) % ry.max(1) - ry / 2) * SCALE;
            let px = (x - rx + 5) * SCALE
                + (((i * 19) % (rx * 2 - 8)) * SCALE)
                + (drift.sin() * 7.0) as i32;
            let length = 3 + ((drift.cos() + 1.0) * 8.0) as i32;
            c.pixel_rect(px, row, length, 1, tint);
        }
        let direction = if phase.cos() < 0.0 { -1 } else { 1 };
        let y = y * SCALE + bob;
        let x = x * SCALE + (phase.sin() * f64::from(rx * (SCALE - 1))) as i32;
        if boat {
            let hull = mix(0xaa7359, self.p.shadow, 111);
            c.pixel_ellipse(x, y + 3, 28, 2, tint);
            c.pixel_polygon(
                [
                    (x - 29, y - 5),
                    (x + 26, y - 5),
                    (x + 17, y + 3),
                    (x - 18, y + 3),
                ],
                hull,
            );
            c.pixel_rect(x - 26, y - 6, 50, 2, mix(hull, self.p.light, 118));
            c.pixel_rect(x + 13 * direction, y - 18, 2, 12, hull);
            c.pixel_rect(x + 13 * direction - 2, y - 19, 6, 8, hull);
            c.pixel_rect(x + 13 * direction - 1, y - 18, 4, 5, self.p.light);
            c.pixel_ellipse(
                x - 6 * direction,
                y - 15,
                7,
                6,
                mix(0x8d716b, self.p.sky, 85),
            );
            c.pixel_ellipse(
                x - 6 * direction,
                y - 21,
                4,
                4,
                mix(0xf0ba95, self.p.sky, 80),
            );
            c.pixel_rect(x - 6 * direction - 5, y - 25, 11, 3, hull);
        } else {
            let feather = mix(0xeab86d, self.p.horizon, 98);
            c.pixel_ellipse(x - 3 * direction, y + 2, 15, 2, tint);
            c.pixel_ellipse(x, y, 11, 4, mix(feather, self.p.shadow, 68));
            c.pixel_ellipse(x - 1, y - 2, 10, 3, feather);
            c.pixel_ellipse(x - 3 * direction, y - 3, 5, 2, self.p.light);
            c.pixel_ellipse(
                x + 7 * direction,
                y - 6,
                5,
                5,
                mix(feather, self.p.light, 121),
            );
            c.pixel_rect(x + 9 * direction, y - 8, 2, 2, self.p.shadow);
            c.pixel_rect(x + 13 * direction - 2, y - 6, 5, 2, 0xf2a270);
        }
    }

    fn meadow(&self, c: &mut Canvas, time: f64, weather: bool) {
        for (index, &(x, y)) in self.props.sheep.iter().enumerate() {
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
            c.pixel_ellipse(x, y + 1, 14, 2, self.p.shadow);
            c.pixel_rect(x - 8 + legs, y - 5, 3, 6, self.p.edge);
            c.pixel_rect(x + 5 - legs, y - 5, 3, 6, self.p.edge);
            c.pixel_ellipse(x, y - 8, 12, 7, mix(wool, self.p.edge, 59));
            for tuft in -2i32..=2 {
                c.pixel_ellipse(x + tuft * 4, y - 10 + tuft.abs(), 5, 5, wool);
                c.pixel_rect(x + tuft * 4, y - 13 + tuft.abs(), 3, 1, self.p.light);
            }
            let face = mix(self.p.edge, self.p.shadow, 123);
            let head_y = head_y - 4;
            c.pixel_ellipse(x + 10 * facing, head_y, 5, 4, face);
            c.pixel_rect(x + 8 * facing, head_y - 3, 5, 2, face);
            c.pixel_rect(x + 11 * facing, head_y - 2, 1, 1, self.p.light);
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
            let x = 8 + grain.x as i32 % (WIDTH - 12);
            let y = HEIGHT - 33 + grain.y as i32 % 43;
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
        let Some((x, y)) = self.props.mill else {
            return;
        };
        let x = x * SCALE;
        let y = y * SCALE;
        let metal = mix(self.p.edge, self.p.light, 104);
        let angle = time * 0.95 + 0.28;
        for i in 0..4 {
            let axis = angle + f64::from(i) * TAU / 4.0;
            let (sine, cosine) = axis.sin_cos();
            for radius in 3..(13 * SCALE) {
                for feather in -1..=1 + i32::from(radius > 6 * SCALE) * 5 {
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
                    let y = HEIGHT / 2 + (particle.y * 0.44) as i32 + sway;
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
                    let y = HEIGHT * 5 / 8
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
