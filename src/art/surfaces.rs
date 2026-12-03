// Moving pieces are registered to the same world coordinates as the walk map.
use std::f64::consts::TAU;

use super::{
    Canvas, Light, Scene,
    backdrop::{View, lit, pixel},
    grain,
    life::{Bed, Frame, Print},
    mix,
    world::{self, Action, Point, point},
};

pub(super) fn paint(c: &mut Canvas, view: &View, scene: Scene, light: Light, life: &Frame, t: f64) {
    entrance(c, scene, life, light);
    match scene {
        Scene::Town => {
            market(c, view, light, life.stock, t);
            market_blind(c, light, life.canopy, t);
        }
        Scene::Forest => {
            pond(c, view, light, life, t);
            if life.cooking > 0 {
                spit(c, light, life.cooking);
            }
        }
        Scene::Meadow => {
            wheel(c, view, light, t);
            garden(c, view, light, life.beds);
        }
        Scene::Snow => snow_bank(c, light, life.drift),
    }
}

fn market(c: &mut Canvas, view: &View, light: Light, stock: u8, t: f64) {
    // Move the stripes inside the actual shape of each canopy. Keep the
    // fastenings and hems fixed where they meet the timber.
    for (outline, phase) in [
        (&[(398, 159), (448, 161), (427, 183), (382, 176)][..], 0.0),
        (&[(452, 181), (480, 185), (489, 200), (464, 201)][..], 1.6),
    ] {
        for y in 159..=201 {
            for x in 381..=489 {
                let at = (x, y);
                if !world::inside(at, outline) {
                    continue;
                }
                let ripple = (t * 2.4 + f64::from(x) * 0.14 + f64::from(y) * 0.22 + phase).sin();
                let source = (x, y + if ripple >= 0.24 { 1 } else { -1 });
                if world::inside(source, outline) {
                    let i = pixel(at).unwrap();
                    let fabric = lit(view.source(pixel(source).unwrap()), light);
                    let color = mix(c.pixels[i], fabric, (ripple.abs() * 140.0) as u32);
                    c.pixels[i] = mix(
                        color,
                        lit(if ripple >= 0.0 { 0xf7daa4 } else { 0x794939 }, light),
                        (ripple.abs() * 22.0) as u32,
                    );
                }
            }
        }
    }

    // Clear the painted fruit from the three tray interiors, leaving their
    // original rims and supports. Fill the same trays as new stock arrives.
    for outline in [
        &[
            (385, 199),
            (392, 193),
            (399, 193),
            (402, 197),
            (396, 201),
            (383, 201),
        ][..],
        &[
            (404, 202),
            (411, 195),
            (419, 195),
            (419, 201),
            (424, 203),
            (418, 205),
            (404, 205),
        ],
        &[
            (421, 204),
            (423, 198),
            (431, 199),
            (431, 205),
            (428, 208),
            (421, 207),
        ],
    ] {
        for y in 192..208 {
            for x in 382..432 {
                if world::inside((x, y), outline) {
                    let wood = if grain(x, y).is_multiple_of(3) {
                        0x967148
                    } else if y % 2 == 0 {
                        0x654934
                    } else {
                        0x75573d
                    };
                    c.blend((x, y), lit(wood, light), 245);
                }
            }
        }
    }
    for &(x, y, shade, bright) in [
        (393, 197, 0xa45232, 0xe3975a),
        (428, 203, 0xb38634, 0xf1c05b),
        (411, 201, 0x6b812b, 0xc4bc63),
        (416, 199, 0x7c8939, 0xd4c46a),
        (389, 200, 0xac593b, 0xe6a476),
    ]
    .iter()
    .take(usize::from(stock))
    {
        for (dx, dy) in [(0, 0), (-2, 1), (2, 1), (0, 2)] {
            c.raster_rect(x + dx - 1, y + dy - 1, 3, 2, lit(shade, light));
            c.raster_rect(x + dx - 1, y + dy - 1, 1, 1, lit(bright, light));
        }
    }
}

fn pond(c: &mut Canvas, view: &View, light: Light, life: &Frame, t: f64) {
    for (id, fish) in life.fish.iter().enumerate() {
        if fish.hidden > 0 {
            continue;
        }
        let (x, y) = point(fish.at);
        let heading = fish.heading;
        let strength = (84.0 + (t * 0.65 + id as f64).cos() * 26.0) as u32;
        for &(dx, dy) in &[
            (0, 0),
            (1, 0),
            (2, 0),
            (0, 1),
            (1, 1),
            (-1, 0),
            (-2, 1),
            (-3, 0),
        ] {
            let at = (x + dx * heading, y + dy);
            if view.is_water(at) {
                c.blend(
                    at,
                    lit(
                        if dx >= 0 && dy == 0 {
                            0xbac48d
                        } else {
                            0x134448
                        },
                        light,
                    ),
                    strength,
                );
            }
        }
    }
    for pose in &life.people {
        if pose.visible && pose.action == Action::Fish {
            let (x, y) = world::fishing_float(point(pose.at), t);
            let age = (t * 0.85).fract();
            let radius = 1 + (age * 11.0) as i32;
            for dx in -radius..=radius {
                let dy = ((1.0 - (f64::from(dx) / f64::from(radius)).powi(2)).sqrt()
                    * f64::from(radius)
                    * 0.34)
                    .round() as i32;
                for at in [(x + dx, y + dy), (x + dx, y - dy)] {
                    if view.is_water(at) {
                        c.blend(at, lit(0xaed0b9, light), (85.0 * (1.0 - age)) as u32);
                    }
                }
            }
        }
    }
}

