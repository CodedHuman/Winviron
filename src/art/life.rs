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
}

impl Resident {
    fn new(home: Point, id: usize) -> Self {
        Self {
            pose: Pose::home(home),
            path: Vec::new(),
            next: 0,
            target: None,
            recent: [None; 2],
            ready: id * 10 + 2,
            fatigue: 0,
            blocked: 0,
            choices: 0,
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
}

impl Life {
    pub fn sample(&mut self, scene: Scene, light: Light, weather: bool, seconds: f64) -> Frame {
        let time = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let cycle = (time / SHIFT as f64) as i32;
        let key = (scene, light, weather, cycle);
        if self.key != Some(key) {
            self.key = Some(key);
            self.replan(scene, light, weather, cycle);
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
                    stride: a.people[id].stride + (b.people[id].stride - a.people[id].stride) * f,
                    ..a.people[id]
                }
            }),
            fuel: a.fuel,
        }
    }

    fn replan(&mut self, scene: Scene, light: Light, weather: bool, cycle: i32) {
        let place = world::place(scene);
        let nav = Nav::new(place);
        let mut actors: [Resident; CAST] =
            std::array::from_fn(|id| Resident::new(place.homes[id], id));
        let mut errands = Errands {
            place,
            nav: &nav,
            scene,
            light,
            weather,
            cycle,
            tick: 0,
            fuel: 0,
            stock: (grain(cycle, 52) % 3 + 1) as u8,
        };
        self.frames.clear();
        self.frames.reserve(END + 1);
        for tick in 0..=END {
            self.frames.push(Frame {
                people: std::array::from_fn(|id| actors[id].pose),
                fuel: errands.fuel,
            });
            errands.tick = tick;
            if tick == END - 55 * HZ {
                for actor in &mut actors {
                    actor.path.clear();
                    actor.next = 0;
                    actor.ready = tick;
                    actor.target = None;
                }
            }
            for turn in 0..CAST {
                let id = (turn + (tick / HZ) % CAST) % CAST;
                let rest =
                    std::array::from_fn(|i| actors[i].pose.visible.then_some(actors[i].pose.at));
                let busy: [Option<usize>; CAST] = std::array::from_fn(|i| actors[i].target);
                let actor = &mut actors[id];
                if tick >= actor.ready && actor.next == actor.path.len() {
                    errands.choose(id, actor, &busy);
                }
                if actor.next < actor.path.len() {
                    errands.step(id, actor, &rest);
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
            if tick % (HZ * 20) == 0 {
                errands.fuel = errands.fuel.saturating_sub(1);
            }
        }

        // Start and end between shifts with the residents indoors.
        debug_assert!(
            actors.iter().zip(place.homes).all(|(actor, home)| {
                !actor.pose.visible && distance(actor.pose.at, pos(home)) < 0.1
            }),
            "{scene:?} {light:?} {cycle}: {:?}",
            actors
                .each_ref()
                .map(|actor| (actor.pose.at, actor.pose.action, actor.pose.visible))
        );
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
    fuel: u8,
    stock: u8,
}

impl Errands<'_> {
    fn choose(&self, id: usize, actor: &mut Resident, busy: &[Option<usize>; CAST]) {
        let here = point(actor.pose.at);
        let home = self.place.homes[id];
        if self.tick >= END - 55 * HZ {
            if here == home {
                actor.pose = Pose::home(home);
                actor.target = None;
                actor.ready = END + 1;
            } else if let Some(path) = self.nav.route(here, home) {
                actor.go(path, None);
            }
            return;
        }
        let random = grain(
            self.cycle.wrapping_add(id as i32 * 791),
            actor.choices as i32,
        );
        actor.choices = actor.choices.wrapping_add(1);
        let social =
            self.tick > 43 * HZ && self.tick < 103 * HZ && !grain(self.cycle, 71).is_multiple_of(4);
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
            let score = self.value(site.action, actor, id, social);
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

    fn value(&self, action: Action, actor: &Resident, id: usize, social: bool) -> i32 {
        use Action::*;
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
                if social {
                    64
                } else {
                    26
                }
            }
            Collect => 35 + i32::from(id == 0) * 26 + i32::from(self.stock <= 1) * 38,
            Browse if self.stock > 0 => 36 + i32::from(id == 2) * 13,
            Water | Harvest if !night => 29 + i32::from(id <= 1) * 23,
            Fish if !night => 44 + i32::from(id == 0) * 21,
            Gather => 21 + i32::from(id == 1) * 26 + i32::from(self.fuel == 0) * 18,
            Warm if self.fuel > 0 || snow || night => {
                27 + i32::from(snow || night) * 34 + i32::from(social) * 15
            }
            Skate => 38 + i32::from(id >= 2) * 21 - i32::from(snow) * 11,
            Watch => 38 + i32::from(social) * 13,
            _ => 0,
        }
    }

    fn step(&mut self, id: usize, actor: &mut Resident, others: &[Option<Position>; CAST]) {
        let target = pos(actor.path[actor.next]);
        let at = actor.pose.at;
        let (dx, dy) = delta(at, target);
        let gap = dx.hypot(dy);
        let on_ice = world::inside(point(at), self.place.ice);
        let returning = self.tick >= END - 55 * HZ;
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
                actor.ready = self.tick + if returning { 1 } else { HZ };
                actor.target = None;
                actor.pose.action = Action::Rest;
            }
        }
    }

    fn arrive(&mut self, actor: &mut Resident) {
        let Some(i) = actor.target else {
            actor.pose = Pose::home(point(actor.pose.at));
            actor.ready = END + 1;
            return;
        };
        let site = self.place.sites[i];
        actor.pose.action = site.action;
        actor.pose.facing = delta(pos(site.at), pos(site.facing));
        actor.recent = [Some(i), actor.recent[0]];
        let previous = actor.pose.parcel;
        let seconds = match site.action {
            Action::Harvest | Action::Collect => {
                actor.pose.parcel = Parcel::Produce;
                6
            }
            Action::Gather => {
                actor.pose.parcel = Parcel::Timber;
                4
            }
            Action::Stock => {
                self.stock = (self.stock + 2).min(5);
                actor.pose.parcel = Parcel::Empty;
                5
            }
            Action::Browse => {
                self.stock = self.stock.saturating_sub(1);
                5
            }
            Action::Warm => {
                actor.pose.parcel = Parcel::Empty;
                9
            }
            Action::Fish => {
                if grain(self.cycle, self.tick as i32) % 5 < 3 {
                    actor.pose.parcel = Parcel::Fish;
                }
                10
            }
            Action::Chat | Action::Watch => 8,
            Action::Water => 7,
            _ => 5,
        };
        actor.fatigue = if matches!(site.action, Action::Rest | Action::Warm) {
            actor.fatigue.saturating_sub(16)
        } else {
            actor.fatigue + 10
        };
        actor.ready = self.tick + HZ * seconds + (actor.choices as usize % HZ);
        if previous == Parcel::Timber && site.action == Action::Warm {
            self.fuel = 4;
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
