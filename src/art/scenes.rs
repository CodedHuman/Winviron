use super::{
    Canvas, Color, Light, SCALE, Scene, WORLD_HEIGHT as HEIGHT, WORLD_WIDTH as WIDTH,
    buildings::{FARM, LODGES, TOWN},
    grain, lighting, mix, props,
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
            let broad = lighting::field(x, y, 79);
            let patch = lighting::field(x + 189, y - 63, 19);
            let form = (broad * 3 + patch) / 4;
            let color = if snow {
                match form {
                    0..=82 => mix(p.ground, p.shadow, 65),
                    83..=109 => p.ground,
                    110..=139 => mix(p.ground, p.grass, 106),
                    140..=167 => mix(p.ground, p.grass, 189),
                    _ => p.grass,
                }
            } else {
                match form {
                    0..=77 => mix(p.ground, p.shadow, 108),
                    78..=102 => mix(p.ground, p.leaf, 56),
                    103..=125 => p.ground,
                    126..=148 => mix(p.ground, p.grass, 66),
                    149..=174 => mix(p.ground, p.grass, 116),
                    _ => mix(p.ground, p.grass, 167),
                }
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

fn rounded_route(nodes: &[Point]) -> Vec<Point> {
    let mut centers = Vec::with_capacity(nodes.len() * 4);
    centers.push((nodes[0].0 * SCALE, nodes[0].1 * SCALE));
    for turn in nodes.windows(3) {
        let [(ax, ay), (bx, by), (cx, cy)] = turn else {
            unreachable!()
        };
        let approach = |x: i32, y: i32| {
            let dx = x - bx;
            let dy = y - by;
            let distance = dx.abs().max(dy.abs()).max(1);
            let reach = (distance / 3).min(5);
            (
                bx * SCALE + dx * reach * SCALE / distance,
                by * SCALE + dy * reach * SCALE / distance,
            )
        };
        let (ax, ay) = approach(*ax, *ay);
        let (cx, cy) = approach(*cx, *cy);
        for t in 0..=4 {
            let left = 4 - t;
            centers.push((
                (ax * left * left + 2 * bx * SCALE * t * left + cx * t * t) / 16,
                (ay * left * left + 2 * by * SCALE * t * left + cy * t * t) / 16,
            ));
        }
    }
    let (x, y) = nodes[nodes.len() - 1];
    centers.push((x * SCALE, y * SCALE));
    centers
}

fn road(c: &mut Canvas, centers: &[Point], brush: i32, color: Color) {
    for pair in centers.windows(2) {
        let [(x, y), (a, b)] = pair else {
            unreachable!()
        };
        let dx = f64::from(a - x);
        let dy = f64::from(b - y);
        let scale = f64::from(brush) / dx.hypot(dy).max(1.0);
        let sx = (dy * scale).round() as i32;
        let sy = (-dx * scale).round() as i32;
        c.pixel_polygon(
            [
                (x + sx, y + sy),
                (a + sx, b + sy),
                (a - sx, b - sy),
                (x - sx, y - sy),
            ],
            color,
        );
        c.pixel_ellipse(*x, *y, brush, brush, color);
    }
    let &(x, y) = centers.last().unwrap();
    c.pixel_ellipse(x, y, brush, brush, color);
}

fn paths(c: &mut Canvas, routes: &[(&[Point], i32)], p: Palette, stone: bool) {
    let edge = mix(p.path, p.shadow, 121);
    let roads: Vec<_> = routes
        .iter()
        .map(|&(nodes, radius)| (rounded_route(nodes), radius * SCALE))
        .collect();
    for (extra, tint) in [(3, edge), (0, p.path)] {
        for (centers, radius) in &roads {
            road(c, centers, radius + extra, tint);
        }
    }
    if stone {
        paving(c, (0, 0, WIDTH, HEIGHT), p);
    } else {
        for y in (0..HEIGHT * SCALE).step_by(4) {
            for x in (0..WIDTH * SCALE).step_by(7) {
                let g = grain(x, y);
                let (px, py) = (x + (g % 7) as i32, y + ((g >> 4) % 4) as i32);
                if c.sample(px, py) == Some(p.path) && g % 5 < 2 {
                    let tint = if g.is_multiple_of(2) { p.light } else { edge };
                    c.pixel_rect(px, py, 1 + (g % 3) as i32, 1, mix(p.path, tint, 50));
                }
            }
        }
    }
}

fn paving(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), p: Palette) {
    let dark = mix(p.path, p.shadow, 89);
    for row in (y * SCALE..(y + h) * SCALE).step_by(7) {
        for col in (x * SCALE..(x + w) * SCALE).step_by(13) {
            let g = grain(col, row);
            let start = col + row % 3 * 4 + (g % 3) as i32 - 6;
            let tone = [0xb79989, 0xbeaa9a, 0x9a8791, 0xc7a585, 0x9f938b][(g % 5) as usize];
            let base = mix(p.path, p.tone(tone), 137);
            for dy in 0..6 {
                for dx in 0..11 {
                    if c.sample(start + dx, row + dy) == Some(p.path) {
                        let color = match (dx, dy) {
                            (0 | 10, 0 | 5) => dark,
                            (_, 0) => mix(base, p.light, 29),
                            (10, _) | (_, 5) => mix(base, dark, 90),
                            _ => base,
                        };
                        c.pixel_rect(start + dx, row + dy, 1, 1, color);
                    }
                }
            }
        }
    }
}

fn plaza(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, p: Palette) {
    let rim = mix(p.path, p.shadow, 151);
    c.rect(x - 1, y - 1, w + 2, h + 2, rim);
    c.rect(x, y, w, h, p.path);
    paving(c, (x, y, w, h), p);
    c.pixel_rect(x * SCALE, y * SCALE, w * SCALE, 1, mix(p.path, p.light, 70));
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
            if !g.is_multiple_of(spread) {
                continue;
            }
            let color = p.tone(colors[((g >> 8) as usize) % colors.len()]);
            let xx = col * SCALE;
            let yy = row * SCALE;
            c.pixel_rect(xx + 1, yy - 4, 1, 5, p.leaf);
            c.pixel_rect(xx - 1, yy - 2, 3, 1, p.grass);
            c.pixel_ellipse(xx + 1, yy - 5, 3, 2, color);
            c.pixel_rect(xx + 1, yy - 5, 1, 1, p.light);
        }
    }
}

