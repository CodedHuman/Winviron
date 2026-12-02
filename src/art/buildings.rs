use super::{
    Canvas, Color, SCALE, grain, lighting, mix,
    scenes::Palette,
    solid::{Oblique, surface},
};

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
    fn view(self) -> Oblique {
        Oblique {
            at: (self.at.0, self.at.1 + 5),
            depth: self.size.1,
        }
    }

    fn wall_height(self) -> i32 {
        match self.roof {
            Roof::Snow | Roof::Thatch => 12,
            _ => 10,
        }
    }

    pub fn shadow(self, c: &mut Canvas, p: Palette) {
        let (x, y) = self.at;
        let (w, d) = self.size;
        let ground = y + d + 5;
        lighting::shadow(
            c,
            (x + w / 2, ground - d / 5),
            (w / 2 + 1, d / 3),
            self.wall_height() + 9,
            p.lighting,
            false,
        );
        for offset in [w / 4, w * 3 / 4] {
            lighting::pool(c, (x + offset, ground + 2), (10, 7), 65, p.lighting);
        }
    }

    pub fn draw(self, c: &mut Canvas, p: Palette) {
        let view = self.view();
        let (w, d) = self.size;
        let h = self.wall_height();
        let peak = h + if matches!(self.roof, Roof::Thatch) {
            10
        } else {
            8
        };
        let hip = if matches!(self.roof, Roof::Tile) {
            7
        } else {
            0
        };
        let middle = d * 3 / 5;
        let dark = p.tone(0x453039);
        let timber = p.tone(if matches!(self.roof, Roof::Snow) {
            0x744437
        } else {
            0x775146
        });
        let panel = |u, v, z| view.point(u, v, z);
        let wall = |c: &mut Canvas, points: [(i32, i32); 4], width, height, front| {
            surface(
                c,
                points,
                [
                    (0, 0),
                    (width * SCALE, 0),
                    (width * SCALE, height * SCALE),
                    (0, height * SCALE),
                ],
                |u, v| self.wall_material(u, v, h, front, p),
            );
        };
        wall(
            c,
            [
                panel(w, 0, h),
                panel(w, d, h),
                panel(w, d, 0),
                panel(w, 0, 0),
            ],
            d,
            h,
            false,
        );
        if hip == 0 {
            surface(
                c,
                [panel(w, 0, h), panel(w, middle, peak), panel(w, d, h)],
                [
                    (0, (peak - h) * SCALE),
                    (middle * SCALE, 0),
                    (d * SCALE, (peak - h) * SCALE),
                ],
                |u, v| self.wall_material(u, v + 4 * SCALE, h + 6, false, p),
            );
        }
        wall(
            c,
            [
                panel(0, d, h),
                panel(w, d, h),
                panel(w, d, 0),
                panel(0, d, 0),
            ],
            w,
            h,
            true,
        );

        for u in [0, w / 3, w * 2 / 3, w] {
            trim(c, panel(u, d, h), panel(u, d, 1), 3, timber);
        }
        trim(c, panel(w, 1, 2), panel(w, d, 2), 2, dark);
        trim(c, panel(0, d, 2), panel(w, d, 2), 2, timber);
        if matches!(self.roof, Roof::Gable) {
            for (from, to) in [(1, 6), (w - 1, w - 6)] {
                trim(c, panel(from, d, 3), panel(to, d, 8), 2, timber);
            }
        }

        let (door, door_width) = (
            w / 2,
            if matches!(self.roof, Roof::Thatch) {
                9
            } else {
                5
            },
        );
        let left = door - door_width / 2;
        surface(
            c,
            [
                panel(left - 1, d + 1, 7),
                panel(left + door_width, d + 1, 7),
                panel(left + door_width, d + 1, 1),
                panel(left - 1, d + 1, 1),
            ],
            [
                (0, 0),
                ((door_width + 1) * SCALE, 0),
                ((door_width + 1) * SCALE, 6 * SCALE),
                (0, 6 * SCALE),
            ],
            |u, v| {
                if u < 2 || u > door_width * SCALE || v < 2 {
                    dark
                } else if u % 5 == 0 {
                    timber
                } else {
                    mix(timber, p.tone(0xb77b57), 123)
                }
            },
        );
        if matches!(self.roof, Roof::Thatch) {
            for u in [left + 1, left + 5] {
                trim(
                    c,
                    panel(u, d + 1, 2),
                    panel(u + 3, d + 1, 6),
                    2,
                    p.tone(0xad7354),
                );
            }
        }
        stair(c, self.at.0 + door, self.at.1 + d + 5, door_width, p);
        for u in [w / 4, w * 3 / 4] {
            window(
                c,
                [
                    panel(u - 2, d, 8),
                    panel(u + 2, d, 8),
                    panel(u + 2, d, 4),
                    panel(u - 2, d, 4),
                ],
                p,
            );
        }
        window(
            c,
            [
                panel(w, d / 2 - 2, 8),
                panel(w, d / 2 + 2, 8),
                panel(w, d / 2 + 2, 4),
                panel(w, d / 2 - 2, 4),
            ],
            p,
        );

        let back_left = panel(-1, -1, h);
        let back_right = panel(w + 1, -1, h);
        let front_left = panel(-1, d + 1, h);
        let front_right = panel(w + 1, d + 1, h);
        let ridge_left = panel(hip - 1, middle, peak);
        let ridge_right = panel(w - hip + 1, middle, peak);
        let span = (w + 2) * SCALE;
        let inset = hip * SCALE;
        let run = (d - middle + 1) * SCALE;
        surface(
            c,
            [back_left, back_right, ridge_right, ridge_left],
            [(0, 0), (span, 0), (span - inset, run), (inset, run)],
            |u, v| self.roof_material(u, v, run, true, p),
        );
        if hip != 0 {
            surface(
                c,
                [back_left, front_left, ridge_left],
                [(0, 0), (d * SCALE, 0), (middle * SCALE, run)],
                |u, v| mix(self.roof_material(u, v, run, false, p), p.light, 28),
            );
            surface(
                c,
                [back_right, front_right, ridge_right],
                [(0, 0), (d * SCALE, 0), (middle * SCALE, run)],
                |u, v| mix(self.roof_material(u, v, run, false, p), dark, 65),
            );
        }
        surface(
            c,
            [ridge_left, ridge_right, front_right, front_left],
            [(inset, 0), (span - inset, 0), (span, run), (0, run)],
            |u, v| self.roof_material(u, v, run, false, p),
        );
        let lip = if matches!(self.roof, Roof::Snow) {
            p.tone(0xe3eced)
        } else {
            mix(p.tone(self.tile), p.light, 85)
        };
        trim(c, front_left, front_right, 3, dark);
        trim(
            c,
            (front_left.0, front_left.1 - 2),
            (front_right.0, front_right.1 - 2),
            2,
            lip,
        );
        trim(c, ridge_left, ridge_right, 2, lip);
        trim(c, ridge_right, front_right, 2, mix(lip, dark, 105));
        if hip != 0 {
            trim(c, ridge_left, front_left, 2, mix(lip, p.light, 32));
        }
        if matches!(self.roof, Roof::Snow) {
            for u in (-1..w).step_by(2) {
                if grain(u, self.at.0) % 5 < 2 {
                    let len = (grain(u, self.at.1) % 5 + 3) as i32;
                    let (x, y) = panel(u, d + 1, h);
                    c.pixel_polygon(
                        [(x - 1, y - 1), (x + 2, y), (x + 1, y + len)],
                        p.tone(0xbdcedb),
                    );
                }
            }
        } else if matches!(self.roof, Roof::Gable | Roof::Thatch) {
            dormer(c, panel(w / 2 - 3, d - 4, h + 2), self.tile, p);
        }
        chimney(c, self.chimney(), p);
    }

    fn wall_material(self, u: i32, v: i32, height: i32, front: bool, p: Palette) -> Color {
        let floor = height * SCALE;
        let wall = p.tone(self.wall);
        let sh = p.tone(0x4d3944);
        let grit = lighting::field(u, v, 5) as u32;
        let base = if v > floor - 7 {
            let stone = p.tone(0x968b83);
            let mortar = v % 4 == 0 || (u + (v / 4 % 2) * 4) % 9 == 0;
            mix(stone, sh, if mortar { 120 } else { grit / 3 })
        } else if matches!(self.roof, Roof::Snow) {
            mix(wall, sh, [128, 89, 48, 19, 0, 38][v.rem_euclid(6) as usize])
        } else if matches!(self.roof, Roof::Thatch) {
            let seam = if u % 6 == 0 { 87 } else { grain(u / 6, 3) % 37 };
            mix(wall, sh, seam)
        } else {
            mix(wall, p.tone(0xe8bc93), (grit / 31) * 10)
        };
        let eave_shadow = (7 - v).max(0) as u32 * 14;
        mix(base, sh, eave_shadow + if front { 8 } else { 91 })
    }

    fn roof_material(self, u: i32, v: i32, run: i32, back: bool, p: Palette) -> Color {
        let material = p.tone(self.tile);
        let dark = p.tone(0x493142);
        let facing = if back {
            mix(material, dark, 57)
        } else {
            mix(material, p.tone(0xffda9d), 33)
        };
        let patch = lighting::field(u + self.at.0, v + self.at.1, 8) as u32;
        match self.roof {
            Roof::Snow if !back && v > run - (patch / 32) as i32 => {
                mix(facing, dark, 58 + (v % 6 == 0) as u32 * 65)
            }
            Roof::Snow => {
                let snow = p.tone(if back { 0x9fb4cb } else { 0xe8e9dd });
                mix(
                    snow,
                    p.tone(0x859cb8),
                    (patch / 23) * 12 + if back { 33 } else { 0 },
                )
            }
            Roof::Thatch => {
                let fiber = grain(u + (v + 2) / 9, v / 5);
                let glow = (fiber % 6) * 12 + (patch / 44) * 13;
                let stalk = mix(facing, p.tone(0xffd796), glow);
                mix(stalk, dark, if v % 12 == 0 { 63 } else { fiber % 23 })
            }
            Roof::Tile | Roof::Gable => {
                let row = v / 7;
                let col = (u + row % 2 * 5) / 11;
                let chip = grain(col, row);
                let value = if chip & 8 == 0 {
                    p.tone(0xf2b988)
                } else {
                    dark
                };
                let tile = mix(facing, value, (chip % 6) * 14);
                if v % 7 == 6 {
                    mix(tile, dark, 113)
                } else if (u + row % 2 * 5) % 11 == 0 {
                    mix(tile, dark, 90)
                } else if v % 7 == 0 {
                    mix(tile, p.tone(0xecc395), 51)
                } else {
                    tile
                }
            }
        }
    }

    pub fn chimney(self) -> (i32, i32) {
        let (x, y) = self.view().point(
            self.size.0 * 3 / 4,
            self.size.1 / 2 + 3,
            self.wall_height() + 12,
        );
        (x / SCALE, y / SCALE + 3)
    }
}

