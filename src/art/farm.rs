use super::{
    Canvas, SCALE, grain, lighting, mix,
    scenes::{Palette, Point},
    solid::{Oblique, surface},
};

const MILL: Point = (105, 37);
pub(super) const MILL_FOOT: Point = (105, 54);

#[derive(Clone, Copy)]
enum Crop {
    Lavender,
    Pumpkin,
    Cabbage,
    Strawberry,
}

pub(super) fn garden(c: &mut Canvas, p: Palette) {
    for (at, length, count, pitch, crop) in [
        ((143, 18), 54, 4, 11, Crop::Lavender),
        ((207, 23), 38, 4, 9, Crop::Pumpkin),
        ((65, 99), 62, 5, 8, Crop::Cabbage),
        ((135, 99), 45, 3, 9, Crop::Strawberry),
    ] {
        field_soil(c, at, length, (count - 1) * pitch, p);
        for row in 0..count {
            let stagger = [3, 1, 0, 2, 6][row as usize];
            let start = (at.0 + stagger, at.1 + row * pitch);
            bed(c, start, length - stagger * 2, crop, p);
        }
    }
}

fn field_soil(c: &mut Canvas, (x, y): Point, length: i32, depth: i32, p: Palette) {
    let (x, top, width, depth) = (
        x * SCALE,
        y * SCALE - 10,
        length * SCALE,
        depth * SCALE + 21,
    );
    let soil = p.tone(0x876344);
    let gravel = p.tone(0xb69a65);
    for v in 0..depth {
        for u in 0..width {
            let edge = u.min(width - u).min(v.min(depth - v));
            let crop = (u - width / 2).abs() * 12 / width;
            let ground = lighting::field(x + u, top + v, 14);
            let margin = edge - crop + (ground - 135) / 31;
            if margin > 0 {
                let material = mix(soil, gravel, (ground as u32 / 27) * 13);
                c.shade_pixel(x + u, top + v, material, (margin * 18).min(132) as u32);
            }
        }
    }
}

fn bed(c: &mut Canvas, (left, y): Point, length: i32, kind: Crop, p: Palette) {
    let width = length * SCALE;
    let left = left * SCALE;
    let y = y * SCALE;
    let soil = p.tone(0x9f6b48);
    let warm = p.tone(0xd1a36c);
    let dark = p.tone(0x684132);
    let bend = |x| {
        y + (x - width / 2) * (x - width / 2) * 14 / (width * width)
            + (lighting::field(left + x, y, 30) - 125) / 48
    };

    // Rounded mounds show their lighter crowns above the darker field soil.
    for x in 0..width {
        let g = grain(left + x, y);
        let radius = ((x.min(width - x) + 3) / 2).clamp(1, 8) + (g % 3) as i32;
        let center = bend(x);
        for dy in -radius..=radius + 3 {
            let detail = grain(left + x, center + dy);
            if dy <= -radius + (detail % 3) as i32 || dy > radius {
                c.shade_pixel(left + x, center + dy, dark, if dy > 0 { 74 } else { 42 });
                continue;
            }
            let ramp = (210 - (dy + radius) * 245 / (radius * 2)).clamp(-104, 210);
            let crumb = lighting::field(left + x, center + dy, 4) as u32;
            let dirt = if ramp >= 0 {
                mix(soil, warm, ramp as u32 / 2)
            } else {
                mix(soil, dark, (-ramp) as u32 * 2)
            };
            let dirt = mix(
                dirt,
                if detail.is_multiple_of(11) {
                    warm
                } else {
                    dark
                },
                crumb / 7,
            );
            c.pixel_rect(left + x, center + dy, 1, 1, dirt);
        }
    }
    let separation = match kind {
        Crop::Lavender => 14,
        Crop::Pumpkin => 22,
        Crop::Cabbage => 16,
        Crop::Strawberry => 15,
    };
    for x in (12..width - 9).step_by(separation) {
        let g = grain(left + x, y);
        if g % 19 < 2 {
            continue;
        }
        let x = x + (g % 5) as i32 - 2;
        plant(c, (left + x, bend(x) + (g % 3) as i32), kind, p, g);
    }
}

