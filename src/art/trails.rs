use super::{
    Canvas, Color, HEIGHT, SCALE, WIDTH, grain,
    lighting::field,
    mix, raster,
    scenes::{Palette, Point},
};

#[derive(Clone, Copy)]
pub(super) enum Bed {
    Cobble,
    Woodland,
    Farm,
    Snow,
}

/// Paint material into the existing terrain. The closest segment sets the wear
/// across a trail, and all branches share one surface at a junction.
pub(super) fn paths(c: &mut Canvas, routes: &[(&[Point], i32)], p: Palette, bed: Bed) {
    let mut surface = vec![(f32::NEG_INFINITY, 0.0); c.pixels.len()];
    for &(nodes, radius) in routes {
        let radius = (radius * SCALE) as f32 * 5.0 / 6.0;
        let margin = radius.ceil() as i32 + 9;
        for pair in rounded_route(nodes).windows(2) {
            let &[(x, y), (a, b)] = pair else {
                unreachable!()
            };
            let (dx, dy) = ((a - x) as f32, (b - y) as f32);
            let length_squared = dx * dx + dy * dy;
            if length_squared == 0.0 {
                continue;
            }
            for py in (y.min(b) - margin).max(0)..(y.max(b) + margin).min(HEIGHT) {
                for px in (x.min(a) - margin).max(0)..(x.max(a) + margin).min(WIDTH) {
                    let (u, v) = ((px - x) as f32, (py - y) as f32);
                    let t = ((u * dx + v * dy) / length_squared).clamp(0.0, 1.0);
                    let distance = (u - t * dx).hypot(v - t * dy);
                    let strength = radius - distance;
                    let cell = &mut surface[(py * WIDTH + px) as usize];
                    if strength > cell.0 {
                        *cell = (strength, distance / radius);
                    }
                }
            }
        }
    }

    for (i, ((edge, offset), pixel)) in surface.into_iter().zip(&mut c.pixels).enumerate() {
        if edge < -8.0 {
            continue;
        }
        let x = i as i32 % WIDTH;
        let y = i as i32 / WIDTH;
        let roughness =
            (field(x, y, 14) - 128) as f32 / 36.0 + (field(x + 84, y - 210, 4) - 128) as f32 / 66.0;
        let depth = edge + roughness;
        let variation = field(x + 150, y, 9);
        let color = match bed {
            Bed::Cobble => cobble(x, y, p),
            Bed::Woodland => {
                let earth = mix(p.path, p.tone(0x8c694b), 113);
                mix(earth, p.ground, quantize(variation) / 2)
            }
            Bed::Farm => {
                // Two wheel ruts with a thin strip of grass through the middle.
                let worn = (1.0 - (offset - 0.43).abs() * 2.1).clamp(0.0, 1.0);
                let earth = mix(p.path, p.tone(0xa48455), quantize(variation));
                mix(*pixel, earth, (72.0 + 180.0 * worn) as u32)
            }
            Bed::Snow => {
                let packed = mix(p.path, p.shadow, 121);
                let snow = mix(p.ground, p.grass, 111);
                mix(
                    packed,
                    snow,
                    quantize(variation) / 2 + (offset.clamp(0.0, 1.0) * 81.0) as u32,
                )
            }
        };
        let g = grain(x, y);
        let feather = ((depth + 2.0) * 58.0).clamp(0.0, 256.0) as u32;
        if feather == 0 {
            continue;
        }
        let shoulder = (-2.0..3.0).contains(&depth);
        let detail = if shoulder && !matches!(bed, Bed::Cobble) && variation < 112 && g % 19 < 3 {
            if matches!(bed, Bed::Snow) {
                mix(*pixel, p.grass, 155)
            } else {
                mix(*pixel, p.leaf, 164)
            }
        } else if depth > 0.0 && g.is_multiple_of(23) && !matches!(bed, Bed::Cobble) {
            mix(color, if g & 32 == 0 { p.light } else { p.shadow }, 91)
        } else {
            color
        };
        *pixel = mix(*pixel, detail, feather);
    }
}

fn quantize(value: i32) -> u32 {
    (value as u32 / 24) * 20
}

pub(super) fn cobble(x: i32, y: i32, p: Palette) -> Color {
    let row = y.div_euclid(5);
    let yy = y.rem_euclid(5);
    let shift = row * 4 + (grain(19, row) % 4) as i32;
    let col = (x - shift).div_euclid(9);
    let seam = (grain(col, row + 10) % 2) as i32;
    let xx = (x - shift).rem_euclid(9);
    let chip = grain(col, row) % 6;
    let mortar = mix(p.path, p.shadow, 98);
    let stone = mix(
        p.path,
        p.tone([0xbb9a80, 0x9f8e86, 0xb8aa91, 0xb99379, 0x9d938e, 0xc0a892][chip as usize]),
        144,
    );
    if yy == 4 || xx == seam || (yy == 0 && (xx == seam + 1 || xx == 8)) {
        mortar
    } else if yy == 0 || xx == seam + 1 {
        mix(stone, p.light, 28)
    } else if yy == 3 {
        mix(stone, mortar, 41)
    } else {
        stone
    }
}

fn rounded_route(nodes: &[Point]) -> Vec<Point> {
    let world = |(x, y): Point| (raster(x * SCALE), raster(y * SCALE));
    let mut centers = Vec::with_capacity(nodes.len() * 4);
    centers.push(world(nodes[0]));
    for turn in nodes.windows(3) {
        let &[(ax, ay), (bx, by), (cx, cy)] = turn else {
            unreachable!()
        };
        let (bx, by) = world((bx, by));
        let approach = |point| {
            let (x, y) = world(point);
            let dx = x - bx;
            let dy = y - by;
            let distance = dx.abs().max(dy.abs()).max(1);
            let reach = (distance / 3).min(19);
            (bx + dx * reach / distance, by + dy * reach / distance)
        };
        let (ax, ay) = approach((ax, ay));
        let (cx, cy) = approach((cx, cy));
        for t in 0..=6 {
            let left = 6 - t;
            centers.push((
                (ax * left * left + 2 * bx * t * left + cx * t * t) / 36,
                (ay * left * left + 2 * by * t * left + cy * t * t) / 36,
            ));
        }
    }
    centers.push(world(nodes[nodes.len() - 1]));
    centers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{Light, Scene, scenes::palette};

    #[test]
    fn trail_junctions_share_the_same_surface() {
        let (horizontal, vertical) = ([(10, 60), (90, 60)], [(45, 35), (45, 80)]);
        let p = palette(Scene::Forest, Light::Day);
        let render = |routes: &[(&[Point], i32)]| {
            let mut canvas = Canvas {
                pixels: vec![p.ground; (WIDTH * HEIGHT) as usize],
            };
            paths(&mut canvas, routes, p, Bed::Woodland);
            canvas
        };
        let joined = render(&[(&horizontal, 3), (&vertical, 3)]);
        assert_eq!(
            joined.pixels,
            render(&[(&vertical, 3), (&horizontal, 3)]).pixels
        );
        assert_eq!(joined.pixels[0], p.ground);
        assert_ne!(joined.sample(45 * SCALE, 60 * SCALE), Some(p.ground));
    }
}
