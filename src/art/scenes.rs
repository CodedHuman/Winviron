use super::{
    Canvas, Color, Light, Random, SCALE, Scene, WORLD_HEIGHT as HEIGHT, WORLD_WIDTH as WIDTH,
    buildings::{Building, Style},
    mix,
};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub sky: Color,
    pub horizon: Color,
    pub cloud: Color,
    pub far: Color,
    pub middle: Color,
    pub near: Color,
    pub ground: Color,
    pub shadow: Color,
    pub grass: Color,
    pub path: Color,
    pub edge: Color,
    pub light: Color,
}

pub(super) fn palette(scene: Scene, light: Light) -> Palette {
    let (top, low, far, middle, near, ground, shadow, grass, path, edge) = match scene {
        Scene::Town => (
            0x689fb7, 0xf8c69d, 0x9299a1, 0x78868a, 0x546e69, 0x6e8966, 0x455b59, 0xa5a26d,
            0xc89776, 0x9b7665,
        ),
        Scene::Forest => (
            0x528f98, 0xe3d3a0, 0x91ad9b, 0x598a7f, 0x3d7169, 0x507454, 0x324f48, 0x859c5b,
            0xb29568, 0x806c56,
        ),
        Scene::Meadow => (
            0x5b9ebd, 0xf6d7a1, 0xb6b395, 0x8ea37b, 0x6d906a, 0x8ca759, 0x638245, 0xb6b966,
            0xc1a677, 0xa89159,
        ),
        Scene::Snow => (
            0x7697bc, 0xf6d5d1, 0xb7c1d5, 0x879db9, 0x5f7e9e, 0xd2dce1, 0xa3b6cc, 0xf3ece4,
            0xacbbcc, 0x8da4bf,
        ),
    };
    let tint = |color| match light {
        Light::Day => color,
        Light::Dusk => mix(color, 0x6f4b78, 101),
        Light::Night => mix(color, 0x192343, 156),
        Light::Local => unreachable!(),
    };
    let (sky, horizon, cloud, glow) = match light {
        Light::Day => (top, low, mix(low, 0xfff7db, 140), 0xffefbf),
        Light::Dusk => (
            0x50416d,
            if scene == Scene::Snow {
                0xe1a0ac
            } else {
                0xe39f82
            },
            0xd08487,
            0xffd398,
        ),
        Light::Night => (0x141d3d, 0x625478, 0x535676, 0xf5dfbb),
        Light::Local => unreachable!(),
    };
    Palette {
        sky,
        horizon,
        cloud,
        far: tint(far),
        middle: tint(middle),
        near: tint(near),
        ground: tint(ground),
        shadow: tint(shadow),
        grass: tint(grass),
        path: tint(path),
        edge: tint(edge),
        light: glow,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Props {
    pub chimneys: Vec<(i32, i32)>,
    pub lamps: Vec<(i32, i32)>,
    pub walks: Vec<(i32, i32, i32)>,         // left, right, baseline
    pub water: Option<(i32, i32, i32, i32)>, // center, radii
    pub mill: Option<(i32, i32)>,
    pub sheep: Vec<(i32, i32)>,
}

pub(super) fn paint(
    c: &mut Canvas,
    sky_mask: &mut [bool],
    scene: Scene,
    seed: u64,
    light: Light,
) -> Props {
    let p = palette(scene, light);
    let mut props = Props::default();
    let mut rng = Random(seed);
    c.pixels.fill(u32::MAX);
    match scene {
        Scene::Town => town(c, &mut rng, p, light, &mut props),
        Scene::Forest => forest(c, &mut rng, p, light, &mut props),
        Scene::Meadow => meadow(c, &mut rng, p, light, &mut props),
        Scene::Snow => snow(c, &mut rng, p, light, &mut props),
    }
    let mut backdrop = Canvas::new();
    sky(&mut backdrop, &mut Random(seed ^ 0xdc1783f0), p, light);
    for ((pixel, is_sky), backdrop) in c.pixels.iter_mut().zip(sky_mask).zip(backdrop.pixels) {
        *is_sky = *pixel == u32::MAX;
        if *is_sky {
            *pixel = backdrop;
        }
    }
    props
}

fn sky(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light) {
    for y in 0..90 * SCALE {
        let shade = (y / 6 * 6 * 256 / (90 * SCALE)) as u32;
        c.pixel_rect(0, y, WIDTH * SCALE, 1, mix(p.sky, p.horizon, shade));
        if y % 6 == 5 {
            for x in (y % 2..WIDTH * SCALE).step_by(2) {
                c.pixel_rect(x, y, 1, 1, mix(p.sky, p.horizon, (shade + 8).min(256)));
            }
        }
    }
    let x = rng.range(154, 193);
    let y = rng.range(22, 32);
    if light == Light::Night {
        for _ in 0..105 {
            let star_x = rng.range(1, WIDTH - 1);
            let y = rng.range(2, 64);
            let color = rng.pick(&[0x646783, 0x8883a0, 0xc0a2aa, 0xe9ceaf]);
            c.pixel_rect(star_x * SCALE, y * SCALE, 1 + rng.range(0, 2), 1, color);
            if rng.range(0, 17) == 0 {
                c.rect(star_x - 1, y, 3, 1, color);
                c.rect(star_x, y - 1, 1, 3, color);
            }
        }
        let sky = |y| {
            mix(
                p.sky,
                p.horizon,
                (y * SCALE / 6 * 6 * 256 / (90 * SCALE)) as u32,
            )
        };
        c.ellipse(x, y, 10, 10, mix(sky(y), p.light, 47));
        c.ellipse(x, y, 8, 8, p.light);
        for dy in -7i32..=7 {
            let span = (64 - dy * dy).isqrt();
            c.rect(x + 4 - span, y - 3 + dy, 2 * span + 1, 1, sky(y - 3 + dy));
        }
    } else {
        let radius = if light == Light::Day { 11 } else { 14 };
        let y = if light == Light::Day { y } else { y + 13 };
        c.ellipse(x, y, radius + 5, radius + 5, mix(p.horizon, p.light, 61));
        c.ellipse(x, y, radius, radius, p.light);
        c.rect(
            x - radius - 10,
            y + 5,
            radius * 2 + 15,
            1,
            mix(p.light, p.horizon, 70),
        );
    }
}

fn ridge(c: &mut Canvas, rng: &mut Random, y: i32, height: i32, spacing: i32, color: Color) {
    let mut left = rng.range(0, height);
    let mut right = rng.range(0, height);
    for x in 0..WIDTH {
        let step = x % spacing;
        let slope = (left * (spacing - step) + right * step) / spacing;
        let top = y - slope - rng.range(0, 2);
        c.rect(x, top, 1, HEIGHT - top, color);
        if step == spacing - 1 {
            left = right;
            right = rng.range(0, height);
        }
    }
}

fn distant_pines(c: &mut Canvas, rng: &mut Random, y: i32, size: i32, color: Color) {
    let mut x = -2;
    while x < WIDTH + 2 {
        let height = rng.range(size / 2, size);
        let base = y + rng.range(-2, 4);
        for row in 0..height {
            let w = (row * 4 / height).max(0);
            c.rect(x - w, base - height + row, 2 * w + 1, 1, color);
        }
        c.rect(x - 4, base - 2, 9, 8, color);
        x += rng.range(3, 6);
    }
}

fn pine(c: &mut Canvas, rng: &mut Random, x: i32, y: i32, size: i32, p: Palette, snow: bool) {
    let dark = mix(p.shadow, p.sky, 66);
    let green = mix(p.near, p.ground, 31);
    let shine = if snow {
        p.grass
    } else {
        mix(p.grass, p.near, 147)
    };
    c.ellipse(
        x + size / 8,
        y,
        (size / 3).max(2),
        (size / 11).max(1),
        p.shadow,
    );
    c.rect(x - 1, y - size / 2, 3, size / 2, mix(p.edge, dark, 88));
    for layer in (0..3).rev() {
        let top = y - size + size * layer / 5;
        let height = size * (5 + layer) / 11;
        for row in 0..height {
            let w = row * (5 + layer) / 15;
            c.rect(x - w, top + row, w * 2 + 1, 1, dark);
            c.rect(x - w + 1, top + row, w.max(1), 1, green);
        }
        for _ in 0..(height / 3).max(2) {
            let row = rng.range(2, height.max(3));
            let w = row * (5 + layer) / 15;
            c.rect(
                x - w + 1,
                top + row,
                rng.range(1, (w / 2).max(1) + 1),
                1,
                shine,
            );
        }
        if snow {
            let w = height * (5 + layer) / 17;
            c.line(
                x - w + 1,
                top + height - 4,
                x + w / 3,
                top + height - 2,
                shine,
            );
            c.line(
                x + w / 3 + 1,
                top + height - 2,
                x + w,
                top + height - 5,
                mix(shine, p.shadow, 54),
            );
        }
    }
}

fn broadleaf(c: &mut Canvas, rng: &mut Random, x: i32, y: i32, size: i32, p: Palette) {
    let ground = mix(p.shadow, p.near, 72);
    let bark = mix(p.edge, p.shadow, 146);
    let leaf = mix(p.near, p.ground, 94);
    let bright = mix(p.grass, leaf, 126);
    c.ellipse(x + size / 5, y + 1, size / 2, size / 9, ground);
    c.rect(
        x - size / 14,
        y - size * 3 / 4,
        (size / 8).max(2),
        size * 3 / 4,
        bark,
    );
    c.line(x, y - size / 4, x - size / 4, y - size / 2, bark);
    c.line(x + 2, y - size / 3, x + size / 3, y - size * 2 / 3, bark);
    c.rect(x - size / 12 - 1, y - size / 3, 1, size / 3, p.edge);
    c.ellipse(x, y - size * 3 / 4, size / 3, size / 3, ground);
    for (dx, dy, rx, ry) in [
        (-6, 0, 7, 5),
        (4, 2, 6, 5),
        (-3, 6, 7, 7),
        (4, 7, 6, 4),
        (0, 10, 6, 5),
    ] {
        let tx = x + dx * size / 20;
        let ty = y - size / 2 - dy * size / 20;
        let rx = (rx * size / 20).max(2);
        let ry = (ry * size / 20).max(2);
        c.ellipse(tx + 1, ty + 2, rx + 1, ry + 1, ground);
        c.ellipse(tx, ty, rx, ry, leaf);
        c.ellipse(
            tx - rx / 3,
            ty - ry / 2,
            rx / 2 + 1,
            (ry / 3).max(1),
            bright,
        );
        for _ in 0..(rx + ry) * 2 {
            let dx = rng.range(-rx * SCALE, rx * SCALE);
            let dy = rng.range(-ry * SCALE, ry * SCALE);
            let nx = f64::from(dx) / f64::from(rx * SCALE);
            let ny = f64::from(dy) / f64::from(ry * SCALE);
            if nx * nx + ny * ny < 0.83 {
                let color = if dy < 0 {
                    mix(bright, p.grass, rng.range(5, 103) as u32)
                } else {
                    mix(leaf, ground, rng.range(18, 124) as u32)
                };
                c.pixel_rect(
                    tx * SCALE + dx,
                    ty * SCALE + dy,
                    rng.range(1, 6),
                    rng.range(1, 3),
                    color,
                );
            }
        }
        c.pixel_rect(
            (tx - rx / 2) * SCALE,
            (ty - ry / 2) * SCALE,
            rng.range(3, 9),
            1,
            mix(bright, p.grass, 80),
        );
    }
}

fn terrain(c: &mut Canvas, rng: &mut Random, y: i32, p: Palette) {
    c.rect(0, y, WIDTH, HEIGHT - y, p.ground);
    // Fine stippling adds surface detail between the larger blades and stones.
    let mut detail = Random(rng.0 ^ 0xe8bf47);
    for _ in 0..1950 {
        let x = detail.range(0, WIDTH * SCALE);
        let at = detail.range(y * SCALE, HEIGHT * SCALE);
        let color = detail.pick(&[mix(p.ground, p.grass, 76), mix(p.ground, p.shadow, 91)]);
        c.pixel_rect(x, at, detail.range(1, 5), 1, color);
    }
    for _ in 0..900 {
        let x = rng.range(0, WIDTH);
        let at = rng.range(y, HEIGHT);
        let color = rng.pick(&[
            mix(p.ground, p.shadow, 75),
            mix(p.ground, p.grass, 58),
            p.shadow,
        ]);
        c.rect(x, at, rng.range(1, 5), 1, color);
    }
}

fn lamp(c: &mut Canvas, x: i32, y: i32, height: i32, p: Palette, light: Light) -> (i32, i32) {
    let top = y - height;
    let iron = mix(p.shadow, p.sky, 63);
    let glass = if light == Light::Day {
        mix(p.horizon, p.near, 107)
    } else {
        0xffbf7f
    };
    if light != Light::Day {
        c.ellipse(x, y, 6, 2, mix(p.path, glass, 87));
        c.ellipse(x, top + 3, 4, 4, mix(p.near, glass, 88));
    }
    c.rect(x, top + 3, 1, height - 2, iron);
    c.rect(x - 1, y - 1, 3, 2, iron);
    c.rect(x - 2, top, 5, 6, iron);
    c.polygon([(x - 3, top), (x, top - 3), (x + 3, top)], iron);
    c.rect(x - 1, top + 1, 3, 3, glass);
    c.pixel_rect(x * SCALE + 1, (top + 1) * SCALE, 1, 3 * SCALE, p.light);
    (x, top + 2)
}

fn fence(c: &mut Canvas, x: i32, y: i32, len: i32, p: Palette) {
    let wood = mix(p.edge, p.shadow, 123);
    c.rect(x, y - 5, len, 1, wood);
    c.pixel_rect(x * SCALE, (y - 5) * SCALE, len * SCALE, 1, p.path);
    c.rect(x, y - 2, len, 1, p.edge);
    for post in (x..x + len).step_by(6) {
        c.rect(post, y - 7, 2, 8, wood);
        c.pixel_rect(post * SCALE, (y - 7) * SCALE, 2 * SCALE, 1, p.path);
    }
}

fn town(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    let quay = rng.range(105, 113);
    ridge(c, rng, 69, 14, 34, p.far);
    let distant = mix(p.middle, p.sky, 85);
    let mut x = -5;
    while x < WIDTH {
        let w = rng.range(6, 14);
        let roof = rng.range(58, 76);
        c.rect(x, roof, w, 28, distant);
        c.polygon(
            [(x - 2, roof), (x + w / 2, roof - 5), (x + w + 1, roof)],
            distant,
        );
        if rng.range(0, 3) == 0 {
            c.rect(x + 2, roof - 7, 1, 6, distant);
        }
        c.pixel_rect(
            (x + 2) * SCALE,
            (roof + 4) * SCALE,
            3,
            2,
            mix(distant, p.horizon, 88),
        );
        x += w + rng.range(1, 4);
    }

    let pier = mix(p.path, p.shadow, 85);
    c.rect(0, quay - 17, WIDTH, 22, pier);
    for y in (quay - 14..quay + 3).step_by(2) {
        let stagger = y % 4 * 2;
        for x in (-4..WIDTH).step_by(7) {
            let rock = rng.pick(&[p.path, mix(p.path, p.horizon, 48), pier, p.edge]);
            c.pixel_rect((x + stagger) * SCALE, y * SCALE, rng.range(12, 20), 2, rock);
        }
    }

    let start = rng.range(-9, 12);
    let gap_at = rng.range(2, 5);
    let mut x = start;
    let mut slot = 0;
    while x < WIDTH - 3 {
        if slot == gap_at {
            let opening = rng.range(12, 21);
            let arch = mix(p.shadow, p.sky, 112);
            c.rect(x, quay - 23, opening, 13, arch);
            c.ellipse(x + opening / 2, quay - 23, opening / 2, 5, arch);
            for step in 0..5 {
                c.rect(x + step / 2, quay - 15 + step, opening - step, 1, pier);
            }
            x += opening;
        }
        let w = rng.range(23, 37);
        let y = quay - rng.range(10, 14);
        let house = Building {
            x,
            y,
            width: w,
            height: rng.range(24, 42),
            roof: rng.pick(&[0xad5d5d, 0x825965, 0x576d85, 0x765272, 0x8c7559]),
            wall: rng.pick(&[0xe6ae83, 0xe8cca1, 0xaac3ac, 0xc98d94, 0xc3b1b6]),
            style: rng.pick(&[Style::Timber, Style::Brick, Style::Shop]),
            snow: false,
        };
        props.chimneys.push(house.paint(c, rng, p, light));
        x += w + rng.range(3, 6);
        slot += 1;
    }
    let wall = mix(p.edge, p.shadow, 145);
    let cap = mix(p.path, p.light, 77);
    c.rect(0, quay + 2, WIDTH, 8, wall);
    c.rect(0, quay + 2, WIDTH, 2, cap);
    for y in (quay + 5..quay + 10).step_by(2) {
        for x in (y % 2 * 3..WIDTH).step_by(8) {
            c.pixel_rect(x * SCALE, y * SCALE, 18, 2, mix(wall, p.path, 63));
        }
    }
    let water_y = quay + 10;
    for y in water_y..HEIGHT {
        let depth = y - water_y;
        for x in 0..WIDTH {
            let sample_x = (x + (depth * 3 + x / 7) % 7 - 3).clamp(0, WIDTH - 1);
            let sample_y = (quay - 8 - depth * 2).max(0);
            let above = c.pixels[(sample_y * SCALE * (WIDTH * SCALE) + sample_x * SCALE) as usize];
            let base = mix(p.sky, p.near, 104);
            let reflection = if above == u32::MAX { p.horizon } else { above };
            let color = mix(base, reflection, (106 - depth * 2).max(24) as u32);
            c.rect(x, y, 1, 1, color);
        }
    }
    let water_color = mix(p.middle, p.horizon, 64);
    for _ in 0..310 {
        let x = rng.range(0, WIDTH * SCALE);
        let y = rng.range(water_y * SCALE, HEIGHT * SCALE);
        c.pixel_rect(
            x,
            y,
            rng.range(2, 21),
            1,
            mix(water_color, p.sky, rng.range(45, 130) as u32),
        );
    }
    for x in (rng.range(12, 31)..WIDTH - 14).step_by(44) {
        props.lamps.push(lamp(c, x, quay - 2, 13, p, light));
        c.rect(x - 1, quay + 3, 3, 10, wall);
        c.pixel_rect(x * SCALE, (quay + 3) * SCALE, 2, 7 * SCALE, p.path);
    }
    let shift = rng.range(-7, 8);
    props.walks.extend([
        (12, 102 + shift, quay),
        (105 + shift, 228, quay + 1),
        (48, 184, quay - 4),
    ]);
    props.water = Some((rng.range(95, 150), water_y + 10, 73, 6));
    for (x, y, w) in [(7, 144, 16), (242, 143, 15)] {
        c.polygon(
            [(x - w, y - 3), (x + w, y - 3), (x + w - 3, y), (x - w, y)],
            wall,
        );
        c.rect(x - w, y - 4, w * 2, 2, cap);
    }
}

fn forest(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    let shore_x = rng.range(113, 177);
    let shore_y = rng.range(111, 124);
    let rx = rng.range(53, 73);
    let ry = rng.range(22, 28);
    ridge(c, rng, 78, 29, 16, p.far);
    distant_pines(c, rng, 83, 28, p.middle);
    distant_pines(c, rng, 92, 33, p.near);
    terrain(c, rng, 86, p);
    for i in 0..18 {
        let x = (i * 15 + rng.range(-6, 7)).clamp(0, WIDTH);
        let y = rng.range(89, 101);
        let size = rng.range(23, 48);
        pine(c, rng, x, y, size, p, false);
    }
    let bank = mix(p.edge, p.shadow, 64);
    let deep = mix(p.sky, p.near, 151);
    let shallow = mix(deep, p.horizon, 81);
    let left_bank = rng.range(0, 80) as f64 * 0.08;
    let right_bank = rng.range(0, 80) as f64 * 0.08;
    for row in -ry * SCALE..=ry * SCALE {
        let t = f64::from(row) / f64::from(ry * SCALE);
        let half = f64::from(rx * SCALE) * (1.0 - t * t).sqrt();
        let lobe = |phase: f64| 1.0 + 0.14 * (t * 5.0 + phase).sin();
        let left = shore_x * SCALE - (half * lobe(left_bank)) as i32;
        let right = shore_x * SCALE + (half * lobe(right_bank)) as i32;
        let y = shore_y * SCALE + row;
        let rim = mix(bank, p.ground, ((t + 1.0) * 29.0) as u32);
        c.pixel_rect(left - 6, y, right - left + 12, 1, p.shadow);
        c.pixel_rect(left - 3, y, right - left + 6, 1, rim);
        c.pixel_rect(left, y, right - left, 1, shallow);
        let shelf = 8 + (t.abs() * 16.0) as i32;
        c.pixel_rect(left + shelf, y, right - left - shelf * 2, 1, deep);
        if row.rem_euclid(4) == 0 && right - left > 30 {
            let x = rng.range(left + 5, right - 7);
            c.pixel_rect(x, y, rng.range(2, 8), 1, mix(deep, shallow, 99));
        }
    }
    for _ in 0..10 {
        let x = shore_x + rng.range(-rx / 2, rx / 2);
        let y = shore_y + rng.range(-ry / 2, ry / 2);
        c.pixel_ellipse(
            x * SCALE,
            y * SCALE,
            rng.range(4, 9),
            3,
            mix(p.near, p.grass, 124),
        );
        c.pixel_rect(x * SCALE + 1, y * SCALE - 1, 3, 1, p.light);
    }
    let from_left = shore_x > 132;
    let land = if from_left {
        shore_x - rx - 10
    } else {
        shore_x + rx + 12
    };
    let end = if from_left {
        shore_x - rx / 2
    } else {
        shore_x + rx / 2
    };
    let bank_path = if from_left { -20 } else { WIDTH + 20 };
    let bend = (land + bank_path) / 2;
    c.polygon(
        [
            (land, shore_y - 12),
            (bend, shore_y - 1),
            (bank_path, shore_y + 20),
            (bank_path, shore_y + 27),
            (bend + if from_left { 4 } else { -4 }, shore_y + 9),
            (land, shore_y - 5),
        ],
        bank,
    );
    c.polygon(
        [
            (land, shore_y - 10),
            (bend, shore_y + 1),
            (bank_path, shore_y + 22),
            (bank_path, shore_y + 26),
            (bend + if from_left { 3 } else { -3 }, shore_y + 7),
            (land, shore_y - 6),
        ],
        mix(p.path, p.ground, 71),
    );
    let board = mix(p.path, p.edge, 97);
    let (a, b) = (land.min(end), land.max(end));
    let dock_y = shore_y - ry / 4;
    c.polygon(
        [
            (a, dock_y - 4),
            (b, dock_y - 4),
            (b, dock_y + 4),
            (a, dock_y + 3),
        ],
        board,
    );
    for x in (a..b).step_by(3) {
        c.pixel_rect(x * SCALE, (dock_y - 4) * SCALE, 1, 8 * SCALE, bank);
    }
    for x in [a + 2, b - 3] {
        c.rect(x, dock_y - 7, 2, 14, bank);
        c.pixel_rect(x * SCALE, (dock_y - 7) * SCALE, 2 * SCALE, 1, p.path);
    }
    props.water = Some((
        shore_x + if from_left { 11 } else { -10 },
        shore_y + 4,
        rx / 3,
        ry / 3,
    ));
    props.lamps.push(lamp(c, land, dock_y - 2, 12, p, light));
    for i in 0..17 {
        let x = if i % 2 == 0 {
            rng.range(-10, 45)
        } else {
            rng.range(212, 270)
        };
        let y = 96 + i * 3;
        let size = rng.range(26, 66);
        if i % 3 == 0 {
            pine(c, rng, x, y, size, p, false);
        } else {
            broadleaf(c, rng, x, y, size, p);
        }
    }
    for _ in 0..140 {
        let x = rng.range(0, WIDTH);
        let y = rng.range(95, 146);
        let dx = f64::from(x - shore_x) / f64::from(rx + 1);
        let dy = f64::from(y - shore_y) / f64::from(ry + 1);
        if dx * dx + dy * dy < 1.03 {
            continue;
        }
        let stem = rng.range(2, 7);
        let leaf = mix(p.grass, p.near, 51);
        c.line(x, y, x - 1, y - stem, p.shadow);
        c.pixel_ellipse(x * SCALE - 2, (y - stem + 1) * SCALE, 3, 1, leaf);
        c.pixel_ellipse(x * SCALE + 3, (y - stem + 3) * SCALE, 3, 1, leaf);
        if rng.range(0, 8) == 0 {
            c.ellipse(x - 1, y - stem, 2, 1, mix(0xe0907a, p.horizon, 69));
            c.pixel_rect((x - 2) * SCALE, (y - stem) * SCALE - 2, 2, 2, p.light);
        }
    }
}

fn meadow(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    let phase = f64::from(rng.range(0, 50)) / 8.0;
    let crest = rng.range(63, 77);
    let tone = mix(0xd1aa5d, p.grass, 122);
    for x in 0..WIDTH * SCALE {
        let wind = f64::from(x) / f64::from(35 * SCALE) + phase;
        let base = crest + (wind.sin() * 8.0) as i32;
        c.pixel_rect(x, base * SCALE, 1, (HEIGHT - base) * SCALE, p.far);
        let knoll = 80 + ((wind + 1.7).sin() * 10.0) as i32;
        c.pixel_rect(x, knoll * SCALE, 1, (HEIGHT - knoll) * SCALE, p.middle);
    }
    let field = rng.range(90, 101);
    terrain(c, rng, field + 5, p);
    let field_edge =
        |x: i32| field + (f64::from(x) / 35.0 + phase + 3.0).sin().mul_add(5.0, 0.0) as i32;
    for x in 0..WIDTH {
        let y = field_edge(x);
        c.rect(x, y, 1, field + 5 - y, mix(p.ground, p.grass, 40));
    }
    let pivot = rng.range(69, 179);
    let slope = rng.range(-50, 51);
    for i in -9..10 {
        let left = pivot + i * 13;
        let wide = pivot + i * 40 + slope;
        let band = if i % 2 == 0 {
            mix(tone, p.ground, 122)
        } else {
            mix(p.grass, p.ground, 145)
        };
        c.polygon(
            [
                (left, field_edge(left)),
                (left + 4, field_edge(left + 4)),
                (wide + 13, HEIGHT),
                (wide, HEIGHT),
            ],
            band,
        );
    }
    let left = rng.range(0, 2) == 0;
    let mill = if left {
        rng.range(51, 96)
    } else {
        rng.range(168, 205)
    };
    let barn = if left {
        rng.range(152, 192)
    } else {
        rng.range(25, 66)
    };
    let b = Building {
        x: barn,
        y: field + 15,
        width: rng.range(30, 41),
        height: 19,
        roof: 0x786c6a,
        wall: 0xb7795c,
        style: Style::Barn,
        snow: false,
    };
    b.paint(c, rng, p, light);
    fence(c, barn - 14, field + 19, b.width + 31, p);
    let t = field - 24;
    let foot = field + 12;
    let mill_stone = mix(p.path, p.light, 64);
    c.ellipse(mill + 3, foot, 22, 4, p.shadow);
    c.polygon(
        [
            (mill - 11, t),
            (mill + 11, t),
            (mill + 17, foot),
            (mill - 17, foot),
        ],
        mill_stone,
    );
    c.polygon(
        [
            (mill + 5, t),
            (mill + 11, t),
            (mill + 17, foot),
            (mill + 9, foot),
        ],
        p.edge,
    );
    for row in (t + 2..foot).step_by(3) {
        let taper = (row - t) / 6 + 11;
        c.pixel_rect(
            (mill - taper) * SCALE,
            row * SCALE,
            2 * taper * SCALE,
            1,
            p.edge,
        );
    }
    c.polygon(
        [
            (mill - 14, t),
            (mill - 8, t - 6),
            (mill, t - 11),
            (mill + 13, t),
        ],
        mix(p.edge, p.shadow, 96),
    );
    c.rect(mill - 5, foot - 11, 8, 11, p.shadow);
    c.rect(mill - 3, foot - 10, 4, 8, p.edge);
    c.rect(mill - 3, t + 16, 5, 5, p.shadow);
    c.pixel_rect((mill - 2) * SCALE, (t + 17) * SCALE, 7, 5, p.light);
    props.mill = Some((mill, t + 4));
    for i in 0..4 {
        props.sheep.push((
            if left { 127 } else { 112 } + i * rng.range(9, 16),
            rng.range(121, 137),
        ));
    }
    let flowers = [0xe6ae75, 0xebc49e, 0xd78fa0, 0xc0a6c8, p.light];
    for _ in 0..15 {
        let cx = rng.range(4, WIDTH - 4);
        let cy = rng.range(field + 23, HEIGHT + 3);
        let color = mix(
            rng.pick(&flowers),
            p.grass,
            if light == Light::Day { 32 } else { 68 },
        );
        for n in 0..rng.range(10, 27) {
            let x = cx + rng.range(-14, 15);
            let y = cy + rng.range(-7, 8);
            let h = rng.range(2, 7) + (y - field) / 13;
            let leaf = mix(p.shadow, p.grass, 58);
            c.line(x, y, x + 1, y - h / 2, leaf);
            c.pixel_rect((x + 1) * SCALE, (y - h) * SCALE, 1, h * SCALE, leaf);
            c.pixel_ellipse((x + 1) * SCALE, (y - h) * SCALE, n % 3 + 2, 2, color);
            c.pixel_rect((x + 1) * SCALE, (y - h) * SCALE, 2, 1, p.light);
        }
    }
}

fn snow(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    let peaks = [
        (36, rng.range(12, 34), rng.range(46, 62)),
        (102, rng.range(10, 31), rng.range(49, 75)),
        (157, rng.range(19, 41), rng.range(43, 71)),
        (213, rng.range(13, 37), rng.range(46, 70)),
    ];
    for (x, y, span) in peaks {
        let turn = x + span / 5;
        let skirt = 84;
        let snow = mix(p.grass, p.horizon, 55);
        c.polygon(
            [
                (x - span, skirt),
                (x - span / 3, y + 21),
                (x, y),
                (turn, y + 9),
                (x + span, skirt),
            ],
            p.far,
        );
        c.polygon(
            [
                (x, y),
                (turn, y + 9),
                (x + span, skirt),
                (x + 6, skirt),
                (x - 12, y + 30),
            ],
            p.middle,
        );
        c.polygon(
            [
                (x - span / 3, y + 21),
                (x, y),
                (turn, y + 9),
                (turn + 12, y + 27),
                (x + 7, y + 24),
                (x - 2, y + 32),
                (x - 9, y + 20),
            ],
            snow,
        );
        c.polygon(
            [
                (x, y),
                (turn, y + 9),
                (turn + 12, y + 27),
                (x + 7, y + 24),
                (x - 2, y + 32),
            ],
            mix(snow, p.middle, 110),
        );
    }
    // Small exposed ledges and wind-scoured streaks stay inside their rock face.
    let mut texture = Random(rng.0 ^ 0x74d5);
    for _ in 0..2600 {
        let x = texture.range(0, WIDTH * SCALE);
        let y = texture.range(17 * SCALE, 81 * SCALE);
        let index = (y * WIDTH * SCALE + x) as usize;
        let color = c.pixels[index];
        if color == p.far || color == p.middle {
            let highlight = mix(color, p.horizon, texture.range(9, 36) as u32);
            let length = texture.range(3, 18);
            for dx in 0..length {
                if x + dx >= WIDTH * SCALE || c.pixels[index + dx as usize] != color {
                    break;
                }
                c.pixels[index + dx as usize] = highlight;
            }
        }
    }
    ridge(c, rng, 85, 16, 37, p.near);
    distant_pines(c, rng, 88, 20, mix(p.near, p.sky, 40));
    terrain(c, rng, 88, p);
    let pond_x = rng.range(100, 148);
    let pond_y = rng.range(125, 132);
    let ice = mix(p.sky, p.shadow, 126);
    c.ellipse(pond_x, pond_y + 1, 94, 24, p.shadow);
    c.ellipse(pond_x - 7, pond_y, 87, 23, p.grass);
    c.ellipse(pond_x + 4, pond_y + 1, 86, 21, ice);
    c.ellipse(pond_x + 12, pond_y + 2, 77, 18, mix(ice, p.middle, 66));
    for i in 0..90 {
        let y = rng.range(-15, 18);
        let x = pond_x + rng.range(-60, 69);
        let glint = mix(ice, if i % 3 == 0 { p.grass } else { p.middle }, 131);
        c.pixel_rect(x * SCALE, (pond_y + y) * SCALE, rng.range(2, 24), 1, glint);
    }
    let lodge_x = if pond_x < 125 {
        rng.range(149, 172)
    } else {
        rng.range(37, 65)
    };
    let lodge = Building {
        x: lodge_x,
        y: 102,
        width: rng.range(41, 52),
        height: 29,
        roof: 0x8a5661,
        wall: 0xc28d72,
        style: Style::Lodge,
        snow: true,
    };
    props.chimneys.push(lodge.paint(c, rng, p, light));
    let cottage_x = if pond_x < 125 {
        rng.range(39, 70)
    } else {
        rng.range(175, 198)
    };
    let cottage = Building {
        x: cottage_x,
        y: 94,
        width: rng.range(22, 29),
        height: 17,
        roof: 0x675a78,
        wall: 0xbb8f7d,
        style: Style::Timber,
        snow: true,
    };
    props.chimneys.push(cottage.paint(c, rng, p, light));
    for side in 0..12 {
        let x = if side % 2 == 0 {
            rng.range(-8, 39)
        } else {
            rng.range(220, 265)
        };
        let y = 97 + side * 4;
        let size = rng.range(22, 52);
        pine(c, rng, x, y, size, p, true);
    }
    for x in [lodge_x - 5, cottage_x + 33] {
        props.lamps.push(lamp(c, x, 104, 12, p, light));
    }
    c.ellipse(lodge_x + 15, 110, 8, 2, p.grass);
    c.ellipse(lodge_x + 15, 106, 3, 4, p.grass);
    c.ellipse(lodge_x + 15, 101, 2, 2, p.grass);
    c.rect(lodge_x + 12, 98, 6, 1, p.near);
    c.dot(lodge_x + 17, 101, 0xd48668);
    props.water = Some((pond_x, pond_y, 60, 13));
    props.walks.push((pond_x - 47, pond_x + 51, pond_y));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_move_scene_landmarks_without_moving_them_when_lighting_changes() {
        let layout = |scene, seed, light| {
            let mut canvas = Canvas::new();
            let mut sky = vec![false; canvas.pixels.len()];
            paint(&mut canvas, &mut sky, scene, seed, light)
        };
        for scene in Scene::ALL {
            let day = layout(scene, 408, Light::Day);
            assert_eq!(day, layout(scene, 408, Light::Night));
            assert_ne!(day, layout(scene, 742, Light::Day), "{scene:?}");
        }
    }
}
