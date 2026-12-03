use super::{
    Canvas, Scene,
    life::{Frame, HZ},
    mix,
    world::{Point, point},
};

pub(super) fn stations(scene: Scene) -> impl Iterator<Item = &'static super::world::Site> {
    super::world::place(scene)
        .sites
        .iter()
        .filter(|site| site.action == super::world::Action::TendLamp)
}

pub(super) fn stockpile(scene: Scene) -> Point {
    match scene {
        Scene::Town => (550, 235),
        Scene::Forest => (170, 212),
        Scene::Meadow => (157, 190),
        Scene::Snow => (113, 266),
    }
}

#[derive(Clone, Copy)]
pub(super) struct Objects {
    // A finite stockpile supplies work. Rain replenishes the farm's tank.
    pub supplies: u8,
    pub delivered: u8,
    pub lanterns: [u16; 2],
    pub requests: [Option<bool>; 2],
    pub closed: [bool; 2],
}

impl Default for Objects {
    fn default() -> Self {
        Self {
            supplies: 4,
            delivered: 0,
            lanterns: [0; 2],
            requests: [None; 2],
            closed: [false; 2],
        }
    }
}

impl Objects {
    pub fn maintain(&mut self, scene: Scene, tick: usize, rain: f32) {
        for fuel in &mut self.lanterns {
            *fuel = fuel.saturating_sub(1);
        }
        let interval = if scene == Scene::Meadow && rain > 0.2 {
            10
        } else {
            34
        };
        if tick > 0 && tick.is_multiple_of(interval * HZ) {
            self.supplies = (self.supplies + 1).min(4);
        }
        if tick > 0 && tick.is_multiple_of(45 * HZ) {
            self.delivered = self.delivered.saturating_sub(1);
        }
    }
}

pub(super) fn carried_light(pose: super::life::Pose) -> Point {
    let (x, y) = point(pose.at);
    let side = if pose.facing.0 < -0.2 { -1 } else { 1 };
    let bob = (pose.stride * 0.48).sin().round() as i32;
    (x + 6 * side, y - 7 + bob)
}

pub(super) fn paint(c: &mut Canvas, view: &mut super::backdrop::View, scene: Scene, frame: &Frame) {
    for station in stations(scene) {
        let fuel = frame.objects.lanterns[station.bed];
        let (x, y) = station.facing;
        for dx in -6i32..=6 {
            c.blend((x + dx, y + 1), 0x26302c, (112 - 12 * dx.abs()) as u32);
        }
        c.raster_rect(x - 2, y - 2, 5, 2, 0x604c38);
        c.raster_rect(x - 1, y - 14, 2, 13, 0x654330);
        c.raster_rect(x - 1, y - 13, 1, 11, 0xa67b51);
        lantern(c, (x, y - 14), fuel > 0);
        view.register_prop((x, y), 2, 18);
    }
    let (x, y) = stockpile(scene);
    view.register_prop((x, y), 13, 8);
    match scene {
        Scene::Forest | Scene::Snow => {
            c.raster_rect(x - 6, y, 14, 2, 0x544235);
            c.raster_rect(x - 6, y - 8, 2, 8, 0x72543a);
            c.raster_rect(x + 6, y - 9, 2, 9, 0x50392c);
            for i in 0..i32::from(frame.objects.supplies) {
                let (dx, dy) = (i % 2 * 5, i / 2 * 3);
                c.raster_rect(x - 5 + dx, y - 3 - dy, 7, 3, 0x77533b);
                c.raster_rect(x - 5 + dx, y - 3 - dy, 2, 2, 0xc09a66);
                c.raster_rect(x - 3 + dx, y - 3 - dy, 4, 1, 0xac8053);
            }
        }
        Scene::Town | Scene::Meadow => {
            // Open crates and a rain barrel expose their actual contents.
            let barrel = scene == Scene::Meadow;
            c.raster_rect(x - 6, y - 6, 13, 7, 0x70492f);
            c.raster_rect(x - 5, y - 8, 11, 3, 0x583e2a);
            c.raster_rect(x - 5, y, 11, 2, 0x352e28);
            for dx in [-5, -2, 2, 5] {
                c.raster_rect(x + dx, y - 5, 1, 5, 0x9c7143);
            }
            c.raster_rect(x - 7, y - 4, 15, 1, 0xb28b56);
            for i in 0..i32::from(frame.objects.supplies) {
                if barrel {
                    c.raster_rect(
                        x - 4,
                        y - 5 - i,
                        9,
                        1,
                        mix(0x325e68, 0x83abb0, (i * 45) as u32),
                    );
                } else {
                    let dx = 2 * i - 4;
                    c.raster_rect(x + dx, y - 8 - i % 2, 2, 2, 0x9f6141);
                    c.raster_rect(x + dx, y - 8 - i % 2, 1, 1, 0xd9a24e);
                }
            }
            if barrel {
                for i in 0..i32::from(frame.objects.delivered) {
                    c.raster_rect(x + 10 + i * 4, y - 2 - i % 2, 4, 4, 0x664831);
                    c.raster_rect(x + 10 + i * 4, y - 3 - i % 2, 4, 2, 0xb69150);
                }
            }
        }
    }
}

pub(super) fn lantern(c: &mut Canvas, (x, y): Point, on: bool) {
    c.raster_rect(x - 2, y - 4, 5, 1, 0x584637);
    c.raster_rect(x - 3, y - 3, 7, 1, 0x68513b);
    c.raster_rect(x - 2, y - 2, 5, 5, 0x372f2c);
    c.raster_rect(x - 1, y - 2, 3, 4, if on { 0xffd682 } else { 0x766d59 });
    c.raster_rect(x - 2, y + 2, 5, 1, 0x594735);
}