fn trim(c: &mut Canvas, (x, y): (i32, i32), (u, v): (i32, i32), width: i32, color: Color) {
    c.stroke(x, y, u, v, width, color);
}

fn window(c: &mut Canvas, points: [(i32, i32); 4], p: Palette) {
    let casing = p.tone(0x4e353b);
    let glass = p.window();
    surface(c, points, [(0, 0), (12, 0), (12, 12), (0, 12)], |u, v| {
        if !(1..=10).contains(&u) || !(1..=10).contains(&v) || u == 6 || v == 6 {
            casing
        } else {
            mix(
                glass,
                if u < 6 { 0xfff1cf } else { 0xc77e60 },
                if v < 6 { 59 } else { 29 },
            )
        }
    });
    trim(c, points[3], points[2], 2, p.tone(0x9e6d57));
}

fn stair(c: &mut Canvas, x: i32, y: i32, width: i32, p: Palette) {
    let width = width + 2;
    c.rect(x - width / 2, y - 1, width, 3, p.tone(0x7e685d));
    c.rect(x - width / 2, y - 1, width, 1, p.tone(0xc8ad91));
    c.pixel_rect(
        (x - width / 2) * SCALE,
        (y + 1) * SCALE,
        width * SCALE,
        1,
        p.tone(0xa68b77),
    );
}

