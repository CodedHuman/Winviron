use super::{
    Canvas, Color, Light, SCALE, Scene, WORLD_HEIGHT as HEIGHT, WORLD_WIDTH as WIDTH,
    buildings::{FARM, LODGES, TOWN},
    grain, lighting, mix, props, raster,
    trails::{self, Bed, paths},
};

pub(super) type Point = (i32, i32);

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub ground: Color,
    pub grass: Color,
    pub leaf: Color,
    pub shadow: Color,
    pub path: Color,
    pub water: Color,
    pub light: Color,
    pub lighting: Light,
}

impl Palette {
    pub fn tone(self, color: Color) -> Color {
        match self.lighting {
            Light::Day | Light::Local => color,
            Light::Dusk => mix(color, 0x302451, 69),
            Light::Night => mix(color, 0x151c40, 165),
        }
    }

    pub fn window(self) -> Color {
        if self.lighting == Light::Day {
            0xb7c9cd
        } else {
            0xffdb94
        }
    }
}

pub(super) fn palette(scene: Scene, lighting: Light) -> Palette {
    let (ground, grass, leaf, shadow, path, water) = match scene {
        Scene::Town => (0x526a4a, 0x9a9a5e, 0x497954, 0x29484e, 0xb79a83, 0x2c6879),
        Scene::Forest => (0x3c604a, 0xa3ad6d, 0x42765b, 0x21434a, 0xb3a076, 0x326a65),
        Scene::Meadow => (0x748646, 0xc9b963, 0x688646, 0x455540, 0xd1ac72, 0x518c85),
        Scene::Snow => (0xb8d0de, 0xf4ece3, 0x416971, 0x678aa9, 0xadbdc9, 0x6b9cbc),
    };
    let base = Palette {
        ground,
        grass,
        leaf,
        shadow,
        path,
        water,
        lighting,
        light: 0xffdb9d,
    };
    Palette {
        ground: base.tone(ground),
        grass: base.tone(grass),
        leaf: base.tone(leaf),
        shadow: base.tone(shadow),
        path: base.tone(path),
        water: base.tone(water),
        ..base
    }
}

pub(super) const TOWN_LAMPS: [Point; 7] = [
    (10, 57),
    (55, 59),
    (92, 61),
    (134, 61),
    (152, 89),
    (193, 90),
    (231, 63),
];
pub(super) const FOREST_SPRING: Point = (155, 34);
pub(super) const TOWN_FOUNTAIN: Point = (107, 88);
pub(super) const TOWN_WALK: [Point; 11] = [
    (0, 58),
    (15, 58),
    (42, 56),
    (63, 57),
    (79, 65),
    (116, 65),
    (140, 68),
    (152, 79),
    (196, 79),
    (217, 77),
    (233, 64),
];
pub(super) const FOREST_WALK: [Point; 12] = [
    (10, 146),
    (16, 129),
    (23, 118),
    (39, 110),
    (61, 112),
    (77, 108),
    (94, 98),
    (96, 83),
    (94, 67),
    (81, 54),
    (63, 27),
    (51, -2),
];
pub(super) const FOREST_DOCKS: [(i32, i32, i32, i32); 2] = [(94, 63, 23, 8), (95, 94, 21, 7)];

pub(super) const FOREST_FIRE: Point = (47, 104);
pub(super) const FARM_MILL: Point = (105, 37);
pub(super) const SNOW_FIRE: Point = (91, 96);
pub(super) const CANAL: [i32; 7] = [172, 165, 173, 180, 173, 177, 186];

pub(super) fn canal_center(y: f64) -> f64 {
    let i = (y / 24.0).floor().clamp(0.0, 5.0) as usize;
    let t = ((y - (i * 24) as f64) / 24.0).clamp(0.0, 1.0);
    f64::from(CANAL[i]) + f64::from(CANAL[i + 1] - CANAL[i]) * t
}

pub(super) fn paint(c: &mut Canvas, scene: Scene, p: Palette) {
    ground(c, p, scene == Scene::Snow);
    match scene {
        Scene::Town => town(c, p),
        Scene::Forest => forest(c, p),
        Scene::Meadow => meadow(c, p),
        Scene::Snow => snow(c, p),
    }
}

fn ground(c: &mut Canvas, p: Palette, snow: bool) {
    for y in 0..HEIGHT * SCALE {
        for x in 0..WIDTH * SCALE {
            let broad = lighting::field(x, y, 91);
            let patch = lighting::field(x + 189, y - 63, 24);
            let form = (broad * 3 + patch) / 4;
            let slope = lighting::field(x + 5, y + 4, 91) - broad;
            let base = mix(
                p.ground,
                p.grass,
                ((form - 53).clamp(0, 158) / 13 * 12) as u32,
            );
            let color = if slope < -1 {
                mix(
                    base,
                    p.shadow,
                    (-slope * if snow { 7 } else { 5 }).min(86) as u32,
                )
            } else {
                mix(base, p.grass, (slope.max(0) * 5).min(53) as u32)
            };
            c.pixel_rect(x, y, 1, 1, color);
        }
    }
    for y in (1..HEIGHT * SCALE).step_by(4) {
        for x in (1..WIDTH * SCALE).step_by(5) {
            let g = grain(x, y);
            let x = x + (g % 5) as i32;
            let y = y + ((g >> 5) % 4) as i32;
            if let Some(color) = c.sample(x, y) {
                if snow {
                    if g.is_multiple_of(7) {
                        c.pixel_rect(x, y, 2 + (g % 6) as i32, 1, mix(color, p.grass, 70));
                        c.pixel_rect(x + 2, y + 1, 4, 1, mix(color, p.shadow, 31));
                    }
                } else if g.is_multiple_of(4) {
                    let shade = mix(color, p.shadow, 47 + g % 53);
                    let tip = mix(color, p.grass, 47 + g % 73);
                    c.pixel_rect(x, y, 4, 1, shade);
                    c.pixel_rect(x + 1, y - 2, 1, 2, tip);
                    c.pixel_rect(x + 3, y - 3, 1, 3, tip);
                    c.pixel_rect(x + 4, y - 2, 1, 1, shade);
                }
            }
        }
    }
}

