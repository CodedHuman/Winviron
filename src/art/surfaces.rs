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
    match scene {
        Scene::Town => market(c, view, light, life.stock, t),
        Scene::Forest => pond(c, view, light, life, t),
        Scene::Meadow => {
            wheel(c, view, light, t);
            garden(c, view, light, life.beds);
        }
        Scene::Snow => {}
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
    // Two small schools follow different loops in open water. Their deeper
    // passes leave only a faint silhouette beneath the reflections.
    for id in 0..6 {
        let group = f64::from(id / 3);
        let phase = t * (0.19 + group * 0.06) + group * 2.4 + f64::from(id % 3) * 0.19;
        let x = (410.0 + 65.0 * group + phase.cos() * 40.0) as i32;
        let y = (252.0 - 103.0 * group + phase.sin() * 30.0) as i32;
        let heading = if phase.sin() >= 0.0 { -1 } else { 1 };
        let strength = (53.0 + (phase * 1.8).cos() * 35.0) as u32;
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
            let (x, y) = fishing_float(point(pose.at), t);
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

pub(super) fn fishing_float((x, y): Point, t: f64) -> Point {
    (x + 42, y + 10 + (t * 2.4).sin().round() as i32)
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
        }
    }
}

pub(super) fn tracks(
    c: &mut Canvas,
    view: &View,
    light: Light,
    marks: &[Print],
    time: f64,
    snowing: bool,
) {
    let lifetime = if snowing { 14.0 } else { 30.0 };
    let snow_shade = lit(0x7e8d9d, light);
    let ice = lit(0xd4eaf1, light);
    let lip = lit(0xffefda, light);
    let place = world::place(Scene::Snow);
    for mark in marks {
        let (x, y) = mark.at;
        let (dx, dy) = mark.heading;
        let alpha = ((1.0 - (time - mark.time) / lifetime).max(0.0) * 118.0) as u32;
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
