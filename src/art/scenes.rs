use super::{
    Canvas, Color, Light, SCALE, Scene, WORLD_HEIGHT as HEIGHT,
    buildings::{FARM, LODGES, TOWN},
    farm, grain, lighting, mix, props, raster,
    terrain::{self, Land, LightMap},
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
    pub shade: u32,
}

impl Palette {
    pub fn tone(self, color: Color) -> Color {
        let lit = match self.lighting {
            Light::Day | Light::Local => color,
            Light::Dusk => mix(color, 0x302451, 69),
            Light::Night => mix(color, 0x151c40, 165),
        };
        mix(lit, 0x27384b, self.shade)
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
        Scene::Town => (0x577b50, 0xa1aa68, 0x497e51, 0x29484e, 0xb79a83, 0x2c6879),
        Scene::Forest => (0x456d4c, 0xafb576, 0x528758, 0x21444a, 0xb3a076, 0x326a65),
        Scene::Meadow => (0x79914b, 0xcdbd6a, 0x6e8d4c, 0x455540, 0xd1ac72, 0x518c85),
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
        shade: 0,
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
pub(super) const FOREST_DOCKS: [(i32, i32, i32, i32); 2] = [(94, 63, 23, 8), (95, 94, 26, 7)];

pub(super) const FOREST_FIRE: Point = (47, 104);
pub(super) const SNOW_FIRE: Point = (91, 96);
pub(super) const CANAL: [i32; 7] = [172, 165, 173, 180, 173, 177, 186];

pub(super) fn canal_center(y: f64) -> f64 {
    let i = (y / 24.0).floor().clamp(0.0, 5.0) as usize;
    let t = ((y - (i * 24) as f64) / 24.0).clamp(0.0, 1.0);
    f64::from(CANAL[i]) + f64::from(CANAL[i + 1] - CANAL[i]) * t
}

pub(super) fn paint(c: &mut Canvas, scene: Scene, p: Palette) -> LightMap {
    let mut land = Land::new(scene);
    land.ground(c, scene, p);
    land.understory(c, p, scene);
    match scene {
        Scene::Town => town(c, p, &mut land),
        Scene::Forest => forest(c, p, &mut land),
        Scene::Meadow => meadow(c, p, &mut land),
        Scene::Snow => snow(c, p, &mut land),
    }
    land.into_light()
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
    let aspect = if pine { 116 } else { 90 };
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
            let coarse = lighting::field(px, py, 8);
            let fine = lighting::field(px + 390, py - 122, 4);
            let rough = (coarse - 128) / 7 + (fine - 127) / 14;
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
            let leaf_cluster = (fine / 53) * 9 - 13;
            let light = height / 4 - dx / 2 - dy / 2 - u / 6 + (coarse - 128) / 5 + leaf_cluster;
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

fn water(c: &mut Canvas, p: Palette, scene: Scene) {
    let ice = scene == Scene::Snow;
    let shoal = mix(p.water, p.tone(if ice { 0xbed5df } else { 0x6f9b82 }), 148);
    let deep = mix(p.water, p.tone(if ice { 0x4c729c } else { 0x17465a }), 139);
    let sky = p.tone(if ice { 0xd7e7ec } else { 0xafc6be });
    let bank = p.tone(if ice { 0xa6bcc7 } else { 0x657a62 });
    for y in 0..HEIGHT * SCALE {
        let Some((left, right)) = terrain::shore(scene, y as f32 / SCALE as f32) else {
            continue;
        };
        let (left, right) = ((left * SCALE as f32) as i32, (right * SCALE as f32) as i32);
        for (x, outward) in [(left, -1), (right - 1, 1)] {
            let broken = lighting::field(x * 2, y, 11) / 37;
            for depth in 1..=5 + broken {
                let edge = x + depth * outward;
                if let Some(under) = c.sample(edge, y) {
                    let damp = (151 - depth * 16 + broken * 7).max(0) as u32;
                    c.pixel_rect(edge, y, 1, 1, mix(under, bank, damp));
                }
            }
        }

        for x in left..right {
            let distance = (x - left).min(right - x);
            let stone = lighting::field(x * 2, y * 2, 12);
            let shelf = (distance + (stone - 114) / 17).clamp(0, 25) as u32;
            let base = mix(shoal, deep, shelf * 10);
            let long = lighting::field(x / 2, y * 5, 24);
            let short = lighting::field(x + 175, y * 4, 13);
            let ripple = (long + short - 255).max(0);
            let color = if ice {
                let grain = lighting::field(x * 2 - y, y * 3, 32);
                mix(base, sky, (grain / 24) as u32 * 9)
            } else if distance < 3 && (long > 139 || short > 161) {
                mix(base, sky, 105)
            } else if ripple > 88 && lighting::field(x / 3, y / 2, 26) > 95 {
                mix(base, sky, 31 + (ripple / 13) as u32 * 5)
            } else {
                mix(base, sky, (ripple / 17) as u32 * 6)
            };
            c.pixel_rect(x, y, 1, 1, color);
        }
    }
}

fn canal_masonry(c: &mut Canvas, p: Palette) {
    for py in (0..HEIGHT * SCALE).step_by(8) {
        let y = py as f32 / SCALE as f32;
        let Some((left, right)) = terrain::shore(Scene::Town, y) else {
            continue;
        };
        for (bank, side) in [(left, -1), (right, 1)] {
            // The busy quay has a low retaining wall. Quiet reaches have reeds and gravel.
            let masonry = if side < 0 {
                (33.0..106.0).contains(&y)
            } else {
                (62.0..100.0).contains(&y)
            };
            let x = (bank * SCALE as f32) as i32 + side * 4;
            let g = grain(x, py);
            if masonry || g % 7 < 2 {
                let stone = p.tone([0x938570, 0x8b807c, 0x777b71][(g % 3) as usize]);
                let size = 3 + (g / 3 % 4) as i32;
                c.pixel_ellipse(x + side, py + 2, size, 3, mix(stone, p.shadow, 96));
                c.pixel_ellipse(x, py, size - 1, 3, stone);
                c.pixel_rect(x - 2, py - 2, 4, 1, mix(stone, p.light, 79));
            } else if g.is_multiple_of(11) {
                props::reeds(c, (x / SCALE + side * 3, py / SCALE), p);
            }
        }
    }
}

fn pier(c: &mut Canvas, (x, y, w, d): (i32, i32, i32, i32), p: Palette) {
    let base = y + d;
    let beam = p.tone(0x6c4b3d);
    let endgrain = p.tone(0x986647);
    let plank = p.tone(0xb58c61);
    lighting::shadow(
        c,
        (x + w / 2, base + 1),
        (w / 2, d / 4 + 1),
        6,
        p.lighting,
        false,
    );
    // Pilings continue below the deck, with short reflected highlights at the waterline.
    for col in [x + 2, x + w / 2, x + w - 4] {
        for z in [y, base - 1] {
            c.rect(col, z, 2, 7, beam);
            c.pixel_rect(col * SCALE, z * SCALE, 2, 6 * SCALE, endgrain);
            c.pixel_rect(
                (col - 1) * SCALE,
                (z + 6) * SCALE,
                8,
                1,
                mix(p.water, p.grass, 75),
            );
        }
    }
    c.polygon(
        [
            (x, base - 1),
            (x + w, base - 1),
            (x + w, base + 3),
            (x + 1, base + 3),
        ],
        beam,
    );
    c.polygon(
        [
            (x + w, y),
            (x + w, base + 3),
            (x + w - 2, base + 1),
            (x + w - 2, y),
        ],
        endgrain,
    );
    for col in (x + 3..x + w - 2).step_by(3) {
        let g = grain(col, y);
        c.pixel_rect(
            col * SCALE,
            (base + 2) * SCALE - 1,
            5,
            1,
            mix(beam, p.water, 64),
        );
        c.pixel_rect(col * SCALE, (base + 1) * SCALE, 2, 5, endgrain);
        c.pixel_rect(
            col * SCALE + 1,
            (base + 1) * SCALE + 2,
            1,
            1,
            mix(endgrain, beam, g % 112),
        );
    }
    c.rect(x, y, w, d, plank);
    for col in (x..x + w).step_by(3) {
        let width = (x + w - col).min(3);
        let g = grain(col, y);
        let tint = mix(plank, if g & 4 == 0 { beam } else { p.light }, g % 65);
        c.rect(col, y, width, d, tint);
        c.pixel_rect(col * SCALE, y * SCALE, 1, d * SCALE, beam);
        c.pixel_rect(
            col * SCALE + 2,
            y * SCALE + 4,
            1,
            3 + (g % (d as u32 * 2)) as i32,
            mix(tint, p.light, 68),
        );
        c.pixel_rect(col * SCALE + 4, (base - 1) * SCALE, 2, 1, beam);
    }
    c.pixel_rect(
        x * SCALE,
        (base - 1) * SCALE + 2,
        w * SCALE,
        1,
        p.tone(0xcfaa77),
    );
    for col in [x + 2, x + w - 4] {
        c.rect(col, y - 2, 2, 3, beam);
        c.pixel_rect(col * SCALE, (y - 2) * SCALE, 5, 2, endgrain);
    }
}

fn stone_bridge(c: &mut Canvas, p: Palette) {
    let (west, east, back, front) = (151 * SCALE, 199 * SCALE, 73 * SCALE, 86 * SCALE);
    let middle = (west + east) / 2;
    let rock = p.tone(0xa89678);
    let recess = p.tone(0x514b56);
    let rim = mix(rock, p.light, 79);
    for x in west..east {
        let distance = (x - middle).abs();
        let arch = if distance < 37 {
            18 - (distance * distance * 14 / (37 * 37))
        } else {
            0
        };
        let underside = front + 23 - arch;
        for y in front - 2..underside {
            let course = (y - front).div_euclid(5);
            let seam = (x + course.rem_euclid(2) * 5).rem_euclid(11) == 0;
            let block = grain(x.div_euclid(11), course);
            let surface = mix(rock, recess, 92 + (block % 50));
            let shade = if y == underside - 1 || (y - front).rem_euclid(5) == 4 || seam {
                mix(surface, recess, 112)
            } else {
                surface
            };
            c.pixel_rect(x, y, 1, 1, shade);
        }
    }
    let bump = |x: i32| {
        ((x - middle).abs() * (x - middle).abs() * 8) / ((east - middle) * (east - middle))
    };
    for x in west..east {
        let rise = bump(x);
        for y in back + rise / 2..front {
            let tile = trails::cobble(raster(x), raster(y), p);
            c.pixel_rect(x, y, 1, 1, mix(tile, rock, 51));
        }
        for y in [back - 2 + rise / 2, front - 4] {
            c.pixel_rect(x, y, 1, 4, recess);
            c.pixel_rect(x, y, 1, 2, if x.rem_euclid(10) == 0 { rock } else { rim });
        }
    }
    for x in [west + 4, west + 19, east - 19, east - 6] {
        for y in [back - 3, front - 6] {
            c.pixel_rect(x, y, 5, 7, rock);
            c.pixel_rect(x, y, 5, 2, rim);
        }
    }
}

fn river_steps(c: &mut Canvas, p: Palette) {
    let base = p.tone(0x87867b);
    let edge = p.tone(0x585d5b);
    let lit = mix(base, p.light, 75);
    for level in (0..5).rev() {
        let x = 201 - level * 2;
        let y = 110 + level;
        c.polygon([(x, y), (x + 5, y - 1), (x + 6, y + 4), (x, y + 5)], edge);
        c.polygon([(x, y), (x + 5, y - 1), (x + 5, y + 3), (x, y + 4)], base);
        c.stroke(
            x * SCALE,
            (y + 4) * SCALE,
            (x + 4) * SCALE,
            (y + 3) * SCALE,
            1,
            lit,
        );
    }
    props::reeds(c, (192, 109), p);
    props::reeds(c, (201, 120), p);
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
    let dark = p.tone(0x60483f);
    let wood = p.tone(0xb08258);
    lighting::shadow(c, (x + 11, y + 11), (11, 4), 11, p.lighting, false);
    lighting::pool(c, (x + 10, y + 12), (13, 7), 50, p.lighting);
    c.polygon(
        [
            (x + 2, y + 7),
            (x + 19, y + 7),
            (x + 21, y + 13),
            (x + 2, y + 13),
        ],
        dark,
    );
    c.polygon(
        [
            (x + 3, y + 9),
            (x + 19, y + 9),
            (x + 20, y + 12),
            (x + 3, y + 12),
        ],
        wood,
    );
    c.pixel_rect(
        (x + 2) * SCALE,
        (y + 9) * SCALE,
        18 * SCALE,
        2,
        mix(wood, p.light, 101),
    );
    for col in [x + 2, x + 20] {
        c.rect(col, y + 4, 1, 10, dark);
        c.pixel_rect(col * SCALE, (y + 4) * SCALE, 1, 9 * SCALE, wood);
    }
    for i in 0..5 {
        let produce = p.tone([0xd98165, 0xd9b265, 0x8e9e65, 0xe4c28b, 0xac727f][i as usize]);
        let xx = (x + 4 + i * 3) * SCALE;
        c.pixel_ellipse(xx, (y + 9) * SCALE - 3, 3, 2, produce);
        c.pixel_rect(xx - 2, (y + 9) * SCALE - 4, 2, 1, mix(produce, p.light, 97));
    }
    let (x, y) = (x * SCALE, y * SCALE);
    super::solid::surface(
        c,
        [
            (x + 10, y - 3),
            (x + 53, y - 3),
            (x + 67, y + 12),
            (x - 2, y + 12),
        ],
        [(0, 0), (60, 0), (60, 20), (0, 20)],
        |u, v| {
            let fabric = p.tone(if (u / 10) % 2 == 0 { color } else { 0xe7c99d });
            let seam = (u % 10 < 2) as u32 * 38;
            mix(
                fabric,
                if v < 7 { p.light } else { dark },
                if v < 7 { 29 } else { (v as u32 - 7) * 7 + seam },
            )
        },
    );
    for i in 0..6 {
        let fabric = p.tone(if i % 2 == 0 { color } else { 0xe7c99d });
        let edge = x - 2 + i * 11;
        c.pixel_polygon(
            [
                (edge, y + 11),
                (edge + 11, y + 11),
                (edge + 10, y + 16),
                (edge + 2, y + 16),
            ],
            mix(fabric, dark, 78),
        );
        c.pixel_rect(edge + 3, y + 12, 7, 1, mix(fabric, p.light, 57));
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

fn town(c: &mut Canvas, p: Palette, land: &mut Land) {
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
    water(c, p, Scene::Town);
    canal_masonry(c, p);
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
        (82, 135, 9),
        (138, 139, 11),
        (241, 139, 11),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    plaza(c, 226, 96, 24, 20, p);
    land.illuminate(
        c,
        p,
        &trees,
        &TOWN,
        &[
            ((175, 80), (22, 5), 5),
            ((90, 75), (10, 3), 7),
            ((119, 75), (10, 3), 7),
        ],
    );
    for house in TOWN {
        house.windows_light(c, p);
    }
    stone_bridge(c, p);
    river_steps(c, p);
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
    let stone = mix(p.path, p.shadow, 37);
    let pale = mix(stone, p.light, 85);
    c.ellipse(fx, fy + 2, 8, 5, mix(stone, p.shadow, 123));
    c.ellipse(fx, fy, 8, 5, stone);
    c.ellipse(fx, fy - 2, 8, 5, pale);
    c.ellipse(fx, fy - 2, 6, 4, mix(p.water, p.shadow, 51));
    c.pixel_ellipse(
        fx * SCALE - 3,
        (fy - 3) * SCALE,
        13,
        5,
        mix(p.water, p.grass, 91),
    );
    c.pixel_rect(fx * SCALE - 2, (fy - 5) * SCALE, 4, 5 * SCALE, stone);
    c.pixel_ellipse(
        fx * SCALE,
        (fy - 4) * SCALE + 2,
        6,
        3,
        mix(stone, p.shadow, 78),
    );
    c.pixel_ellipse(fx * SCALE, (fy - 4) * SCALE, 6, 3, pale);
    c.pixel_ellipse(fx * SCALE, (fy - 4) * SCALE - 1, 4, 1, p.water);
    props::bunting(c, (79, 66), 58, p);
    props::planter(c, (24, 46), 12, 0xda8f90, p);
    props::planter(c, (113, 48), 15, 0xb7a1cc, p);
    props::planter(c, (209, 48), 15, 0xe3a479, p);
    props::planter(c, (81, 104), 19, 0xe8ada4, p);
    props::planter(c, (121, 104), 14, 0xe3ae82, p);
    props::crate_of(c, (77, 79), 0xd99165, p);
    props::crate_of(c, (130, 79), 0xd5a0b2, p);
    props::bench(c, (109, 109), p, false);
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

fn forest(c: &mut Canvas, p: Palette, land: &mut Land) {
    flowers(c, (9, 78, 70, 27), p, &[0xe7bc8b, 0xcaa6bc, 0xddd4a0], 26);
    flowers(c, (204, 43, 29, 45), p, &[0xe0a793, 0xe7da9d], 24);
    paths(
        c,
        &[
            (&FOREST_WALK, 4),
            (&[(94, 67), (101, 67)], 3),
            (&[(94, 98), (101, 98)], 3),
            (&[(39, 110), (44, 106), (47, 105)], 2),
        ],
        p,
        Bed::Woodland,
    );
    water(c, p, Scene::Forest);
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
        (7, 85, 12),
        (58, 24, 9),
        (236, 95, 11),
        (160, 137, 11),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    land.illuminate(
        c,
        p,
        &trees,
        &[],
        &[((39, 88), (9, 7), 11), (FOREST_SPRING, (11, 3), 8)],
    );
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
    props::spring(c, FOREST_SPRING, p);
    for shore in [
        (126, 34),
        (179, 29),
        (201, 48),
        (206, 67),
        (204, 76),
        (207, 87),
        (187, 107),
        (146, 106),
        (116, 88),
    ] {
        props::reeds(c, shore, p);
    }
    for (x, y, r) in [
        (116, 91, 6),
        (134, 107, 7),
        (201, 93, 5),
        (211, 81, 4),
        (209, 75, 4),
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

fn meadow(c: &mut Canvas, p: Palette, land: &mut Land) {
    for plot in [
        (5, 45, 26, 60),
        (63, 4, 22, 13),
        (58, 87, 15, 53),
        (128, 126, 28, 18),
        (176, 130, 62, 14),
    ] {
        flowers(c, plot, p, &[0xe4b97c, 0xe7a1ae, 0xf2dfad, 0xb6a7cf], 16);
    }
    water(c, p, Scene::Meadow);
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
    farm::garden(c, p);
    let mut trees = [
        (4, 15, 14),
        (17, 31, 10),
        (89, 12, 9),
        (0, 111, 10),
        (32, 141, 9),
        (253, 14, 12),
        (253, 142, 14),
        (160, 139, 10),
        (13, 48, 8),
        (20, 62, 8),
        (12, 79, 8),
        (9, 93, 7),
        (240, 6, 10),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    land.illuminate(c, p, &trees, &[FARM], &[(farm::MILL_FOOT, (7, 5), 27)]);
    FARM.windows_light(c, p);
    FARM.draw(c, p);
    farm::lean_to(c, p);
    farm::mill(c, p);
    props::planter(c, (44, 54), 12, 0xd8a490, p);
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
    farm::well(c, (16, 105), p);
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
        if x <= 20 && (46..=95).contains(&y) {
            let fruit = p.tone(0xc48448);
            for (dx, dy) in [(-4, -3), (0, -6), (3, -4), (-2, 0), (4, 1)] {
                let (x, y) = ((x + dx) * SCALE, (y + dy) * SCALE);
                c.pixel_ellipse(x + 1, y + 1, 2, 2, mix(fruit, p.shadow, 139));
                c.pixel_ellipse(x, y, 2, 2, fruit);
                c.pixel_rect(x - 1, y - 1, 1, 1, mix(fruit, p.light, 103));
            }
        }
    }
}

fn campsite(c: &mut Canvas, (x, y): Point, p: Palette) {
    lighting::pool(c, (x, y), (24, 17), 118, p.lighting);
    let stone = mix(p.path, p.shadow, 76);
    let lit = mix(p.path, p.light, 89);
    c.ellipse(x, y + 1, 8, 5, p.shadow);
    c.ellipse(x, y, 8, 4, stone);
    c.ellipse(x, y - 1, 6, 3, p.tone(0x54423c));
    for (dx, dy, size) in [
        (-6, 0, 5),
        (5, 1, 5),
        (-4, 2, 4),
        (0, 3, 5),
        (3, 2, 4),
        (-4, -3, 4),
        (5, -2, 4),
    ] {
        let (xx, yy) = ((x + dx) * SCALE, (y + dy) * SCALE);
        c.pixel_ellipse(xx, yy, size, 3, mix(stone, p.shadow, 89));
        c.pixel_ellipse(xx - 1, yy - 2, size - 1, 2, lit);
    }
    c.line(x - 3, y - 1, x + 3, y + 1, p.tone(0x9b684f));
    c.line(x - 3, y + 1, x + 3, y - 1, p.tone(0x9b684f));
    c.rect(x - 10, y - 7, 9, 2, p.tone(0x9f7856));
}

fn snow(c: &mut Canvas, p: Palette, land: &mut Land) {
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
    water(c, p, Scene::Snow);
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
        (130, 35, 10),
        (239, 45, 11),
        (177, 141, 10),
        (155, 141, 9),
    ];
    trees.sort_unstable_by_key(|&(_, y, _)| y);
    land.illuminate(c, p, &trees, &LODGES, &[]);
    for house in LODGES {
        house.windows_light(c, p);
    }
    for house in LODGES {
        house.draw(c, p);
    }
    for (x, y, r) in trees {
        tree(c, x, y, r, p, true, true);
    }
    pier(c, (191, 132, 21, 7), p);
    for col in [192, 211] {
        c.pixel_rect(col * SCALE, 132 * SCALE - 2, 5, 2, p.grass);
        c.pixel_rect(col * SCALE, 138 * SCALE - 2, 5, 2, p.grass);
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