fn plaza(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, p: Palette) {
    let (left, top) = (raster(x * SCALE), raster(y * SCALE));
    let (right, bottom) = (raster((x + w) * SCALE), raster((y + h) * SCALE));
    for py in top..bottom {
        for px in left..right {
            let side = (px - left).min(right - 1 - px);
            let end = (py - top).min(bottom - 1 - py);
            if side + end < 6 {
                continue;
            }
            let tile = trails::cobble(px, py, p);
            let color = if side.min(end) < 2 {
                mix(tile, p.shadow, 90)
            } else {
                tile
            };
            c.raster_rect(px, py, 1, 1, color);
        }
    }
}

fn tree(c: &mut Canvas, x: i32, y: i32, r: i32, p: Palette, pine: bool, snow: bool) {
    let bark = p.tone(0x564536);
    c.rect(x - 1, y - 4, 3, 7, bark);
    c.pixel_rect(x * SCALE - 2, y * SCALE - 6, 2, 14, p.tone(0x917056));
    let aspect = if pine { 110 } else { 77 };
    let radius = r * SCALE;
    let (cx, cy) = (x * SCALE, (y - r / 3) * SCALE);
    let direction = if grain(x, y) & 1 == 0 { 1 } else { -1 };
    let lobes: &[(i32, i32, i32, i32)] = if pine {
        &[
            (-31, 37, 46, -12),
            (37, 41, 42, -16),
            (1, 55, 41, -9),
            (-39, 12, 39, -1),
            (35, 8, 38, -2),
            (0, 18, 43, 5),
            (-21, -21, 36, 9),
            (16, -25, 34, 12),
            (-5, -51, 31, 17),
            (0, -73, 18, 15),
            (1, -91, 9, 5),
        ]
    } else {
        &[
            (-53, 8, 43, -5),
            (47, 11, 46, -10),
            (9, 50, 47, -3),
            (-39, 40, 41, 3),
            (41, 39, 37, -2),
            (-42, -44, 44, 8),
            (37, -44, 46, 4),
            (-13, -17, 51, 18),
            (19, 3, 47, 14),
        ]
    };
    let variation = (grain(x, y) % 5) as usize;
    let tone = if pine {
        [0x386755, 0x3a6b60, 0x416c59, 0x406e65, 0x47745b][variation]
    } else {
        [0x708846, 0x4c7e54, 0x548359, 0x65784a, 0x60834b][variation]
    };
    let deep = p.tone(0x203d41);
    let mid = p.tone(tone);
    let tip = p.tone(if pine { 0x9aa268 } else { 0xc7b76a });
    let snow_dark = p.tone(0x8caac5);
    let snow_lit = p.tone(0xf5eddf);
    for py in cy - radius * 5 / 4..cy + radius {
        for px in cx - radius..cx + radius {
            let u = (px - cx) * 100 / radius;
            let v = (py - cy) * aspect / radius;
            let coarse = lighting::field(px, py, 7);
            let fine = lighting::field(px + 390, py - 122, 3);
            let rough = (coarse - 128) / 9;
            let surface = lobes
                .iter()
                .filter_map(|&(ox, oy, rr, rise)| {
                    let dx = u - ox * direction;
                    let dy = v - oy;
                    let distance = (dx * dx + dy * dy) * 100 / (rr * rr);
                    (distance < 100 + rough).then_some((100 - distance + rise * 5, dx, dy))
                })
                .max_by_key(|&(height, _, _)| height);
            let Some((height, dx, dy)) = surface else {
                continue;
            };
            let light =
                height / 4 - dx / 2 - dy / 2 - u / 6 + (coarse - 128) / 5 + (fine - 128) / 8;
            let branch = pine && (px + py * 2 + coarse / 25).rem_euclid(13) < 3;
            let color = if snow && light > 14 && !branch {
                match light {
                    ..=24 => snow_dark,
                    25..=42 => mix(snow_dark, snow_lit, 104),
                    43..=59 => mix(snow_dark, snow_lit, 188),
                    _ => snow_lit,
                }
            } else {
                let light = light - if branch { 12 } else { 0 };
                match light {
                    ..=-10 => deep,
                    -9..=4 => mix(deep, mid, 95),
                    5..=20 => mix(deep, mid, 187),
                    21..=38 => mid,
                    39..=53 => mix(mid, tip, 80),
                    54..=69 => mix(mid, tip, 142),
                    _ => mix(mid, tip, 202),
                }
            };
            c.pixel_rect(px, py, 1, 1, color);
        }
    }
}

fn grove_shadows(c: &mut Canvas, trees: &[(i32, i32, i32)], p: Palette) {
    for &(x, y, r) in trees {
        lighting::shadow(c, (x, y), (r * 4 / 5, r / 2), r, p.lighting, true);
    }
}

