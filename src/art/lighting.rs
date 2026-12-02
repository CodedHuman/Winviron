use super::{Canvas, HEIGHT, Light, SCALE, WIDTH, grain, mix, raster};

/// Ground-plane direction toward the light and its rise per world unit.
pub(super) fn sun(light: Light) -> (f32, f32, f32) {
    match light {
        Light::Night => (0.79, -0.61, 0.95),
        Light::Dusk => (-0.87, -0.49, 0.55),
        _ => (-0.69, -0.72, 0.88),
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
    let (sun_x, sun_y, rise) = sun(light);
    let reach = height as f32 / rise * 0.68;
    let opacity = if light == Light::Night { 52.0 } else { 79.0 };
    let x = raster(x * SCALE);
    let y = raster(y * SCALE);
    let rx = raster(half_width * SCALE).max(1);
    let ry = raster(half_depth * SCALE).max(1);
    let dx = raster((-reach * sun_x * SCALE as f32).round() as i32);
    let dy = raster((-reach * sun_y * SCALE as f32).round() as i32);
    let shade = match light {
        Light::Night => 0x151c37,
        Light::Dusk => 0x292743,
        _ => 0x253c4a,
    };
    let sx = dx as f32 / rx as f32;
    let sy = dy as f32 / ry as f32;
    let length = (sx * sx + sy * sy).max(f32::EPSILON);
    let margin = 6;
    for py in (y + dy.min(0) - ry - margin).max(0)..(y + dy.max(0) + ry + margin).min(HEIGHT) {
        for px in (x + dx.min(0) - rx - margin).max(0)..(x + dx.max(0) + rx + margin).min(WIDTH) {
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
                let color = &mut c.pixels[(py * WIDTH + px) as usize];
                let distance = 256 - remaining;
                let rolloff = 65_536 + distance * 290;
                let energy =
                    (remaining * remaining * power + (grain(px, py) % 65_536) as i32) / rolloff;
                let r = (*color >> 16) & 255;
                let g = (*color >> 8) & 255;
                let b = *color & 255;
                let r = (r + energy as u32 * (160 + r) / 280).min(255);
                let g = (g + energy as u32 * (132 + g / 2) / 280).min(255);
                let b = (b + energy as u32 * (53 + b / 4) / 280).min(255);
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
