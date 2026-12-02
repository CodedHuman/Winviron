use super::{
    Canvas, Color, SCALE, grain, lighting, mix,
    scenes::{Palette, Point},
    solid::{Oblique, surface},
};

pub(super) fn planter(c: &mut Canvas, (x, y): Point, width: i32, color: Color, p: Palette) {
    let wood = p.tone(0xb0805e);
    let dark = p.tone(0x64493d);
    lighting::contact(
        c,
        ((x + width / 2) * SCALE, (y + 4) * SCALE),
        (width * SCALE / 2 + 3, 7),
        dark,
    );
    c.polygon(
        [
            (x, y + 2),
            (x + width, y + 2),
            (x + width - 1, y + 5),
            (x + 1, y + 5),
        ],
        dark,
    );
    c.polygon(
        [
            (x + 1, y + 2),
            (x + width - 1, y + 2),
            (x + width - 2, y + 4),
            (x + 2, y + 4),
        ],
        wood,
    );
    c.rect(x, y - 1, width, 4, mix(wood, p.light, 81));
    c.rect(x + 1, y, width - 2, 2, p.tone(0x554139));
    for col in (x + 2..x + width - 1).step_by(3) {
        let offset = (grain(col, y) % 3) as i32;
        c.pixel_ellipse(col * SCALE, y * SCALE - offset, 4, 3, p.leaf);
        c.pixel_ellipse(col * SCALE - 1, y * SCALE - 2 - offset, 3, 2, p.tone(color));
        c.pixel_rect(
            col * SCALE - 2,
            y * SCALE - 3 - offset,
            2,
            1,
            mix(p.tone(color), p.light, 112),
        );
    }
}

pub(super) fn bench(c: &mut Canvas, (x, y): Point, p: Palette, snow: bool) {
    let dark = p.tone(0x604551);
    let wood = p.tone(0xba8760);
    let bevel = mix(wood, p.light, 97);
    lighting::contact(c, ((x + 7) * SCALE, (y + 5) * SCALE), (20, 6), dark);
    for dx in [1, 11] {
        c.rect(x + dx, y + 2, 1, 4, dark);
        c.rect(x + dx, y - 2, 1, 6, dark);
    }
    c.rect(x, y - 2, 13, 2, wood);
    c.pixel_rect(x * SCALE, (y - 2) * SCALE, 13 * SCALE, 2, bevel);
    c.polygon(
        [(x, y + 1), (x + 12, y + 1), (x + 13, y + 4), (x + 1, y + 4)],
        bevel,
    );
    c.rect(x + 1, y + 3, 12, 1, wood);
    c.rect(x + 1, y + 4, 12, 1, dark);
    if snow {
        c.pixel_rect((x + 1) * SCALE, (y - 2) * SCALE - 1, 10 * SCALE, 2, p.grass);
        c.pixel_rect((x + 3) * SCALE, (y + 1) * SCALE + 1, 7 * SCALE, 2, p.grass);
    }
}

pub(super) fn rock(c: &mut Canvas, (x, y): Point, radius: i32, p: Palette, snow: bool) {
    let stone = p.tone(if snow { 0x8d9baa } else { 0x85837a });
    let bright = p.tone(if snow { 0xe9f1ef } else { 0xb7ad90 });
    let lichen = p.tone(if snow { 0xa6bdcf } else { 0x95976c });
    let cut = (grain(x, y) % 3) as i32;
    lighting::shadow(
        c,
        (x, y + 2),
        (radius + 1, radius / 2 + 1),
        radius + 1,
        p.lighting,
        true,
    );
    c.polygon(
        [
            (x - radius, y),
            (x - radius / 2, y - radius / 2 - 1),
            (x + radius / 3, y - radius / 2 - cut),
            (x + radius, y - 1),
            (x + radius - 1, y + 2),
            (x - radius + 2, y + 3),
        ],
        mix(stone, p.shadow, 91),
    );
    let ridge = (x + radius / 2, y - 1);
    c.polygon(
        [
            (x - radius, y),
            (x - radius / 2, y - radius / 2 - 1),
            (x + radius / 3, y - radius / 2 - cut),
            ridge,
            (x - radius / 3, y + 1),
        ],
        bright,
    );
    c.polygon(
        [
            ridge,
            (x + radius, y - 1),
            (x + radius - 1, y + 2),
            (x - radius + 2, y + 3),
            (x - radius / 3, y + 1),
        ],
        stone,
    );
    for dx in -radius..radius {
        let g = grain(x + dx, y);
        if g % 3 < 2 {
            let px = (x + dx) * SCALE;
            let py = y * SCALE - (g % (radius as u32 + 1)) as i32;
            if c.sample(px, py) == Some(bright) {
                c.pixel_rect(px, py, 2 + (g % 4) as i32, 1, mix(bright, lichen, 130));
            }
        }
    }
    if radius >= 6 {
        c.stroke(
            (x - 1) * SCALE,
            (y - 2) * SCALE,
            (x - 1) * SCALE + 4,
            (y - 1) * SCALE,
            1,
            lichen,
        );
    }
}

