use super::{Canvas, Color, SCALE, grain, lighting, mix, scenes::Palette};

#[derive(Clone, Copy)]
pub(super) enum Roof {
    Tile,
    Gable,
    Thatch,
    Snow,
}

#[derive(Clone, Copy)]
pub(super) struct House {
    pub at: (i32, i32),
    pub size: (i32, i32),
    pub roof: Roof,
    pub tile: Color,
    pub wall: Color,
}

impl House {
    pub fn shadow(self, c: &mut Canvas, p: Palette) {
        let (x, y) = self.at;
        let (w, d) = self.size;
        let eave = y + d;
        lighting::shadow(
            c,
            (x + w / 2, eave + 1),
            (w / 2, 5),
            d / 2 + 3,
            p.lighting,
            false,
        );
        for window in [x + 7, x + w - 7] {
            lighting::pool(c, (window, eave + 7), (12, 8), 104, p.lighting);
        }
    }

    pub fn draw(self, c: &mut Canvas, p: Palette) {
        let (x, y) = self.at;
        let (w, d) = self.size;
        let edge = p.tone(0x3b2d3a);
        let beam = mix(edge, p.tone(self.wall), 98);
        let wall = p.tone(self.wall);
        let wall_shadow = mix(wall, edge, 77);
        let tile = p.tone(match self.roof {
            Roof::Snow => 0xd5dce6,
            _ => self.tile,
        });
        let cedar = p.tone(self.tile);
        let far_face = mix(tile, p.tone(0xffd7a0), 48);
        let front = mix(tile, p.tone(0x464457), 52);
        let ridge = y + d / 2 - 1;
        let eave = y + d;
        let shoulder = if matches!(self.roof, Roof::Gable | Roof::Thatch) {
            2
        } else {
            9
        };
        c.rect(x + 1, eave - 1, w - 1, 6, edge);
        c.rect(x + 2, eave, w - 3, 4, wall);
        c.rect(x + w - 5, eave, 3, 4, wall_shadow);
        c.pixel_rect(
            (x + 2) * SCALE,
            eave * SCALE + 5,
            (w - 4) * SCALE,
            2,
            wall_shadow,
        );
        for post in [x + 2, x + w / 2 - 5, x + w / 2 + 5, x + w - 3] {
            c.pixel_rect(post * SCALE, (eave + 1) * SCALE, 2, 3 * SCALE, wall_shadow);
        }
        c.pixel_rect(
            (x + 2) * SCALE,
            eave * SCALE + 2,
            (w - 4) * SCALE,
            1,
            mix(wall, p.light, 45),
        );
        let door = x + w / 2 - 2;
        c.rect(door - 1, eave, 6, 5, edge);
        c.rect(door, eave + 1, 4, 4, p.tone(0xa07156));
        c.pixel_rect(
            door * SCALE,
            (eave + 1) * SCALE,
            1,
            4 * SCALE,
            p.tone(0xc49872),
        );
        c.pixel_rect((door + 2) * SCALE, (eave + 2) * SCALE, 1, 3 * SCALE, beam);
        c.pixel_rect(door * SCALE + 7, eave * SCALE + 9, 2, 1, p.light);
        c.rect(door - 2, eave + 5, 8, 1, wall_shadow);
        for column in [x + 5, x + w - 9] {
            c.rect(column - 1, eave, 6, 4, edge);
            c.rect(column, eave + 1, 4, 2, p.window());
            c.pixel_rect(
                column * SCALE,
                (eave + 1) * SCALE,
                4 * SCALE,
                1,
                mix(p.window(), p.light, 120),
            );
            c.pixel_rect(column * SCALE + 5, (eave + 1) * SCALE, 1, 2 * SCALE, edge);
            c.pixel_rect(
                (column - 1) * SCALE,
                (eave + 3) * SCALE,
                6 * SCALE,
                2,
                cedar,
            );
        }
        let x0 = x * SCALE;
        let y0 = y * SCALE;
        let ridge = ridge * SCALE;
        let eave_pixels = eave * SCALE;
        let width = w * SCALE;
        let shoulder = shoulder * SCALE;
        let outline = [
            (x - 1, y - 1),
            (x + w, y - 1),
            (x + w + 2, y + 1),
            (x + w + 2, eave),
            (x + w, eave + 1),
            (x - 1, eave + 1),
            (x - 2, eave - 1),
            (x - 2, y + 1),
        ];
        c.polygon(outline, edge);

        for py in y0..eave_pixels {
            let upper = py < ridge;
            let rise = if upper { py - y0 } else { eave_pixels - py };
            let run = if upper {
                ridge - y0
            } else {
                eave_pixels - ridge
            };
            let hip = shoulder * rise / run;
            let face = if upper { far_face } else { front };
            for px in x0..=x0 + width {
                let local = px - x0;
                let cut = if matches!(self.roof, Roof::Tile | Roof::Snow) {
                    (5 - rise).max(0)
                } else {
                    0
                };
                if local < cut || local > width - cut {
                    continue;
                }
                let face = if local < hip {
                    mix(far_face, p.tone(0xffd8a3), 47)
                } else if local > width - hip {
                    mix(front, edge, 79)
                } else {
                    face
                };
                let row = (py - ridge).rem_euclid(6);
                let column = (local + (py - ridge).div_euclid(6).rem_euclid(2) * 5).rem_euclid(10);
                let cluster = lighting::field(px, py, 9);
                let tile_id = grain(px - column, py - row);
                let color = match self.roof {
                    Roof::Snow if cluster / 20 + rise / 9 < 6 && py > eave_pixels - 8 => {
                        if row == 5 || column == 9 {
                            mix(cedar, edge, 70)
                        } else {
                            cedar
                        }
                    }
                    Roof::Snow => {
                        let frost = (cluster as u32 / 29) * 21;
                        mix(
                            mix(face, p.shadow, frost),
                            p.tone(0xf9ede1),
                            (8 - row) as u32 * 5,
                        )
                    }
                    Roof::Thatch => {
                        let fiber = grain(px + py / 10, py / 8);
                        if row == 5 {
                            mix(face, edge, 45)
                        } else {
                            mix(face, p.tone(0xffdd92), fiber % 102)
                        }
                    }
                    _ => {
                        let base = mix(
                            face,
                            if tile_id & 4 == 0 {
                                edge
                            } else {
                                p.tone(0xf6c598)
                            },
                            (tile_id % 7) * 10,
                        );
                        match (row, column) {
                            (5, _) | (_, 9) => mix(base, edge, 92),
                            (0, 1..=8) => mix(base, p.tone(0xffdcae), 65),
                            _ => base,
                        }
                    }
                };
                c.pixel_rect(px, py, 1, 1, color);
            }
        }
        c.pixel_rect(
            x0 + shoulder - 2,
            ridge - 2,
            width - 2 * shoulder + 4,
            4,
            mix(cedar, edge, 57),
        );
        c.pixel_rect(
            x0 + shoulder - 1,
            ridge - 2,
            width - 2 * shoulder + 2,
            1,
            mix(cedar, p.tone(0xfad098), 105),
        );
        c.pixel_rect(
            x0,
            eave_pixels,
            width + 1,
            1,
            mix(cedar, p.tone(0xf7d3ad), 65),
        );
        if matches!(self.roof, Roof::Snow) {
            for drip in [x0 + 9, x0 + 13, x0 + 34, x0 + width - 19, x0 + width - 13] {
                c.pixel_rect(
                    drip,
                    eave_pixels + 1,
                    1,
                    2 + (grain(drip, y0) % 5) as i32,
                    mix(tile, p.water, 80),
                );
            }
        } else if matches!(self.roof, Roof::Gable) {
            let center = x + w / 2;
            let sill = eave - 4;
            c.polygon(
                [
                    (center - 5, sill),
                    (center - 5, sill - 5),
                    (center, sill - 9),
                    (center + 5, sill - 5),
                    (center + 5, sill),
                ],
                edge,
            );
            c.polygon(
                [
                    (center - 4, sill),
                    (center - 4, sill - 5),
                    (center, sill - 8),
                    (center + 4, sill - 5),
                    (center + 4, sill),
                ],
                wall,
            );
            lighting::pool(c, (center, sill - 1), (7, 5), 53, p.lighting);
            c.rect(center - 2, sill - 4, 4, 3, p.window());
            c.pixel_rect(center * SCALE - 1, (sill - 4) * SCALE, 2, 3 * SCALE, edge);
            c.stroke(
                (center - 5) * SCALE,
                (sill - 5) * SCALE,
                center * SCALE,
                (sill - 9) * SCALE,
                2,
                mix(cedar, p.light, 72),
            );
        }
        let (cx, cy) = self.chimney();
        c.polygon(
            [
                (cx - 2, cy + 1),
                (cx + 2, cy),
                (cx + 10, cy + 5),
                (cx + 7, cy + 7),
                (cx - 2, cy + 4),
            ],
            mix(tile, edge, 122),
        );
        c.rect(cx - 2, cy, 5, 5, edge);
        c.rect(cx - 2, cy - 3, 4, 6, p.tone(0xb77662));
        c.pixel_rect(
            cx * SCALE + 2,
            (cy - 2) * SCALE,
            4,
            5 * SCALE,
            p.tone(0x795057),
        );
        for row in [cy, cy + 2] {
            c.pixel_rect(
                (cx - 2) * SCALE,
                row * SCALE,
                4 * SCALE,
                1,
                p.tone(0x805959),
            );
        }
        c.rect(cx - 3, cy - 3, 6, 2, edge);
        c.pixel_rect(
            (cx - 3) * SCALE,
            (cy - 3) * SCALE,
            5 * SCALE,
            1,
            mix(cedar, p.light, 70),
        );
    }

