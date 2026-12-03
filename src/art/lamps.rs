use std::sync::OnceLock;

use super::{
    Canvas, Color, Scene, WIDTH,
    backdrop::{View, pixel},
    life::{Frame, HZ},
    lighting::SkyLight,
    mix, objects,
    world::{self, Point, point},
};

#[derive(Clone, Copy)]
struct Lamp {
    at: Point,
    foot: Point,
    radius: i32,
    color: Color,
    power: f32,
    owner: Option<usize>,
    core: bool,
}

#[derive(Default)]
pub(super) struct Lights {
    lamps: Vec<Lamp>,
}

impl Lights {
    pub fn update(&mut self, view: &View, sky: SkyLight, scene: Scene, frame: &Frame, t: f64) {
        self.lamps.clear();
        let place = world::place(scene);
        let ambient = sky.lamps();
        for &(x, y) in place.windows {
            if ambient <= 0.0 {
                break;
            }
            let at = (x, y);
            // Project the light from the glass to its wall or post foot.
            let ground = view.footline(at).clamp(y + 7, y + 27);
            self.lamps.push(Lamp {
                at,
                foot: (x, ground),
                radius: 41,
                color: 0xffc474,
                power: ambient * flicker(at, t, 0.06),
                owner: None,
                core: true,
            });
        }
        for station in objects::stations(scene) {
            let fuel = frame.objects.lanterns[station.bed];
            if fuel == 0 {
                continue;
            }
            let (x, y) = station.facing;
            let at = (x, y - 14);
            self.lamps.push(Lamp {
                at,
                foot: station.facing,
                radius: 60,
                color: 0xffb868,
                power: flicker(at, t, 0.10)
                    * (0.32 + 0.98 * ambient)
                    * (f32::from(fuel) / (5 * HZ) as f32).min(1.0),
                owner: None,
                core: true,
            });
        }
        if let Some((x, y)) = place.fire
            && frame.fuel > 0
        {
            let at = (x, y - 6);
            self.lamps.push(Lamp {
                at,
                foot: (x, y),
                radius: 48 + i32::from(frame.fuel) * 4,
                color: 0xffa24c,
                power: flicker(at, t, 0.22) * (0.42 + ambient * 1.06),
                owner: None,
                core: true,
            });
        }
        let open = frame
            .door
            .max(if scene == Scene::Forest && frame.sheltered {
                0.36
            } else {
                0.0
            });
        if open > 0.0 {
            let (x, y) = place.shelter;
            self.lamps.push(Lamp {
                at: (x, y - 10),
                foot: (x, y),
                radius: 36,
                color: 0xfab161,
                power: open * (0.15 + ambient * 0.85),
                owner: None,
                core: false,
            });
        }
        for (id, actor) in frame.people.into_iter().enumerate() {
            let at = objects::carried_light(actor);
            let foot = point(actor.at);
            if actor.visible && actor.lantern && !view.occludes(at, foot.1) {
                self.lamps.push(Lamp {
                    at,
                    foot,
                    radius: 43,
                    color: 0xffb566,
                    power: flicker(at, t, 0.09) * (0.30 + ambient * 0.83),
                    owner: Some(id),
                    core: true,
                });
            }
        }
    }

    pub fn direction(&self, at: Point) -> Option<(f32, f32, f32)> {
        self.lamps
            .iter()
            .filter_map(|lamp| {
                let dx = (at.0 - lamp.foot.0) as f32;
                let dy = (at.1 - lamp.foot.1) as f32;
                let distance = dx.hypot(dy * 1.6);
                let power = (1.0 - distance / lamp.radius as f32).max(0.0).powi(2) * lamp.power;
                (distance > 4.0 && power > 0.0)
                    .then(|| (dx / distance, dy / distance, power.min(1.0)))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2))
    }

