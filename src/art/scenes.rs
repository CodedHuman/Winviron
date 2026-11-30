use super::{
    Canvas, Color, Light, SCALE, Scene, WIDTH as PIXELS, WORLD_HEIGHT as HEIGHT,
    WORLD_WIDTH as WIDTH,
    buildings::{FARM, LODGES, TOWN},
    grain, mix,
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
            Light::Dusk => mix(color, 0x594264, 90),
            Light::Night => mix(color, 0x243457, 158),
        }
    }

    pub fn window(self) -> Color {
        if self.lighting == Light::Day {
            0xb7c9cd
        } else {
            0xffce88
        }
    }
}

pub(super) fn palette(scene: Scene, lighting: Light) -> Palette {
    let (ground, grass, leaf, shadow, path, water) = match scene {
        Scene::Town => (0x74846a, 0xa9ab75, 0x5d886c, 0x4d6263, 0xc7ab91, 0x558891),
        Scene::Forest => (0x587961, 0x849d67, 0x4f8266, 0x344e54, 0xb49b73, 0x487f83),
        Scene::Meadow => (0x959f65, 0xc0bd78, 0x728d5c, 0x646e53, 0xceae7b, 0x6d9a8c),
        Scene::Snow => (0xc9d5dc, 0xe2e4e1, 0x68928c, 0x7c9eaf, 0xadbfcc, 0x91b7ce),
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
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let height = (f64::from(x) * 0.045 + f64::from(y) * 0.063).sin()
                + (f64::from(x) * 0.11 - f64::from(y) * 0.051).sin() * 0.43;
            let contour = ((height + 1.45) * 2.7) as u32;
            let color = mix(p.ground, p.grass, contour * 11);
            c.rect(x, y, 1, 1, color);
            let sample = grain(x, y);
            if sample.is_multiple_of(11) {
                let fleck = mix(color, if snow { p.grass } else { p.shadow }, 58);
                c.pixel_rect(x * SCALE, y * SCALE + 1, 2 + (sample % 5) as i32, 1, fleck);
            }
            if !snow && sample.is_multiple_of(73) {
                c.pixel_rect(x * SCALE + 1, y * SCALE, 1, 4, p.leaf);
                c.pixel_rect(x * SCALE + 3, y * SCALE + 1, 1, 2, p.grass);
            }
        }
    }
}

fn path(c: &mut Canvas, nodes: &[Point], radius: i32, p: Palette, stone: bool) {
    let edge = mix(p.path, p.shadow, 121);
    for (width, color) in [(radius * 2 + 2, edge), (radius * 2, p.path)] {
        for pair in nodes.windows(2) {
            let [(x, y), (a, b)] = pair else {
                unreachable!()
            };
            c.stroke(
                x * SCALE,
                y * SCALE,
                a * SCALE,
                b * SCALE,
                width * SCALE,
                color,
            );
        }
    }
    if stone {
        for y in (0..HEIGHT).step_by(3) {
            for x in (y % 2 * 3..WIDTH).step_by(6) {
                for dx in 0..5 * SCALE {
                    let px = x * SCALE + dx;
                    if px < PIXELS && c.pixels[(y * SCALE * PIXELS + px) as usize] == p.path {
                        c.pixel_rect(px, y * SCALE, 1, 1, mix(p.path, edge, 135));
                    }
                }
                if c.pixels[(y * SCALE * PIXELS + x * SCALE) as usize] == p.path {
                    c.pixel_rect(x * SCALE, y * SCALE + 1, 1, 2 * SCALE, edge);
                }
            }
        }
    }
}

fn plaza(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, p: Palette) {
    let rim = mix(p.path, p.shadow, 103);
    c.rect(x - 1, y - 1, w + 2, h + 2, rim);
    c.rect(x, y, w, h, p.path);
    for row in (y + 2..y + h).step_by(4) {
        c.pixel_rect(x * SCALE, row * SCALE, w * SCALE, 1, rim);
        for col in (x + row % 3 * 2..x + w - 2).step_by(7) {
            let glint = mix(p.path, p.light, grain(col, row) % 72);
            c.pixel_rect(col * SCALE, row * SCALE + 2, 1, 3 * SCALE, rim);
            c.pixel_rect(col * SCALE + 3, row * SCALE + 2, 5, 1, glint);
        }
    }
}