fn wheel(c: &mut Canvas, view: &View, light: Light, t: f64) {
    // Keep the painted wheel housing and replace its interior with a set
    // of rotating spokes, seen at the same oblique angle as the stone mill.
    let angle = t * 0.67;
    for y in -19..22 {
        for x in -18..19 {
            let u = f64::from(x) / 17.0;
            let v = f64::from(y - x / 4) / 19.0;
            let r = u.hypot(v);
            if r > 1.0 {
                continue;
            }
            let face = v.atan2(u);
            let beam = (face - angle).rem_euclid(TAU / 7.0) / (TAU / 7.0);
            let wood = if r < 0.24 {
                if v < 0.0 { 0xba8752 } else { 0x715037 }
            } else if beam.min(1.0 - beam) * r < 0.058 {
                if beam < 0.5 { 0x90663e } else { 0xb58652 }
            } else if r > 0.94 {
                0x7b553a
            } else if v > 0.04 {
                0x294c48
            } else {
                0x5a5644
            };
            let i = pixel((62 + x, 224 + y)).unwrap();
            let source = view.source(i);
            // In the lower left, the stream passes over the face of the wheel.
            let blue = source & 255;
            let red = (source >> 16) & 255;
            if y < 4 || x >= 1 || blue < red + 14 {
                let roughness = grain(x / 2, y) % 48;
                let shadow = ((v + u * 0.38 + 0.3).clamp(0.0, 1.0) * 69.0) as u32;
                let material = mix(wood, 0x302c2d, shadow + roughness);
                c.pixels[i] = mix(lit(material, light), c.pixels[i], 27 + roughness);
            }
        }
    }
    for spoke in 0..7 {
        let phase = angle + f64::from(spoke) * TAU / 7.0;
        let x = (phase.cos() * 20.0) as i32;
        let y = (phase.sin() * 21.0) as i32 + x / 4;
        if y < 10 || x > 3 {
            c.raster_rect(61 + x, 223 + y, 3, 2, lit(0xa57b4e, light));
        }
    }
}

const PLANTS: [[Point; 5]; 2] = [
    [(496, 102), (503, 91), (507, 83), (511, 102), (515, 92)],
    [(340, 208), (350, 213), (333, 218), (363, 210), (325, 223)],
];

fn garden(c: &mut Canvas, view: &View, light: Light, beds: [Bed; 2]) {
    for (row, bed) in beds.into_iter().enumerate() {
        let moisture = (bed.damp_until * 4.0).min(80.0) as u32;
        for (plant, &(x, y)) in PLANTS[row].iter().enumerate() {
            for dy in -5i32..=5 {
                for dx in -5i32..=5 {
                    if dx.pow(2) + dy.pow(2) > 25 + (grain(dx, dy) % 6) as i32 {
                        continue;
                    }
                    let at = (x + dx, y + dy);
                    let color = view.source(pixel(at).unwrap());
                    let red = (color >> 16) & 255;
                    let green = (color >> 8) & 255;
                    let blue = color & 255;
                    if plant >= usize::from(bed.crop)
                        && (green > blue + 24 || red > green + 18)
                        && dx.abs() + dy.abs() < 8
                    {
                        let soil = mix(0x60452f, 0x9c7043, grain(dx + x, dy + y) % 151);
                        c.blend(at, lit(soil, light), 220);
                    }
                    if dy >= 2 || plant >= usize::from(bed.crop) {
                        c.blend(at, lit(0x46372f, light), moisture);
                    }
                }
            }
            if bed.planted && plant >= usize::from(bed.crop) {
                c.raster_rect(x, y, 1, 3, lit(0x56753e, light));
                c.raster_rect(x - 2, y, 2, 1, lit(0x9cac4c, light));
                c.raster_rect(x + 1, y - 1, 2, 1, lit(0xc3c765, light));
            }
        }
    }
}

