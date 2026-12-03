// A moving, continuous light field shared by terrain, water and residents.
// Shade the composited daylight pixels once. Warm emitters and the clock
// are drawn afterwards so a cloud cannot dim a lantern or the time display.
use super::{Canvas, HEIGHT, Light, Moment, WIDTH, backdrop::pixel, grain};
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub(super) struct SkyLight {
    day: f32,
    dusk: f32,
    night: f32,
    cloud: f32,
    direction: f32,
}

fn smooth(x: f32) -> f32 {
    let a = x.clamp(0.0, 1.0);
    a * a * (3.0 - 2.0 * a)
}

impl SkyLight {
    pub fn new(mode: Light, moment: Moment, cloud: f32) -> Self {
        let (day, night) = match mode {
            Light::Day => (1.0, 0.0),
            Light::Dusk => (0.0, 0.0),
            Light::Night => (0.0, 1.0),
            Light::Local => {
                let hour = moment.hour as f32 + moment.minute as f32 / 60.0;
                let sun = (hour - 4.5).min(20.5 - hour);
                (smooth((sun - 1.5) / 1.5), 1.0 - smooth(sun / 1.5))
            }
        };
        Self {
            day,
            night,
            dusk: 1.0 - day - night,
            cloud,
            direction: if mode == Light::Local {
                let hour = moment.hour as f32 + moment.minute as f32 / 60.0;
                ((hour - 12.5) / 5.5).clamp(-1.0, 1.0)
            } else {
                0.8
            },
        }
    }

    pub fn lamps(self) -> f32 {
        (self.night + self.dusk * 0.77 + self.cloud * 0.24).min(1.0)
    }

    pub fn shadows(
        self,
        c: &mut Canvas,
        view: &super::backdrop::View,
        scene: super::Scene,
        life: &super::life::Frame,
    ) {
        let place = super::world::place(scene);
        for actor in life.people.iter().filter(|p| p.visible) {
            let (x, y) = super::world::point(actor.at);
            let reach = 7.0 + 9.0 * self.dusk;
            let mut dx = self.direction * reach;
            let mut dy = 3.0 + reach * 0.23;
            let mut strength = (1.0 - 0.8 * self.cloud) * (0.82 - 0.44 * self.night);
            // Close to a flame or street light, the shadow points away from
            // that source and turns continuously as the resident walks past.
            let mut best = 0.0;
            let mut direction = (dx, dy);
            let fire = place
                .fire
                .filter(|_| life.fuel > 0)
                .map(|at| (at, 0.35 + 0.65 * self.lamps()));
            for ((lx, ly), power) in place
                .windows
                .iter()
                .map(|&(u, v)| ((u, v + 18), self.lamps()))
                .chain(fire)
            {
                let (u, v) = ((x - lx) as f32, (y - ly) as f32);
                let distance = u.hypot(v * 1.45).max(1.0);
                let weight = power * smooth(1.0 - distance / 55.0);
                if weight > best {
                    best = weight;
                    direction = (16.0 * u / distance, 16.0 * v / distance);
                }
            }
            dx += (direction.0 - dx) * best;
            dy += (direction.1 - dy) * best;
            strength = strength.max(best);
            let length = (dx * dx + dy * dy).max(1.0);
            for v in -20..=20 {
                for u in -20..=20 {
                    let at = (x + u, y + v);
                    let (u, v) = (u as f32, v as f32);
                    let along = ((u * dx + v * dy) / length).clamp(0.0, 1.0);
                    let distance = (u - along * dx).hypot((v - along * dy) * 1.4);
                    let edge = (3.1 + along * 1.6 - distance).clamp(0.0, 1.0);
                    let cast = edge * strength * (1.0 - 0.45 * along);
                    let contact = (1.0 - u.hypot(v * 1.6) / 4.5).max(0.0);
                    let alpha = (cast * 103.0 + contact * 104.0) as u32;
                    if alpha > 0 && !view.occludes(at, y) && !view.is_water(at) {
                        c.blend(at, 0x202335, alpha);
                    }
                }
            }
        }
    }

    fn table(self) -> [[[u8; 256]; 3]; 32] {
        let mut table = [[[0u8; 256]; 3]; 32];
        for (level, channels) in table.iter_mut().enumerate() {
            let sun = level as f32 / 31.0;
            for (k, channel) in channels.iter_mut().enumerate() {
                let lerp = |a: [f32; 3], b: [f32; 3]| a[k] + (b[k] - a[k]) * sun;
                let direct = self.day * lerp([0.69, 0.77, 0.90], [1.17, 1.09, 0.98])
                    + self.dusk * lerp([0.47, 0.49, 0.71], [1.08, 0.75, 0.73])
                    + self.night * lerp([0.21, 0.30, 0.49], [0.48, 0.59, 0.81]);
                let overcast = self.day * [0.61, 0.70, 0.79][k]
                    + self.dusk * [0.47, 0.49, 0.63][k]
                    + self.night * [0.22, 0.32, 0.48][k];
                let gain = direct + (overcast - direct) * self.cloud * 0.87;
                let lift = (1.0 - self.day) * [7.0, 9.0, 20.0][k]
                    + (1.0 - sun) * [1.0, 3.0, 8.0][k]
                    + self.cloud * [2.0, 4.0, 8.0][k];
                for (v, out) in channel.iter_mut().enumerate() {
                    *out = (v as f32 * gain + lift).round() as u8;
                }
            }
        }
        table
    }