fn dormer(c: &mut Canvas, (x, y): (i32, i32), tile: Color, p: Palette) {
    let pts = [
        (x - 3, y + 3),
        (x + 7, y - 15),
        (x + 23, y + 3),
        (x + 19, y + 11),
        (x - 3, y + 11),
    ];
    c.pixel_polygon(pts, p.tone(0x573d40));
    c.pixel_polygon(
        [
            (x, y + 3),
            (x + 7, y - 7),
            (x + 14, y + 3),
            (x + 14, y + 10),
            (x, y + 10),
        ],
        p.tone(0xd69e73),
    );
    c.pixel_polygon(
        [
            (x + 7, y - 15),
            (x + 16, y - 13),
            (x + 23, y + 3),
            (x + 15, y + 3),
        ],
        p.tone(tile),
    );
    window(
        c,
        [
            (x + 4, y + 1),
            (x + 11, y + 1),
            (x + 11, y + 9),
            (x + 4, y + 9),
        ],
        p,
    );
}

fn chimney(c: &mut Canvas, (x, y): (i32, i32), p: Palette) {
    let (x, y) = (x * SCALE, (y - 3) * SCALE);
    let top = [(x - 4, y), (x + 4, y), (x + 7, y + 4), (x - 1, y + 4)];
    c.pixel_polygon(
        [(x + 4, y), (x + 7, y + 4), (x + 7, y + 14), (x + 4, y + 11)],
        p.tone(0x744b47),
    );
    c.pixel_polygon(
        [
            (x - 1, y + 4),
            (x + 7, y + 4),
            (x + 7, y + 14),
            (x - 1, y + 14),
        ],
        p.tone(0xab6d55),
    );
    c.pixel_rect(x, y + 8, 7, 1, p.tone(0x8c5648));
    c.pixel_polygon(top, p.tone(0xc9966e));
    c.pixel_rect(x, y + 1, 4, 2, p.tone(0x403239));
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