    pub fn paint(&self, c: &mut Canvas, view: &View, frame: &Frame, t: f64) {
        let field = polar_field();
        for lamp in &self.lamps {
            let (u, v) = lamp.foot;
            let radius = lamp.radius;
            // A small angular shadow map prevents light from crossing a raised
            // wall or bank. Each ray searches outward from the emitter.
            let mut rays = [radius as f32; 128];
            for (i, ray) in rays.iter_mut().enumerate() {
                let angle = i as f32 * std::f32::consts::TAU / 128.0;
                let (dy, dx) = angle.sin_cos();
                for d in (8..radius).step_by(2) {
                    let at = (
                        u + (dx * d as f32).round() as i32,
                        v + (dy * d as f32 / 1.6).round() as i32,
                    );
                    if view.blocks_light(at) {
                        *ray = d as f32;
                        break;
                    }
                }
            }
            let mut bodies = [None; world::CAST];
            for (id, actor) in frame.people.iter().enumerate() {
                let (x, y) = point(actor.at);
                let x = (x - u) as f32;
                let y = (y - v) as f32 * 1.6;
                let length = x.hypot(y);
                if actor.visible && lamp.owner != Some(id) && length > 3.0 && length < radius as f32
                {
                    bodies[id] = Some((x / length, y / length, length));
                }
            }
            for dy in -radius * 5 / 8..=radius * 5 / 8 {
                for dx in -radius..=radius {
                    let at = (u + dx, v + dy);
                    let Some(i) = pixel(at) else { continue };
                    let (x, y) = (dx as f32, dy as f32 * 1.6);
                    let (distance, angle) = field[((dy + 40) * 129 + dx + 64) as usize];
                    if distance >= radius as f32 {
                        continue;
                    }
                    let ray = angle as usize;
                    let closest = rays[ray] + (rays[(ray + 1) % 128] - rays[ray]) * angle.fract();
                    let visibility = visibility(distance, closest);
                    let mut gain =
                        (1.0 - distance / radius as f32).powi(2) * visibility * lamp.power;
                    for (a, b, length) in bodies.iter().flatten().copied() {
                        let forward = x * a + y * b - length;
                        let lateral = (x * b - y * a).abs();
                        if forward > 4.0 && lateral < 5.0 + forward * 0.14 {
                            gain *= 1.0 - 0.85 * (1.0 - lateral / (5.0 + forward * 0.14));
                        }
                    }
                    if view.is_water(at) {
                        let glimmer = (t * 4.3 - f64::from(dy) * 1.1 + f64::from(dx) * 0.27)
                            .sin()
                            .max(0.0);
                        gain *= 0.32 + glimmer as f32 * 0.57;
                    }
                    // Retain relief and texture on the receiving material.
                    let (r, g, b) = view.source_rgb(i);
                    let material = (r * 2 + g * 5 + b) as f32 / (255.0 * 8.0);
                    add(
                        &mut c.pixels[i],
                        lamp.color,
                        gain * (0.48 + material * 0.49),
                    );
                }
            }
            // The emissive surface has its own bright core. The surrounding
            // pixels only pick up the light calculated above.
            if !lamp.core {
                continue;
            }
            for dy in -2i32..=2 {
                for dx in -3i32..=3 {
                    if let Some(i) = pixel((lamp.at.0 + dx, lamp.at.1 + dy)) {
                        let (x, y) = (i as i32 % WIDTH, i as i32 / WIDTH);
                        let (r, g, b) = view.source_rgb(i);
                        let bright = r > 135 && r > g + 11 && g > b + 14;
                        if bright
                            || (dx.abs() <= 1
                                && dy.abs() <= 1
                                && (lamp.owner.is_some() || lamp.radius >= 48))
                        {
                            c.pixels[i] = mix(
                                c.pixels[i],
                                lamp.color,
                                (185.0 * lamp.power).min(244.0) as u32,
                            );
                            c.blend((x, y), 0xfff1bc, (47.0 * lamp.power).min(85.0) as u32);
                        }
                    }
                }
            }
        }
    }
}

// Shared between preview and wallpaper. The light centres move, so cache
// the geometry of the local offsets once, independent of scene or emitter.
fn polar_field() -> &'static [(f32, f32)] {
    static FIELD: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    FIELD.get_or_init(|| {
        (-40..=40)
            .flat_map(|dy| {
                (-64..=64).map(move |dx| {
                    let (x, y) = (dx as f32, dy as f32 * 1.6);
                    let angle = (y.atan2(x) * (128.0 / std::f32::consts::TAU))
                        .rem_euclid(128.0)
                        .min(127.999);
                    (x.hypot(y), angle)
                })
            })
            .collect()
    })
}

fn visibility(distance: f32, obstacle: f32) -> f32 {
    (1.0 - (distance - obstacle).max(0.0) / 7.0).clamp(0.07, 1.0)
}

fn flicker((x, y): Point, t: f64, strength: f32) -> f32 {
    let phase = f64::from(x * 7 + y * 13) * 0.023;
    1.0 + strength * ((t * 5.6 + phase).sin() as f32 * 0.67 + (t * 9.1 - phase).sin() as f32 * 0.33)
}

fn add(pixel: &mut Color, color: Color, gain: f32) {
    let original = *pixel;
    let channel = |shift: usize| {
        let v = (original >> shift) & 255;
        let light = ((color >> shift) & 255) as f32 / 255.0;
        // Soft shoulder retains texture in bright pools of light.
        v + ((255 - v) as f32 * light * gain.min(0.86) * [0.34, 0.79, 1.0][shift / 8]) as u32
    };
    *pixel = (channel(16) << 16) | (channel(8) << 8) | channel(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_blocks_a_lamp_without_dimming_the_near_side() {
        let scene = Scene::Town;
        let mut view = View::default();
        let mut lit = Canvas::new();
        view.prepare(scene, &mut lit);
        let frame = super::super::life::Life::default().sample(
            scene,
            super::super::Light::Night,
            false,
            0.0,
        );
        let lights = Lights {
            lamps: vec![Lamp {
                at: (310, 187),
                foot: (310, 200),
                radius: 60,
                color: 0xffbc6a,
                power: 1.4,
                owner: None,
                core: false,
            }],
        };
        let near = pixel((319, 200)).unwrap();
        let far = pixel((340, 200)).unwrap();
        lit.pixels.fill(0x171b24);
        lights.paint(&mut lit, &view, &frame, 0.0);
        let before = (lit.pixels[near], lit.pixels[far]);
        view.register_prop((326, 218), 4, 24);
        lit.pixels.fill(0x171b24);
        lights.paint(&mut lit, &view, &frame, 0.0);
        assert_eq!(lit.pixels[near], before.0);
        assert!(lit.pixels[far] < before.1);
    }
}