    pub fn chimney(self) -> (i32, i32) {
        (self.at.0 + self.size.0 - 8, self.at.1 + 5)
    }
}

pub(super) const TOWN: [House; 5] = [
    House {
        at: (17, 16),
        size: (36, 23),
        roof: Roof::Tile,
        tile: 0xb9625d,
        wall: 0xd59176,
    },
    House {
        at: (60, 11),
        size: (32, 23),
        roof: Roof::Gable,
        tile: 0x557a81,
        wall: 0xd2b395,
    },
    House {
        at: (104, 17),
        size: (33, 24),
        roof: Roof::Tile,
        tile: 0xb4815d,
        wall: 0xe7b987,
    },
    House {
        at: (204, 17),
        size: (32, 25),
        roof: Roof::Gable,
        tile: 0x507f75,
        wall: 0xd6ad8c,
    },
    House {
        at: (18, 97),
        size: (31, 23),
        roof: Roof::Tile,
        tile: 0x716287,
        wall: 0xcd9c90,
    },
];

pub(super) const FARM: House = House {
    at: (38, 23),
    size: (44, 28),
    roof: Roof::Thatch,
    tile: 0xbe9a61,
    wall: 0xc5876a,
};

pub(super) const LODGES: [House; 2] = [
    House {
        at: (35, 24),
        size: (47, 28),
        roof: Roof::Snow,
        tile: 0x945861,
        wall: 0xaf7762,
    },
    House {
        at: (196, 20),
        size: (34, 22),
        roof: Roof::Snow,
        tile: 0x6a647e,
        wall: 0xa87669,
    },
];
