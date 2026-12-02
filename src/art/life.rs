use std::cmp::Reverse;

use super::{
    Light, Scene, grain,
    world::{self, Action, CAST, Nav, Place, Point, Position, point},
};

const HZ: usize = 8;
const SHIFT: usize = 240;
const END: usize = SHIFT * HZ;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Parcel {
    Empty,
    Produce,
    Groceries,
    Timber,
    Fish,
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub at: Position,
    pub facing: Position,
    pub action: Action,
    pub parcel: Parcel,
    pub stride: f32,
    pub visible: bool,
}

impl Pose {
    fn home(at: Point) -> Self {
        Self {
            at: pos(at),
            facing: (0.0, 1.0),
            action: Action::Rest,
            parcel: Parcel::Empty,
            stride: 0.0,
            visible: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub people: [Pose; CAST],
    pub fuel: u8,
    pub stock: u8,
    pub beds: [Bed; 2],
}

#[derive(Clone, Copy)]
pub(super) struct Bed {
    pub crop: u8,
    pub damp_until: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Print {
    pub at: Point,
    pub heading: Point,
    pub time: f64,
    pub skate: bool,
}

struct Resident {
    pose: Pose,
    path: Vec<Point>,
    next: usize,
    target: Option<usize>,
    recent: [Option<usize>; 2],
    ready: usize,
    fatigue: u32,
    blocked: usize,
    choices: u32,
    skating: bool,
}

impl Resident {
    fn new(home: Point, id: usize, start: usize) -> Self {
        Self {
            pose: Pose::home(home),
            path: Vec::new(),
            next: 0,
            target: None,
            recent: [None; 2],
            ready: start + id * 10 + 2,
            fatigue: 0,
            blocked: 0,
            choices: 0,
            skating: false,
        }
    }

    fn go(&mut self, path: Vec<Point>, target: Option<usize>) {
        self.path = path;
        self.next = 0;
        self.target = target;
        self.pose.action = Action::Walk;
        self.pose.visible = true;
        self.blocked = 0;
    }
}

#[derive(Default)]
pub(super) struct Life {
    key: Option<(Scene, Light, bool, i32)>,
    frames: Vec<Frame>,
    prints: Vec<Print>,
    next: Option<Continuation>,
}

struct Continuation {
    actors: [Resident; CAST],
    supplies: Supplies,
}

struct Supplies {
    fuel: u8,
    stock: u8,
    beds: [Bed; 2],
}

impl Life {
    pub fn prints(&self, seconds: f64, snowing: bool) -> (&[Print], f64) {
        let duration = if snowing { 14.0 } else { 30.0 };
        let time = seconds;
        let first = self
            .prints
            .partition_point(|mark| mark.time < time - duration);
        let last = self.prints.partition_point(|mark| mark.time <= time);
        (&self.prints[first..last], time)
    }

    pub fn sample(&mut self, scene: Scene, light: Light, weather: bool, seconds: f64) -> Frame {
        let time = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let cycle = (time / SHIFT as f64) as i32;
        let key = (scene, light, weather, cycle);
        if self.key != Some(key) {
            self.replan(scene, light, weather, cycle);
            self.key = Some(key);
        }
        let frame = time.rem_euclid(SHIFT as f64) * HZ as f64;
        let i = frame as usize;
        let a = self.frames[i];
        let b = self.frames[i + 1];
        let f = frame.fract() as f32;
        Frame {
            people: std::array::from_fn(|id| {
                let at = a.people[id].at;
                let to = b.people[id].at;
                Pose {
                    at: (at.0 + (to.0 - at.0) * f, at.1 + (to.1 - at.1) * f),
                    stride: if b.people[id].visible {
                        a.people[id].stride + (b.people[id].stride - a.people[id].stride) * f
                    } else {
                        a.people[id].stride
                    },
                    ..a.people[id]
                }
            }),
            beds: a.beds.map(|mut bed| {
                bed.damp_until = (bed.damp_until - time).max(0.0);
                bed
            }),
            ..a
        }
    }

    fn replan(&mut self, scene: Scene, light: Light, weather: bool, cycle: i32) {
        let place = world::place(scene);
        let nav = Nav::new(place);
        let start = (cycle as usize)
            .saturating_mul(END)
            .min(usize::MAX - END * 2);
        let adjacent = self.key.is_some_and(|key| {
            (key.0, key.1, key.2, key.3.saturating_add(1)) == (scene, light, weather, cycle)
        });
        let saved = self.next.take().filter(|_| adjacent);
        let Continuation {
            mut actors,
            supplies,
        } = saved.unwrap_or_else(|| Continuation {
            actors: std::array::from_fn(|id| Resident::new(place.homes[id], id, start)),
            supplies: Supplies {
                fuel: u8::from(scene == Scene::Snow) * 2,
                stock: (grain(cycle, 52) % 3 + 1) as u8,
                beds: [
                    Bed {
                        crop: 5,
                        damp_until: 0.0,
                    },
                    Bed {
                        crop: 4,
                        damp_until: 0.0,
                    },
                ],
            },
        });
        let mut errands = Errands {
            place,
            nav: &nav,
            scene,
            light,
            weather,
            cycle,
            tick: start,
            supplies,
        };
        self.frames.clear();
        if adjacent {
            let oldest = start as f64 / HZ as f64 - 30.0;
            self.prints.retain(|mark| mark.time >= oldest);
        } else {
            self.prints.clear();
        }
        self.frames.reserve(END + 1);
        for tick in start..=start + END {
            self.frames.push(Frame {
                people: std::array::from_fn(|id| actors[id].pose),
                fuel: errands.supplies.fuel,
                stock: errands.supplies.stock,
                beds: errands.supplies.beds,
            });
            if tick == start + END {
                break;
            }
            errands.tick = tick;
            for turn in 0..CAST {
                let id = (turn + (tick / HZ) % CAST) % CAST;
                let rest =
                    std::array::from_fn(|i| actors[i].pose.visible.then_some(actors[i].pose.at));
                let busy: [Option<usize>; CAST] = std::array::from_fn(|i| actors[i].target);
                let actor = &mut actors[id];
                if tick >= actor.ready && actor.next == actor.path.len() {
                    let entry_clear = actor.pose.visible
                        || rest
                            .iter()
                            .flatten()
                            .all(|&near| distance(actor.pose.at, near) >= 8.0);
                    if entry_clear {
                        errands.finish(actor);
                        errands.choose(id, actor, &busy);
                    }
                }
                if actor.next < actor.path.len() {
                    let stride = actor.pose.stride;
                    errands.step(id, actor, &rest);
                    if scene == Scene::Snow
                        && actor.pose.visible
                        && (stride / 5.0) as i32 != (actor.pose.stride / 5.0) as i32
                    {
                        let heading = actor.pose.facing;
                        let length = heading.0.hypot(heading.1).max(0.01);
                        let skate = world::inside(point(actor.pose.at), place.ice);
                        let side = if (actor.pose.stride / 5.0) as i32 % 2 == 0 {
                            -1.5
                        } else {
                            1.5
                        };
                        self.prints.push(Print {
                            at: point((
                                actor.pose.at.0 - side * heading.1 / length,
                                actor.pose.at.1 + side * heading.0 / length,
                            )),
                            heading: point((heading.0 * 2.0 / length, heading.1 * 2.0 / length)),
                            time: tick as f64 / HZ as f64,
                            skate,
                        });
                    }
                } else if actor.pose.action == Action::Chat
                    && let Some(other) = rest
                        .iter()
                        .enumerate()
                        .filter_map(|(i, at)| if i != id { *at } else { None })
                        .find(|&at| distance(at, actor.pose.at) < 20.0)
                {
                    actor.pose.facing = delta(actor.pose.at, other);
                }
            }
            if scene == Scene::Meadow && tick.is_multiple_of(32 * HZ) && tick > 0 {
                for bed in &mut errands.supplies.beds {
                    if bed.damp_until > tick as f64 / HZ as f64 {
                        bed.crop = (bed.crop + 1).min(5);
                    }
                }
            }
            if tick > 0 && tick.is_multiple_of(HZ * 14) {
                errands.supplies.fuel = errands.supplies.fuel.saturating_sub(1);
            }
        }

        self.next = Some(Continuation {
            actors,
            supplies: errands.supplies,
        });
    }
}

struct Errands<'a> {
    place: &'a Place,
    nav: &'a Nav,
    scene: Scene,
    light: Light,
    weather: bool,
    cycle: i32,
    tick: usize,
    supplies: Supplies,
}

impl Errands<'_> {
    fn choose(&self, id: usize, actor: &mut Resident, busy: &[Option<usize>; CAST]) {
        let here = point(actor.pose.at);
        let home = self.place.homes[id];
        let night = self.light == Light::Night;
        let due_home = actor.pose.parcel == Parcel::Groceries
            || actor.pose.parcel == Parcel::Empty && actor.fatigue >= if night { 72 } else { 104 };
        if actor.pose.visible
            && due_home
            && let Some(path) = self.nav.route(here, home)
        {
            actor.go(path, None);
            return;
        }
        let random = grain(
            self.cycle.wrapping_add(id as i32 * 791),
            actor.choices as i32,
        );
        actor.choices = actor.choices.wrapping_add(1);
        let mut picks = Vec::with_capacity(self.place.sites.len());
        for (i, site) in self.place.sites.iter().enumerate() {
            if busy
                .iter()
                .enumerate()
                .any(|(other, slot)| other != id && *slot == Some(i))
                || actor.recent[0] == Some(i)
            {
                continue;
            }
            let companion = site.action == Action::Chat
                && busy.iter().enumerate().any(|(other, slot)| {
                    other != id
                        && slot.is_some_and(|other| {
                            let destination = self.place.sites[other];
                            destination.action == Action::Chat
                                && distance(pos(destination.at), pos(site.at)) < 30.0
                        })
                });
            let score = self.value(site, actor, id, companion);
            if score <= 0 {
                continue;
            }
            let cost = (distance(actor.pose.at, pos(site.at)) / 18.0) as i32;
            let history = i32::from(actor.recent[1] == Some(i)) * 18;
            let variety = grain(random as i32, i as i32) % 33;
            picks.push((score + variety as i32 - cost - history, i));
        }
        picks.sort_unstable_by_key(|&(score, _)| Reverse(score));
        for (_, i) in picks {
            if let Some(path) = self.nav.route(here, self.place.sites[i].at) {
                actor.go(path, Some(i));
                return;
            }
        }
        actor.ready = self.tick + HZ * 2;
        actor.target = None;
        actor.pose.action = Action::Rest;
    }

    fn value(&self, site: &world::Site, actor: &Resident, id: usize, companion: bool) -> i32 {
        use Action::*;
        let action = site.action;
        let bed = self.supplies.beds[site.bed];
        match (actor.pose.parcel, action) {
            (Parcel::Produce, Stock) | (Parcel::Timber | Parcel::Fish, Warm) => return 200,
            (Parcel::Empty, Stock) => return 0,
            (parcel, Collect | Gather | Harvest | Fish) if parcel != Parcel::Empty => return 0,
            _ => {}
        }
        let night = self.light == Light::Night;
        let snow = self.scene == Scene::Snow && self.weather;
        match action {
            Rest => 18 + (actor.fatigue / 2).min(28) as i32,
            Chat => {
                if companion {
                    68
                } else {
                    27
                }
            }
            Collect => 35 + i32::from(id == 0) * 26 + i32::from(self.supplies.stock <= 1) * 38,
            Browse if self.supplies.stock > 0 && actor.pose.parcel == Parcel::Empty => {
                36 + i32::from(id == 2) * 13
            }
            Water if !night && bed.damp_until <= self.tick as f64 / HZ as f64 => {
                40 + i32::from(id == 1) * 24
            }
            Harvest if !night && bed.crop != 0 => 38 + i32::from(id <= 1) * 24,
            Fish if !night => 44 + i32::from(id == 0) * 21,
            Gather => 21 + i32::from(id == 1) * 26 + i32::from(self.supplies.fuel == 0) * 18,
            Warm if self.supplies.fuel > 0 => 27 + i32::from(snow || night) * 34,
            Skate => 38 + i32::from(id >= 2) * 21 - i32::from(snow) * 11,
            Watch => 38,
            _ => 0,
        }
    }

    fn step(&mut self, id: usize, actor: &mut Resident, others: &[Option<Position>; CAST]) {
        let target = pos(actor.path[actor.next]);
        let at = actor.pose.at;
        let (dx, dy) = delta(at, target);
        let gap = dx.hypot(dy);
        let on_ice = world::inside(point(at), self.place.ice);
        let returning = actor.target.is_none();
        let pace = if on_ice {
            25.0
        } else if returning {
            21.0
        } else {
            16.0 + id as f32
        };
        let length = pace / HZ as f32;
        let amount = (length / gap.max(0.001)).min(1.0);
        let next = (at.0 + dx * amount, at.1 + dy * amount);
        let open = |candidate| {
            self.nav.clear(point(at), point(candidate))
                && others.iter().enumerate().all(|(other, &near)| {
                    id == other
                        || near.is_none_or(|near| {
                            distance(candidate, near) >= 7.0
                                || distance(candidate, near) >= distance(at, near) + 0.05
                        })
                })
        };
        if open(next) {
            actor.pose.at = next;
            actor.pose.facing = (dx, dy);
            actor.pose.stride += gap.min(length);
            actor.pose.action = if on_ice { Action::Skate } else { Action::Walk };
            actor.blocked = 0;
            if amount >= 1.0 {
                actor.next += 1;
                if actor.next == actor.path.len() {
                    self.arrive(actor);
                }
            }
        } else {
            // Yield by moving sideways on shared lanes. Every sidestep must stay on the walk map.
            let n = gap.max(0.001);
            for side in [1.0, -1.0] {
                let candidate = (at.0 - dy / n * side * length, at.1 + dx / n * side * length);
                if open(candidate) {
                    actor.pose.at = candidate;
                    break;
                }
            }
            actor.blocked += 1;
            if actor.blocked >= 2 * HZ {
                let blockers: Vec<_> = others
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &at)| if i != id { at.map(point) } else { None })
                    .collect();
                let destination = actor.path[actor.path.len() - 1];
                if let Some(path) = self.nav.detour(point(at), destination, &blockers) {
                    actor.go(path, actor.target);
                    return;
                }
                actor.path.clear();
                actor.next = 0;
                actor.ready = self.tick + HZ;
                actor.target = None;
                actor.skating = false;
                actor.pose.action = Action::Rest;
            }
        }
    }

    fn arrive(&mut self, actor: &mut Resident) {
        let Some(i) = actor.target else {
            actor.pose = Pose::home(point(actor.pose.at));
            actor.ready = self.tick + HZ * (8 + actor.choices as usize % 9);
            actor.fatigue = 0;
            return;
        };
        let site = self.place.sites[i];
        actor.pose.action = site.action;
        actor.pose.facing = delta(pos(site.at), pos(site.facing));
        actor.recent = [Some(i), actor.recent[0]];
        if site.action == Action::Skate && !actor.skating {
            actor.skating = true;
            let at = point(actor.pose.at);
            let phase = (f64::from(at.1 - 197) / 38.0).atan2(f64::from(at.0 - 448) / 66.0);
            let direction = if actor.choices.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let radius = if actor.choices.is_multiple_of(3) {
                0.75
            } else {
                1.0
            };
            let mut from = at;
            let mut lap = Vec::with_capacity(19);
            for step in 0..=18 {
                let angle = phase + direction * f64::from(step) * std::f64::consts::TAU / 18.0;
                let next = (
                    448 + (angle.cos() * 66.0 * radius) as i32,
                    197 + (angle.sin() * 66.0 * 0.57 * radius) as i32,
                );
                if self.nav.clear(from, next) {
                    lap.push(next);
                    from = next;
                }
            }
            if !lap.is_empty() {
                actor.go(lap, Some(i));
                actor.pose.action = Action::Skate;
                return;
            }
        }
        actor.skating = false;
        let seconds = match site.action {
            Action::Harvest | Action::Collect => 6,
            Action::Gather => 4,
            Action::Stock | Action::Browse => 5,
            Action::Fish => 12,
            Action::Warm => 10,
            Action::Chat | Action::Watch => 8,
            Action::Water => 7,
            Action::Skate => 1,
            _ => 5,
        };
        actor.fatigue = if matches!(site.action, Action::Rest | Action::Warm) {
            actor.fatigue.saturating_sub(16)
        } else {
            actor.fatigue + 10
        };
        actor.ready = self.tick + HZ * seconds + (actor.choices as usize % HZ);
    }

    fn finish(&mut self, actor: &mut Resident) {
        let Some(i) = actor.target.take() else { return };
        let site = self.place.sites[i];
        match site.action {
            Action::Harvest if self.supplies.beds[site.bed].crop > 0 => {
                self.supplies.beds[site.bed].crop =
                    self.supplies.beds[site.bed].crop.saturating_sub(2);
                actor.pose.parcel = Parcel::Produce;
            }
            Action::Collect => actor.pose.parcel = Parcel::Produce,
            Action::Gather => actor.pose.parcel = Parcel::Timber,
            Action::Stock => {
                self.supplies.stock = (self.supplies.stock + 2).min(5);
                actor.pose.parcel = Parcel::Empty;
            }
            Action::Browse if self.supplies.stock > 0 => {
                self.supplies.stock -= 1;
                actor.pose.parcel = Parcel::Groceries;
            }
            Action::Fish => actor.pose.parcel = Parcel::Fish,
            Action::Warm => {
                if actor.pose.parcel == Parcel::Timber {
                    self.supplies.fuel = 4;
                }
                actor.pose.parcel = Parcel::Empty;
            }
            Action::Water => {
                self.supplies.beds[site.bed].damp_until = self.tick as f64 / HZ as f64 + 36.0
            }
            _ => {}
        }
    }
}

