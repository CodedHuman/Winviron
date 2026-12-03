use std::cmp::Reverse;

use super::{
    Light, Scene, grain,
    objects::Objects,
    weather::Weather,
    world::{self, Action, CAST, Nav, Place, Point, Position, point},
};

pub(super) const HZ: usize = 8;
const SHIFT: usize = 240;
const END: usize = SHIFT * HZ;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Parcel {
    Empty,
    Produce,
    Groceries,
    Timber,
    Fish,
    WaterCan,
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub at: Position,
    pub facing: Position,
    pub action: Action,
    pub parcel: Parcel,
    pub stride: f32,
    pub visible: bool,
    pub lantern: bool,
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
            lantern: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub people: [Pose; CAST],
    pub fuel: u8,
    pub stock: u8,
    pub beds: [Bed; 2],
    pub canopy: f32,
    pub cooking: u16,
    pub drift: f32,
    pub door: f32,
    pub sheltered: bool,
    pub fish: [Fish; 6],
    pub objects: Objects,
}

#[derive(Clone, Copy)]
pub(super) struct Bed {
    pub crop: u8,
    pub planted: bool,
    pub damp_until: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Print {
    pub at: Point,
    pub heading: Point,
    pub fading: f32,
    pub skate: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Fish {
    pub at: Position,
    pub heading: i32,
    pub hidden: usize,
}

impl Fish {
    fn new(id: usize) -> Self {
        Self {
            at: (392.0 + id as f32 * 13.0, 164.0 + id as f32 * 5.0),
            heading: 1,
            hidden: 0,
        }
    }
}

#[derive(Clone)]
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
    sheltering: bool,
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
            sheltering: false,
        }
    }

    fn cancel(&mut self, ready: usize) {
        self.path.clear();
        self.next = 0;
        self.ready = ready;
        self.target = None;
        self.skating = false;
        self.sheltering = false;
        self.pose.action = Action::Rest;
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

#[derive(Clone, Default)]
pub(super) struct Life {
    simulations: [Option<Simulation>; 4],
    active: Scene,
}

#[derive(Clone)]
struct Simulation {
    scene: Scene,
    nav: Nav,
    actors: [Resident; CAST],
    supplies: Supplies,
    tick: usize,
    previous: Frame,
    prints: Vec<Print>,
}

#[derive(Clone, Copy)]
struct Supplies {
    fuel: u8,
    stock: u8,
    beds: [Bed; 2],
    canopy: f32,
    covered: bool,
    cooking: u16,
    drift: f32,
    door: f32,
    fish: [Fish; 6],
    objects: Objects,
}

impl Life {
    pub fn prints(&self) -> &[Print] {
        self.simulations[self.active as usize]
            .as_ref()
            .map_or(&[], |s| &s.prints)
    }

    pub fn request_lamp(&mut self, scene: Scene, at: Point) -> Option<bool> {
        let sim = self.simulations[scene as usize].as_mut()?;
        let station = super::objects::stations(scene).find(|s| {
            let (x, y) = s.facing;
            (at.0 - x).abs() <= 7 && (y - 20..=y + 4).contains(&at.1)
        })?;
        let slot = station.bed;
        let next =
            !sim.supplies.objects.requests[slot].unwrap_or(sim.supplies.objects.lanterns[slot] > 0);
        sim.supplies.objects.requests[slot] = Some(next);
        Some(next)
    }

    pub fn sample(&mut self, scene: Scene, light: Light, enabled: bool, seconds: f64) -> Frame {
        let time = seconds.max(0.0).min((usize::MAX / (HZ * 2)) as f64);
        let tick = (time * HZ as f64) as usize;
        // Advance only as far as the next interpolated frame. A change in
        // lighting or weather can now affect an errand already in progress.
        self.active = scene;
        let slot = &mut self.simulations[scene as usize];
        if slot.as_ref().is_none_or(|s| tick + 1 < s.tick) {
            *slot = Some(Simulation::new(scene, tick.saturating_sub(END)));
        }
        let sim = slot.as_mut().unwrap();
        // Bound catch-up work after a long pause without replacing objects,
        // inventory, or resident routes with a new world.
        if tick > sim.tick + 2 * END {
            sim.skip_to(tick - END);
        }
        while sim.tick <= tick {
            sim.advance(light, enabled);
        }
        let f = (time * HZ as f64).fract() as f32;
        let mut frame = sim.previous;
        for (pose, actor) in frame.people.iter_mut().zip(&sim.actors) {
            pose.at.0 += (actor.pose.at.0 - pose.at.0) * f;
            pose.at.1 += (actor.pose.at.1 - pose.at.1) * f;
            if actor.pose.visible {
                pose.stride += (actor.pose.stride - pose.stride) * f;
            }
        }
        for (fish, next) in frame.fish.iter_mut().zip(sim.supplies.fish) {
            if fish.hidden == 0 && next.hidden == 0 {
                fish.at.0 += (next.at.0 - fish.at.0) * f;
                fish.at.1 += (next.at.1 - fish.at.1) * f;
            }
        }
        for bed in &mut frame.beds {
            bed.damp_until = (bed.damp_until - time).max(0.0);
        }
        frame
    }
}

impl Simulation {
    fn new(scene: Scene, tick: usize) -> Self {
        let place = world::place(scene);
        let actors = std::array::from_fn(|id| Resident::new(place.homes[id], id, tick));
        let supplies = Supplies {
            fuel: u8::from(scene == Scene::Snow) * 2,
            stock: 3,
            beds: [Bed {
                crop: 5,
                damp_until: 0.0,
                planted: true,
            }; 2],
            covered: false,
            canopy: 0.0,
            cooking: 0,
            drift: 0.0,
            door: 0.0,
            fish: std::array::from_fn(Fish::new),
            objects: Objects::default(),
        };
        Self {
            previous: Frame::capture(&actors, supplies),
            scene,
            nav: Nav::new(place),
            actors,
            supplies,
            tick,
            prints: Vec::new(),
        }
    }

    fn skip_to(&mut self, tick: usize) {
        let skipped = tick - self.tick;
        self.tick = tick;
        for actor in &mut self.actors {
            actor.ready = actor.ready.saturating_add(skipped);
        }
        self.supplies.beds.iter_mut().for_each(|bed| {
            bed.damp_until += skipped as f64 / HZ as f64;
        });
        self.prints.clear();
    }

    fn advance(&mut self, light: Light, enabled: bool) {
        let tick = self.tick;
        let time = tick as f64 / HZ as f64;
        let sky = Weather::at(self.scene, enabled, time);
        let place = world::place(self.scene);
        self.previous = Frame::capture(&self.actors, self.supplies);
        self.tick += 1;
        let mut errands = Errands {
            scene: self.scene,
            place,
            nav: &self.nav,
            light,
            sky,
            cycle: (tick / END) as i32,
            tick,
            supplies: &mut self.supplies,
        };
        errands.environment();
        if self.scene == Scene::Forest {
            errands.fish(&mut self.actors);
        }
        let crossing = self
            .actors
            .iter()
            .any(|actor| actor.pose.visible && distance(actor.pose.at, pos(place.shelter)) < 10.0);
        let opening = if crossing { 1.0 } else { 0.0 };
        errands.supplies.door += (opening - errands.supplies.door).clamp(-0.18, 0.25);
        if self.scene == Scene::Snow {
            self.prints.retain_mut(|mark| {
                mark.fading += (1.0 + 2.5 * sky.snow) / (30 * HZ) as f32;
                mark.fading < 1.0
            });
        }
        let actors = &mut self.actors;
        for turn in 0..CAST {
            let id = (turn + tick / HZ) % CAST;
            let rest = std::array::from_fn(|i| actors[i].pose.visible.then_some(actors[i].pose.at));
            let busy = std::array::from_fn(|i| actors[i].target);
            let actor = &mut actors[id];
            actor.pose.lantern = light != Light::Day && (id == 0 || id == 2);
            let shelter = place.shelter;
            let seek_cover = sky.severe() && (id == 1 || id == 3);
            if actor.sheltering && !actor.pose.visible {
                if sky.cloud > 0.1 && (sky.rain > 0.12 || sky.snow > 0.32) {
                    continue;
                }
                actor.sheltering = false;
                actor.ready = tick;
            }
            if seek_cover
                && actor.pose.visible
                && !actor.sheltering
                && let Some(route) = self.nav.route(point(actor.pose.at), shelter)
            {
                actor.skating = false;
                actor.sheltering = true;
                actor.go(route, None);
            }
            if !actor.pose.visible && seek_cover {
                continue;
            }
            if actor.pose.visible
                && !actor.sheltering
                && actor.target.is_some_and(|i| {
                    matches!(place.sites[i].action, Action::Warm) && sky.rain > 0.42
                        || matches!(place.sites[i].action, Action::Water) && sky.rain > 0.1
                        || matches!(place.sites[i].action, Action::Fish | Action::Skate)
                            && sky.severe()
                        || matches!(place.sites[i].action, Action::Browse | Action::Stock)
                            && self.scene == Scene::Town
                            && errands.supplies.covered
                })
            {
                actor.cancel(tick);
            }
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
            if actor.pose.action == Action::Shovel {
                errands.supplies.drift = (errands.supplies.drift - 1.0 / (6 * HZ) as f32).max(0.0);
            }
            if actor.next < actor.path.len() {
                let stride = actor.pose.stride;
                errands.step(id, actor, &rest);
                if self.scene == Scene::Snow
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
                        fading: 0.0,
                        skate,
                    });
                }
            } else if actor.pose.action == Action::Chat
                && let Some(other) = rest
                    .iter()
                    .enumerate()
                    .filter_map(|(i, at)| if i != id { *at } else { None })
                    .find(|&at| distance(at, actor.pose.at) < 30.0)
            {
                actor.pose.facing = delta(actor.pose.at, other);
            }
        }
    }
}

