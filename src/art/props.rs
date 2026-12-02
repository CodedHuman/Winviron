use super::{
    Canvas, Color, SCALE, grain, lighting, mix,
    scenes::{Palette, Point},
};

pub(super) fn planter(c: &mut Canvas, (x, y): Point, width: i32, color: Color, p: Palette) {
    let wood = p.tone(0xae7e61);
    c.rect(x + 1, y + 1, width, 5, p.shadow);
    c.rect(x, y, width, 5, wood);
    c.rect(x + 1, y + 1, width - 2, 3, p.tone(0x5d493c));
    c.pixel_rect(
        x * SCALE,
        y * SCALE,
        width * SCALE,
        1,
        mix(wood, p.light, 77),
    );
    for col in (x + 2..x + width - 1).step_by(3) {
        c.ellipse(col, y + 1, 1, 1, p.leaf);
        c.pixel_ellipse(col * SCALE, y * SCALE + 1, 3, 2, p.tone(color));
        c.pixel_rect(col * SCALE, y * SCALE, 1, 1, p.light);
    }
}

pub(super) fn bench(c: &mut Canvas, (x, y): Point, p: Palette, snow: bool) {
    let dark = p.tone(0x604952);
    let wood = p.tone(0xc49569);
    c.rect(x + 2, y + 3, 10, 3, p.shadow);
    c.rect(x, y, 13, 5, dark);
    c.rect(x + 1, y + 1, 11, 3, wood);
    c.pixel_rect(x * SCALE + 3, y * SCALE + 2, 11 * SCALE, 1, p.light);
    c.pixel_rect(x * SCALE + 3, y * SCALE + 8, 11 * SCALE, 1, dark);
    for post in [x, x + 12] {
        c.rect(post, y - 1, 1, 6, dark);
    }
    if snow {
        c.rect(x + 2, y, 9, 1, p.grass);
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
    let seam = p.tone(0x496460);
    let cloth = p.tone(0x94a173);
    let flap = p.tone(0xc4b083);
    c.ellipse(x + 12, y + 10, 14, 8, p.shadow);
    c.polygon(
        [(x, y + 14), (x + 7, y), (x + 19, y), (x + 26, y + 14)],
        seam,
    );
    c.polygon(
        [
            (x + 2, y + 13),
            (x + 8, y + 1),
            (x + 18, y + 1),
            (x + 20, y + 13),
        ],
        cloth,
    );
    c.polygon([(x + 16, y + 13), (x + 20, y + 2), (x + 25, y + 13)], flap);
    c.polygon([(x + 19, y + 13), (x + 21, y + 6), (x + 24, y + 13)], seam);
    c.stroke(
        (x + 8) * SCALE,
        (y + 1) * SCALE,
        (x + 19) * SCALE,
        (y + 1) * SCALE,
        2,
        flap,
    );
    c.line(x + 7, y + 2, x - 5, y + 10, mix(cloth, p.path, 138));
    c.rect(x - 5, y + 10, 1, 2, seam);
    c.rect(x + 7, y + 17, 8, 3, p.tone(0xc6897c));
    c.pixel_ellipse((x + 7) * SCALE, (y + 18) * SCALE, 3, 4, flap);
}

pub(super) fn crate_of(c: &mut Canvas, (x, y): Point, color: Color, p: Palette) {
    let wood = p.tone(0xb28a64);
    let dark = p.tone(0x684b41);
    c.rect(x + 1, y + 2, 7, 6, p.shadow);
    c.rect(x, y, 7, 6, wood);
    c.rect(x + 1, y + 1, 5, 3, dark);
    c.pixel_rect(x * SCALE, (y + 5) * SCALE, 7 * SCALE, 1, dark);
    for (dx, dy) in [(2, 2), (4, 2), (3, 3), (5, 3)] {
        c.pixel_ellipse((x + dx) * SCALE, (y + dy) * SCALE, 2, 1, p.tone(color));
        c.pixel_rect((x + dx) * SCALE, (y + dy) * SCALE - 1, 1, 1, p.light);
    }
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

pub(super) fn crop(c: &mut Canvas, (x, y): Point, family: usize, p: Palette) {
    let xx = x * SCALE;
    let yy = y * SCALE;
    let leaf = mix(p.leaf, p.grass, grain(x, y) % 68);
    match family {
        0 | 3 => {
            let petal = p.tone(if family == 0 { 0xbaa0c7 } else { 0xda97ab });
            for dx in [-3, 0, 3] {
                c.stroke(xx + dx, yy + 3, xx + dx * 2, yy - 4 - dx.abs() / 2, 2, leaf);
                c.pixel_ellipse(xx + dx * 2, yy - 4 - dx.abs() / 2, 2, 3, petal);
                c.pixel_rect(xx + dx * 2, yy - 6 - dx.abs() / 2, 1, 1, p.light);
            }
        }
        1 => {
            let rind = p.tone(0xda9860);
            c.pixel_ellipse(xx, yy, 6, 4, p.tone(0xad7351));
            c.pixel_ellipse(xx - 1, yy - 1, 5, 3, rind);
            c.pixel_rect(xx, yy - 5, 2, 3, leaf);
            c.pixel_rect(xx - 3, yy - 2, 2, 1, mix(rind, p.light, 115));
        }
        _ => {
            c.pixel_ellipse(xx, yy, 4, 3, leaf);
            c.pixel_rect(xx - 2, yy - 4, 2, 7, leaf);
            c.pixel_rect(xx, yy - 4, 3, 2, p.grass);
            c.pixel_rect(xx + 1, yy + 1, 2, 3, p.tone(0xd4ab66));
        }
    }
}