fn pos((x, y): Point) -> Position {
    (x as f32, y as f32)
}

fn delta((x, y): Position, (u, v): Position) -> Position {
    (u - x, v - y)
}

fn distance(a: Position, b: Position) -> f32 {
    let (x, y) = delta(a, b);
    x.hypot(y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn residents_and_supplies_continue_across_cached_intervals() {
        for scene in Scene::ALL {
            let mut life = Life::default();
            let boundary = SHIFT as f64;
            life.sample(scene, Light::Day, true, boundary - 0.01);
            let before = life.frames[END];
            let after = life.sample(scene, Light::Day, true, boundary);
            assert_eq!(after.stock, before.stock);
            assert_eq!(after.fuel, before.fuel);
            for (a, b) in before.people.into_iter().zip(after.people) {
                assert_eq!(a.at, b.at);
                assert_eq!(a.visible, b.visible);
                assert_eq!(a.parcel, b.parcel);
            }
            assert_eq!(
                before.beds.map(|bed| bed.crop),
                after.beds.map(|bed| bed.crop)
            );
        }
    }

    #[test]
    fn residents_change_scene_surfaces() {
        let mut life = Life::default();
        for scene in Scene::ALL {
            life.replan(scene, Light::Day, true, 0);
            let changed = match scene {
                Scene::Town => {
                    life.frames
                        .windows(2)
                        .any(|pair| pair[0].stock > pair[1].stock)
                        && life
                            .frames
                            .windows(2)
                            .any(|pair| pair[0].stock < pair[1].stock)
                }
                Scene::Forest => life
                    .frames
                    .windows(2)
                    .any(|pair| pair[0].fuel < pair[1].fuel),
                Scene::Meadow => {
                    life.frames
                        .iter()
                        .any(|frame| frame.beds.iter().any(|bed| bed.damp_until > 0.0))
                        && life
                            .frames
                            .iter()
                            .any(|frame| frame.beds[0].crop < 5 || frame.beds[1].crop < 4)
                }
                Scene::Snow => {
                    life.prints.iter().any(|mark| mark.skate)
                        && life.prints.iter().any(|mark| !mark.skate)
                }
            };
            assert!(changed, "{scene:?} has no visible state change");
        }
    }

    #[test]
    fn residents_stay_on_the_map_and_run_scene_specific_errands() {
        let mut life = Life::default();
        for (scene, action) in [
            (Scene::Town, Action::Stock),
            (Scene::Forest, Action::Fish),
            (Scene::Meadow, Action::Harvest),
            (Scene::Snow, Action::Skate),
        ] {
            let nav = Nav::new(world::place(scene));
            let mut has_activity = false;
            for (light, weather, cycle) in [
                (Light::Day, true, 0),
                (Light::Day, false, 7),
                (Light::Day, true, 13),
                (Light::Dusk, false, 1),
                (Light::Dusk, true, 4),
                (Light::Night, true, 6),
            ] {
                life.replan(scene, light, weather, cycle);
                for frame in &life.frames {
                    for (id, a) in frame.people.iter().enumerate().filter(|(_, p)| p.visible) {
                        assert!(
                            nav.contains(point(a.at)),
                            "{scene:?} outside navigation: {:?}",
                            a.at
                        );
                        has_activity |= a.action == action;
                        for b in frame.people[id + 1..].iter().filter(|p| p.visible) {
                            assert!(
                                distance(a.at, b.at) >= 6.0,
                                "{scene:?} collision at {:?} and {:?}",
                                a.at,
                                b.at
                            );
                        }
                    }
                }
            }
            assert!(has_activity, "{scene:?} never chose {action:?}");
        }
    }
}