fn water(c: &mut Canvas, left: i32, right: i32, y: i32, p: Palette, ice: bool) {
    let ripple = grain(left / 2, y / 2);
    let bank = mix(p.ground, p.shadow, 156);
    let shoal = mix(p.water, p.tone(if ice { 0xb6d5e4 } else { 0x85a287 }), 139);
    let deep = mix(p.water, p.tone(if ice { 0x567da4 } else { 0x194c5b }), 152);
    let sky = p.tone(if ice { 0xc8dfec } else { 0x9ac5bc });
    c.pixel_rect(left - 6, y, right - left + 11, 1, bank);
    c.pixel_rect(left - 3, y, right - left + 5, 1, mix(p.path, p.shadow, 87));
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
    if y % 8 != 0 {
        return;
    }
    let g = grain(left, y);
    for (x, skew) in [(left - 4, -1), (right + 3, 1)] {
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

fn terrace(c: &mut Canvas, (x, y): Point, width: i32, p: Palette, snow: bool) {
    let stone = p.tone(if snow { 0xa0b1c1 } else { 0x777961 });
    let (x, y) = (x * SCALE, y * SCALE);
    let width = width * SCALE;
    for dx in 0..width {
        let wobble = lighting::field((x + dx) * 2, y, 31) / 18;
        let tail = dx.min(width - dx).min(15);
        let ledge = y + wobble;
        let height = (lighting::field(x + dx, y, 41) / 17 + 5).min(tail);
        let crack = lighting::field((x + dx) * 3, y, 18) < 84;
        let mid = mix(
            stone,
            p.shadow,
            (lighting::field(x + dx, y, 8) / 26) as u32 * 14,
        );
        for dy in 0..height {
            let color = if dy < 3 {
                if snow {
                    p.grass
                } else {
                    mix(p.leaf, p.grass, 115)
                }
            } else if crack || dy >= height - 2 {
                mix(stone, p.shadow, 141)
            } else {
                mid
            };
            c.pixel_rect(x + dx, ledge + dy, 1, 1, color);
        }
    }
}

fn town(c: &mut Canvas, p: Palette) {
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
            (&[(0, 57), (64, 57), (73, 66), (137, 66), (151, 79)], 6),
            (
                &[
                    (60, 144),
                    (60, 107),
                    (76, 95),
                    (87, 90),
                    (136, 90),
                    (151, 79),
                ],
                5,
            ),
            (&[(199, 79), (218, 79), (236, 62), (256, 62)], 5),
            (&[(218, 79), (223, 109), (256, 121)], 4),
        ],
        p,
        true,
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
    for (x, y) in [(27, 84), (36, 82), (95, 126), (105, 128), (218, 127)] {
        props::planter(c, (x, y), 7, 0xe7a98d, p);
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
    for plot in [
        (4, 92, 12, 44),
        (66, 112, 51, 27),
        (200, 93, 20, 33),
        (231, 115, 25, 25),
    ] {
        flowers(c, plot, p, &[0xe1a3a8, 0xf2d090, 0xbdb7d7], 19);
    }
    for y in [25, 41, 105, 124] {
        let x = canal_center(f64::from(y)) as i32 - 15;
        c.pixel_rect(x * SCALE - 3, y * SCALE, 4, 6, p.tone(0x7c6354));
        c.pixel_rect(x * SCALE + 6, (y + 2) * SCALE, 8, 1, p.grass);
    }
}

fn forest(c: &mut Canvas, p: Palette) {
    for (at, span) in [
        ((100, 26), 98),
        ((118, 22), 59),
        ((212, 66), 36),
        ((127, 117), 75),
        ((9, 57), 38),
    ] {
        terrace(c, at, span, p, false);
    }
    lake(c, (156, 67), (60, 43), p, false);
    let winding = [
        (9, 143),
        (19, 120),
        (37, 110),
        (75, 109),
        (96, 98),
        (99, 66),
        (82, 47),
        (65, 30),
        (52, 0),
    ];
    paths(c, &[(&winding, 5)], p, false);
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
        (69, 82, 8),
        (109, 38, 10),
        (122, 112, 10),
        (232, 79, 11),
        (204, 117, 8),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    grove_shadows(c, &trees, p);
    pier(c, (94, 61, 21, 9), p);
    pier(c, (96, 93, 17, 8), p);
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
    flowers(c, (18, 73, 65, 23), p, &[0xe4b68b, 0xcaa6bc, 0xddd4a0], 21);
    flowers(c, (203, 47, 30, 36), p, &[0xedb6a4, 0xe7da9d], 26);
    for (x, y) in [(29, 85), (70, 121), (94, 119), (215, 50), (220, 87)] {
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
    for (at, span) in [
        ((1, 14), 109),
        ((153, 6), 87),
        ((4, 62), 32),
        ((59, 82), 46),
        ((197, 67), 53),
    ] {
        terrace(c, at, span, p, false);
    }
    c.polygon(
        [
            (0, 91),
            (61, 85),
            (113, 113),
            (165, 109),
            (209, 95),
            (256, 109),
            (256, 144),
            (0, 144),
        ],
        mix(p.ground, p.grass, 92),
    );
    for (at, span) in [((1, 100), 32), ((30, 118), 34), ((131, 137), 65)] {
        terrace(c, at, span, p, false);
    }
    for py in 116 * SCALE..HEIGHT * SCALE {
        let along = f64::from(py) / f64::from(SCALE) - 116.0;
        let center = (28.0 - along * 0.88 + (along * 0.24).sin() * 3.0) * f64::from(SCALE);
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
                    (131, 0),
                    (128, 48),
                    (116, 67),
                    (68, 74),
                    (48, 90),
                    (46, 144),
                ],
                5,
            ),
            (&[(116, 67), (156, 76), (195, 82), (256, 72)], 4),
        ],
        p,
        false,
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
    c.ellipse(mx + 2, my + 14, 12, 5, p.shadow);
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
    props::bench(c, (70, 58), p, false);
    for (at, produce) in [
        ((29, 68), 0xe4bd66),
        ((35, 71), 0xd38b6a),
        ((156, 58), 0xc59cb8),
        ((166, 59), 0xd08a70),
        ((207, 88), 0xcda56e),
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
    hedge(c, (169, 62), 57, p);
    hedge(c, (207, 135), 26, p);
    for (x, y, r) in trees {
        tree(c, x, y, r, p, false, false);
    }
    for plot in [
        (5, 45, 26, 60),
        (63, 4, 22, 13),
        (58, 87, 15, 53),
        (128, 126, 28, 18),
        (176, 130, 62, 14),
    ] {
        flowers(c, plot, p, &[0xe4b97c, 0xe7a1ae, 0xf2dfad, 0xb6a7cf], 16);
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
    for (at, span) in [
        ((109, 40), 67),
        ((184, 49), 64),
        ((3, 61), 87),
        ((7, 121), 60),
        ((107, 131), 128),
        ((226, 76), 30),
    ] {
        terrace(c, at, span, p, true);
    }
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
    paths(
        c,
        &[
            (
                &[
                    (0, 108),
                    (40, 83),
                    (67, 76),
                    (96, 78),
                    (111, 105),
                    (130, 128),
                    (256, 131),
                ],
                4,
            ),
            (&[(67, 76), (64, 64)], 4),
            (&[(96, 78), (121, 46), (165, 43), (217, 54), (243, 55)], 4),
        ],
        p,
        false,
    );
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
        (108, 62, 5),
        (132, 52, 6),
        (194, 124, 6),
        (226, 116, 5),
        (210, 58, 5),
    ] {
        props::rock(c, (x, y), radius, p, true);
    }
    props::woodpile(c, (31, 57), p, true);
    props::woodpile(c, (231, 43), p, true);
    props::bench(c, (81, 102), p, true);
    props::bench(c, (212, 124), p, true);
    props::bunting(c, (130, 48), 41, p);
    let track = mix(p.path, p.shadow, 71);
    for step in 0..9 {
        let x = (133 + step * 2) * SCALE;
        let y = (118 + step) * SCALE;
        c.pixel_ellipse(x, y + (step % 2) * 3, 2, 1, track);
    }
    campsite(c, SNOW_FIRE, p);
    let x = 99;
    let y = 57;
    c.ellipse(x, y + 2, 5, 2, p.shadow);
    c.ellipse(x, y, 4, 3, p.grass);
    c.ellipse(x, y - 4, 3, 2, p.grass);
    c.rect(x - 3, y - 6, 6, 1, p.shadow);
    c.pixel_rect(x * SCALE + 4, (y - 4) * SCALE, 3, 2, p.tone(0xd68b6d));
}