fn tree(c: &mut Canvas, x: i32, y: i32, r: i32, p: Palette, pine: bool, snow: bool) {
    let edge = mix(p.shadow, p.leaf, 39);
    let leaf = p.leaf;
    let highlight = mix(leaf, p.grass, 88);
    c.ellipse(
        x + 4,
        y + 5,
        r + 6,
        (r * 3 / 5).max(3),
        mix(p.ground, p.shadow, 111),
    );
    c.ellipse(x + 3, y + 3, r + 3, (r / 2).max(3), p.shadow);
    c.rect(x - 2, y - 3, 4, 8, p.tone(0x886d5b));
    c.pixel_rect(x * SCALE - 3, y * SCALE + 1, 2, 3 * SCALE, p.tone(0xb0916e));
    if pine {
        for i in (0..3).rev() {
            let width = r * (5 + i) / 8;
            let top = y - r - r / 3 + i * r / 3;
            let foot = top + r * 3 / 4 + i * 2;
            c.polygon(
                [
                    (x, top),
                    (x - width, foot - 2),
                    (x - width / 3, foot),
                    (x + width / 3, foot + 1),
                    (x + width, foot - 2),
                ],
                edge,
            );
            c.polygon(
                [
                    (x - 1, top + 2),
                    (x - width + 1, foot - 3),
                    (x - width / 3, foot - 2),
                    (x + width / 2, foot - 1),
                    (x + width / 3, foot - 4),
                ],
                leaf,
            );
            c.polygon(
                [
                    (x - 1, top + 2),
                    (x - width / 2, foot - 5),
                    (x - width / 5, foot - 4),
                    (x + width / 4, foot - 5),
                    (x + width / 4, foot - 6),
                ],
                if snow { p.grass } else { highlight },
            );
            c.pixel_rect(
                (x - width / 3) * SCALE,
                (foot - 4) * SCALE,
                width * SCALE / 2,
                1,
                highlight,
            );
        }
    } else {
        let crown = y - r / 3;
        for (dx, dy, rz) in [
            (-r / 2, 1, 6),
            (r / 2, 0, 6),
            (0, r / 5, 9),
            (-r / 3, -r / 2, 7),
            (r / 3, -r / 2, 7),
            (0, -r / 3, 8),
        ] {
            let rx = (r * rz / 13).max(3);
            let ry = (rx * 3 / 4).max(2);
            c.ellipse(x + dx + 1, crown + dy + 2, rx + 1, ry + 1, edge);
            c.ellipse(x + dx, crown + dy, rx, ry, leaf);
            c.ellipse(
                x + dx - 1,
                crown + dy - 2,
                (rx - 2).max(2),
                (ry - 3).max(1),
                highlight,
            );
            for col in -rx / 2..rx / 2 {
                let g = grain(x + col + dx, crown + dy);
                c.pixel_rect(
                    (x + dx + col) * SCALE,
                    (crown + dy - 1) * SCALE - (g % 6) as i32,
                    2 + (g % 3) as i32,
                    1,
                    mix(highlight, p.grass, g % 86),
                );
            }
        }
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
    let edge = mix(p.water, p.shadow, 88);
    let pale = mix(p.water, p.grass, 104);
    c.pixel_rect(left - 4, y, right - left + 8, 1, p.shadow);
    c.pixel_rect(left - 2, y, right - left + 4, 1, pale);
    c.pixel_rect(left, y, right - left, 1, edge);
    c.pixel_rect(left + 5, y, right - left - 10, 1, p.water);
    if y % 3 == 0 && right - left > 30 {
        let gap = (grain(left / 3, y) % (right - left - 20) as u32) as i32;
        c.pixel_rect(
            left + 7 + gap,
            y,
            if ice { 13 } else { 9 },
            1,
            mix(p.water, pale, 96),
        );
    }
}

fn water_lines(c: &mut Canvas, area: (i32, i32, i32, i32), p: Palette) {
    let (x, y, w, h) = area;
    let tint = mix(p.water, p.grass, 74);
    for row in (y * SCALE + 2..(y + h) * SCALE).step_by(6) {
        for left in (x * SCALE..(x + w) * SCALE).step_by(29) {
            let g = grain(left, row);
            let from = left + (g % 21) as i32;
            for col in from..from + 4 + (g % 17) as i32 {
                if col < PIXELS && c.pixels[(row * PIXELS + col) as usize] == p.water {
                    c.pixel_rect(col, row, 1, 1, tint);
                }
            }
        }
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
    water_lines(
        c,
        (at.0 - radii.0, at.1 - radii.1, radii.0 * 2, radii.1 * 2),
        p,
    );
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

fn glow(c: &mut Canvas, (x, y): Point, tint: Color) {
    let (x, y) = (x * SCALE, y * SCALE);
    for dy in -13..=13 {
        for dx in -24..=24 {
            let falloff = f64::from(dx * dx) / 576.0 + f64::from(dy * dy) / 169.0;
            if falloff < 1.0 {
                c.shade_pixel(x + dx, y + dy, tint, ((1.0 - falloff) * 99.0) as u32);
            }
        }
    }
}

fn lamp(c: &mut Canvas, (x, y): Point, p: Palette) {
    let base = p.tone(0x4f4149);
    if p.lighting != Light::Day {
        glow(c, (x, y + 1), 0xedb378);
    }
    c.rect(x, y - 5, 1, 7, base);
    c.rect(x - 2, y - 8, 5, 5, base);
    c.rect(x - 1, y - 7, 3, 3, p.window());
    c.pixel_rect(x * SCALE + 1, (y - 7) * SCALE, 1, 3 * SCALE, p.light);
    c.pixel_ellipse(x * SCALE, (y - 8) * SCALE, 6, 2, base);
}

fn stalls(c: &mut Canvas, x: i32, y: i32, color: Color, p: Palette) {
    let outline = p.tone(0x65504b);
    c.ellipse(x + 8, y + 9, 13, 5, p.shadow);
    c.rect(x + 1, y + 2, 20, 10, outline);
    c.rect(x + 2, y + 7, 18, 4, p.tone(0xcba279));
    for i in 0..3 {
        c.rect(
            x + 4 + i * 5,
            y + 7,
            3,
            2,
            p.tone([0xd5896b, 0xa19b73, 0xc98a9a][i as usize]),
        );
    }
    c.polygon(
        [(x, y + 7), (x + 3, y), (x + 19, y), (x + 22, y + 7)],
        outline,
    );
    for i in 0..5 {
        let tint = if i % 2 == 0 {
            p.tone(color)
        } else {
            p.tone(0xe7c3a0)
        };
        c.polygon(
            [
                (x + 3 + i * 3, y + 1),
                (x + 6 + i * 3, y + 1),
                (x + 5 + i * 4, y + 7),
                (x + 1 + i * 4, y + 7),
            ],
            tint,
        );
    }
}

fn town(c: &mut Canvas, p: Palette) {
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
    water_lines(c, (144, 0, 61, HEIGHT), p);
    path(
        c,
        &[(0, 57), (64, 57), (73, 66), (137, 66), (151, 79)],
        6,
        p,
        true,
    );
    path(
        c,
        &[
            (60, 144),
            (60, 107),
            (76, 95),
            (87, 90),
            (136, 90),
            (151, 79),
        ],
        5,
        p,
        true,
    );
    path(c, &[(199, 79), (218, 79), (236, 62), (256, 62)], 5, p, true);
    path(c, &[(218, 79), (223, 109), (256, 121)], 4, p, true);
    plaza(c, 76, 66, 66, 36, p);
    pier(c, (151, 73, 48, 13), p);
    for house in TOWN {
        house.draw(c, p);
    }
    for (x, y, r) in [
        (0, 26, 14),
        (5, 78, 12),
        (62, 81, 9),
        (57, 132, 13),
        (128, 124, 13),
        (144, 8, 15),
        (210, 135, 13),
        (246, 20, 13),
        (252, 91, 13),
    ] {
        tree(c, x, y, r, p, false, false);
    }
    stalls(c, 80, 69, 0xaf687d, p);
    stalls(c, 109, 69, 0x5f998d, p);
    c.ellipse(108, 90, 9, 5, p.shadow);
    c.ellipse(107, 88, 8, 5, mix(p.path, p.grass, 124));
    c.ellipse(107, 88, 6, 3, p.water);
    c.rect(106, 84, 2, 4, p.path);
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
    path(c, &winding, 5, p, false);
    pier(c, (94, 61, 21, 9), p);
    pier(c, (96, 93, 17, 8), p);
    for (x, y, r) in [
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
    ] {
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
    path(
        c,
        &[
            (131, 0),
            (128, 48),
            (116, 67),
            (68, 74),
            (48, 90),
            (46, 144),
        ],
        5,
        p,
        false,
    );
    path(
        c,
        &[(116, 67), (156, 76), (195, 82), (256, 72)],
        4,
        p,
        false,
    );
    for (x, y, w, h, color) in [
        (151, 13, 49, 42, 0xa58db2),
        (207, 20, 36, 41, 0xd6ae72),
        (73, 94, 57, 46, 0xc2a97b),
        (139, 97, 45, 27, 0xaa8cbd),
    ] {
        let soil = p.tone(0x9e815e);
        c.rect(x - 1, y - 1, w + 2, h + 2, p.shadow);
        c.rect(x, y, w, h, soil);
        for row in (y + 4..y + h).step_by(6) {
            c.rect(x + 2, row - 2, w - 4, 4, mix(soil, p.path, 104));
            for col in (x + 5..x + w - 2).step_by(4) {
                c.pixel_ellipse(col * SCALE, row * SCALE, 4, 3, p.tone(color));
                c.pixel_rect(
                    col * SCALE - 2,
                    row * SCALE - 3,
                    4,
                    1,
                    mix(p.tone(color), p.light, 48),
                );
                c.pixel_rect(col * SCALE, row * SCALE, 2, 3, p.leaf);
            }
        }
    }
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
    for row in (my + 2..my + 14).step_by(3) {
        c.pixel_rect(
            (mx - 7) * SCALE,
            row * SCALE,
            14 * SCALE,
            1,
            mix(stone, p.shadow, 52),
        );
    }
    c.rect(mx - 2, my + 8, 4, 7, p.tone(0x856553));
    fence(c, 194, 93, 57, 37, p);
    for (x, y, r) in [
        (4, 15, 14),
        (17, 31, 10),
        (89, 12, 9),
        (2, 139, 16),
        (17, 121, 11),
        (253, 14, 12),
        (253, 142, 14),
        (160, 139, 10),
    ] {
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
    for (x, y) in [(29, 68), (32, 71), (156, 59), (169, 59)] {
        let box_color = p.tone(0xaf8062);
        c.rect(x, y, 4, 4, box_color);
        c.pixel_rect(x * SCALE, y * SCALE, 4 * SCALE, 2, p.path);
    }
}

fn campsite(c: &mut Canvas, (x, y): Point, p: Palette) {
    if p.lighting != Light::Day {
        glow(c, (x, y), 0xffb179);
    }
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
    lake(c, (170, 91), (55, 37), p, true);
    let tint = mix(p.water, p.grass, 100);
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
    path(
        c,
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
        p,
        false,
    );
    path(c, &[(67, 76), (64, 64)], 4, p, false);
    path(
        c,
        &[(96, 78), (121, 46), (165, 43), (217, 54), (243, 55)],
        4,
        p,
        false,
    );
    for house in LODGES {
        house.draw(c, p);
    }
    for (x, y, r) in [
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
    ] {
        tree(c, x, y, r, p, true, true);
    }
    for point in [(27, 87), (81, 76), (118, 109), (227, 60), (223, 128)] {
        lamp(c, point, p);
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
