use super::{Canvas, Color, Light, Random, SCALE, mix, scenes::Palette};

#[derive(Clone, Copy)]
pub(super) enum Style {
    Brick,
    Timber,
    Shop,
    Barn,
    Lodge,
}

pub(super) struct Building {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub roof: Color,
    pub wall: Color,
    pub style: Style,
    pub snow: bool,
}

impl Building {
    pub fn paint(&self, c: &mut Canvas, rng: &mut Random, p: Palette, light: Light) -> (i32, i32) {
        let Self {
            x,
            y,
            width: w,
            height: h,
            roof,
            wall,
            style,
            snow,
        } = *self;
        let top = y - h;
        let center = x + w / 2;
        let timber = matches!(style, Style::Timber | Style::Lodge);
        let tall = matches!(style, Style::Brick | Style::Timber | Style::Lodge) && h > 26;
        let depth = (w / 6).clamp(3, 8);
        let trim = mix(p.shadow, 0x251d2d, 139);
        let tinted = |color| {
            mix(
                color,
                p.sky,
                match light {
                    Light::Day => 24,
                    Light::Dusk => 51,
                    _ => 94,
                },
            )
        };
        let plaster = tinted(wall);
        let shingles = tinted(roof);
        let stone = mix(plaster, trim, 107);
        let stucco_glint = mix(plaster, p.light, 53);
        let shadow = mix(plaster, trim, 75);
        let eave = top + 1;

        c.ellipse(center + 3, y, w / 2 + depth, 3, p.shadow);
        c.polygon(
            [
                (x + w - 1, top),
                (x + w + depth, top - 4),
                (x + w + depth, y - 3),
                (x + w - 1, y),
            ],
            shadow,
        );
        c.rect(x - 1, top, w + 2, h + 1, trim);
        c.rect(x, top + 1, w, h - 1, plaster);
        let (row_step, textured) = match style {
            Style::Brick | Style::Shop => (3, true),
            Style::Barn | Style::Lodge => (2, false),
            Style::Timber => (7, false),
        };
        for row in (top + 3..y - 2).step_by(row_step) {
            c.pixel_rect(
                x * SCALE,
                row * SCALE,
                w * SCALE,
                1,
                mix(plaster, stone, 112),
            );
            if textured {
                for col in (x + row % 2 * 3..x + w - 2).step_by(6) {
                    c.pixel_rect(col * SCALE, (row - 2) * SCALE, 1, 2 * SCALE, shadow);
                    c.pixel_rect(
                        col * SCALE + 1,
                        (row - 2) * SCALE,
                        rng.range(2, 6),
                        1,
                        stucco_glint,
                    );
                }
            }
        }
        if timber {
            for post in [x + 1, x + w - 3] {
                c.rect(post, top, 2, h - 2, stone);
                c.pixel_rect(post * SCALE, top * SCALE, 1, (h - 2) * SCALE, stucco_glint);
            }
            c.rect(x, y - h / 2 - 1, w, 2, stone);
        }
        c.rect(x - 1, y - 2, w + 1, 2, stone);
        c.pixel_rect(x * SCALE, (y - 2) * SCALE, w * SCALE, 1, stucco_glint);

        let rise = match style {
            Style::Shop => w * 2 / 7 + rng.range(0, 4),
            Style::Barn => w / 2,
            Style::Lodge => w * 5 / 9,
            _ => w * 3 / 7 + rng.range(0, 6),
        };
        let peak = top - rise;
        let hip = match style {
            Style::Shop | Style::Barn => w / 5,
            _ => 1,
        };
        let shoulder = if matches!(style, Style::Barn) {
            w / 3
        } else {
            w / 4
        };
        let lower = if matches!(style, Style::Barn) { 2 } else { 4 };

        let chimney = x + w * 3 / 4;
        let chimney_y = top - rise * 3 / 4 - rng.range(2, 6);
        if !matches!(style, Style::Barn) {
            c.rect(chimney, chimney_y, 4, rise, stone);
            c.rect(chimney + 1, chimney_y, 2, rise, plaster);
            c.rect(chimney - 1, chimney_y, 6, 2, trim);
            if snow {
                c.rect(chimney - 1, chimney_y - 1, 6, 1, p.grass);
            }
        }

        c.polygon(
            [
                (center - hip, peak),
                (center + hip + depth, peak - 3),
                (x + w + depth + 2, eave - 2),
                (x + w + 2, eave + 1),
            ],
            mix(shingles, trim, 112),
        );
        c.polygon(
            [
                (x - 3, eave),
                (center - shoulder, peak + rise / lower),
                (center - hip, peak),
                (center + hip, peak),
                (center + shoulder, peak + rise / lower),
                (x + w + 3, eave),
            ],
            trim,
        );
        let roof_color = if snow {
            mix(p.grass, p.sky, 37)
        } else {
            shingles
        };
        for py in peak * SCALE..eave * SCALE {
            let row = py - peak * SCALE;
            let slant = rise * SCALE / lower;
            let half = if row < slant {
                hip * SCALE + (shoulder - hip) * SCALE * row / slant.max(1)
            } else {
                shoulder * SCALE
                    + (w / 2 + 2 - shoulder) * SCALE * (row - slant) / (rise * SCALE - slant).max(1)
            };
            let start = center * SCALE - half + 1;
            let end = center * SCALE + half;
            c.pixel_rect(start, py, end - start, 1, roof_color);
            if row % (SCALE * 2) == SCALE {
                let tile_edge = mix(roof_color, trim, if snow { 36 } else { 87 });
                c.pixel_rect(start, py, end - start, 1, tile_edge);
                for px in (start + 4..end).step_by(10) {
                    c.pixel_rect(px + row / SCALE % 4, py - 2, 1, 2, tile_edge);
                }
            }
        }
        c.rect(x - 2, eave, w + 5, 2, trim);
        c.pixel_rect(
            (x - 2) * SCALE,
            eave * SCALE,
            (w + 5) * SCALE,
            1,
            mix(shingles, p.light, 83),
        );
        if snow {
            for drip in (x - 2..x + w + 3).step_by(3) {
                let length = rng.range(1, 4);
                c.rect(drip, eave - 2, 3, 2, p.grass);
                c.pixel_rect(
                    drip * SCALE + 1,
                    eave * SCALE,
                    2,
                    length * SCALE,
                    mix(p.grass, p.sky, 33),
                );
            }
        } else if hip * 2 + 5 < w && rise >= 12 {
            let attic = peak + rise * 2 / 3;
            c.polygon(
                [
                    (center - 5, attic + 1),
                    (center, attic - 5),
                    (center + 5, attic + 1),
                ],
                trim,
            );
            c.rect(center - 3, attic, 7, 5, plaster);
            c.rect(
                center - 1,
                attic + 1,
                3,
                3,
                if light == Light::Day {
                    p.near
                } else {
                    0xffd490
                },
            );
        }

        let panes = if light == Light::Day {
            mix(p.sky, p.near, 70)
        } else {
            mix(0xffbe69, p.light, 78)
        };
        let glass = |c: &mut Canvas, x: i32, y: i32, width: i32, height: i32| {
            c.rect(x - 1, y - 1, width + 2, height + 2, trim);
            c.rect(x, y, width, height, panes);
            c.pixel_rect(
                x * SCALE,
                y * SCALE,
                width * SCALE,
                2,
                mix(panes, p.light, 88),
            );
            c.pixel_rect((x + width / 2) * SCALE, y * SCALE, 2, height * SCALE, stone);
            c.pixel_rect(x * SCALE, (y + height / 2) * SCALE, width * SCALE, 1, stone);
            c.rect(x - 2, y + height, width + 4, 1, stucco_glint);
        };

        if tall {
            for col in [x + 5, x + w - 11] {
                glass(c, col, top + 6, 6, 6);
                for shutter in [col - 3, col + 7] {
                    c.rect(shutter, top + 6, 2, 6, shingles);
                    c.pixel_rect(
                        shutter * SCALE,
                        (top + 7) * SCALE,
                        2 * SCALE,
                        1,
                        stucco_glint,
                    );
                }
            }
        }
        match style {
            Style::Shop => {
                glass(c, x + 4, y - 10, w / 2 - 3, 6);
                glass(c, center + 2, y - 10, w / 3, 6);
                c.rect(x + 2, y - 13, w - 4, 2, stone);
                for col in x + 2..x + w - 2 {
                    c.rect(
                        col,
                        y - 12,
                        1,
                        3,
                        if (col - x) % 4 < 2 {
                            shingles
                        } else {
                            stucco_glint
                        },
                    );
                }
                c.rect(center - 5, top + 5, 11, 4, stone);
                c.pixel_rect(
                    (center - 4) * SCALE,
                    (top + 6) * SCALE,
                    9 * SCALE,
                    2,
                    p.light,
                );
            }
            Style::Barn => {
                c.rect(center - 8, y - 13, 17, 13, trim);
                c.rect(center - 6, y - 12, 13, 12, shingles);
                c.line(center - 6, y - 2, center + 6, y - 11, plaster);
                c.line(center - 6, y - 11, center + 6, y - 2, plaster);
                glass(c, center - 3, top + 4, 6, 4);
            }
            _ => {
                c.rect(center - 4, y - 12, 9, 12, trim);
                c.rect(center - 3, y - 11, 7, 10, shingles);
                c.rect(center - 2, y - 10, 5, 4, panes);
                c.pixel_rect((center + 2) * SCALE, (y - 5) * SCALE, 2, 2, p.light);
                c.rect(center - 6, y - 1, 13, 2, stone);
                for col in [x + 4, x + w - 10] {
                    glass(c, col, y - 11, 6, 6);
                    if snow {
                        c.pixel_rect((col - 1) * SCALE, (y - 5) * SCALE, 8 * SCALE, 2, p.grass);
                    } else {
                        c.pixel_rect((col - 1) * SCALE, (y - 5) * SCALE, 8 * SCALE, 3, 0x806041);
                        for n in 0..4 {
                            let flower = mix(0xed8b93, p.light, (n * 23) as u32);
                            c.pixel_ellipse(
                                (col + n * 2) * SCALE,
                                (y - 5) * SCALE - 2,
                                2,
                                2,
                                flower,
                            );
                        }
                    }
                }
                if matches!(style, Style::Lodge) && w > 40 {
                    c.rect(x + 7, y - 14, w - 14, 2, trim);
                    c.rect(x + 8, y - 15, w - 16, 1, p.grass);
                    for post in [x + 8, x + w - 9] {
                        c.rect(post, y - 12, 1, 11, stone);
                    }
                }
            }
        }
        (chimney + 2, chimney_y)
    }
}
