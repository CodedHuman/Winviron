use super::{
    Canvas, Color, Light, Random, SCALE, Scene, WORLD_HEIGHT as HEIGHT, WORLD_WIDTH as WIDTH, mix,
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

#[derive(Default)]
pub(super) struct Props {
    pub chimneys: Vec<(i32, i32)>,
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
        Scene::Forest => forest(c, &mut rng, p),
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
        c.rect(
            tx - rx / 2,
            ty - ry / 2,
            rng.range(1, 4),
            1,
            mix(bright, p.grass, 71),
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

struct Trail {
    start: i32,
    origin: i32,
    bend: i32,
    end: i32,
    span: i32,
}

impl Trail {
    fn at(&self, y: i32) -> (i32, i32) {
        let t = (y - self.start) * 256 / (HEIGHT - self.start);
        let inv = 256 - t;
        let x =
            (inv * inv * self.origin + 2 * inv * t * self.bend + t * t * self.end) / (256 * 256);
        let width = 2 + self.span * t * t / (256 * 256);
        (x, width)
    }

    fn paint(&self, c: &mut Canvas, rng: &mut Random, p: Palette) {
        for y in self.start..HEIGHT {
            let (x, half) = self.at(y);
            c.rect(x - half - 2, y, 2 * half + 5, 1, p.edge);
            c.rect(x - half, y, 2 * half + 1, 1, p.path);
            c.rect(x - half + 1, y, 2, 1, mix(p.path, p.grass, 63));
            for _ in 0..half / 8 + 1 {
                c.rect(
                    x + rng.range(-half, half),
                    y,
                    rng.range(1, 4),
                    1,
                    mix(p.path, p.edge, 60),
                );
            }
        }
    }

    fn off_path(&self, x: i32, y: i32) -> bool {
        let (center, half) = self.at(y);
        (x - center).abs() > half + 3
    }
}

fn flowers(
    c: &mut Canvas,
    rng: &mut Random,
    trail: &Trail,
    p: Palette,
    colors: &[Color],
    count: i32,
) {
    for _ in 0..count {
        let y = rng.range(trail.start + 6, HEIGHT + 1);
        let x = rng.range(0, WIDTH);
        if !trail.off_path(x, y) {
            continue;
        }
        let h = 1 + (y - trail.start) / 24;
        let color = rng.pick(colors);
        c.rect(x, y - h, 1, h + 1, p.shadow);
        c.dot(x, y - h - 1, color);
        if h > 2 {
            c.rect(x - 1, y - h, 3, 1, color);
            c.dot(x, y - h, p.light);
            c.dot(x + 1, y - 1, p.grass);
        }
    }
}

struct Cottage {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    roof: Color,
    wall: Color,
    snow: bool,
}

impl Cottage {
    fn paint(&self, c: &mut Canvas, rng: &mut Random, p: Palette, light: Light) -> (i32, i32) {
        let Self {
            x,
            y,
            w,
            h,
            roof,
            wall,
            snow,
        } = *self;
        let wood = mix(p.shadow, 0x392938, 140);
        let sun_wall = if light == Light::Day {
            wall
        } else {
            mix(wall, p.sky, 83)
        };
        let tiles = if light == Light::Day {
            roof
        } else {
            mix(roof, p.sky, 102)
        };
        let side = mix(sun_wall, wood, 78);
        let frame = mix(sun_wall, wood, 158);
        let pane = if light == Light::Day {
            0x607782
        } else {
            0xffbd72
        };
        let roof_top = y - h - w / 2;
        c.ellipse(x + w / 2, y, w * 2 / 3, (w / 7).max(2), p.shadow);
        c.rect(x - 2, y - h, w + 4, h + 1, wood);
        c.rect(x, y - h, w, h, sun_wall);
        c.rect(x + w * 3 / 4, y - h, (w + 3) / 4, h, side);
        c.rect(x, y - 3, w, 2, side);
        for row in (y - h + 3..y - 4).step_by(3) {
            c.rect(x + 1, row, w - 2, 1, mix(sun_wall, side, 108));
            c.dot(x + rng.range(1, w - 1), row - 1, side);
        }
        c.rect(x + w * 3 / 4, roof_top - 1, 4, w / 3 + 5, wood);
        c.rect(x + w * 3 / 4 + 1, roof_top, 2, w / 3, side);
        c.rect(x + w * 3 / 4 - 1, roof_top - 2, 6, 2, side);
        for row in 0..=w / 2 + 1 {
            let center = x + w / 2;
            let shade = if row % 3 == 0 {
                mix(tiles, wood, 58)
            } else {
                tiles
            };
            c.rect(center - row - 1, roof_top + row, 2 * row + 3, 1, wood);
            c.rect(center - row, roof_top + row, row * 2 + 1, 1, shade);
            c.rect(
                center + row / 2,
                roof_top + row,
                row / 2 + 1,
                1,
                mix(shade, wood, 58),
            );
            if snow && (row < 4 || row % 5 < 2) {
                c.rect(center - row, roof_top + row, row + 1, 1, p.grass);
            }
        }
        c.rect(x - 3, y - h + 2, w + 6, 2, wood);
        if snow {
            c.rect(x - 3, y - h + 2, w / 2 + 3, 1, p.grass);
        }
        let door = x + w / 2 - 2;
        c.rect(door - 1, y - 9, 7, 9, frame);
        c.rect(door, y - 8, 5, 8, mix(tiles, wood, 120));
        c.dot(door + 3, y - 4, p.light);
        c.rect(door - 2, y, 9, 1, p.edge);
        for window in [x + 2, x + w - 8] {
            c.rect(window, y - 10, 6, 6, frame);
            c.rect(window + 1, y - 9, 4, 4, pane);
            c.rect(window + 3, y - 9, 1, 4, frame);
            c.rect(window - 1, y - 4, 8, 1, if snow { p.grass } else { wood });
            if !snow && w > 24 {
                c.rect(window, y - 5, 6, 1, 0x996653);
                c.dot(window + 1, y - 6, 0xf49491);
                c.dot(window + 4, y - 6, 0xe7ab7c);
            }
        }
        (x + w * 3 / 4 + 2, roof_top - 2)
    }
}

fn lamp(c: &mut Canvas, x: i32, y: i32, height: i32, p: Palette, light: Light) {
    let iron = mix(p.shadow, 0x23243c, 133);
    let glow = if light == Light::Day {
        0xd5bd8b
    } else {
        0xffca7f
    };
    if light != Light::Day {
        c.ellipse(x, y - height + 3, 5, 5, mix(p.near, glow, 73));
        c.ellipse(x, y, 6, 2, mix(p.path, glow, 111));
    }
    c.rect(x, y - height, 1, height, iron);
    c.rect(x - 2, y - height + 1, 5, 5, iron);
    c.rect(x - 1, y - height + 2, 3, 3, glow);
    c.rect(x - 1, y - height, 3, 1, iron);
    c.rect(x - 1, y - 1, 3, 1, iron);
}

fn fence(c: &mut Canvas, x: i32, y: i32, len: i32, p: Palette) {
    let wood = mix(p.edge, p.shadow, 123);
    c.rect(x, y - 5, len, 1, wood);
    c.rect(x, y - 2, len, 1, p.edge);
    for post in (x..x + len).step_by(6) {
        c.rect(post, y - 7, 2, 8, wood);
        c.dot(post, y - 7, p.path);
    }
}

fn town(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    ridge(c, rng, 74, 23, 31, p.far);
    ridge(c, rng, 81, 18, 26, p.middle);
    distant_pines(c, rng, 82, 13, p.near);
    terrain(c, rng, 81, p);
    for x in [9, 29, 226, 247] {
        let y = rng.range(94, 103);
        let size = rng.range(17, 29);
        broadleaf(c, rng, x, y, size, p);
    }
    let lane = Trail {
        start: 82,
        origin: 139,
        bend: 171,
        end: 114,
        span: 24,
    };
    lane.paint(c, rng, p);
    c.rect(26, 108, 192, 2, p.edge);
    c.rect(19, 110, 209, 7, p.path);
    c.rect(26, 117, 195, 2, p.edge);
    for row in 0..3 {
        for x in (26..219).step_by(6) {
            c.rect(
                x + row % 2 * 3,
                110 + row * 3,
                4,
                1,
                mix(p.path, p.grass, 76),
            );
        }
    }
    for (x, y, width, house_height, roof, wall) in [
        (45, 104, 29, 19, 0xa65056, 0xe4b291),
        (88, 108, 36, 23, 0x696083, 0xf1c99c),
        (167, 107, 28, 19, 0xab6353, 0xe9bc9d),
        (205, 103, 22, 15, 0x586d76, 0xd5b093),
    ] {
        let house = Cottage {
            x: x + rng.range(-3, 4),
            y,
            w: width + rng.range(-2, 3),
            h: house_height,
            roof,
            wall,
            snow: false,
        };
        props.chimneys.push(house.paint(c, rng, p, light));
    }
    for x in [33, 78, 153, 200, 232] {
        lamp(c, x, 112, 11, p, light);
    }
    let heart = mix(p.light, 0xf0a18b, 100);
    for x in 80..154 {
        let y = 96 + ((x - 80) * (154 - x) / 185);
        c.dot(x, y, p.shadow);
        if x % 7 == 0 {
            c.rect(x, y + 1, 2, 1, heart);
        }
    }
    fence(c, 18, 121, 56, p);
    fence(c, 182, 120, 59, p);
    flowers(c, rng, &lane, p, &[0xd99893, 0xe6c27e, p.grass], 42);
    broadleaf(c, rng, 17, 147, 43, p);
    broadleaf(c, rng, 244, 151, 39, p);
}

fn forest(c: &mut Canvas, rng: &mut Random, p: Palette) {
    ridge(c, rng, 75, 25, 22, p.far);
    ridge(c, rng, 85, 23, 27, p.middle);
    distant_pines(c, rng, 88, 21, p.near);
    terrain(c, rng, 88, p);
    let trail = Trail {
        start: 87,
        origin: 137,
        bend: 197,
        end: 88,
        span: 30,
    };
    trail.paint(c, rng, p);
    for (x, y, size) in [
        (63, 96, 28),
        (98, 96, 24),
        (192, 98, 28),
        (219, 97, 33),
        (35, 111, 42),
        (235, 117, 47),
    ] {
        let dx = rng.range(-2, 3);
        pine(c, rng, x + dx, y, size, p, false);
    }
    for (x, y) in [
        (111, 111),
        (193, 114),
        (53, 124),
        (218, 129),
        (123, 135),
        (34, 139),
    ] {
        let radius = rng.range(3, 7);
        c.ellipse(x, y, radius, 2, p.shadow);
        c.ellipse(x - 1, y - 2, radius - 1, 2, p.middle);
        c.rect(x - 3, y - 3, 3, 1, p.grass);
    }
    for (x, y, size) in [(2, 137, 68), (46, 151, 48), (248, 145, 63)] {
        broadleaf(c, rng, x, y, size, p);
    }
    flowers(c, rng, &trail, p, &[0xdd8f76, 0xddba92, p.grass], 85);
    for (x, y) in [(75, 131), (181, 124), (209, 138), (151, 126)] {
        c.rect(x, y - 2, 1, 3, 0xe6cfab);
        c.ellipse(x, y - 3, 2, 1, 0xb76556);
        c.dot(x - 1, y - 4, 0xe6cfab);
    }
    // A little pool in the foreground, with shallows and stepping stones.
    c.ellipse(199, 133, 35, 9, p.shadow);
    c.ellipse(187, 133, 25, 6, mix(p.near, p.sky, 164));
    c.ellipse(209, 132, 21, 7, mix(p.near, p.sky, 164));
    c.ellipse(200, 133, 27, 6, mix(p.near, p.sky, 134));
    c.rect(174, 133, 17, 1, mix(p.near, p.horizon, 105));
    c.rect(207, 136, 15, 1, mix(p.near, p.horizon, 95));
    for (x, y) in [(172, 128), (224, 129), (216, 139), (183, 140)] {
        c.ellipse(x, y, 3, 1, p.middle);
        c.pixel_rect(x * SCALE - 3, y * SCALE - 1, 6, 1, p.grass);
    }
    for (x, y) in [(170, 136), (175, 139), (217, 140), (226, 134)] {
        c.line(x, y, x - 1, y - 4, p.shadow);
        c.pixel_rect(x * SCALE - 3, (y - 5) * SCALE, 3, 4, p.edge);
        c.pixel_rect(x * SCALE + 2, y * SCALE - 6, 1, 7, p.grass);
    }
    let x = 112;
    c.rect(x, 95, 2, 9, p.shadow);
    c.rect(x - 5, 94, 12, 4, p.edge);
    c.dot(x + 7, 95, p.edge);
    c.rect(x - 2, 95, 6, 1, p.path);
}

fn meadow(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    ridge(c, rng, 78, 20, 40, p.far);
    ridge(c, rng, 89, 19, 32, p.middle);
    ridge(c, rng, 92, 9, 37, p.near);
    terrain(c, rng, 94, p);
    for (x, y, w) in [
        (8, 105, 33),
        (81, 115, 47),
        (223, 108, 43),
        (221, 133, 66),
        (17, 135, 31),
    ] {
        c.ellipse(x, y, w, 3, mix(p.grass, p.ground, 142));
        c.ellipse(x + 4, y + 4, w / 2, 1, p.grass);
    }
    let trail = Trail {
        start: 94,
        origin: 154,
        bend: 83,
        end: 148,
        span: 32,
    };
    trail.paint(c, rng, p);
    broadleaf(c, rng, 51, 115, 41, p);
    broadleaf(c, rng, 33, 111, 22, p);
    props.chimneys.push(
        Cottage {
            x: 165,
            y: 101,
            w: 26,
            h: 15,
            roof: 0xa76052,
            wall: 0xe5c89b,
            snow: false,
        }
        .paint(c, rng, p, light),
    );
    fence(c, 183, 106, 45, p);
    c.ellipse(88, 105, 7, 2, p.shadow);
    c.line(81, 105, 86, 83, p.edge);
    c.line(91, 105, 86, 83, p.shadow);
    c.line(83, 98, 89, 98, p.edge);
    c.line(84, 91, 88, 91, p.edge);
    c.line(83, 103, 89, 98, p.edge);
    c.line(84, 97, 88, 91, p.edge);
    flowers(
        c,
        rng,
        &trail,
        p,
        &[p.grass, 0xf2cc82, 0xe693a1, 0xe9ddac],
        200,
    );
    for (x, y) in [(7, 140), (22, 143), (235, 141), (245, 139), (253, 146)] {
        c.line(x, y + 5, x - 2, y - 5, p.shadow);
        c.rect(x - 3, y - 6, 2, 4, p.path);
        c.dot(x - 3, y - 7, p.light);
    }
}

fn snow(c: &mut Canvas, rng: &mut Random, p: Palette, light: Light, props: &mut Props) {
    ridge(c, rng, 80, 34, 34, p.far);
    ridge(c, rng, 88, 17, 27, p.middle);
    distant_pines(c, rng, 92, 22, p.near);
    terrain(c, rng, 93, p);
    for (x, y, w) in [
        (20, 104, 38),
        (63, 117, 44),
        (201, 104, 29),
        (226, 130, 48),
        (42, 138, 57),
    ] {
        c.ellipse(x, y, w, 3, p.grass);
        c.ellipse(x + 5, y + 4, w / 2, 1, p.shadow);
    }
    let trail = Trail {
        start: 99,
        origin: 130,
        bend: 170,
        end: 94,
        span: 19,
    };
    trail.paint(c, rng, p);
    for (x, y, size) in [
        (37, 110, 38),
        (57, 105, 30),
        (196, 107, 41),
        (218, 112, 50),
        (235, 106, 25),
    ] {
        let dx = rng.range(-4, 5);
        pine(c, rng, x + dx, y, size, p, true);
    }
    props.chimneys.push(
        Cottage {
            x: 103,
            y: 105,
            w: 34,
            h: 20,
            roof: 0x9b5965,
            wall: 0xe0b4a1,
            snow: true,
        }
        .paint(c, rng, p, light),
    );
    props.chimneys.push(
        Cottage {
            x: 159,
            y: 99,
            w: 22,
            h: 15,
            roof: 0x6c627e,
            wall: 0xcebab1,
            snow: true,
        }
        .paint(c, rng, p, light),
    );
    fence(c, 57, 114, 43, p);
    fence(c, 163, 113, 39, p);
    lamp(c, 145, 112, 12, p, light);
    for step in 0..8 {
        c.rect(141 - step * 3, 119 + step * 3, 2, 1, p.shadow);
        c.dot(143 - step * 3, 120 + step * 3, p.grass);
    }
    pine(c, rng, 14, 144, 56, p, true);
    pine(c, rng, 242, 147, 58, p, true);
    c.ellipse(195, 130, 5, 2, p.shadow);
    c.ellipse(194, 126, 3, 3, p.grass);
    c.ellipse(194, 122, 2, 2, p.grass);
    c.rect(192, 119, 5, 1, p.near);
    c.dot(195, 122, 0xc98169);
    c.dot(194, 126, p.shadow);
    c.line(191, 126, 188, 124, p.edge);
}
