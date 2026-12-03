// Water samples only the original surface. A displaced sample that lands on
// land falls back to the local colour, keeping piers and banks stationary.
use super::{
    Canvas, Scene, WIDTH,
    backdrop::{View, pixel},
    grain, mix, world,
};

#[derive(Default)]
pub(super) struct Water {
    cells: Vec<Cell>,
}

struct Cell {
    index: usize,
    waves: [u8; 3],
    reflection: u32,
}

fn phase(v: f32) -> u8 {
    (v * (256.0 / std::f32::consts::TAU)).round() as i32 as u8
}

impl Water {
    pub fn prepare(&mut self, scene: Scene, view: &View) {
        self.cells.clear();
        if scene == Scene::Snow {
            return;
        }
        for y in 0..super::HEIGHT {
            for x in 0..WIDTH {
                if !view.is_water((x, y)) {
                    continue;
                }
                let index = pixel((x, y)).unwrap();
                let (u, v) = (x as f32, y as f32);
                // The creeks run down and right. Short cross waves spread
                // from the falls across the much calmer forest pool.
                let along = match scene {
                    Scene::Forest => ((u - 435.0) * 0.55).hypot(v - 83.0),
                    Scene::Town => v + 0.37 * u,
                    _ => 0.57 * v + 0.72 * u,
                };
                let bend = (u * 0.09 + v * 0.035).sin() * 1.6 + (u * 0.023 - v * 0.14).cos();
                let waves = [
                    phase(along * 0.38 + bend),
                    phase(v * 0.79 - u * 0.115 + bend * 0.47),
                    phase(v * 1.76 + u * 0.31 + (v * 0.23 + u * 0.17).sin() * 1.9),
                ];
                // Pick up a broken reflection from the bank above the water.
                let mut reflection = 0x91cad5;
                for dy in (4..=60).step_by(4) {
                    let at = (x, y - dy);
                    if !view.is_water(at) {
                        if let Some(j) = pixel(at) {
                            reflection = mix(view.source(j), reflection, (dy * 3) as u32);
                        }
                        break;
                    }
                }
                self.cells.push(Cell {
                    index,
                    waves,
                    reflection,
                });
            }
        }
    }

    pub fn draw(&self, c: &mut Canvas, view: &View, scene: Scene, t: f64, storm: f32) {
        if self.cells.is_empty() {
            return;
        }
        let speed = if scene == Scene::Forest { 1.0 } else { 2.35 };
        let phase = |rate: f64| ((t * rate).rem_euclid(256.0)) as u8;
        let offsets = [phase(-44.0 * speed), phase(-71.0 * speed), phase(53.0)];
        let wave: [i32; 256] = std::array::from_fn(|i| {
            ((i as f32 * std::f32::consts::TAU / 256.0).sin() * 128.0).round() as i32
        });
        let rough = 1.0 + storm * 0.55;
        for cell in &self.cells {
            let i = cell.index;
            let (x, y) = (i as i32 % WIDTH, i as i32 / WIDTH);
            let [a, b, d] =
                std::array::from_fn(|k| wave[cell.waves[k].wrapping_add(offsets[k]) as usize]);
            let dx = ((a + d / 2) as f32 * rough / 96.0).round() as i32;
            let dy = ((b + a / 2) as f32 * rough / 78.0).round() as i32;
            let at = (x + dx, y + dy);
            let mut color = view.source(i);
            if view.is_water(at) {
                color = mix(color, view.source(pixel(at).unwrap()), 158);
            }
            let slope = a + b + d / 2;
            if slope > 0 {
                color = mix(color, cell.reflection, (slope / 4) as u32);
            } else {
                color = mix(color, 0x073651, (-slope / 4) as u32);
            }
            // Narrow crests catch light in short horizontal runs.
            let crest = slope - 193 - (grain(x / 4, y) % 51) as i32;
            if crest > 0 {
                color = mix(color, 0xc8f4ed, (crest * 2).min(184) as u32);
            }
            c.pixels[i] = color;
        }
        for &(_, (x, y), width) in world::place(scene).cascades {
            // Ripples at the plunge pool expand, break apart and fade.
            for ring in 0..4 {
                let age = (t * 0.42 + f64::from(ring) * 0.25).fract();
                let radius = width as f64 * (0.24 + age * 1.55);
                for dx in -(radius as i32)..=radius as i32 {
                    let dy = ((radius * radius - f64::from(dx * dx)).sqrt() * 0.38) as i32;
                    let at = (x + dx, y + dy);
                    if view.is_water(at) && grain(at.0 / 4, at.1) % 9 < 6 {
                        c.blend(at, 0xc9efed, ((1.0 - age) * 132.0) as u32);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_water_changes_the_surface_and_preserves_every_bank() {
        for scene in Scene::ALL {
            let mut view = View::default();
            let mut a = Canvas::new();
            view.prepare(scene, &mut a);
            let mut b = Canvas::new();
            b.pixels.copy_from_slice(&a.pixels);
            let mut water = Water::default();
            water.prepare(scene, &view);
            water.draw(&mut a, &view, scene, 2.0, 0.0);
            water.draw(&mut b, &view, scene, 2.5, 0.0);
            let mut changed = 0;
            for (i, (u, v)) in a.pixels.iter().zip(&b.pixels).enumerate() {
                if u != v {
                    assert!(view.is_water((i as i32 % WIDTH, i as i32 / WIDTH)));
                    changed += 1;
                }
            }
            if scene == Scene::Snow {
                assert_eq!(changed, 0);
            } else {
                assert!(
                    changed > water.cells.len() / 2 && changed > 500,
                    "{scene:?}: {changed}"
                );
            }
        }
    }
}
