use super::{Canvas, HEIGHT, Light, SCALE, Scene, WIDTH, grain, mix, raster};

/// Shapes the light in the cached scene. Individual objects supply the cast shadows
/// and emissive surfaces, so the falloff here can stay broad and unobtrusive.
pub(super) fn grade(c: &mut Canvas, scene: Scene, light: Light) {
    let (focus_x, focus_y, cool, warm, strength) = match (scene, light) {
        (Scene::Town, Light::Dusk) => (285, 185, 0x1d2344, 0xffba80, 20),
        (Scene::Forest, _) => (334, 146, 0x0d2d36, 0xe1d498, 36),
        (Scene::Meadow, _) => (234, 120, 0x393740, 0xf9d698, 24),
        (Scene::Snow, _) => (360, 206, 0x222d55, 0xc6e3fb, 23),
        _ => (265, 139, 0x2b354c, 0xf3db97, 20),
    };
    let warmth = match light {
        Light::Night => strength / 6,
        Light::Dusk => strength / 2,
        _ => strength,
    };
    for (y, row) in c
        .pixels
        .as_chunks_mut::<{ WIDTH as usize }>()
        .0
        .iter_mut()
        .enumerate()
    {
        let dy = (y as i32 - focus_y) * 3 / 2;
        for (x, color) in row.iter_mut().enumerate() {
            let dx = x as i32 - focus_x;
            let radius = (dx * dx + dy * dy) / 1800;
            let shade = (radius - 27).clamp(0, 53) as u32;
            let key = warmth * (70 - radius).max(0) / 70;
            let light = if matches!(scene, Scene::Forest | Scene::Meadow) && light != Light::Night {
                let beam = x as i32 + y as i32 / 2;
                (field(beam, y as i32 / 3, 81) - 161).max(0) / 5
            } else {
                0
            };
            *color = mix(mix(*color, warm, (key + light) as u32), cool, shade);
        }
    }
}

/// A tapered projection of a footprint onto the ground. A light penumbra sits
/// outside the umbra, while blending a cool tone preserves the ground material.
pub(super) fn shadow(
    c: &mut Canvas,
    (x, y): (i32, i32),
    (half_width, half_depth): (i32, i32),
    height: i32,
    light: Light,
    rounded: bool,
) {
    let (reach, opacity) = match light {
        Light::Dusk => (height * 3 / 2, 119.0),
        Light::Night => (height / 2, 60.0),
        _ => (height, 104.0),
    };
    let x = raster(x * SCALE);
    let y = raster(y * SCALE);
    let rx = raster(half_width * SCALE).max(1);
    let ry = raster(half_depth * SCALE).max(1);
    let dx = raster(reach * SCALE);
    let dy = dx * 2 / 5;
    let shade = match light {
        Light::Night => 0x151c37,
        Light::Dusk => 0x292743,
        _ => 0x253c4a,
    };
    let sx = dx as f32 / rx as f32;
    let sy = dy as f32 / ry as f32;
    let length = (sx * sx + sy * sy).max(f32::EPSILON);
    let margin = 6;
    for py in (y - ry - margin).max(0)..(y + dy + ry + margin).min(HEIGHT) {
        for px in (x - rx - margin).max(0)..(x + dx + rx + margin).min(WIDTH) {
            let u = (px - x) as f32 / rx as f32;
            let v = (py - y) as f32 / ry as f32;
            let t = ((u * sx + v * sy) / length).clamp(0.0, 1.0);
            let a = (u - sx * t).abs();
            let b = (v - sy * t).abs();
            let distance = if rounded {
                a.hypot(b)
            } else {
                a.max(b * 0.92 + a * 0.08)
            };
            let feather = 0.30 + t * 0.34;
            let cover = ((1.17 - distance) / feather).clamp(0.0, 1.0);
            if cover > 0.0 {
                let strength = (opacity * cover * (1.0 - t * 0.68)).round() as u32;
                let pixel = &mut c.pixels[(py * WIDTH + px) as usize];
                *pixel = mix(*pixel, shade, strength);
            }
        }
    }
}

/// A small contact shadow for moving sprites, blended over the material underfoot.
pub(super) fn contact(c: &mut Canvas, (x, y): (i32, i32), (rx, ry): (i32, i32), shade: u32) {
    let (x, y, rx, ry) = (raster(x), raster(y), raster(rx).max(1), raster(ry).max(1));
    for py in (y - ry).max(0)..(y + ry + 1).min(HEIGHT) {
        for px in (x - rx).max(0)..(x + rx + 1).min(WIDTH) {
            let (dx, dy) = (px - x, py - y);
            let weight = 140 - (dx * dx * 105 / (rx * rx) + dy * dy * 105 / (ry * ry));
            if weight > 0 {
                let to = &mut c.pixels[(py * WIDTH + px) as usize];
                *to = mix(*to, shade, weight as u32);
            }
        }
    }
}

/// A pool of bounced light. Warm channels are added to the existing material
/// so cobble, water and wood retain their own hue and texture in the light.
pub(super) fn pool(
    c: &mut Canvas,
    (x, y): (i32, i32),
    (rx, ry): (i32, i32),
    strength: i32,
    light: Light,
) {
    if light == Light::Day {
        return;
    }
    let power = if light == Light::Night {
        strength
    } else {
        strength * 4 / 5
    };
    let (x, y, rx, ry) = (
        raster(x * SCALE),
        raster(y * SCALE),
        raster(rx * SCALE),
        raster(ry * SCALE),
    );
    for py in (y - ry).max(0)..(y + ry).min(HEIGHT) {
        for px in (x - rx).max(0)..(x + rx).min(WIDTH) {
            let dx = px - x;
            let dy = py - y;
            let remaining = 256 - dx * dx * 256 / (rx * rx) - dy * dy * 256 / (ry * ry);
            if remaining > 0 {
                let gain = (remaining * remaining * power + (grain(px, py) % 65536) as i32) / 65536;
                let color = &mut c.pixels[(py * WIDTH + px) as usize];
                let r = (((*color >> 16) & 255) + gain as u32).min(255);
                let g = (((*color >> 8) & 255) + (gain * 13 / 23) as u32).min(255);
                let b = ((*color & 255) + (gain / 5) as u32).min(255);
                *color = (r << 16) | (g << 8) | b;
            }
        }
    }
}

/// Coherent, integer-valued noise for the broad shapes within a material.
pub(super) fn field(x: i32, y: i32, spacing: i32) -> i32 {
    let (ix, iy) = (x.div_euclid(spacing), y.div_euclid(spacing));
    let (fx, fy) = (x.rem_euclid(spacing), y.rem_euclid(spacing));
    let value = |dx, dy| (grain(ix + dx, iy + dy) & 255) as i32;
    let blend = |a: i32, b: i32, t| a + (b - a) * t / spacing;
    blend(
        blend(value(0, 0), value(1, 0), fx),
        blend(value(0, 1), value(1, 1), fx),
        fy,
    )
}