fn flowers(c: &mut Canvas, area: (i32, i32, i32, i32), p: Palette, colors: &[Color], spread: u32) {
    let (x, y, w, h) = area;
    for row in y..y + h {
        for col in x..x + w {
            let g = grain(col, row);
            if !g.is_multiple_of(spread) || lighting::field(col + 73, row + 19, 11) < 111 {
                continue;
            }
            let stem = mix(p.leaf, p.shadow, 44);
            for (dx, dy) in [(0, 0), (-3, 2), (4, 2)] {
                if dx != 0 && (g >> (4 + dx)) & 1 == 0 {
                    continue;
                }
                let color = p.tone(colors[((g >> 8) as usize) % colors.len()]);
                let xx = col * SCALE + dx;
                let yy = row * SCALE + dy;
                c.pixel_rect(xx + 1, yy - 3, 1, 4, stem);
                c.pixel_rect(xx - 1, yy - 1, 3, 1, p.leaf);
                c.pixel_rect(xx, yy - 4, 3, 2, color);
            }
        }
    }
}

fn water(c: &mut Canvas, left: i32, right: i32, y: i32, p: Palette, ice: bool) {
    let ripple = grain(left / 2, y / 2);
    let bank = mix(p.ground, p.shadow, 156);
    let shoal = mix(p.water, p.tone(if ice { 0xb6d5e4 } else { 0x85a287 }), 139);
    let deep = mix(p.water, p.tone(if ice { 0x567da4 } else { 0x194c5b }), 152);
    let sky = p.tone(if ice { 0xc8dfec } else { 0x9ac5bc });
    for (edge, outward) in [(left, -1), (right - 1, 1)] {
        let rim = lighting::field(edge * 2, y, 10);
        for distance in 1..=5 + rim / 74 {
            let x = edge + outward * distance;
            if let Some(ground) = c.sample(x, y) {
                let amount = (161 - distance * 15 + rim / 9).clamp(0, 256) as u32;
                let material = if ice {
                    mix(p.ground, p.water, 72)
                } else {
                    bank
                };
                c.pixel_rect(x, y, 1, 1, mix(ground, material, amount));
            }
        }
    }
    let span = (right - left).max(1);
    let crest = (left + right) / 2 + (y - 202) / 7;
    for x in left..right {
        let margin = (x - left).min(right - x);
        let depth = lighting::field(x + 89, y / 2, if ice { 32 } else { 16 });
        let shelf = (margin + (depth - 128) / 16).clamp(0, 20) as u32;
        let color = mix(shoal, deep, shelf * 12);
        let shimmer = lighting::field(x, y * 2, 13);
        let beam = (57 - (x - crest).abs() * 150 / span).max(0);
        let light = if ice {
            depth / 4 + shimmer / 20
        } else {
            12 + (((shimmer - 89).max(0) * beam) / 123)
        };
        let color = if shelf < 6 && ripple % 7 < 2 {
            mix(color, sky, 87)
        } else {
            mix(color, sky, (light / 12 * 12) as u32)
        };
        c.pixel_rect(x, y, 1, 1, color);
    }
}

fn shore_stones(c: &mut Canvas, left: i32, right: i32, y: i32, p: Palette) {
    let g = grain(left, y);
    for (x, skew, phase) in [(left - 4, -1, 1), (right + 3, 1, 6)] {
        let rhythm = (y + phase).div_euclid(12);
        let gap = (grain(rhythm, phase) % 5) as i32;
        if (y + phase).rem_euclid(12) != 3 + gap {
            continue;
        }
        let size = 3 + ((g >> (3 + skew)) % 6) as i32;
        let base = p.tone([0x817c73, 0x9b8a75, 0x676c6c][(g % 3) as usize]);
        c.pixel_ellipse(x + skew, y + 2, size, 3, mix(base, p.shadow, 105));
        c.pixel_ellipse(x, y, size, 3, base);
        c.pixel_rect(x - size / 2, y - 2, size, 1, mix(base, p.light, 65));
    }
}

fn lake(c: &mut Canvas, at: Point, radii: Point, p: Palette, ice: bool) {
    let (x, y) = (at.0 * SCALE, at.1 * SCALE);
    let (rx, ry) = (radii.0 * SCALE, radii.1 * SCALE);
    for row in -ry..=ry {
        let t = f64::from(row) / f64::from(ry);
        let width = f64::from(rx) * (1.0 - t * t).sqrt();
        let left = x - (width * (1.0 + (t * 5.3).sin() * 0.12)) as i32;
        let right = x + (width * (1.0 + (t * 4.1 + 1.9).sin() * 0.1)) as i32;
        water(c, left, right, y + row, p, ice);
    }
}

fn pier(c: &mut Canvas, area: (i32, i32, i32, i32), p: Palette) {
    let (x, y, w, h) = area;
    let dark = p.tone(0x70574b);
    let wood = p.tone(0xb5916a);
    c.rect(x - 1, y + 2, w + 2, h, dark);
    c.rect(x, y, w, h, wood);
    for col in (x..x + w).step_by(3) {
        c.pixel_rect(col * SCALE, y * SCALE, 1, h * SCALE, dark);
        c.pixel_rect(
            col * SCALE + 2,
            y * SCALE,
            2,
            h * SCALE,
            mix(wood, p.light, 48),
        );
    }
    for col in [x + 1, x + w - 3] {
        c.rect(col, y - 1, 2, 3, dark);
        c.rect(col, y + h - 1, 2, 3, dark);
    }
    c.pixel_rect(x * SCALE, y * SCALE, w * SCALE, 1, mix(wood, p.light, 68));
}