    pub fn paint(self, c: &mut Canvas, t: f64) {
        let lut = self.table();
        let field = clouds();
        let (x, y) = (
            (t * 3.2).rem_euclid(256.0) as f32,
            (t * 0.79).rem_euclid(256.0) as f32,
        );
        // Interpolate a coarse grid. The light changes smoothly across a
        // sprite without doing noise or trigonometry per display pixel.
        const STEP: usize = 4;
        const N: usize = WIDTH as usize / STEP + 1;
        let row = |v: f32| -> [i32; N] {
            std::array::from_fn(|i| {
                let u = (i * STEP) as f32;
                let broad = sample(field, u * 0.46 + v * 0.18 - x, v * 0.64 - y);
                let leaves = sample(
                    field,
                    u * 2.1 + v * 0.57 - (t * 1.6).sin() as f32 * 2.1,
                    v * 3.1 + (t * 1.25).cos() as f32,
                );
                (smooth((broad + 0.18 * (leaves - 0.5) - 0.27) * 2.35) * 31.0 * 256.0) as i32
            })
        };
        let mut top = row(0.0);
        for y in (0..HEIGHT as usize).step_by(STEP) {
            let bottom = row((y + STEP) as f32);
            for dy in 0..STEP {
                let start = (y + dy) * WIDTH as usize;
                let line = &mut c.pixels[start..start + WIDTH as usize];
                let at = |i: usize| top[i] + (bottom[i] - top[i]) * dy as i32 / STEP as i32;
                for (i, chunk) in line.as_chunks_mut::<STEP>().0.iter_mut().enumerate() {
                    let a = at(i);
                    let b = at(i + 1);
                    for (dx, p) in chunk.iter_mut().enumerate() {
                        let level = (a + (b - a) * dx as i32 / STEP as i32 + 128) >> 8;
                        let map = &lut[level as usize];
                        *p = (u32::from(map[0][(*p >> 16 & 255) as usize]) << 16)
                            | (u32::from(map[1][(*p >> 8 & 255) as usize]) << 8)
                            | u32::from(map[2][(*p & 255) as usize]);
                    }
                }
            }
            top = bottom;
        }
    }
}

// Periodic value noise. Wrap lattice neighbours too, so no seam crosses
// the scene when the wind carries the field through its origin.
fn clouds() -> &'static [f32] {
    static FIELD: OnceLock<Vec<f32>> = OnceLock::new();
    FIELD.get_or_init(|| {
        (0..256 * 256)
            .map(|i| {
                let (x, y) = (i % 256, i / 256);
                let mut total = 0.0;
                for (size, weight) in [(64, 0.52), (32, 0.26), (16, 0.13), (8, 0.06), (4, 0.03)] {
                    let value = |u: i32, v: i32| {
                        (grain(u % (256 / size) + size, v % (256 / size)) % 1024) as f32 / 1023.0
                    };
                    let (u, v) = (x / size, y / size);
                    let a = smooth((x % size) as f32 / size as f32);
                    let b = smooth((y % size) as f32 / size as f32);
                    total += weight
                        * ((1.0 - b) * ((1.0 - a) * value(u, v) + a * value(u + 1, v))
                            + b * ((1.0 - a) * value(u, v + 1) + a * value(u + 1, v + 1)));
                }
                total
            })
            .collect()
    })
}

fn sample(field: &[f32], x: f32, y: f32) -> f32 {
    let (u, v) = (x.floor() as i32, y.floor() as i32);
    let (a, b) = (x - u as f32, y - v as f32);
    let at = |x: i32, y: i32| field[((y & 255) * 256 + (x & 255)) as usize];
    (1.0 - b) * ((1.0 - a) * at(u, v) + a * at(u + 1, v))
        + b * ((1.0 - a) * at(u, v + 1) + a * at(u + 1, v + 1))
}

pub(super) fn spill(c: &mut Canvas, (x, y): (i32, i32), radius: i32, power: f32) {
    if power <= 0.0 {
        return;
    }
    for dy in -radius / 2..=radius / 2 {
        for dx in -radius..=radius {
            let d = (dx * dx + 4 * dy * dy) as f32 / (radius * radius) as f32;
            if d >= 1.0 {
                continue;
            }
            if let Some(i) = pixel((x + dx, y + dy)) {
                let gain = power * (1.0 - d).powi(3);
                let p = c.pixels[i];
                let add = |v: u32, amount: f32| (v + (gain * amount) as u32).min(255);
                c.pixels[i] = (add(p >> 16, 108.0) << 16)
                    | (add((p >> 8) & 255, 53.0) << 8)
                    | add(p & 255, 10.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadows_travel_across_still_ground_in_every_mode() {
        for light in Light::ALL {
            let sky = SkyLight::new(light, Moment::SAMPLE, 0.0);
            let render = |t| {
                let mut c = Canvas::new();
                c.pixels.fill(0x909090);
                sky.paint(&mut c, t);
                c.pixels
            };
            let a = render(0.0);
            let b = render(9.0);
            let brighter = a.iter().zip(&b).filter(|(x, y)| x < y).count();
            let darker = a.iter().zip(&b).filter(|(x, y)| x > y).count();
            assert!(brighter > a.len() / 8 && darker > a.len() / 8);
        }
    }

    #[test]
    fn local_light_crosses_hour_boundaries_gradually() {
        let sky = |minute: u16| {
            SkyLight::new(
                Light::Local,
                Moment {
                    hour: minute / 60,
                    minute: minute % 60,
                    ..Moment::SAMPLE
                },
                0.0,
            )
        };
        assert_eq!(sky(720).day, 1.0);
        assert_eq!(sky(0).night, 1.0);
        for m in 1..1440 {
            let (a, b) = (sky(m - 1), sky(m));
            assert!((a.day - b.day).abs() < 0.02 && (a.night - b.night).abs() < 0.02);
            assert!((a.lamps() - b.lamps()).abs() < 0.02);
        }
    }
}
