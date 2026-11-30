use super::{Canvas, Color, Random, mix, scenes::Palette};

#[derive(Clone, Copy)]
pub(super) struct Person {
    skin: Color,
    hair: Color,
    coat: Color,
    accent: Color,
    style: i32,
}

impl Person {
    pub fn cast(rng: &mut Random) -> [Self; 3] {
        let first = rng.range(0, 3);
        std::array::from_fn(|index| {
            let (coat, accent) = [
                (0xcf7166, 0xf1c173),
                (0x699795, 0xe7aa86),
                (0x8c76aa, 0xd4d1a6),
            ][(index + first as usize) % 3];
            Self {
                skin: rng.pick(&[0xf0b997, 0xd99972, 0xb97c60, 0x9c6049]),
                hair: rng.pick(&[0x563845, 0x78534a, 0xb57955, 0x3a2c38]),
                coat,
                accent,
                style: (first + index as i32) % 3,
            }
        })
    }

    pub fn paint(
        &self,
        c: &mut Canvas,
        position: (i32, i32),
        direction: i32,
        gait: f64,
        p: Palette,
        skating: bool,
    ) {
        let (x, y) = position;
        let outline = mix(p.shadow, 0x2c2638, 151);
        let cloth = mix(self.coat, p.sky, 50);
        let shade = mix(cloth, outline, 88);
        let seam = mix(cloth, p.light, 65);
        let skin = mix(self.skin, p.horizon, 31);
        let blush = mix(skin, 0xdc7b74, 88);
        let accent = mix(self.accent, p.light, 47);
        let step = (gait.sin() * if skating { 7.0 } else { 4.8 }).round() as i32;
        let bob = (gait.cos().abs() * 2.0).round() as i32;
        let cx = x + if skating { direction * 3 } else { 0 };
        let top = y - 32 + bob + i32::from(self.style == 2) * 2;

        c.pixel_ellipse(x, y + 1, 13, 2, mix(p.path, p.shadow, 164));
        for (lane, swing) in [(-4, -step), (4, step)] {
            let foot = x + lane + swing;
            let ground = y - if swing * direction < 0 {
                (swing.abs() / 2).min(2)
            } else {
                0
            };
            c.pixel_polygon(
                [
                    (cx + lane - 3, y - 14),
                    (cx + lane + 3, y - 14),
                    (foot + 2, ground - 1),
                    (foot - 3, ground - 1),
                ],
                outline,
            );
            c.pixel_rect(
                foot - 3 + direction,
                ground - 3,
                8,
                3,
                mix(self.hair, outline, 58),
            );
            c.pixel_rect(foot - 2 + direction, ground - 2, 4, 1, seam);
            if skating {
                c.pixel_rect(foot - 5, ground, 11, 1, 0xc1cad9);
            }
        }

        c.pixel_polygon(
            [
                (cx - 6, top + 9),
                (cx + 6, top + 9),
                (cx + 10, y - 10),
                (cx + 8, y - 7),
                (cx - 8, y - 7),
                (cx - 10, y - 10),
            ],
            outline,
        );
        c.pixel_polygon(
            [
                (cx - 6, top + 11),
                (cx + 6, top + 11),
                (cx + 8, y - 9),
                (cx - 8, y - 9),
            ],
            cloth,
        );
        c.pixel_polygon(
            [
                (cx - 6, top + 12),
                (cx - 1, top + 12),
                (cx - 2, y - 9),
                (cx - 8, y - 9),
            ],
            shade,
        );
        c.pixel_rect(cx + direction * 2, top + 14, 1, 9, shade);
        c.pixel_rect(cx - 3, y - 13, 5, 1, seam);
        for i in 0..3 {
            c.pixel_rect(cx + direction * 3, top + 15 + i * 3, 2, 1, accent);
        }
        let hand = cx + direction * (7 + i32::from(skating) * 5) + (step / 2);
        let sleeve = top + 14 + (step / 3);
        c.pixel_polygon(
            [
                (cx + direction * 2, top + 12),
                (cx + direction * 6, top + 11),
                (hand + 2, sleeve + 6),
                (hand - 2, sleeve + 6),
            ],
            seam,
        );
        c.pixel_ellipse(hand, sleeve + 6, 2, 2, skin);

        c.pixel_ellipse(cx, top + 4, 7, 7, outline);
        c.pixel_ellipse(cx + direction, top + 5, 6, 6, skin);
        c.pixel_ellipse(cx + 5 * direction, top + 6, 3, 2, skin);
        c.pixel_rect(cx + 4 * direction, top + 4, 2, 2, outline);
        c.pixel_rect(cx + 2 * direction, top + 7, 3, 1, blush);
        c.pixel_rect(cx + 4 * direction, top + 9, 2, 1, mix(skin, outline, 78));
        c.pixel_rect(cx - direction * 5 - 1, top + 2, 3, 7, self.hair);

        match self.style {
            0 => {
                c.pixel_ellipse(cx, top - 1, 8, 5, shade);
                c.pixel_rect(cx - 7, top - 1, 15, 3, cloth);
                c.pixel_rect(cx - 3, top - 5, 6, 2, seam);
                c.pixel_rect(cx - 8, top + 1, 18, 2, accent);
                if skating {
                    c.pixel_ellipse(cx, top - 7, 3, 3, accent);
                }
            }
            1 => {
                c.pixel_ellipse(cx - 1, top, 7, 4, self.hair);
                c.pixel_ellipse(cx - direction * 6, top + 5, 4, 5, self.hair);
                c.pixel_rect(
                    cx - direction * 3,
                    top - 1,
                    5,
                    2,
                    mix(self.hair, p.light, 69),
                );
                c.pixel_rect(cx - direction * 7, top + 7, 3, 2, accent);
            }
            _ => {
                c.pixel_ellipse(cx, top - 1, 6, 5, outline);
                c.pixel_rect(cx - 5, top - 4, 10, 3, seam);
                c.pixel_rect(cx - 9, top, 19, 3, cloth);
                c.pixel_rect(cx - 7, top + 2, 15, 1, outline);
            }
        }
        c.pixel_rect(cx - 7, top + 10, 14, 3, accent);
        if skating || self.style == 0 {
            let wind = (gait.sin() * 3.0).round() as i32;
            c.pixel_polygon(
                [
                    (cx - direction * 4, top + 10),
                    (cx - direction * (14 + wind), top + 9),
                    (cx - direction * (14 + wind), top + 12),
                    (cx - direction * 3, top + 14),
                ],
                accent,
            );
        } else if self.style == 1 {
            c.pixel_rect(
                cx - direction * 7 - 3,
                top + 20,
                8,
                7,
                mix(self.hair, p.light, 57),
            );
            c.pixel_rect(cx - direction * 7 - 1, top + 18, 4, 2, seam);
        }
    }
}