fn plant(c: &mut Canvas, (x, y): Point, kind: Crop, p: Palette, grain: u32) {
    let deep = p.tone(0x354633);
    let green = p.tone(0x627b42);
    let young = mix(green, p.tone(0xb1b164), grain % 70 + 50);
    let spread = 5 + (grain % 3) as i32;
    lighting::contact(c, (x + 3, y + 2), (spread + 3, 4), p.tone(0x614433));
    for (dx, dy, r) in [(-4, -1, spread - 2), (3, 1, spread - 1), (0, -4, spread)] {
        c.pixel_ellipse(x + dx, y + dy, r, r / 2, deep);
        c.pixel_ellipse(x + dx - 1, y + dy - 1, r - 1, r / 2, green);
        c.pixel_rect(x + dx - 3, y + dy - 2, 3, 1, young);
    }

    match kind {
        Crop::Lavender => {
            for (dx, lean, height) in [(-4, -2, 9), (0, 0, 14), (4, 2, 11)] {
                let top = y - height + ((grain >> (dx + 4)) % 4) as i32;
                c.stroke(x + dx, y - 1, x + dx + lean, top + 2, 2, young);
                let bloom = p.tone([0x896488, 0xac81ae, 0xc298bf][((grain >> 9) % 3) as usize]);
                c.pixel_ellipse(x + dx + lean, top, 2, 4, p.tone(0x664b79));
                c.pixel_rect(x + dx + lean - 1, top - 3, 2, 4, bloom);
                c.pixel_rect(x + dx + lean - 1, top - 3, 1, 2, mix(bloom, p.light, 88));
            }
        }
        Crop::Pumpkin => {
            let x = x + (grain % 5) as i32 - 1;
            let shell = p.tone([0xe69d45, 0xd37d39, 0xe8ae61][(grain % 3) as usize]);
            let rim = p.tone(0x884c31);
            let r = 4 + (grain / 7 % 3) as i32;
            c.pixel_ellipse(x, y - 2, r + 1, r, rim);
            c.pixel_ellipse(x - 1, y - 3, r, r - 1, shell);
            c.pixel_ellipse(x - 2, y - 4, r / 2, r - 2, mix(shell, p.light, 83));
            c.pixel_rect(x, y - r - 2, 2, 4, deep);
            c.pixel_rect(x - r + 1, y - r, 2, 1, mix(shell, p.light, 143));
        }
        Crop::Cabbage => {
            c.pixel_ellipse(x, y - 4, spread - 1, 4, mix(deep, young, 101));
            c.pixel_ellipse(x - 2, y - 6, 4, 3, young);
            c.pixel_ellipse(x - 1, y - 7, 2, 2, mix(young, p.tone(0xd4c881), 109));
            c.pixel_rect(x + 1, y - 5, 4, 1, deep);
        }
        Crop::Strawberry => {
            for (dx, dy) in [(-4, -2), (2, 0), (5, -3)] {
                let fruit = p.tone(0xb85249);
                c.pixel_ellipse(x + dx, y + dy, 2, 2, fruit);
                c.pixel_rect(x + dx - 1, y + dy - 1, 1, 1, mix(fruit, p.light, 124));
            }
        }
    }
}