pub(super) fn tracks(c: &mut Canvas, view: &View, light: Light, marks: &[Print]) {
    let snow_shade = lit(0x7e8d9d, light);
    let ice = lit(0xd4eaf1, light);
    let lip = lit(0xffefda, light);
    let place = world::place(Scene::Snow);
    for mark in marks {
        let (x, y) = mark.at;
        let (dx, dy) = mark.heading;
        let alpha = ((1.0 - mark.fading) * 118.0) as u32;
        let length = if mark.skate { 2 } else { 1 };
        for step in -length..=length {
            let at = (x + dx * step / 2, y + dy * step / 2);
            if view.occludes(at, y) || mark.skate != world::inside(at, place.ice) {
                continue;
            }
            c.blend(at, if mark.skate { ice } else { snow_shade }, alpha);
        }
        if !mark.skate && !view.occludes((x, y + 1), y) {
            c.blend((x, y + 1), lip, alpha / 2);
        }
    }
}

// The blind hangs from the existing sloped front beam, between its two posts.
fn market_blind(c: &mut Canvas, light: Light, amount: f32, t: f64) {
    if amount <= 0.0 {
        return;
    }
    let drop = (amount * 28.0).round() as i32;
    for x in 381..434 {
        let u = x - 381;
        let top = 178 + u / 7;
        let fold = u % 11;
        let cloth = if (u / 11) % 2 == 0 {
            0xbd6645
        } else {
            0xe2b87f
        };
        let sag = ((u * (52 - u)) / 230).min(2);
        let flutter = ((t * 2.7 + f64::from(u) * 0.13).sin() * f64::from(amount)).round() as i32;
        let hem = drop + sag + flutter;
        for y in 0..=hem {
            let weave = grain(x / 2, y / 2) % 15;
            let crease = [71, 52, 29, 14, 4, 0, 6, 12, 22, 34, 50][fold as usize];
            let shadow = (8 - y).max(0) as u32 * 7 + weave + crease;
            let shade = if y == hem {
                0x5e3728
            } else if y + 1 == hem {
                0xc28e55
            } else if (u == 1 || u == 50) && y > 1 {
                0x9d7950
            } else {
                mix(cloth, 0x462f31, shadow)
            };
            c.blend((x, top + y), lit(shade, light), 248);
        }
    }
}

fn spit(c: &mut Canvas, light: Light, remaining: u16) {
    for x in [143, 163] {
        c.raster_rect(x, 213, 2, 14, lit(0x583c2b, light));
        c.raster_rect(x, 214, 1, 10, lit(0xb68353, light));
    }
    c.raster_rect(142, 214, 24, 1, lit(0x764a30, light));
    let fish = if remaining > 70 { 0x9faca0 } else { 0xc68147 };
    c.raster_rect(150, 213, 7, 3, lit(fish, light));
    c.raster_rect(148, 212, 2, 4, lit(fish, light));
    c.raster_rect(152, 213, 3, 1, lit(0xe8c698, light));
}

fn snow_bank(c: &mut Canvas, light: Light, drift: f32) {
    // Snow builds up across the ramp. The bank recedes when the path is cleared.
    for y in 244i32..277 {
        let center = 388 - (y - 245) * 3 / 4;
        for x in center - 11..=center + 11 {
            let edge = (x - center).abs() as f32 / 12.0;
            let grain = grain(x / 3, y / 2) % 17;
            let coverage = (drift * 1.6 + edge * 0.35 - grain as f32 / 31.0).clamp(0.0, 1.0);
            let snow = if grain < 4 { 0xd1d8e3 } else { 0xf8e9db };
            c.blend((x, y), lit(snow, light), (coverage * 182.0) as u32);
        }
    }
}

// Each threshold follows the existing door frame or tent opening. A visitor
// pushes the door open and a shaft of interior light crosses the step.
fn entrance(c: &mut Canvas, scene: Scene, life: &Frame, light: Light) {
    if life.door <= 0.0 && !life.sheltered {
        return;
    }
    let (x, y, w, h) = match scene {
        Scene::Town => (259, 125, 12, 20),
        Scene::Forest => (125, 208, 14, 13),
        Scene::Meadow => (173, 188, 10, 16),
        Scene::Snow => (131, 101, 14, 14),
    };
    let warmth = if light == Light::Day {
        0xd9a766
    } else {
        0xffb85e
    };
    let opening = if scene == Scene::Forest && life.sheltered {
        1.0
    } else {
        life.door
    };
    let width = (w as f32 * opening).round() as i32;
    for dy in 0..h {
        let span = if scene == Scene::Forest {
            width * (h - dy) / h
        } else {
            width
        };
        for dx in 0..span {
            let u = x + dx
                - if scene == Scene::Forest {
                    span / 2
                } else {
                    w / 2
                };
            c.blend(
                (u, y - dy),
                mix(0x35262a, warmth, (100 - dy * 4).max(0) as u32),
                210,
            );
        }
    }
    for dy in 1..=12 {
        for dx in -w..=w {
            let falloff = (w - dx.abs()) * (13 - dy);
            c.blend(
                (x + dx + dy / 3, y + dy),
                warmth,
                (opening * falloff as f32 * 0.55) as u32,
            );
        }
    }
}