fn lamp(c: &mut Canvas, (x, y): Point, p: Palette) {
    let base = p.tone(0x4f4149);
    lighting::shadow(c, (x, y + 1), (1, 2), 7, p.lighting, true);
    lighting::pool(c, (x + 1, y), (16, 10), 94, p.lighting);
    lighting::pool(c, (x, y - 6), (6, 6), 53, p.lighting);
    c.rect(x, y - 5, 1, 7, base);
    c.rect(x - 2, y - 8, 5, 5, base);
    c.rect(x - 1, y - 7, 3, 3, p.window());
    c.pixel_rect(x * SCALE + 1, (y - 7) * SCALE, 1, 3 * SCALE, p.light);
    c.pixel_ellipse(x * SCALE, (y - 8) * SCALE, 6, 2, base);
}

fn stalls(c: &mut Canvas, x: i32, y: i32, color: Color, p: Palette) {
    let outline = p.tone(0x594248);
    let wood = p.tone(0xae805e);
    lighting::shadow(c, (x + 11, y + 8), (10, 4), 8, p.lighting, false);
    lighting::pool(c, (x + 12, y + 11), (13, 7), 48, p.lighting);
    c.rect(x + 1, y + 2, 20, 10, outline);
    c.rect(x + 2, y + 8, 18, 3, wood);
    c.pixel_rect(
        (x + 2) * SCALE,
        (y + 9) * SCALE,
        18 * SCALE,
        2,
        mix(wood, p.light, 72),
    );
    for i in 0..5 {
        let trim = p.tone([0xdf8c6a, 0xd6a75a, 0x98a972, 0xe8ba82, 0xb67c85][i as usize]);
        let px = (x + 3 + i * 3) * SCALE;
        let py = (y + 9) * SCALE;
        c.pixel_rect(px, py - 4, 7, 5, mix(wood, outline, 80));
        c.pixel_ellipse(px + 2, py - 4, 2, 2, trim);
        c.pixel_ellipse(px + 5, py - 3, 2, 2, mix(trim, p.light, 65));
    }
    c.polygon(
        [(x, y + 7), (x + 3, y), (x + 19, y), (x + 22, y + 7)],
        outline,
    );
    for i in 0..6 {
        let base = p.tone(if i % 2 == 0 { color } else { 0xe9c8a7 });
        for dy in 0..20 {
            let left = x * SCALE + 9 - dy / 3 + (48 + dy / 2) * i / 6;
            let right = x * SCALE + 9 - dy / 3 + (48 + dy / 2) * (i + 1) / 6;
            let folds = (dy * dy / 4) as u32;
            let tint = if dy < 14 {
                mix(base, p.tone(0xffd6a2), 79u32.saturating_sub(folds).max(14))
            } else {
                mix(base, outline, 35 + (dy - 14) as u32 * 11)
            };
            c.pixel_rect(left, y * SCALE + dy, right - left, 1, tint);
            if dy == 19 {
                c.pixel_rect(left + 1, y * SCALE + 20, (right - left - 2).max(1), 2, tint);
            }
        }
    }
    for (dx, dye) in [(4, 0xe3bb83), (17, 0xf1ce8c)] {
        c.pixel_rect((x + dx) * SCALE, (y + 8) * SCALE - 2, 2, 3, p.tone(dye));
    }
}

fn hedge(c: &mut Canvas, (x, y): Point, length: i32, p: Palette) {
    let base = p.tone(0x47694e);
    lighting::shadow(
        c,
        (x + length / 2, y + 1),
        (length / 2, 2),
        4,
        p.lighting,
        false,
    );
    for col in (x..x + length).step_by(2) {
        let g = grain(col, y);
        let yy = y + (g % 3) as i32 - 1;
        c.ellipse(col, yy, 3, 2, mix(base, p.shadow, (g % 4) * 28));
        c.pixel_ellipse(
            col * SCALE - 2,
            yy * SCALE - 3,
            4,
            2,
            mix(base, p.grass, 48 + g % 78),
        );
        if g.is_multiple_of(5) {
            c.pixel_rect(col * SCALE - 1, yy * SCALE - 4, 2, 2, p.tone(0xcb8590));
        }
    }
}

