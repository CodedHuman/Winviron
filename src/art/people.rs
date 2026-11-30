use super::{Canvas, Color, mix, raster, scenes::Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    pub fn from_movement(dx: i32, dy: i32) -> Self {
        if dx.abs() > dy.abs() {
            if dx < 0 { Self::West } else { Self::East }
        } else if dy < 0 {
            Self::North
        } else {
            Self::South
        }
    }
}

#[derive(Clone, Copy)]
enum Hat {
    Beanie,
    Hair,
    Hood,
    Straw,
}

#[derive(Clone, Copy)]
pub(super) struct Person {
    skin: Color,
    hair: Color,
    coat: Color,
    accent: Color,
    hat: Hat,
}

const FRONT: [&[u8]; 5] = [b"..ooo..", b".ohhho.", b"ohsssho", b"osdsdso", b".ossso."];
const BACK: [&[u8]; 5] = [b"..ooo..", b".ohhho.", b"ohhhhho", b"ohhhhho", b".ohhho."];
const SIDE: [&[u8]; 5] = [b"..ooo..", b".ohhho.", b"ohhhsso", b"ohssds.", b"..osso."];
const JACKET: [&[u8]; 3] = [b".ocaco.", b"occacco", b".occco."];

impl Person {
    pub const CAST: [Self; 4] = [
        Self {
            skin: 0xf1bf9b,
            hair: 0x795044,
            coat: 0xb86260,
            accent: 0xe5ad75,
            hat: Hat::Beanie,
        },
        Self {
            skin: 0xbc7a56,
            hair: 0x4c333a,
            coat: 0x658c7c,
            accent: 0xd9ab87,
            hat: Hat::Hair,
        },
        Self {
            skin: 0xd69776,
            hair: 0x604957,
            coat: 0x8d7aab,
            accent: 0xe9c6a4,
            hat: Hat::Hood,
        },
        Self {
            skin: 0xa76748,
            hair: 0x413037,
            coat: 0x6b858f,
            accent: 0xe7bc81,
            hat: Hat::Straw,
        },
    ];

    pub fn paint(
        &self,
        c: &mut Canvas,
        position: (i32, i32),
        facing: Facing,
        gait: f64,
        p: Palette,
        skating: bool,
    ) {
        let (x, y) = position;
        let (cx, cy) = (raster(x), raster(y));
        let outline = p.tone(0x473641);
        let jacket = p.tone(self.coat);
        let accent = p.tone(self.accent);
        let hair = p.tone(self.hair);
        let skin = p.tone(self.skin);
        let bob = (gait.sin().abs() > 0.64) as i32;
        let step = (gait.sin() * if skating { 2.4 } else { 1.4 }).round() as i32;
        c.pixel_ellipse(x + 1, y + 1, 9, 3, mix(p.ground, p.shadow, 110));
        for (side, shift) in [(-1, -step), (1, step)] {
            let foot = cx
                + side * 3
                + if matches!(facing, Facing::East | Facing::West) {
                    shift
                } else {
                    0
                };
            let depth = if matches!(facing, Facing::North | Facing::South) {
                shift
            } else {
                0
            };
            c.raster_rect(foot - 1, cy - 3 + depth, 3, 3, outline);
            if skating {
                c.raster_rect(foot - 2, cy + depth, 5, 1, 0xcfdae2);
            }
        }
        let head = match facing {
            Facing::North => BACK,
            Facing::South => FRONT,
            _ => SIDE,
        };
        let mirrored = facing == Facing::West;
        for (row, line) in head.into_iter().chain(JACKET).enumerate() {
            for (column, &cell) in line.iter().enumerate() {
                let color = match cell {
                    b'o' => outline,
                    b'h' => hair,
                    b's' => skin,
                    b'd' => mix(skin, outline, 166),
                    b'c' => jacket,
                    b'a' => {
                        if facing == Facing::North {
                            jacket
                        } else {
                            accent
                        }
                    }
                    _ => continue,
                };
                let column = if mirrored { 6 - column } else { column };
                c.raster_rect(
                    cx + column as i32 * 2 - 7,
                    cy + row as i32 * 2 - 17 - bob,
                    2,
                    2,
                    color,
                );
            }
        }
        let top = cy - 17 - bob;
        match self.hat {
            Hat::Beanie => {
                c.raster_rect(cx - 5, top - 1, 10, 4, jacket);
                c.raster_rect(cx - 6, top + 3, 12, 2, accent);
                c.raster_rect(cx - 1, top - 3, 3, 2, accent);
            }
            Hat::Hair => c.raster_rect(cx - 4, top + 1, 5, 2, mix(hair, p.light, 65)),
            Hat::Hood => {
                c.raster_rect(cx - 5, top - 1, 10, 4, jacket);
                c.raster_rect(cx - 6, top + 2, 2, 5, jacket);
                c.raster_rect(cx + 4, top + 2, 2, 5, jacket);
            }
            Hat::Straw => {
                c.raster_rect(cx - 5, top - 2, 10, 5, mix(accent, p.light, 55));
                c.raster_rect(cx - 8, top + 2, 16, 2, accent);
                c.raster_rect(cx - 5, top + 1, 10, 1, hair);
            }
        }
        if facing == Facing::North && matches!(self.hat, Hat::Hair | Hat::Straw) {
            c.raster_rect(cx - 3, cy - 7, 6, 4, accent);
            c.raster_rect(cx - 2, cy - 4, 4, 1, outline);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walkers_use_all_four_views() {
        assert!(Facing::from_movement(5, 1) == Facing::East);
        assert!(Facing::from_movement(-5, 1) == Facing::West);
        assert!(Facing::from_movement(1, 5) == Facing::South);
        assert!(Facing::from_movement(1, -5) == Facing::North);
    }
}