pub(super) fn spring(c: &mut Canvas, (x, y): Point, p: Palette) {
    let dark = p.tone(0x4a5146);
    let crown = p.tone(0x8c9671);
    let strata = p.tone(0x747971);
    lighting::shadow(c, (x, y + 2), (19, 6), 10, p.lighting, true);
    let at = |u, v| ((x + u) * SCALE, (y + v) * SCALE);
    for (left, right, bend) in [(-21, -5, -1), (4, 22, 1)] {
        let upper_left = at(left + 4, -9 + bend);
        let upper_right = at(right - 2, -9);
        let lip_left = at(left, -3);
        let lip_right = at(right, -5 + bend);
        let foot_left = at(left + 3, 4 - bend);
        let foot_right = at(right + 2, 4);
        surface(
            c,
            [lip_left, lip_right, foot_right, foot_left],
            [
                (0, 0),
                ((right - left) * SCALE, 0),
                ((right - left) * SCALE, 24),
                (0, 24),
            ],
            |u, v| {
                let beds = (v + u / 8 + lighting::field(u, v, 7) / 38).rem_euclid(11);
                let joint = (u + (v / 8 % 2) * 6).rem_euclid(15) == 0;
                mix(
                    strata,
                    dark,
                    [138, 120, 90, 49, 30, 24, 37, 68, 90, 103, 131][beds as usize]
                        + if joint { 72 } else { 0 },
                )
            },
        );
        surface(
            c,
            [upper_left, upper_right, lip_right, lip_left],
            [
                (0, 0),
                ((right - left) * SCALE, 0),
                ((right - left) * SCALE, 18),
                (0, 18),
            ],
            |u, v| {
                mix(
                    crown,
                    strata,
                    (lighting::field(u + 33 * bend, v, 6) as u32 / 27) * 15,
                )
            },
        );
        c.stroke(
            lip_left.0,
            lip_left.1,
            lip_right.0,
            lip_right.1,
            2,
            mix(crown, p.light, 76),
        );
    }
    let deep = mix(p.water, p.shadow, 91);
    let aqua = mix(p.water, p.tone(0x90cab7), 146);
    c.polygon(
        [
            (x - 5, y - 10),
            (x + 4, y - 10),
            (x + 3, y - 4),
            (x + 6, y + 3),
            (x + 2, y + 5),
            (x - 6, y + 3),
            (x - 3, y - 4),
        ],
        deep,
    );
    c.polygon(
        [
            (x - 4, y - 10),
            (x + 1, y - 10),
            (x + 2, y - 4),
            (x + 5, y + 3),
            (x - 4, y + 3),
            (x - 2, y - 4),
        ],
        aqua,
    );
    c.pixel_ellipse(
        x * SCALE,
        (y + 4) * SCALE,
        16,
        4,
        mix(aqua, p.tone(0xe3dbc0), 109),
    );
    c.pixel_rect(
        (x - 3) * SCALE,
        (y - 4) * SCALE,
        12,
        2,
        mix(aqua, p.light, 102),
    );
    for (dx, dy, radius) in [(-18, 1, 5), (-10, 3, 4), (10, 3, 4), (20, 1, 5)] {
        rock(c, (x + dx, y + dy), radius, p, false);
    }
}

pub(super) fn reeds(c: &mut Canvas, (x, y): Point, p: Palette) {
    let gold = p.tone(0xaf7d58);
    for (dx, bend, height) in [(-4, -3, 6), (-2, 1, 7), (0, -2, 8), (2, 2, 5), (4, 3, 7)] {
        c.stroke(
            (x + dx) * SCALE,
            y * SCALE,
            (x + dx + bend) * SCALE,
            (y - height) * SCALE,
            2,
            p.leaf,
        );
        if height > 6 {
            c.pixel_ellipse(
                (x + dx + bend) * SCALE,
                (y - height + 1) * SCALE,
                2,
                4,
                gold,
            );
        }
    }
    c.pixel_rect(
        (x - 5) * SCALE,
        (y + 1) * SCALE,
        10 * SCALE,
        1,
        mix(p.water, p.grass, 73),
    );
}