fn town(c: &mut Canvas, p: Palette) {
    for plot in [
        (4, 92, 12, 44),
        (66, 112, 51, 27),
        (200, 93, 20, 33),
        (231, 115, 25, 25),
    ] {
        flowers(c, plot, p, &[0xe1a3a8, 0xf2d090, 0xbdb7d7], 19);
    }
    for (at, span) in [
        ((13, 50), 38),
        ((65, 43), 26),
        ((111, 10), 25),
        ((210, 10), 26),
        ((7, 91), 36),
        ((71, 126), 42),
        ((204, 118), 15),
    ] {
        hedge(c, at, span, p);
    }
    for py in 0..HEIGHT * SCALE {
        let y = f64::from(py) / f64::from(SCALE);
        let channel = canal_center(y) * f64::from(SCALE);
        let width = (16.0 + (y / 21.0).sin() * 1.8) * f64::from(SCALE);
        water(
            c,
            (channel - width) as i32,
            (channel + width) as i32,
            py,
            p,
            false,
        );
    }
    for py in 0..HEIGHT * SCALE {
        let y = f64::from(py) / f64::from(SCALE);
        let channel = canal_center(y) * f64::from(SCALE);
        let width = (16.0 + (y / 21.0).sin() * 1.8) * f64::from(SCALE);
        shore_stones(c, (channel - width) as i32, (channel + width) as i32, py, p);
    }
    paths(
        c,
        &[
            (&TOWN_WALK, 5),
            (&[(233, 64), (245, 61), (257, 63)], 4),
            (&[(60, 146), (60, 121), (63, 106), (77, 95), (97, 92)], 4),
            (&[(217, 77), (220, 87), (221, 100), (232, 102)], 3),
            (&[(33, 43), (34, 58)], 2),
            (&[(76, 39), (71, 54), (70, 60)], 2),
            (&[(120, 47), (120, 65)], 2),
            (&[(220, 47), (230, 56), (233, 64)], 2),
            (&[(33, 125), (47, 126), (60, 125)], 2),
        ],
        p,
        Bed::Cobble,
    );
    plaza(c, 76, 66, 66, 36, p);
    let mut trees = [
        (0, 26, 14),
        (5, 78, 12),
        (62, 81, 9),
        (57, 132, 13),
        (128, 124, 13),
        (144, 8, 15),
        (210, 135, 13),
        (246, 20, 13),
        (252, 91, 13),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    grove_shadows(c, &trees, p);
    for house in TOWN {
        house.shadow(c, p);
    }
    lighting::shadow(c, (175, 82), (22, 5), 9, p.lighting, false);
    pier(c, (151, 73, 48, 13), p);
    for rail in [73, 85] {
        let timber = p.tone(0x9b7659);
        c.rect(151, rail - 1, 48, 2, p.tone(0x604855));
        c.pixel_rect(151 * SCALE, (rail - 1) * SCALE, 48 * SCALE, 2, timber);
        for post in [151, 163, 175, 187, 197] {
            c.rect(post, rail - 2, 2, 3, timber);
            c.pixel_rect(
                post * SCALE,
                (rail - 2) * SCALE,
                6,
                1,
                mix(timber, p.light, 75),
            );
        }
    }
    for house in TOWN {
        house.draw(c, p);
    }
    for (x, y, r) in trees {
        tree(c, x, y, r, p, false, false);
    }
    props::bench(c, (211, 85), p, false);
    stalls(c, 80, 69, 0xaf687d, p);
    stalls(c, 109, 69, 0x5f998d, p);
    let (fx, fy) = TOWN_FOUNTAIN;
    lighting::shadow(c, (fx, fy + 1), (8, 4), 6, p.lighting, true);
    c.ellipse(fx, fy + 1, 8, 5, mix(p.path, p.shadow, 147));
    c.ellipse(fx, fy - 1, 8, 5, mix(p.path, p.light, 73));
    c.ellipse(fx, fy - 1, 6, 3, mix(p.water, p.shadow, 62));
    c.pixel_rect(fx * SCALE - 2, (fy - 4) * SCALE, 4, 3 * SCALE, p.path);
    c.pixel_ellipse(
        fx * SCALE,
        (fy - 4) * SCALE,
        6,
        3,
        mix(p.path, p.light, 113),
    );
    c.pixel_ellipse(fx * SCALE, (fy - 4) * SCALE, 4, 1, p.water);
    props::bunting(c, (79, 66), 58, p);
    props::planter(c, (24, 46), 12, 0xda8f90, p);
    props::planter(c, (113, 48), 15, 0xb7a1cc, p);
    props::planter(c, (209, 48), 15, 0xe3a479, p);
    props::planter(c, (81, 104), 19, 0xe8ada4, p);
    props::planter(c, (121, 104), 14, 0xe3ae82, p);
    props::crate_of(c, (77, 79), 0xd99165, p);
    props::crate_of(c, (130, 79), 0xd5a0b2, p);
    props::bench(c, (109, 109), p, false);
    plaza(c, 226, 96, 24, 20, p);
    for (x, y) in [(233, 101), (243, 109)] {
        let wood = p.tone(0x8d6455);
        c.ellipse(x + 1, y + 1, 4, 3, p.shadow);
        c.ellipse(x, y, 4, 3, wood);
        c.ellipse(x, y - 1, 3, 2, mix(wood, p.light, 104));
        c.pixel_ellipse(x * SCALE + 3, y * SCALE - 2, 3, 2, p.tone(0xf0d5bb));
        c.rect(x - 5, y + 1, 2, 2, wood);
        c.rect(x + 4, y - 1, 2, 2, wood);
    }
    props::planter(c, (228, 115), 20, 0xd9a695, p);
    for (x, y) in TOWN_LAMPS {
        lamp(c, (x, y), p);
    }
}

fn forest(c: &mut Canvas, p: Palette) {
    flowers(c, (9, 78, 70, 27), p, &[0xe7bc8b, 0xcaa6bc, 0xddd4a0], 26);
    flowers(c, (204, 43, 29, 45), p, &[0xe0a793, 0xe7da9d], 24);
    paths(
        c,
        &[
            (&FOREST_WALK, 3),
            (&[(94, 67), (101, 67)], 3),
            (&[(94, 98), (101, 98)], 3),
            (&[(39, 110), (44, 106), (47, 105)], 2),
        ],
        p,
        Bed::Woodland,
    );
    lake(c, (156, 67), (60, 43), p, false);
    let mut trees = [
        (8, 25, 18),
        (28, 20, 14),
        (73, 13, 14),
        (99, 18, 15),
        (130, 12, 14),
        (164, 13, 12),
        (193, 18, 17),
        (225, 32, 13),
        (246, 20, 16),
        (254, 65, 14),
        (223, 99, 14),
        (246, 111, 16),
        (211, 127, 16),
        (181, 133, 15),
        (141, 135, 16),
        (108, 128, 12),
        (79, 137, 16),
        (41, 139, 11),
        (5, 103, 16),
        (16, 67, 16),
        (53, 58, 10),
        (27, 48, 12),
        (33, 65, 8),
        (63, 44, 7),
        (65, 80, 8),
        (115, 38, 9),
        (122, 112, 10),
        (232, 79, 11),
        (204, 117, 8),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    grove_shadows(c, &trees, p);
    for (x, y, w, h) in FOREST_DOCKS {
        for (dx, dy) in [(-6, 0), (-3, 0), (-2, 2)] {
            let (xx, yy) = ((x + dx) * SCALE, (y + h / 2 + dy) * SCALE);
            c.pixel_ellipse(xx, yy + 1, 4, 2, mix(p.path, p.shadow, 93));
            c.pixel_rect(xx - 2, yy - 1, 5, 1, mix(p.path, p.grass, 49));
        }
        pier(c, (x, y, w, h), p);
    }
    for (x, y, r) in trees {
        tree(c, x, y, r, p, (x + y) % 3 != 0, false);
    }
    for (x, y) in [
        (152, 43),
        (160, 45),
        (186, 54),
        (175, 90),
        (144, 94),
        (130, 81),
        (199, 70),
    ] {
        c.ellipse(x + 1, y + 1, 4, 2, p.shadow);
        c.ellipse(x, y, 3, 2, p.leaf);
        c.pixel_rect(x * SCALE - 1, y * SCALE - 2, 4, 1, p.grass);
        if x % 2 == 0 {
            c.pixel_ellipse(x * SCALE, y * SCALE - 2, 3, 2, p.tone(0xe2a7b4));
        }
    }
    let (sx, sy) = FOREST_SPRING;
    for (x, y, radius) in [
        (sx - 12, sy - 3, 8),
        (sx + 11, sy - 4, 8),
        (sx - 7, sy + 1, 5),
        (sx + 8, sy + 1, 5),
        (sx + 3, sy - 6, 7),
        (sx - 2, sy - 7, 7),
    ] {
        props::rock(c, (x, y), radius, p, false);
    }
    c.polygon(
        [
            (sx - 5, sy - 5),
            (sx + 4, sy - 5),
            (sx + 3, sy),
            (sx + 5, sy + 3),
            (sx - 5, sy + 3),
            (sx - 3, sy),
        ],
        mix(p.water, p.tone(0x9bbfad), 120),
    );
    c.ellipse(sx, sy + 3, 7, 2, mix(p.water, p.tone(0xc5d4ba), 120));
    for shore in [
        (126, 34),
        (179, 29),
        (201, 48),
        (210, 65),
        (207, 87),
        (186, 100),
        (145, 104),
        (116, 88),
    ] {
        props::reeds(c, shore, p);
    }
    for (x, y, r) in [
        (116, 91, 6),
        (134, 107, 7),
        (201, 93, 5),
        (211, 81, 4),
        (82, 119, 4),
        (61, 76, 5),
    ] {
        props::rock(c, (x, y), r, p, false);
    }
    for (x, y) in [(136, 55), (183, 71), (172, 94)] {
        c.ellipse(x, y, 4, 2, mix(p.leaf, p.water, 31));
        c.polygon([(x, y), (x + 4, y - 2), (x + 5, y)], p.water);
        c.pixel_ellipse(x * SCALE - 3, y * SCALE - 2, 3, 2, p.tone(0xddb1bd));
    }
    props::tent(c, (29, 76), p);
    for (x, y) in [
        (20, 53),
        (78, 61),
        (102, 35),
        (204, 112),
        (215, 89),
        (49, 128),
    ] {
        hedge(c, (x, y), 6, p);
    }
    props::woodpile(c, (61, 98), p, false);
    campsite(c, FOREST_FIRE, p);
    for (x, y) in [(22, 91), (70, 121), (94, 119), (221, 50), (220, 87)] {
        c.ellipse(x, y + 2, 4, 2, p.shadow);
        c.rect(x, y - 1, 1, 4, p.tone(0xdac2a4));
        c.ellipse(x, y - 2, 3, 2, p.tone(0xc47b69));
        c.pixel_rect(x * SCALE - 2, (y - 3) * SCALE, 2, 1, p.tone(0xffddd2));
    }
}

fn fence(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, p: Palette) {
    let rail = p.tone(0xa18368);
    let edge = p.tone(0x716053);
    for row in [y, y + h] {
        c.rect(x, row - 2, w, 2, edge);
        c.pixel_rect(x * SCALE, (row - 2) * SCALE, w * SCALE, 2, rail);
        for col in (x..=x + w).step_by(7) {
            c.rect(col, row - 4, 2, 6, edge);
            c.pixel_rect(col * SCALE, (row - 4) * SCALE, 5, 2, rail);
        }
    }
    for col in [x, x + w] {
        c.rect(col, y, 1, h, edge);
        for row in (y..y + h).step_by(6) {
            c.rect(col, row - 2, 2, 4, rail);
        }
    }
}

fn meadow(c: &mut Canvas, p: Palette) {
    for plot in [
        (5, 45, 26, 60),
        (63, 4, 22, 13),
        (58, 87, 15, 53),
        (128, 126, 28, 18),
        (176, 130, 62, 14),
    ] {
        flowers(c, plot, p, &[0xe4b97c, 0xe7a1ae, 0xf2dfad, 0xb6a7cf], 16);
    }
    lake(c, (24, 116), (8, 7), p, false);
    for py in 116 * SCALE..HEIGHT * SCALE {
        let along = f64::from(py) / f64::from(SCALE) - 116.0;
        let center = (25.0 - along * 0.78 + (along * 0.24).sin() * 3.0) * f64::from(SCALE);
        water(c, center as i32 - 13, center as i32 + 13, py, p, false);
    }
    for (x, y, size) in [(24, 120, 3), (22, 124, 3), (20, 128, 4)] {
        props::rock(c, (x, y), size, p, false);
    }
    props::reeds(c, (15, 135), p);
    paths(
        c,
        &[
            (
                &[
                    (132, -2),
                    (129, 24),
                    (130, 45),
                    (119, 61),
                    (106, 68),
                    (81, 70),
                    (63, 76),
                    (51, 88),
                    (48, 107),
                    (47, 124),
                    (46, 145),
                ],
                4,
            ),
            (
                &[
                    (106, 68),
                    (131, 69),
                    (157, 77),
                    (192, 81),
                    (218, 78),
                    (258, 71),
                ],
                4,
            ),
            (&[(59, 56), (61, 65), (63, 76)], 2),
            (&[(105, 51), (106, 68)], 2),
            (
                &[
                    (117, 63),
                    (135, 57),
                    (167, 59),
                    (192, 61),
                    (203, 67),
                    (204, 79),
                ],
                2,
            ),
            (&[(222, 78), (222, 94)], 2),
        ],
        p,
        Bed::Farm,
    );
    for (family, (x, y, w, h)) in [
        (151, 13, 49, 42),
        (207, 20, 36, 41),
        (73, 94, 57, 46),
        (139, 97, 45, 27),
    ]
    .into_iter()
    .enumerate()
    {
        let soil = p.tone(0xa18063);
        c.rect(x - 1, y - 1, w + 2, h + 2, p.shadow);
        c.rect(x, y, w, h, soil);
        for row in (y + 4..y + h - 1).step_by(6) {
            c.rect(x + 2, row - 2, w - 4, 4, mix(soil, p.path, 82));
            c.pixel_rect(
                (x + 2) * SCALE,
                (row + 2) * SCALE,
                (w - 4) * SCALE,
                2,
                mix(soil, p.shadow, 117),
            );
            for col in (x + 5..x + w - 2).step_by(if family == 1 { 6 } else { 5 }) {
                props::crop(c, (col, row), family, p);
            }
        }
    }
    let mut trees = [
        (4, 15, 14),
        (17, 31, 10),
        (89, 12, 9),
        (0, 111, 10),
        (32, 141, 9),
        (253, 14, 12),
        (253, 142, 14),
        (160, 139, 10),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    grove_shadows(c, &trees, p);
    FARM.shadow(c, p);
    lighting::shadow(c, (105, 50), (8, 4), 17, p.lighting, true);
    FARM.draw(c, p);
    let (mx, my) = FARM_MILL;
    let stone = p.tone(0xd5ba90);

    c.polygon(
        [
            (mx - 7, my - 1),
            (mx + 7, my - 1),
            (mx + 9, my + 15),
            (mx - 9, my + 15),
        ],
        stone,
    );
    c.polygon(
        [
            (mx - 9, my),
            (mx - 5, my - 8),
            (mx + 6, my - 8),
            (mx + 9, my),
        ],
        p.tone(0x927364),
    );
    for py in (my + 1) * SCALE..(my + 15) * SCALE {
        let height = py - my * SCALE;
        let radius = 21 + height / 7;
        for dx in -radius..=radius {
            let mortar = (height + dx * dx / 130).rem_euclid(7);
            let xx = mx * SCALE + dx;
            let block = grain((dx + height / 7 % 2 * 4).div_euclid(9), height / 7);
            let mut color = mix(stone, p.shadow, (dx + radius) as u32 * 73 / radius as u32);
            color = mix(color, p.tone(0xe4ca9d), block % 57);
            if mortar == 0 || (dx + height / 7 % 2 * 4).rem_euclid(9) == 0 {
                color = mix(color, p.shadow, 82);
            }
            c.pixel_rect(xx, py, 1, 1, color);
        }
    }
    c.rect(mx - 2, my + 8, 4, 7, p.tone(0x856553));
    props::planter(c, (44, 54), 12, 0xd8a490, p);
    props::woodpile(c, (30, 48), p, false);
    props::bench(c, (73, 56), p, false);
    for (at, produce) in [
        ((29, 68), 0xe4bd66),
        ((35, 71), 0xd38b6a),
        ((156, 58), 0xc59cb8),
        ((166, 59), 0xd08a70),
        ((211, 89), 0xcda56e),
    ] {
        props::crate_of(c, at, produce, p);
    }
    let (wx, wy) = (16, 105);
    c.ellipse(wx + 2, wy + 2, 7, 6, p.shadow);
    c.ellipse(wx, wy, 7, 5, mix(p.path, p.grass, 68));
    c.ellipse(wx, wy, 5, 3, p.water);
    c.rect(wx - 6, wy - 5, 2, 6, p.tone(0x876c53));
    c.rect(wx + 5, wy - 5, 2, 6, p.tone(0x876c53));
    c.rect(wx - 7, wy - 6, 15, 2, p.tone(0xb59367));
    fence(c, 194, 93, 57, 37, p);
    let gate = p.tone(0xb2916d);
    c.rect(217, 89, 2, 7, p.tone(0x72594d));
    c.rect(227, 89, 2, 7, p.tone(0x72594d));
    c.rect(219, 90, 8, 4, gate);
    c.pixel_rect(219 * SCALE, 91 * SCALE + 1, 8 * SCALE, 1, p.tone(0x72594d));
    c.line(219, 94, 226, 90, p.tone(0xd3b18a));
    hedge(c, (207, 64), 30, p);
    hedge(c, (207, 135), 26, p);
    for (x, y, r) in trees {
        tree(c, x, y, r, p, false, false);
    }
}

fn campsite(c: &mut Canvas, (x, y): Point, p: Palette) {
    lighting::pool(c, (x, y), (24, 17), 118, p.lighting);
    c.ellipse(x, y, 9, 5, mix(p.path, p.shadow, 74));
    c.ellipse(x, y, 6, 3, p.shadow);
    c.line(x - 3, y - 1, x + 3, y + 1, p.tone(0x9b684f));
    c.line(x - 3, y + 1, x + 3, y - 1, p.tone(0x9b684f));
    for (dx, dy) in [(-5, 0), (5, 0), (0, 3), (0, -3)] {
        c.pixel_ellipse((x + dx) * SCALE, (y + dy) * SCALE, 4, 3, p.path);
    }
    c.rect(x - 10, y - 7, 9, 2, p.tone(0x9f7856));
}

fn snow(c: &mut Canvas, p: Palette) {
    paths(
        c,
        &[
            (
                &[
                    (0, 107),
                    (22, 98),
                    (44, 83),
                    (65, 76),
                    (89, 75),
                    (103, 83),
                    (112, 103),
                    (123, 123),
                    (147, 133),
                    (190, 136),
                    (227, 132),
                    (257, 131),
                ],
                4,
            ),
            (&[(65, 76), (61, 58)], 3),
            (
                &[
                    (94, 77),
                    (101, 65),
                    (121, 49),
                    (156, 43),
                    (185, 43),
                    (208, 50),
                    (230, 53),
                    (245, 53),
                ],
                3,
            ),
            (&[(214, 47), (215, 53)], 2),
        ],
        p,
        Bed::Snow,
    );
    lake(c, (170, 91), (55, 37), p, true);
    let tint = mix(p.water, p.grass, 128);
    for crack in [
        [(126, 74), (132, 81), (144, 84)],
        [(174, 61), (178, 71), (174, 76)],
        [(156, 118), (165, 111), (178, 110)],
        [(210, 82), (202, 87), (205, 96)],
    ] {
        for pair in crack.windows(2) {
            let [(x, y), (a, b)] = pair else {
                unreachable!()
            };
            c.stroke(x * SCALE, y * SCALE, a * SCALE, b * SCALE, 1, tint);
        }
    }
    let mut trees = [
        (8, 27, 18),
        (19, 44, 14),
        (25, 21, 14),
        (77, 12, 13),
        (99, 29, 13),
        (120, 15, 16),
        (149, 24, 13),
        (175, 22, 16),
        (249, 26, 16),
        (247, 74, 14),
        (247, 99, 14),
        (242, 125, 16),
        (49, 121, 15),
        (31, 133, 18),
        (76, 133, 13),
        (12, 129, 15),
        (11, 77, 11),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    grove_shadows(c, &trees, p);
    for house in LODGES {
        house.shadow(c, p);
    }
    for house in LODGES {
        house.draw(c, p);
    }
    for (x, y, r) in trees {
        tree(c, x, y, r, p, true, true);
    }
    for point in [(27, 87), (81, 76), (118, 109), (227, 60), (223, 128)] {
        lamp(c, point, p);
    }
    for (x, y, radius) in [
        (22, 63, 7),
        (26, 115, 7),
        (64, 100, 5),
        (112, 57, 4),
        (132, 52, 6),
        (194, 124, 6),
        (226, 116, 5),
        (230, 63, 4),
    ] {
        props::rock(c, (x, y), radius, p, true);
    }
    props::woodpile(c, (31, 57), p, true);
    props::woodpile(c, (231, 43), p, true);
    props::bench(c, (81, 102), p, true);
    props::bench(c, (212, 124), p, true);
    props::bunting(c, (130, 48), 41, p);
    let track = mix(p.path, p.shadow, 81);
    for (x, y, dx) in [
        (89, 77, 1),
        (93, 80, 2),
        (96, 83, 1),
        (96, 86, -1),
        (94, 89, 1),
        (94, 92, -1),
        (132, 128, 1),
        (135, 130, 1),
        (138, 131, 1),
        (141, 132, 1),
        (144, 133, 1),
    ] {
        let (xx, yy) = (x * SCALE + dx, y * SCALE);
        c.pixel_ellipse(xx, yy, 3, 2, track);
        c.pixel_rect(xx - 1, yy + 2, 3, 1, mix(p.path, p.grass, 140));
    }
    campsite(c, SNOW_FIRE, p);
    let x = 99;
    let y = 57;
    lighting::shadow(c, (x, y + 2), (4, 2), 6, p.lighting, true);
    c.ellipse(x, y, 4, 3, p.grass);
    c.ellipse(x, y - 4, 3, 2, p.grass);
    c.rect(x - 3, y - 6, 6, 1, p.shadow);
    c.pixel_rect(x * SCALE + 4, (y - 4) * SCALE, 3, 2, p.tone(0xd68b6d));
}