impl Frame {
    fn capture(actors: &[Resident; CAST], supplies: Supplies) -> Self {
        Self {
            people: std::array::from_fn(|id| actors[id].pose),
            stock: supplies.stock,
            fuel: supplies.fuel,
            beds: supplies.beds,
            canopy: supplies.canopy,
            cooking: supplies.cooking,
            drift: supplies.drift,
            door: supplies.door,
            fish: supplies.fish,
            objects: supplies.objects,
            sheltered: actors.iter().any(|a| a.sheltering && !a.pose.visible),
        }
    }
}

struct Errands<'a> {
    place: &'a Place,
    nav: &'a Nav,
    scene: Scene,
    light: Light,
    sky: Weather,
    cycle: i32,
    tick: usize,
    supplies: &'a mut Supplies,
}

impl Errands<'_> {
    fn fish(&mut self, actors: &mut [Resident; CAST]) {
        let time = self.tick as f64 / HZ as f64;
        let angler = actors
            .iter()
            .position(|a| a.pose.visible && a.pose.action == Action::Fish && !self.sky.severe());
        let bait = angler.map(|id| pos(world::fishing_float(point(actors[id].pose.at), time)));
        let school = &mut self.supplies.fish;
        let interested = bait.and_then(|at| {
            school
                .iter()
                .enumerate()
                .filter(|(_, fish)| fish.hidden == 0)
                .min_by(|(_, a), (_, b)| distance(a.at, at).total_cmp(&distance(b.at, at)))
                .map(|(id, _)| id)
        });
        for (id, fish) in school.iter_mut().enumerate() {
            if fish.hidden > 0 {
                fish.hidden -= 1;
                if fish.hidden == 0 {
                    *fish = Fish::new(id);
                }
                continue;
            }
            let biting = interested == Some(id);
            let phase = time * 0.16 + id as f64 * 1.1;
            let patrol = (
                423.0 + phase.cos() as f32 * 38.0,
                177.0 + phase.sin() as f32 * 37.0,
            );
            let target = if biting { bait.unwrap() } else { patrol };
            let (dx, dy) = delta(fish.at, target);
            let gap = dx.hypot(dy);
            let speed = if biting { 12.0 } else { 6.0 };
            let step = (speed / HZ as f32 / gap.max(0.01)).min(1.0);
            fish.at.0 += dx * step;
            fish.at.1 += dy * step;
            fish.heading = if dx < 0.0 { -1 } else { 1 };
            if biting
                && gap < 2.0
                && let Some(angler) = angler
            {
                fish.hidden = HZ * 55;
                let actor = &mut actors[angler];
                actor.pose.parcel = Parcel::Fish;
                actor.pose.action = Action::Watch;
                actor.ready = self.tick + 2 * HZ;
            }
        }
    }

    fn environment(&mut self) {
        let time = self.tick as f64 / HZ as f64;
        let supplies = &mut self.supplies;
        supplies
            .objects
            .maintain(self.scene, self.tick, self.sky.rain);
        let goal = if supplies.covered { 1.0 } else { 0.0 };
        supplies.canopy += (goal - supplies.canopy).clamp(-0.0625, 0.0625);
        if self.scene == Scene::Snow {
            supplies.drift = (supplies.drift + self.sky.snow / (HZ as f32 * 36.0)).min(1.0);
        }
        if self.scene == Scene::Meadow {
            for bed in &mut supplies.beds {
                if self.sky.rain > 0.08 {
                    bed.damp_until = time + 48.0;
                }
                if self.tick.is_multiple_of(21 * HZ) && bed.planted && bed.damp_until > time {
                    bed.crop = (bed.crop + 1).min(5);
                }
            }
        }
        if self.tick > 0 && self.tick.is_multiple_of(14 * HZ) {
            supplies.fuel = supplies.fuel.saturating_sub(1);
        }
        if self.sky.rain > 0.5 && self.tick.is_multiple_of(3 * HZ) {
            supplies.fuel = supplies.fuel.saturating_sub(1);
        }
        if supplies.fuel > 0 {
            supplies.cooking = supplies.cooking.saturating_sub(1);
        }
    }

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
            if busy.iter().enumerate().any(|(other, slot)| {
                other != id && slot.is_some_and(|j| self.place.sites[j].at == site.at)
            }) || (actor.recent[0] == Some(i)
                && !matches!(
                    site.action,
                    Action::Blind | Action::TendLamp | Action::FillCan
                ))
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
        if self.scene == Scene::Town && self.supplies.covered && matches!(action, Stock | Browse) {
            return 0;
        }
        if self.sky.rain > 0.42 && action == Warm {
            return 0;
        }
        let needs_water = self
            .supplies
            .beds
            .iter()
            .any(|b| b.damp_until <= self.tick as f64 / HZ as f64);
        let can_water = self.scene == Scene::Meadow
            && self.light != Light::Night
            && self.sky.rain < 0.08
            && needs_water;
        if action == TendLamp {
            let objects = self.supplies.objects;
            if actor.pose.parcel != Parcel::Empty || self.sky.severe() {
                return 0;
            }
            if objects.requests[site.bed].is_some() {
                return 310;
            }
            return if self.light != Light::Day
                && !objects.closed[site.bed]
                && objects.lanterns[site.bed] < (12 * HZ) as u16
            {
                if id == 0 || id == 2 { 153 } else { 84 }
            } else {
                0
            };
        }
        match (actor.pose.parcel, action) {
            (Parcel::WaterCan, Water)
                if can_water && bed.damp_until <= self.tick as f64 / HZ as f64 =>
            {
                return 190;
            }
            (_, Water) => return 0,
            (Parcel::WaterCan, FillCan) if !can_water => return 180,
            (Parcel::Empty, FillCan) if can_water && self.supplies.objects.supplies > 0 => {
                return 92;
            }
            (_, FillCan) => return 0,
            (_, Gather | Collect) if self.supplies.objects.supplies == 0 => return 0,
            (Parcel::Produce, Stock) | (Parcel::Timber | Parcel::Fish, Warm) => return 200,
            (Parcel::Empty, Stock) => return 0,
            (parcel, Collect | Gather | Harvest | Fish) if parcel != Parcel::Empty => return 0,
            _ => {}
        }
        let night = self.light == Light::Night;
        let snow = self.sky.snow > 0.3;
        let severe = self.sky.severe();
        match action {
            Blind
                if (severe && !self.supplies.covered)
                    || (self.sky.rain < 0.1 && self.supplies.covered) =>
            {
                270
            }
            Shovel
                if self.supplies.drift > 0.38 && !severe && actor.pose.parcel == Parcel::Empty =>
            {
                140
            }
            Sow if !bed.planted && !night && !severe && actor.pose.parcel == Parcel::Empty => 110,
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
            Harvest if !night && !severe && bed.crop != 0 => 38 + i32::from(id <= 1) * 24,
            Fish if !night && !severe && self.supplies.cooking == 0 => 44 + i32::from(id == 0) * 21,
            Gather => 21 + i32::from(id == 1) * 26 + i32::from(self.supplies.fuel == 0) * 18,
            Warm if self.supplies.fuel > 0 => 27 + i32::from(snow || night) * 34,
            Skate if !severe => 38 + i32::from(id >= 2) * 21 - i32::from(snow) * 11,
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
        } else if self.scene == Scene::Snow && distance(at, (378.0, 257.0)) < 18.0 {
            17.0 - 9.0 * self.supplies.drift
        } else if returning || self.sky.severe() {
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
                actor.cancel(self.tick + HZ);
            }
        }
    }

    fn arrive(&mut self, actor: &mut Resident) {
        let Some(i) = actor.target else {
            if actor.sheltering {
                actor.pose.visible = false;
                actor.pose.action = Action::Rest;
                return;
            }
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
            Action::Blind | Action::TendLamp | Action::FillCan => 2,
            Action::Shovel => 6,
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
            Action::Blind => self.supplies.covered = self.sky.rain > 0.18,
            Action::Shovel => self.supplies.drift = 0.0,
            Action::Sow => self.supplies.beds[site.bed].planted = true,
            Action::Harvest if self.supplies.beds[site.bed].crop > 0 => {
                self.supplies.beds[site.bed].crop =
                    self.supplies.beds[site.bed].crop.saturating_sub(2);
                self.supplies.beds[site.bed].planted = self.supplies.beds[site.bed].crop > 0;
                actor.pose.parcel = Parcel::Produce;
            }
            Action::TendLamp => {
                let objects = &mut self.supplies.objects;
                let on = objects.requests[site.bed].take().unwrap_or(true);
                objects.closed[site.bed] = !on;
                objects.lanterns[site.bed] = if on { (105 * HZ) as u16 } else { 0 };
            }
            Action::FillCan if actor.pose.parcel == Parcel::WaterCan => {
                self.supplies.objects.supplies = (self.supplies.objects.supplies + 1).min(4);
                actor.pose.parcel = Parcel::Empty;
            }
            Action::Collect | Action::Gather | Action::FillCan
                if self.supplies.objects.supplies > 0 =>
            {
                self.supplies.objects.supplies -= 1;
                actor.pose.parcel = match site.action {
                    Action::Collect => Parcel::Produce,
                    Action::Gather => Parcel::Timber,
                    _ => Parcel::WaterCan,
                };
            }
            Action::Stock => {
                self.supplies.stock = (self.supplies.stock + 2).min(5);
                self.supplies.objects.delivered = (self.supplies.objects.delivered + 1).min(3);
                actor.pose.parcel = Parcel::Empty;
            }
            Action::Browse if self.supplies.stock > 0 => {
                self.supplies.stock -= 1;
                actor.pose.parcel = Parcel::Groceries;
            }

            Action::Warm => {
                if actor.pose.parcel == Parcel::Timber {
                    self.supplies.fuel = 4;
                } else if actor.pose.parcel == Parcel::Fish {
                    self.supplies.cooking = (18 * HZ) as u16;
                }
                actor.pose.parcel = Parcel::Empty;
            }
            Action::Water => {
                self.supplies.beds[site.bed].damp_until = self.tick as f64 / HZ as f64 + 54.0;
                actor.pose.parcel = Parcel::Empty;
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
    fn resident_services_a_requested_lantern_across_scene_switches() {
        for scene in Scene::ALL {
            let mut life = Life::default();
            let station = super::super::objects::stations(scene).next().unwrap();
            let at = (station.facing.0, station.facing.1 - 14);
            life.sample(scene, Light::Day, false, 0.0);
            assert_eq!(life.request_lamp(scene, at), Some(true));

            let other = if scene == Scene::Town {
                Scene::Forest
            } else {
                Scene::Town
            };
            life.sample(other, Light::Day, false, 1.0);
            let lit = (2..100)
                .find(|&t| {
                    life.sample(scene, Light::Day, false, f64::from(t))
                        .objects
                        .lanterns[station.bed]
                        > 0
                })
                .unwrap_or_else(|| panic!("{scene:?} never lit the requested lamp"));
            assert_eq!(life.request_lamp(scene, at), Some(false));
            let extinguished = (lit + 1..lit + 92).find(|&t| {
                let state = life.sample(scene, Light::Dusk, false, f64::from(t)).objects;
                state.lanterns[station.bed] == 0
                    && state.requests[station.bed].is_none()
                    && state.closed[station.bed]
            });
            assert!(
                extinguished.is_some(),
                "{scene:?} never put out the requested lamp"
            );
        }
    }

    #[test]
    fn residents_and_supplies_continue_across_time_and_setting_changes() {
        for scene in Scene::ALL {
            let mut life = Life::default();
            let boundary = SHIFT as f64;
            life.sample(scene, Light::Day, true, boundary - 0.01);
            let sim = life.simulations[scene as usize].as_ref().unwrap();
            let before = Frame::capture(&sim.actors, sim.supplies);
            let after = life.sample(scene, Light::Night, false, boundary);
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
            let mut frames = Vec::new();
            let mut skate = false;
            let mut boot = false;
            let mut sheltered = false;
            for t in 0..330 {
                frames.push(life.sample(scene, Light::Day, true, f64::from(t)));
                skate |= life.prints().iter().any(|p| p.skate);
                boot |= life.prints().iter().any(|p| !p.skate);
                sheltered |= life.simulations[scene as usize]
                    .as_ref()
                    .unwrap()
                    .actors
                    .iter()
                    .any(|p| p.sheltering && !p.pose.visible);
            }
            assert!(sheltered, "{scene:?}: no resident reached shelter");
            let changed = match scene {
                Scene::Town => {
                    frames.windows(2).any(|p| p[0].stock > p[1].stock)
                        && frames.windows(2).any(|p| p[0].stock < p[1].stock)
                        && frames.iter().any(|f| f.canopy == 1.0)
                        && frames.windows(2).any(|p| p[0].canopy > p[1].canopy)
                }
                Scene::Forest => {
                    frames.iter().any(|f| f.cooking > 0)
                        && frames.windows(2).any(|p| p[0].fuel < p[1].fuel)
                }
                Scene::Meadow => {
                    frames
                        .iter()
                        .any(|f| f.beds.iter().all(|b| b.damp_until > 0.0))
                        && frames.iter().any(|f| f.beds.iter().any(|b| b.crop < 5))
                }
                Scene::Snow => skate && boot && frames.windows(2).any(|p| p[0].drift > p[1].drift),
            };
            assert!(changed, "{scene:?} has no visible state change");
        }
    }

    #[test]
    fn a_catch_needs_a_bite_and_cooking_needs_heat() {
        let scene = Scene::Forest;
        let place = world::place(scene);
        let mut sim = Simulation::new(scene, 0);
        let mut errands = Errands {
            scene,
            place,
            nav: &sim.nav,
            light: Light::Day,
            sky: Weather::default(),
            cycle: 0,
            tick: 1,
            supplies: &mut sim.supplies,
        };
        let fishing = place
            .sites
            .iter()
            .position(|s| s.action == Action::Fish)
            .unwrap();
        let fire = place
            .sites
            .iter()
            .position(|s| s.action == Action::Warm)
            .unwrap();
        let pier = place.sites[fishing].at;
        sim.actors[0].pose.at = pos(pier);
        sim.actors[0].pose.visible = true;
        sim.actors[0].pose.action = Action::Fish;
        sim.actors[0].target = Some(fishing);
        for fish in &mut errands.supplies.fish {
            fish.hidden = 100;
        }
        errands.fish(&mut sim.actors);
        errands.finish(&mut sim.actors[0]);
        assert_eq!(sim.actors[0].pose.parcel, Parcel::Empty);

        let fish = &mut errands.supplies.fish[0];
        fish.hidden = 0;
        fish.at = pos(world::fishing_float(pier, 1.0 / HZ as f64));
        sim.actors[0].target = Some(fishing);
        errands.fish(&mut sim.actors);
        assert!(errands.supplies.fish[0].hidden > 0);
        assert_eq!(sim.actors[0].pose.parcel, Parcel::Fish);
        assert_eq!(errands.supplies.cooking, 0);

        sim.actors[0].target = Some(fire);
        errands.finish(&mut sim.actors[0]);
        assert_eq!(sim.actors[0].pose.parcel, Parcel::Empty);
        let remaining = errands.supplies.cooking;
        assert!(remaining > 0);
        errands.supplies.fuel = 0;
        errands.environment();
        assert_eq!(errands.supplies.cooking, remaining);
        errands.supplies.fuel = 1;
        errands.environment();
        assert_eq!(errands.supplies.cooking, remaining - 1);
    }

    #[test]
    fn rain_waters_both_beds_and_interrupts_outdoor_work() {
        for scene in [Scene::Meadow, Scene::Forest, Scene::Snow] {
            let mut life = Life::default();
            for tick in 0..END {
                let time = tick as f64 / HZ as f64;
                let sky = Weather::at(scene, true, time);
                let frame = life.sample(scene, Light::Day, true, time);
                if sky.severe() && Weather::at(scene, true, time - 1.0).severe() {
                    if scene == Scene::Meadow {
                        assert!(frame.beds.iter().all(|bed| bed.damp_until > 46.0));
                    }
                    for actor in &life.simulations[scene as usize].as_ref().unwrap().actors {
                        if let Some(i) = actor.target {
                            assert!(!matches!(
                                world::place(scene).sites[i].action,
                                Action::Fish | Action::Water | Action::Skate
                            ));
                        }
                    }
                }
            }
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
                for tick in 0..END {
                    let time = (cycle * END + tick) as f64 / HZ as f64;
                    let frame = life.sample(scene, light, weather, time);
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
