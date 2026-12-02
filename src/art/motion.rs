use std::f64::consts::TAU;

use super::{
    Canvas, DESIGN_HEIGHT as HEIGHT, DESIGN_WIDTH as WIDTH, Light, SCALE, Scene,
    buildings::{FARM, LODGES, TOWN},
    grain, lighting, mix,
    people::{Facing, Person},
    scenes::{
        FARM_MILL, FOREST_FIRE, FOREST_SPRING, FOREST_WALK, Palette, Point, SNOW_FIRE,
        TOWN_FOUNTAIN, TOWN_LAMPS, TOWN_WALK, canal_center,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Activity {
    Walk,
    Browse,
    Fish,
    Water,
    Rest,
    Skate,
}

#[derive(Clone, Copy)]
struct Stop(Point, Activity);

#[derive(Clone, Copy)]
struct Actor {
    at: Point,
    facing: Facing,
    activity: Activity,
    beat: f64,
    outfit: usize,
}

fn actor(route: &[Stop], seconds: f64, outfit: usize, speed: f64) -> Actor {
    let segments = || route.iter().zip(route.iter().cycle().skip(1));
    let timing = |from: &Stop, to: &Stop| {
        let (x, y) = from.0;
        let (target_x, target_y) = to.0;
        let dx = target_x - x;
        let dy = target_y - y;
        let travel = f64::from(dx).hypot(f64::from(dy)) / speed;
        let pause = match from.1 {
            Activity::Walk | Activity::Skate => 0.0,
            Activity::Browse => 3.0,
            Activity::Fish => 6.0,
            Activity::Water => 3.6,
            Activity::Rest => 4.5,
        };
        (dx, dy, travel, pause)
    };
    let duration: f64 = segments()
        .map(|(from, to)| {
            let (_, _, travel, pause) = timing(from, to);
            travel + pause
        })
        .sum();
    let mut time = seconds.rem_euclid(duration);
    for (from, to) in segments() {
        let (dx, dy, travel, pause) = timing(from, to);
        if time >= pause + travel {
            time -= pause + travel;
            continue;
        }
        let waiting = time < pause;
        let f = if waiting {
            0.0
        } else {
            (time - pause) / travel
        };
        let (x, y) = from.0;
        let x = (f64::from(SCALE) * (f64::from(x) + f64::from(dx) * f)).round() as i32;
        let y = (f64::from(SCALE) * (f64::from(y) + f64::from(dy) * f)).round() as i32;
        return Actor {
            at: (x, y),
            facing: if waiting && from.1 == Activity::Fish {
                Facing::East
            } else if waiting && from.1 == Activity::Water {
                Facing::North
            } else {
                Facing::from_movement(dx, dy)
            },
            activity: if waiting || from.1 == Activity::Skate {
                from.1
            } else {
                Activity::Walk
            },
            beat: if waiting { 0.0 } else { seconds * 8.0 },
            outfit,
        };
    }
    unreachable!("a finite time within the route ends on one segment")
}

fn people<const N: usize>(c: &mut Canvas, p: Palette, mut actors: [Actor; N], t: f64) {
    actors.sort_by_key(|actor| actor.at.1);
    for person in actors {
        Person::CAST[person.outfit].paint(
            c,
            person.at,
            person.facing,
            person.beat,
            p,
            person.activity == Activity::Skate,
        );
        let (x, y) = person.at;
        let side = if person.facing == Facing::West { -1 } else { 1 };
        match person.activity {
            Activity::Fish => {
                let twitch = (t * 2.1).sin() as i32;
                c.stroke(
                    x + side * 9,
                    y - 9,
                    x + side * 19,
                    y - 16 + twitch,
                    2,
                    p.tone(0xc69b72),
                );
                c.stroke(
                    x + side * 19,
                    y - 16 + twitch,
                    x + side * 23,
                    y + 1,
                    1,
                    p.tone(0xd3dad1),
                );
                c.pixel_rect(x + side * 22, y + 1, 3, 2, 0xe98f85);
            }
            Activity::Water => {
                let can = p.tone(0x9dbccc);
                c.pixel_ellipse(x + side * 12, y - 8, 5, 3, can);
                c.stroke(x + side * 13, y - 8, x + side * 19, y - 10, 2, can);
                for i in 0..5 {
                    let fall = (t * 18.0 + f64::from(i * 5)).rem_euclid(14.0) as i32;
                    c.pixel_rect(x + side * (20 + fall / 3), y - 10 + fall, 1, 2, can);
                }
            }
            Activity::Browse => {
                c.pixel_rect(x + side * 9, y - 9, 4, 4, p.tone(0xebc588));
                c.pixel_rect(x + side * 9, y - 9, 4, 1, p.light);
            }
            Activity::Rest | Activity::Walk | Activity::Skate => {}
        }
    }
}

fn lanterns_due(t: f64) -> bool {
    let cycle = (t / 36.0).floor() as i32;
    let start = 15.0 + f64::from(grain(cycle, 2) % 10);
    (start..start + 8.0).contains(&t.rem_euclid(36.0))
}

pub(super) fn paint(c: &mut Canvas, scene: Scene, p: Palette, t: f64, weather: bool) {
    match scene {
        Scene::Town => town(c, p, t),
        Scene::Forest => forest(c, p, t),
        Scene::Meadow => meadow(c, p, t, weather),
        Scene::Snow => snow(c, p, t),
    }
    if weather {
        atmosphere(c, scene, p, t);
    }
}

fn town(c: &mut Canvas, p: Palette, t: f64) {
    let (fx, fy) = TOWN_FOUNTAIN;
    for i in 0..8 {
        let age = (t * 2.0 + f64::from(i) / 8.0).fract();
        let dx = if i % 2 == 0 { -1.0 } else { 1.0 };
        let x = fx * SCALE + (age * dx * 12.0) as i32;
        let y = (fy - 4) * SCALE + (age * (17.0 * age - 10.0)) as i32;
        c.shade_pixel(x, y, p.tone(0xdce2d1), 122);
    }
    if p.lighting != Light::Day {
        // Short, broken horizontal highlights mirror the bridge lanterns below the deck.
        for (x, seed) in [(159, 31), (192, 18)] {
            for i in 0..13 {
                let phase = (t * 1.5 + f64::from(i * 13 + seed)).sin();
                let px = x * SCALE + (phase * 3.0) as i32;
                let y = (88 + i) * SCALE + (phase * 2.0) as i32;
                let amplitude = (75 - i * 4) as u32;
                let width = 1 + ((i * 7 + seed) % 5) + (phase * 2.0).max(0.0) as i32;
                for dx in -width..width {
                    c.shade_pixel(px + dx, y, 0xf4bf86, amplitude);
                }
            }
        }
    }
    let boat_y = 70.0 + (t * 0.15).sin() * 44.0;
    // On the far side of the bridge the hull is occluded by the deck.
    if !(69.0..91.0).contains(&boat_y) {
        let x = (canal_center(boat_y) * f64::from(SCALE)).round() as i32;
        let y = (boat_y * f64::from(SCALE)).round() as i32;
        let hull = p.tone(0x93694e);
        let wake = mix(p.water, p.grass, 117);
        let stern = if (t * 0.15).cos() > 0.0 { -1 } else { 1 };
        for lap in 0..3 {
            let depth = 16 + lap * 6;
            let span = 8 + lap * 3;
            c.stroke(
                x - span,
                y + (depth + 2) * stern,
                x,
                y + depth * stern,
                1,
                wake,
            );
            c.stroke(
                x,
                y + depth * stern,
                x + span,
                y + (depth + 2) * stern,
                1,
                wake,
            );
        }
        c.pixel_polygon(
            [
                (x, y - 16),
                (x + 8, y - 9),
                (x + 7, y + 7),
                (x, y + 15),
                (x - 8, y + 6),
                (x - 8, y - 9),
            ],
            hull,
        );
        let deck = p.tone(0xbc9674);
        c.pixel_rect(x - 5, y - 9, 11, 18, deck);
        for slat in [-7, -3, 1, 5] {
            c.pixel_rect(x - 5, y + slat, 11, 1, mix(deck, hull, 95));
        }
        c.pixel_rect(x - 6, y - 6, 2, 11, mix(deck, p.light, 63));
        c.pixel_rect(x + 5, y - 6, 2, 11, p.tone(0x684a48));
        c.pixel_ellipse(x, y - 5, 4, 4, p.tone(0x765664));
        c.pixel_rect(x - 2, y + 5, 5, 5, hull);
        c.pixel_rect(x - 1, y + 6, 3, 3, p.window());
        let swing = (t * 3.7).sin();
        c.stroke(
            x - 12,
            y - (swing * 8.0) as i32,
            x - 5,
            y - 2,
            2,
            p.tone(0xc0aa8a),
        );
        c.stroke(
            x + 12,
            y + (swing * 8.0) as i32,
            x + 5,
            y - 2,
            2,
            p.tone(0xc0aa8a),
        );
    }
    let market = lanterns_due(t);
    let cross: [Stop; 19] = std::array::from_fn(|i| {
        let point = if i < 10 { i + 1 } else { 19 - i };
        let activity = if point == 10 {
            Activity::Rest
        } else {
            Activity::Walk
        };
        Stop(TOWN_WALK[point], activity)
    });
    let browse = [
        Stop((78, 99), Activity::Walk),
        Stop((85, 86), Activity::Browse),
        Stop((97, 83), Activity::Walk),
        Stop((124, 85), Activity::Browse),
        Stop((137, 93), Activity::Walk),
        Stop((115, 99), Activity::Rest),
    ];
    let home = [
        Stop((60, 132), Activity::Walk),
        Stop((62, 108), Activity::Walk),
        Stop((73, 98), Activity::Walk),
        Stop((95, 99), Activity::Rest),
        Stop((73, 98), Activity::Walk),
        Stop((62, 108), Activity::Walk),
    ];
    people(
        c,
        p,
        [
            actor(&cross, t, 0, 6.8),
            actor(&browse, t + 6.3, 1, 4.9),
            actor(&home, t + 12.0, 2, 5.3),
        ],
        t,
    );
    if market {
        for (x, y) in TOWN_LAMPS {
            let glow = (55.0 + (t * 4.0 + f64::from(x)).sin() * 31.0) as u32;
            for dx in -5..=5 {
                c.shade_pixel(x * SCALE + dx, (y - 6) * SCALE - 2, p.light, glow);
            }
        }
        // Warm lanterns drift from the market, rising above the roofs.
        for i in 0..10 {
            let rise = (t * 13.0 + f64::from(i * 27)).rem_euclid(144.0);
            let x = (92 + i * 4) * SCALE + ((t * 1.3 + f64::from(i)).sin() * 7.0) as i32;
            let y = 66 * SCALE - rise as i32;
            c.shade_pixel(x, y - 1, 0xffb374, 126);
            c.pixel_rect(x - 1, y, 4, 4, p.tone(0xec9b69));
            c.pixel_rect(x, y + 1, 2, 2, p.light);
        }
    }
    for house in [TOWN[0], TOWN[2], TOWN[3]] {
        smoke(c, house.chimney(), t, p);
    }
}

fn forest(c: &mut Canvas, p: Palette, t: f64) {
    let (x, y) = (FOREST_SPRING.0 * SCALE, FOREST_SPRING.1 * SCALE);
    let foam = p.tone(0xcbe3c9);
    for i in 0..10 {
        let g = grain(i, 31);
        let length = 2 + (g % 5) as i32;
        let drop = (t * 21.0 + f64::from(i * 7)).rem_euclid(21.0) as i32;
        let xx = x + ((g >> 8) % 19) as i32 - 9;
        for dy in 0..length {
            c.shade_pixel(xx, y - 13 + drop + dy, foam, 96);
        }
        let ring = (t * 7.0 + f64::from(i * 5)).rem_euclid(19.0) as i32;
        let outward = (xx - x).signum() * ring / 2;
        c.shade_pixel(xx + outward, y + 9 + ring / 3, foam, 100 - ring as u32 * 4);
    }
    let angle = t * 0.38;
    for (offset, size) in [(0.0, 1.0), (0.24, 0.67)] {
        let theta = angle - offset;
        duck(
            c,
            (151.0 + theta.cos() * 26.0, 67.0 + theta.sin() * 14.0),
            theta.sin() < 0.0,
            size,
            p,
        );
    }
    let fishing = [
        Stop(FOREST_WALK[6], Activity::Walk),
        Stop((109, 98), Activity::Fish),
        Stop(FOREST_WALK[6], Activity::Walk),
        Stop(FOREST_WALK[5], Activity::Walk),
        Stop(FOREST_WALK[4], Activity::Rest),
        Stop(FOREST_WALK[5], Activity::Walk),
    ];
    let hike = [
        Stop(FOREST_WALK[1], Activity::Walk),
        Stop(FOREST_WALK[2], Activity::Walk),
        Stop(FOREST_WALK[3], Activity::Walk),
        Stop(FOREST_WALK[4], Activity::Walk),
        Stop(FOREST_WALK[5], Activity::Walk),
        Stop(FOREST_WALK[6], Activity::Walk),
        Stop(FOREST_WALK[7], Activity::Walk),
        Stop(FOREST_WALK[8], Activity::Walk),
        Stop((111, 67), Activity::Fish),
        Stop(FOREST_WALK[8], Activity::Walk),
        Stop(FOREST_WALK[7], Activity::Walk),
        Stop(FOREST_WALK[6], Activity::Walk),
        Stop(FOREST_WALK[5], Activity::Walk),
        Stop(FOREST_WALK[4], Activity::Walk),
        Stop(FOREST_WALK[3], Activity::Walk),
        Stop(FOREST_WALK[2], Activity::Walk),
    ];
    people(
        c,
        p,
        [
            actor(&fishing, t + 4.0, 3, 5.2),
            actor(&hike, t + 10.0, 0, 6.0),
        ],
        t,
    );
    fire(c, FOREST_FIRE, p, t);
}

fn duck(c: &mut Canvas, at: (f64, f64), east: bool, size: f64, p: Palette) {
    let x = (at.0 * f64::from(SCALE)) as i32;
    let y = (at.1 * f64::from(SCALE)) as i32;
    let width = (10.0 * size) as i32;
    let direction = if east { 1 } else { -1 };
    let down = p.tone(0xf2d3a4);
    let cream = p.tone(if size < 1.0 { 0xf4d287 } else { 0xf5e3c3 });
    let shade = mix(down, p.tone(0xad8867), 117);
    let tail = x - direction * width;
    let crest = x + direction * (width - 3);
    let wake = mix(p.water, p.grass, 104);
    for i in [0, 1] {
        c.stroke(
            tail - direction * (5 + i * 4),
            y + 3 + i * 2,
            x,
            y + 3 + i * 2,
            1,
            wake,
        );
    }
    c.pixel_ellipse(x, y, width, 5, shade);
    c.pixel_ellipse(x - direction, y - 2, width - 1, 4, down);
    c.pixel_ellipse(x - direction * 2, y - 3, (width - 3).max(2), 2, cream);
    c.pixel_rect(tail - 1, y - 2, 3, 2, cream);
    c.pixel_ellipse(crest, y - 4, 4, 4, cream);
    c.pixel_rect(crest + direction, y - 6, 2, 1, p.shadow);
    c.pixel_rect(crest + direction * 4 - 1, y - 4, 4, 2, p.tone(0xe9a16b));
}

fn meadow(c: &mut Canvas, p: Palette, t: f64, weather: bool) {
    let (x, y) = FARM_MILL;
    let velocity = if weather { 0.64 } else { 0.3 };
    let x = x * SCALE;
    let y = y * SCALE;
    for i in 0..4 {
        let (s, co) = (t * velocity + f64::from(i) * TAU / 4.0).sin_cos();
        let endpoint = |radius: f64, width: f64| {
            (
                x + (co * radius - s * width) as i32,
                y + (s * radius + co * width) as i32,
            )
        };
        c.pixel_polygon(
            [
                endpoint(2.0, -1.0),
                endpoint(34.0, -2.0),
                endpoint(36.0, 6.0),
                endpoint(13.0, 5.0),
            ],
            p.tone(0x7f6557),
        );
        c.pixel_polygon(
            [
                endpoint(14.0, 0.0),
                endpoint(33.0, 0.0),
                endpoint(33.0, 5.0),
                endpoint(16.0, 4.0),
            ],
            p.tone(0xead4a5),
        );
    }
    c.pixel_ellipse(x, y, 4, 4, p.tone(0x72645a));
    c.pixel_ellipse(x - 1, y - 1, 2, 2, p.light);
    let farming = [
        Stop((117, 63), Activity::Walk),
        Stop((139, 59), Activity::Walk),
        Stop((162, 59), Activity::Water),
        Stop((189, 60), Activity::Water),
        Stop((203, 67), Activity::Walk),
        Stop((204, 79), Activity::Walk),
        Stop((192, 81), Activity::Walk),
        Stop((148, 76), Activity::Walk),
        Stop((116, 68), Activity::Walk),
    ];
    let walk = [
        Stop((48, 124), Activity::Walk),
        Stop((50, 91), Activity::Walk),
        Stop((67, 75), Activity::Walk),
        Stop((107, 69), Activity::Rest),
        Stop((67, 75), Activity::Walk),
        Stop((50, 91), Activity::Walk),
    ];
    people(
        c,
        p,
        [
            actor(&farming, t + 8.0, 3, 5.2),
            actor(&walk, t + 15.0, 1, 5.3),
        ],
        t,
    );
    for i in 0..4 {
        let a = t * (0.39 + f64::from(i) * 0.03) + f64::from(i) * 1.7;
        let x = (207 + i % 2 * 24) * SCALE + (a.sin() * 15.0) as i32;
        let y = (103 + i / 2 * 15) * SCALE + ((a * 0.8).cos() * 11.0) as i32;
        let side = if a.cos() >= 0.0 { 1 } else { -1 };
        let wool = p.tone(0xe7d7b6);
        c.pixel_ellipse(x, y + 1, 11, 3, p.shadow);
        c.pixel_rect(x + side * 6, y - 2, 2, 4, p.shadow);
        c.pixel_rect(x - side * 4, y - 2, 2, 4, p.shadow);
        c.pixel_ellipse(x, y - 5, 11, 6, wool);
        let fleece = p.tone(0xf0e6c8);
        for (dx, dy, r) in [(-6, -6, 4), (-3, -9, 4), (2, -8, 5), (6, -5, 4), (0, -4, 3)] {
            c.pixel_ellipse(x + dx, y + dy, r, 3, fleece);
            c.pixel_rect(x + dx - 1, y + dy - 1, 2, 1, mix(fleece, p.light, 82));
        }
        let graze = if ((t + f64::from(i)) * 0.9).sin() > 0.4 {
            3
        } else {
            0
        };
        c.pixel_ellipse(x + side * 9, y - 7 + graze, 4, 4, p.tone(0x957f6c));
        c.pixel_rect(x + side * 10, y - 8 + graze, 1, 1, p.light);
        c.pixel_rect(x + side * 6, y - 11 + graze, 3, 2, wool);
    }
    for i in 0..3 {
        let a = t * 1.5 + f64::from(i) * 2.1;
        let east = if a.cos() >= 0.0 { 1 } else { -1 };
        let x = (30 + 6 * i) * SCALE + (a.sin() * 12.0) as i32;
        let y = (78 + i * 4) * SCALE + ((a * 1.4).cos() * 5.0) as i32;
        c.pixel_ellipse(x, y + 1, 6, 3, p.shadow);
        c.pixel_ellipse(x, y - 1, 6, 4, p.tone(0xe6bd8f));
        c.pixel_ellipse(x - 2 * east, y - 2, 3, 2, p.tone(0xc38b6c));
        c.pixel_ellipse(x + east * 4, y - 3, 3, 3, p.tone(0xf5dcb5));
        c.pixel_rect(x + east * 6, y - 3, 2, 1, p.tone(0xe79477));
        c.pixel_rect(x + east * 4, y - 6, 2, 2, p.tone(0xc86f6c));
    }
    smoke(c, FARM.chimney(), t, p);
}

fn snow(c: &mut Canvas, p: Palette, t: f64) {
    let loop_ice = [
        Stop((134, 86), Activity::Skate),
        Stop((148, 70), Activity::Skate),
        Stop((183, 72), Activity::Skate),
        Stop((205, 87), Activity::Skate),
        Stop((190, 108), Activity::Skate),
        Stop((156, 111), Activity::Skate),
    ];
    let visit = [
        Stop((42, 84), Activity::Walk),
        Stop((65, 76), Activity::Walk),
        Stop((89, 77), Activity::Walk),
        Stop((99, 89), Activity::Rest),
        Stop((89, 77), Activity::Walk),
        Stop((65, 76), Activity::Walk),
    ];
    people(
        c,
        p,
        [
            actor(&loop_ice, t + 3.0, 0, 12.5),
            actor(&loop_ice, t + 9.0, 2, 11.0),
            actor(&visit, t + 2.5, 1, 5.4),
        ],
        t,
    );
    fire(c, SNOW_FIRE, p, t);
    for house in LODGES {
        smoke(c, house.chimney(), t, p);
    }
}

fn fire(c: &mut Canvas, (x, y): Point, p: Palette, t: f64) {
    let flicker = 17 + ((t * 9.7).sin() * 8.0 + (t * 21.0).cos() * 4.0) as i32;
    lighting::pool(c, (x, y), (13, 9), flicker, p.lighting);
    let x = x * SCALE;
    let y = y * SCALE;
    let height = 13 + (t * 14.0).sin().mul_add(3.0, 0.0) as i32;
    c.pixel_ellipse(x, y - 3, 9, 4, 0xe7956a);
    c.pixel_polygon(
        [
            (x - 7, y - 3),
            (x - 7, y - 10),
            (x - 2, y - 8),
            (x + 1, y - height),
            (x + 6, y - 10),
            (x + 8, y - 3),
        ],
        0xf5a06a,
    );
    c.pixel_polygon([(x - 3, y - 3), (x + 1, y - 10), (x + 4, y - 3)], p.light);
    for i in 0..5 {
        let age = (t * 10.0 + f64::from(i * 8)).rem_euclid(29.0);
        let ember = ((t * 2.7 + f64::from(i)).sin() * age / 6.0) as i32;
        c.shade_pixel(
            x + ember,
            y - 11 - age as i32,
            p.light,
            185 - age as u32 * 4,
        );
    }
}

fn smoke(c: &mut Canvas, (x, y): Point, t: f64, p: Palette) {
    let tone = p.tone(0xe5d7ce);
    for i in 0..6 {
        let rise = (t * 11.0 + f64::from(i * 7)).rem_euclid(39.0);
        let a = (t * 0.7 + rise * 0.13).sin();
        let xx = x * SCALE + (rise * 0.35 + a * rise * 0.17) as i32;
        let yy = (y - 3) * SCALE - rise as i32;
        let r = 1 + rise as i32 / 10;
        let alpha = (78.0 * (1.0 - rise / 39.0)) as u32;
        for dy in -r..=r {
            for dx in -(r + 1)..=r + 1 {
                if dx.abs() + dy.abs() < r * 2 + 1 {
                    c.shade_pixel(xx + dx, yy + dy, tone, alpha);
                }
            }
        }
    }
}

fn atmosphere(c: &mut Canvas, scene: Scene, p: Palette, t: f64) {
    let snow = scene == Scene::Snow;
    let gust = if snow {
        ((t / 18.0).sin().max(0.0)).powi(6) * 24.0
    } else {
        0.0
    };
    for i in 0..if snow { 270 } else { 54 } {
        let g = grain(i, 23);
        let x0 = g % WIDTH as u32;
        let y0 = (g >> 11) % HEIGHT as u32;
        let variation = 0.5 + f64::from(g % 19) * 0.08;
        let x = (f64::from(x0)
            + t * variation * if snow { 7.0 } else { 3.0 }
            + (t * 0.9 + f64::from(i)).sin() * (9.0 + gust))
            .rem_euclid(f64::from(WIDTH)) as i32;
        let y = (f64::from(y0) + t * variation * if snow { 15.0 } else { -1.7 })
            .rem_euclid(f64::from(HEIGHT)) as i32;
        let intensity = if snow {
            118 + g % 86
        } else {
            (80.0 + (t * 2.5 + f64::from(i)).sin() * 71.0) as u32
        };
        let color = if snow { 0xf6f1e9 } else { p.light };
        c.shade_pixel(x, y, color, intensity);
        if snow && g.is_multiple_of(5) {
            c.shade_pixel(x + 1, y, color, intensity / 2);
            c.shade_pixel(x, y + 1, color, intensity / 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_travels_then_stops_for_an_activity() {
        let route = [
            Stop((10, 10), Activity::Walk),
            Stop((18, 10), Activity::Water),
        ];
        let walking = actor(&route, 1.0, 0, 4.0);
        let watering = actor(&route, 3.0, 0, 4.0);
        assert_eq!(
            (walking.at, walking.activity),
            ((14 * SCALE, 10 * SCALE), Activity::Walk)
        );
        assert_eq!(
            (watering.at, watering.activity),
            ((18 * SCALE, 10 * SCALE), Activity::Water)
        );
        assert_eq!(watering.beat, 0.0);
        assert_eq!(actor(&route, 4.0, 0, 4.0).at, watering.at);
    }

    #[test]
    fn the_lantern_event_has_a_start_and_end() {
        for (cycle, time) in [0, 1, 2, 60].into_iter().map(|n| (n, f64::from(n * 36))) {
            let start = 15.0 + f64::from(grain(cycle, 2) % 10);
            assert!(!lanterns_due(time + start - 0.1));
            assert!(lanterns_due(time + start + 3.0));
            assert!(!lanterns_due(time + start + 8.0));
        }
    }
}