pub(super) fn lean_to(c: &mut Canvas, p: Palette) {
    let view = Oblique {
        at: (24, 42),
        depth: 13,
    };
    let at = |x, y, z| view.point(x, y, z);
    let oak = p.tone(0x97714e);
    let dark = p.tone(0x503c34);
    lighting::shadow(c, (31, 54), (8, 4), 8, p.lighting, false);
    c.pixel_polygon(
        [at(0, 0, 5), at(14, 0, 10), at(14, 13, 0), at(0, 13, 0)],
        dark,
    );
    for x in (1..12).step_by(3) {
        for z in [1, 3] {
            let (px, py) = at(x, 10, z);
            c.pixel_rect(px, py, 3 * SCALE, 2 * SCALE, oak);
            c.pixel_ellipse(px + 8, py + 2, 3, 3, p.tone(0xc4a06f));
            c.pixel_rect(px + 8, py + 2, 1, 1, dark);
        }
    }
    for x in [1, 13] {
        let (ax, ay) = at(x, 13, if x < 5 { 5 } else { 10 });
        let (bx, by) = at(x, 13, 0);
        c.stroke(ax, ay, bx, by, 4, dark);
        c.stroke(ax, ay, bx, by, 2, oak);
    }
    let roof = [at(-1, -1, 5), at(15, -1, 10), at(15, 14, 10), at(-1, 14, 5)];
    let shingles = p.tone(0xa17652);
    surface(c, roof, [(0, 0), (48, 0), (48, 45), (0, 45)], |u, v| {
        let g = grain(u / 7, v / 6);
        let texture = mix(shingles, p.light, g % 62);
        mix(
            texture,
            dark,
            if v % 6 == 0 || (u + v / 6 % 2 * 3) % 7 == 0 {
                93
            } else {
                8
            },
        )
    });
    c.stroke(roof[3].0, roof[3].1, roof[2].0, roof[2].1, 3, oak);
}

pub(super) fn well(c: &mut Canvas, (x, y): Point, p: Palette) {
    let (x, y) = (x * SCALE, y * SCALE);
    let stone = p.tone(0xb3a286);
    let mortar = p.tone(0x6c6560);
    let wood = p.tone(0x8b6447);
    lighting::contact(c, (x + 3, y + 5), (22, 12), mortar);
    c.pixel_ellipse(x, y + 6, 21, 12, mortar);
    c.pixel_ellipse(x - 1, y + 4, 20, 11, stone);
    for dx in [-15i32, -6, 5, 14] {
        let edge = dx.abs() / 4;
        c.pixel_rect(x + dx, y + 8 - edge, 1, 7, mortar);
        c.pixel_rect(x + dx + 2, y + 11 - edge, 5, 1, mix(stone, p.light, 75));
    }
    c.pixel_ellipse(x, y - 2, 21, 11, mix(stone, p.light, 79));
    c.pixel_ellipse(x, y - 2, 15, 8, mortar);
    c.pixel_ellipse(x, y + 1, 13, 5, mix(p.water, p.shadow, 62));
    c.pixel_rect(x - 9, y + 1, 7, 1, mix(p.water, p.grass, 127));
    for dx in [-16, 15] {
        c.pixel_rect(x + dx, y - 24, 4, 27, wood);
        c.pixel_rect(x + dx, y - 24, 1, 27, mix(wood, p.light, 88));
    }
    c.pixel_rect(x - 16, y - 15, 35, 3, wood);
    c.pixel_rect(x, y - 14, 1, 15, p.tone(0xc5ab87));
    c.pixel_polygon(
        [
            (x - 22, y - 21),
            (x - 15, y - 35),
            (x + 16, y - 35),
            (x + 22, y - 21),
        ],
        wood,
    );
    c.pixel_polygon(
        [
            (x - 17, y - 24),
            (x - 13, y - 34),
            (x + 12, y - 34),
            (x + 15, y - 24),
        ],
        p.tone(0xb57957),
    );
    c.pixel_rect(x - 18, y - 25, 35, 1, p.tone(0xd69f76));
}

