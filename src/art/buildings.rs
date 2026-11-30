use super::{Canvas, Color, SCALE, mix, scenes::Palette};

#[derive(Clone, Copy)]
pub(super) enum Roof {
    Tile,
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
        let shade = mix(tile, edge, 72);
        let highlight = mix(tile, p.light, 65);
        let eave = y + d;
        c.ellipse(x + w / 2 + 4, eave + 6, w / 2 + 5, 6, p.shadow);
        c.rect(x + 1, eave - 1, w - 1, 9, edge);
        c.rect(x + 2, eave, w - 3, 7, wall);
        c.rect(x + 2, eave + 5, w - 3, 2, wall_shadow);
        c.rect(x + w - 7, eave, 5, 7, wall_shadow);
        c.pixel_rect(
            (x + 2) * SCALE,
            (eave + 1) * SCALE,
            (w - 4) * SCALE,
            1,
            mix(wall, p.light, 63),
        );
        let door = x + w / 2 - 2;
        c.rect(door - 1, eave + 1, 6, 7, edge);
        c.rect(door, eave + 2, 4, 6, p.tone(0x9a6650));
        c.pixel_rect(door * SCALE + 6, eave * SCALE + 14, 2, 2, p.light);
        c.rect(door - 2, eave + 8, 8, 2, wall_shadow);
        for column in [x + 5, x + w - 9] {
            c.rect(column - 1, eave + 1, 6, 4, edge);
            c.rect(column, eave + 2, 4, 2, p.window());
            c.pixel_rect(column * SCALE + 5, (eave + 2) * SCALE, 1, 2 * SCALE, edge);
            c.rect(column - 1, eave + 5, 6, 1, wall_shadow);
        }
        c.polygon(
            [
                (x - 2, y + 4),
                (x + 3, y),
                (x + w - 3, y),
                (x + w + 2, y + 5),
                (x + w + 3, eave + 1),
                (x - 2, eave + 1),
            ],
            edge,
        );
        c.polygon(
            [
                (x, y + 5),
                (x + 4, y + 1),
                (x + w - 4, y + 1),
                (x + w, y + 5),
                (x + w + 1, eave - 1),
                (x - 1, eave - 1),
            ],
            tile,
        );
        c.polygon(
            [
                (x + 4, y + 1),
                (x + w - 4, y + 1),
                (x + w, y + 5),
                (x + w + 1, eave - 1),
                (x + w - 6, eave - 1),
                (x + w - 9, y + d / 2),
            ],
            shade,
        );
        let spacing = if matches!(self.roof, Roof::Thatch) {
            2
        } else {
            3
        };
        for row in (y + 5..eave - 1).step_by(spacing) {
            c.pixel_rect(x * SCALE, row * SCALE, (w - 1) * SCALE, 1, shade);
            for col in (x + 2 + row % 2 * 2..x + w - 3).step_by(5) {
                c.pixel_rect(col * SCALE, row * SCALE + 1, 1, SCALE + 1, shade);
                c.pixel_rect(col * SCALE + 2, row * SCALE + 2, 5, 1, highlight);
            }
        }
        c.pixel_rect(
            (x + 4) * SCALE,
            (y + 1) * SCALE,
            (w - 8) * SCALE,
            2,
            highlight,
        );
        c.pixel_rect(
            (x - 1) * SCALE,
            (eave - 1) * SCALE,
            (w + 2) * SCALE,
            2,
            highlight,
        );
        let (cx, cy) = self.chimney();
        c.rect(cx - 2, cy, 5, 5, edge);
        c.rect(cx - 2, cy - 3, 4, 6, p.tone(0xb77662));
        c.rect(cx - 3, cy - 3, 6, 2, edge);
        c.pixel_rect((cx - 3) * SCALE, (cy - 3) * SCALE, 5 * SCALE, 1, highlight);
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
        tile: 0xa75c64,
        wall: 0xd59176,
    },
    House {
        at: (60, 11),
        size: (32, 23),
        roof: Roof::Tile,
        tile: 0x677789,
        wall: 0xd2b395,
    },
    House {
        at: (104, 17),
        size: (33, 24),
        roof: Roof::Tile,
        tile: 0x9c735f,
        wall: 0xe7b987,
    },
    House {
        at: (204, 17),
        size: (32, 25),
        roof: Roof::Tile,
        tile: 0x667d79,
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
