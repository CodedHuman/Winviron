use super::{Canvas, Color, SCALE, mix, scenes::Palette};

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
    pub fn draw(self, c: &mut Canvas, p: Palette) {
        let (x, y) = self.at;
        let (w, d) = self.size;
        let edge = p.tone(0x3b2d3a);
        let wall = p.tone(self.wall);
        let wall_shadow = mix(wall, edge, 77);
        let tile = p.tone(match self.roof {
            Roof::Snow => 0xd5dce6,
            _ => self.tile,
        });
        let cedar = p.tone(self.tile);
        let dark_face = mix(tile, edge, 80);
        let front = mix(
            tile,
            p.light,
            if matches!(self.roof, Roof::Snow) {
                20
            } else {
                49
            },
        );
        let ridge = y + d / 2 - 1;
        let eave = y + d;
        let shoulder = if matches!(self.roof, Roof::Gable | Roof::Thatch) {
            2
        } else {
            9
        };
        c.ellipse(
            x + w / 2 + 4,
            eave + 4,
            w / 2 + 5,
            5,
            mix(p.ground, p.shadow, 124),
        );
        c.rect(x + 1, eave - 1, w - 1, 6, edge);
        c.rect(x + 2, eave, w - 3, 4, wall);
        c.rect(x + w - 7, eave, 5, 4, wall_shadow);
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
        c.pixel_rect(door * SCALE + 7, eave * SCALE + 9, 2, 1, p.light);
        c.rect(door - 2, eave + 5, 8, 1, wall_shadow);
        for column in [x + 5, x + w - 9] {
            c.rect(column - 1, eave, 6, 4, edge);
            c.rect(column, eave + 1, 4, 2, p.window());
            c.pixel_rect(column * SCALE + 5, (eave + 1) * SCALE, 1, 2 * SCALE, edge);
            c.pixel_rect(
                (column - 1) * SCALE,
                (eave + 3) * SCALE,
                6 * SCALE,
                2,
                cedar,
            );
        }
        c.rect(x - 2, y - 2, w + 4, d + 3, edge);
        c.polygon(
            [
                (x, y),
                (x + w, y),
                (x + w - shoulder, ridge),
                (x + shoulder, ridge),
            ],
            dark_face,
        );
        c.polygon(
            [
                (x + shoulder, ridge),
                (x + w - shoulder, ridge),
                (x + w, eave),
                (x, eave),
            ],
            front,
        );
        c.polygon(
            [(x + w, y), (x + w - shoulder, ridge), (x + w, eave)],
            mix(tile, edge, 103),
        );
        c.polygon(
            [(x, y), (x + shoulder, ridge), (x, eave)],
            mix(tile, p.light, 31),
        );
        let spacing = if matches!(self.roof, Roof::Thatch) {
            2
        } else {
            3
        };
        for row in (y + 2..eave).step_by(spacing) {
            let spread = shoulder * (d / 2 - (row - ridge).abs()).max(0) / (d / 2);
            let left = x + spread;
            let right = x + w - spread;
            let face = if row < ridge { dark_face } else { front };
            let mortar = mix(
                face,
                edge,
                if matches!(self.roof, Roof::Snow) {
                    23
                } else {
                    74
                },
            );
            let glint = mix(face, p.light, 36);
            c.pixel_rect(left * SCALE, row * SCALE, (right - left) * SCALE, 1, mortar);
            for col in (left + 2 + row % 2 * 2..right - 2).step_by(5) {
                c.pixel_rect(col * SCALE, row * SCALE + 1, 1, SCALE, mortar);
                c.pixel_rect(col * SCALE + 1, row * SCALE + 1, 5, 1, glint);
            }
        }
        c.rect(x + shoulder - 1, ridge - 1, w - 2 * shoulder + 2, 2, cedar);
        c.pixel_rect(
            (x + shoulder) * SCALE,
            (ridge - 1) * SCALE,
            (w - 2 * shoulder) * SCALE,
            2,
            mix(cedar, p.light, 88),
        );
        c.pixel_rect(
            x * SCALE,
            (eave - 1) * SCALE,
            w * SCALE,
            2,
            mix(front, p.light, 60),
        );
        if matches!(self.roof, Roof::Snow) {
            for drift in (x + 3..x + w - 2).step_by(5) {
                c.rect(drift, eave - 1, 3, 1, p.grass);
                c.pixel_rect(
                    (drift + 1) * SCALE,
                    eave * SCALE + 1,
                    2,
                    SCALE * 2,
                    mix(p.grass, p.water, 45),
                );
            }
        } else if matches!(self.roof, Roof::Gable) {
            let center = x + w / 2;
            c.rect(center - 4, y + 2, 8, 6, edge);
            c.rect(center - 3, y + 3, 6, 4, p.window());
            c.pixel_rect(center * SCALE - 1, (y + 3) * SCALE, 2, SCALE * 4, cedar);
            c.pixel_rect((center - 3) * SCALE, (y + 5) * SCALE, 6 * SCALE, 2, cedar);
        }
        let (cx, cy) = self.chimney();
        c.rect(cx - 2, cy, 5, 5, edge);
        c.rect(cx - 2, cy - 3, 4, 6, p.tone(0xb77662));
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