pub(super) fn tent(c: &mut Canvas, (x, y): Point, p: Palette) {
    let view = Oblique {
        at: (x, y + 3),
        depth: 15,
    };
    let posture = |u, v, z| view.point(u, v, z);
    let seam = p.tone(0x4c4f3d);
    let face = p.tone(0xc2ad76);
    let sunlit = p.tone(0xdac78b);
    let skirt = p.tone(0x8f804e);
    let hollow = p.tone(0x474335);
    lighting::shadow(c, (x + 11, y + 15), (12, 8), 14, p.lighting, true);
    lighting::pool(c, (x + 10, y + 19), (12, 8), 77, p.lighting);
    let back = posture(11, 0, 15);
    let top = posture(11, 15, 15);
    let left = posture(0, 15, 0);
    let right = posture(22, 15, 0);
    let far = posture(22, 0, 0);
    surface(
        c,
        [back, far, right, top],
        [(0, 0), (34, 0), (34, 44), (0, 44)],
        |u, v| {
            let warp = lighting::field(u, v, 7);
            let shade = (u * 2 + (warp / 35) * 9) as u32;
            mix(sunlit, skirt, shade.min(157))
        },
    );
    c.pixel_polygon([left, top, right], face);
    let lip = posture(11, 15, 11);
    let lower_left = posture(5, 15, 0);
    let lower_right = posture(16, 15, 0);
    c.pixel_polygon([lip, lower_right, lower_left], hollow);
    c.pixel_polygon(
        [
            posture(8, 15, 1),
            posture(13, 15, 2),
            posture(15, 16, 0),
            posture(7, 16, 0),
        ],
        p.tone(0xc8836c),
    );
    for (a, b, tint) in [
        (back, top, sunlit),
        (top, left, sunlit),
        (top, right, seam),
        (lip, lower_right, sunlit),
        (far, right, skirt),
    ] {
        c.stroke(a.0, a.1, b.0, b.1, 2, tint);
    }
    for (start, peg) in [(top, posture(-4, 17, 0)), (far, posture(24, 4, 0))] {
        c.stroke(
            start.0,
            start.1,
            peg.0,
            peg.1,
            1,
            mix(p.path, p.shadow, 108),
        );
        c.pixel_rect(peg.0, peg.1 - 2, 2, 3, seam);
    }
}

pub(super) fn crate_of(c: &mut Canvas, (x, y): Point, color: Color, p: Palette) {
    let wood = p.tone(0xbb895c);
    let dark = p.tone(0x644636);
    let shade = mix(wood, dark, 134);
    lighting::contact(c, ((x + 5) * SCALE, (y + 6) * SCALE), (12, 6), dark);
    c.polygon(
        [(x, y + 2), (x + 7, y + 2), (x + 7, y + 6), (x, y + 6)],
        shade,
    );
    c.polygon(
        [(x + 7, y + 2), (x + 9, y), (x + 9, y + 4), (x + 7, y + 6)],
        dark,
    );
    c.polygon(
        [(x, y + 2), (x + 2, y - 1), (x + 9, y - 1), (x + 7, y + 2)],
        wood,
    );
    c.polygon(
        [
            (x + 1, y + 1),
            (x + 3, y - 1),
            (x + 8, y - 1),
            (x + 6, y + 1),
        ],
        dark,
    );
    for (dx, dy) in [(3, 0), (5, 0), (7, -1)] {
        let produce = p.tone(color);
        c.pixel_ellipse((x + dx) * SCALE, (y + dy) * SCALE, 3, 2, produce);
        c.pixel_rect(
            (x + dx) * SCALE - 2,
            (y + dy) * SCALE - 1,
            2,
            1,
            mix(produce, p.light, 115),
        );
    }
    c.pixel_rect(x * SCALE, (y + 2) * SCALE, 7 * SCALE, 2, wood);
    c.pixel_rect((x + 1) * SCALE, (y + 4) * SCALE, 5 * SCALE, 1, dark);
}

pub(super) fn woodpile(c: &mut Canvas, (x, y): Point, p: Palette, snow: bool) {
    let bark = p.tone(0x8b654e);
    let core = p.tone(0xcfa57a);
    c.rect(x + 2, y + 2, 13, 8, p.shadow);
    for (dx, dy) in [(0, 0), (3, 1), (6, 2), (1, 3), (4, 4)] {
        c.rect(x + dx, y + dy, 8, 2, bark);
        c.pixel_ellipse((x + dx + 7) * SCALE, (y + dy + 1) * SCALE, 3, 3, core);
        c.pixel_rect((x + dx + 7) * SCALE, (y + dy + 1) * SCALE, 1, 1, bark);
    }
    if snow {
        c.rect(x + 1, y, 8, 1, p.grass);
    }
}

pub(super) fn bunting(c: &mut Canvas, (x, y): Point, width: i32, p: Palette) {
    let rope = p.tone(0x6b5753);
    c.rect(x, y - 1, 1, 5, rope);
    c.rect(x + width, y - 1, 1, 5, rope);
    for dx in 0..width {
        let dip = dx * (width - dx) * 4 / (width * width / 2);
        c.pixel_rect((x + dx) * SCALE, (y + dip) * SCALE, SCALE, 1, rope);
        if dx % 6 == 2 {
            let color = p.tone([0xc77683, 0xe1a56c, 0x87a59c][(dx / 6) as usize % 3]);
            c.polygon(
                [
                    (x + dx, y + dip),
                    (x + dx + 3, y + dip),
                    (x + dx + 2, y + dip + 3),
                ],
                color,
            );
        }
    }
}