pub(super) fn mill(c: &mut Canvas, p: Palette) {
    let (x, y) = MILL;
    let (cx, top) = (x * SCALE, (y - 2) * SCALE);
    let (base, height) = (MILL_FOOT.1 * SCALE, 19 * SCALE);
    let stone = p.tone(0xd0ac83);
    let deep = p.tone(0x63494b);
    lighting::contact(c, (cx + 1, base), (29, 9), deep);
    for py in top..base {
        let rise = py - top;
        let radius = 21 + (rise * 6 / height);
        for dx in -radius..=radius {
            let curvature = (dx * dx * 8 / (radius * radius)) as u32;
            let row = rise - curvature as i32;
            let brick_x = dx + row.div_euclid(7).rem_euclid(2) * 4;
            let g = grain(brick_x.div_euclid(9), row.div_euclid(7));
            let shade = ((dx + radius) * 110 / radius) as u32;
            let base = mix(stone, deep, shade + (g % 3) * 10);
            let color = if row.rem_euclid(7) == 0 || brick_x.rem_euclid(9) == 0 {
                mix(base, deep, 72)
            } else if row.rem_euclid(7) == 1 {
                mix(base, p.light, 47)
            } else {
                base
            };
            c.pixel_rect(cx + dx, py, 1, 1, color);
        }
    }
    let roof = p.tone(0xa76049);
    let (top, eave) = ((y - 15) * SCALE, (y - 1) * SCALE);
    for py in top..=eave + 4 {
        let slope = (py - top).min(eave - top);
        let radius = 3 + slope * 26 / (eave - top);
        for dx in -radius..=radius {
            let sag = dx * dx * 5 / (radius * radius);
            if py + sag > eave + 4 {
                continue;
            }
            let shade = ((dx + radius) * 69 / radius) as u32;
            let row = (py + sag - top).rem_euclid(6);
            let tint = mix(roof, deep, shade + if row >= 4 { 49 } else { 0 });
            c.pixel_rect(cx + dx, py, 1, 1, tint);
        }
    }
    c.pixel_ellipse(cx - 1, top, 4, 2, p.tone(0xca9165));
    c.pixel_ellipse(cx - 6, base - 12, 7, 6, deep);
    c.pixel_rect(cx - 13, base - 12, 15, 12, deep);
    c.pixel_ellipse(cx - 7, base - 11, 5, 5, p.tone(0x8c5b42));
    c.pixel_rect(cx - 12, base - 11, 11, 11, p.tone(0x8c5b42));
    c.pixel_rect(cx - 10, base - 14, 2, 13, p.tone(0xc18b61));
    c.pixel_rect(cx - 3, base - 6, 2, 1, p.light);
    c.pixel_rect(cx + 9, base - 23, 8, 10, deep);
    c.pixel_rect(cx + 10, base - 22, 5, 6, p.window());
    c.pixel_rect(cx + 12, base - 22, 1, 6, deep);
}

pub(super) fn sails(c: &mut Canvas, p: Palette, t: f64, weather: bool) {
    let (x, y) = MILL;
    let (x, y) = ((x - 1) * SCALE, y * SCALE);
    let spin = t * if weather { 0.64 } else { 0.3 };
    let wood = p.tone(0x765140);
    let canvas = p.tone(0xe8cfa3);
    for i in 0..4 {
        let (sine, cosine) = (spin + f64::from(i) * std::f64::consts::FRAC_PI_2).sin_cos();
        let at = |radius, width| {
            (
                x + (cosine * radius - sine * width) as i32,
                y + ((sine * radius + cosine * width) * 0.85) as i32,
            )
        };
        let (tip_x, tip_y) = at(44.0, 0.0);
        c.stroke(x, y, tip_x, tip_y, 3, wood);
        let k = if i % 2 == 0 { 1.0 } else { 0.93 };
        c.pixel_polygon(
            [at(16.0, 0.0), at(43.0, 0.0), at(43.0, 10.0), at(19.0, 9.0)],
            wood,
        );
        c.pixel_polygon(
            [at(18.0, 1.0), at(42.0, 1.0), at(42.0, 8.0), at(20.0, 7.0)],
            mix(canvas, p.tone(0x9f7d65), ((1.0 - k) * 256.0) as u32),
        );
        for batten in [23.0, 30.0, 37.0] {
            let (ax, ay) = at(batten, 1.0);
            let (bx, by) = at(batten, 8.0);
            c.stroke(ax, ay, bx, by, 1, mix(wood, canvas, 128));
        }
    }
    c.pixel_ellipse(x, y, 5, 4, wood);
    c.pixel_ellipse(x - 1, y - 1, 2, 2, p.tone(0xe9ba86));
}
