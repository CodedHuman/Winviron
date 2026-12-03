use std::{cmp::Reverse, collections::BinaryHeap};

use super::{HEIGHT, Scene, WIDTH};

pub(super) type Point = (i32, i32);
pub(super) type Position = (f32, f32);

const CELL: i32 = 4;
const COLS: i32 = ((WIDTH as usize).div_ceil(CELL as usize)) as i32;
const ROWS: i32 = ((HEIGHT as usize).div_ceil(CELL as usize)) as i32;
const COUNT: usize = (COLS * ROWS) as usize;
pub(super) const CAST: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Walk,
    Rest,
    Chat,
    Stock,
    Collect,
    Browse,
    Harvest,
    Water,
    Fish,
    Gather,
    Warm,
    Skate,
    Watch,
    Blind,
    Sow,
    Shovel,
    TendLamp,
    FillCan,
}

#[derive(Clone, Copy)]
pub(super) struct Site {
    pub at: Point,
    pub facing: Point,
    pub action: Action,
    pub bed: usize,
}

impl Site {
    pub const fn new(at: Point, facing: Point, action: Action) -> Self {
        Self {
            at,
            facing,
            action,
            bed: 0,
        }
    }

    pub const fn in_bed(mut self, bed: usize) -> Self {
        self.bed = bed;
        self
    }
}

pub(super) struct Lane(pub &'static [Point], pub i32);

/// A foreground surface covers a sprite only if the sprite is behind its footline.
pub(super) struct Cover {
    pub outline: &'static [Point],
    foot: (Point, Point),
}

impl Cover {
    pub const fn level(outline: &'static [Point], y: i32) -> Self {
        Self::slope(outline, (0, y), (1, y))
    }

    pub const fn slope(outline: &'static [Point], left: Point, right: Point) -> Self {
        Self {
            outline,
            foot: (left, right),
        }
    }

    pub fn depth(&self, x: i32) -> i32 {
        let ((left, start), (right, end)) = self.foot;
        start + (end - start) * (x.clamp(left, right) - left) / (right - left)
    }
}

pub(super) struct Place {
    pub lanes: &'static [Lane],
    pub ice: &'static [Point],
    pub water: &'static [&'static [Point]],
    pub cover: &'static [Cover],
    pub solid: &'static [&'static [Point]],
    pub shelter: Point,
    pub homes: [Point; CAST],
    pub sites: &'static [Site],
    pub windows: &'static [Point],
    pub chimneys: &'static [Point],
    pub fire: Option<Point>,
    pub cascades: &'static [(Point, Point, i32)],
}

pub(super) fn place(scene: Scene) -> &'static Place {
    match scene {
        Scene::Town => &super::layouts::TOWN,
        Scene::Forest => &super::layouts::FOREST,
        Scene::Meadow => &super::layouts::MEADOW,
        Scene::Snow => &super::layouts::SNOW,
    }
}

pub(super) fn inside((x, y): Point, polygon: &[Point]) -> bool {
    let mut crossings = false;
    for (&(ax, ay), &(bx, by)) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        if (ay > y) != (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay) {
            crossings = !crossings;
        }
    }
    crossings
}

pub(super) fn fishing_float((x, y): Point, t: f64) -> Point {
    (x + 42, y + 10 + (t * 2.4).sin().round() as i32)
}

pub(super) fn point(pos: Position) -> Point {
    (pos.0.round() as i32, pos.1.round() as i32)
}

#[derive(Clone)]
pub(super) struct Nav {
    walk: Vec<bool>,
}

impl Nav {
    pub fn new(place: &Place) -> Self {
        let posts: Vec<_> = place
            .sites
            .iter()
            .filter_map(|site| (site.action == Action::TendLamp).then_some(site.facing))
            .collect();
        let mut walk = vec![false; COUNT];
        for (i, tile) in walk.iter_mut().enumerate() {
            let at = tile_point(i);
            let open = inside(at, place.ice)
                || place.lanes.iter().any(|lane| {
                    lane.0.windows(2).any(|pair| {
                        distance_to_segment(at, pair[0], pair[1]) <= (lane.1 * lane.1) as f32
                    })
                });
            // Leave room for both feet even at a cell corner.
            *tile = open
                && posts
                    .iter()
                    .all(|&(x, y)| (at.0 - x).pow(2) + (at.1 - y).pow(2) > 16)
                && [-3, 0, 3].into_iter().all(|dx| {
                    [-3, 0, 3].into_iter().all(|dy| {
                        let near = (at.0 + dx, at.1 + dy);
                        !place
                            .solid
                            .iter()
                            .chain(place.water)
                            .any(|shape| inside(near, shape))
                    })
                });
        }
        Self { walk }
    }

    pub fn contains(&self, at: Point) -> bool {
        cell(at).is_some_and(|i| self.walk[i])
    }

    /// Finds a path through walkable ground. Diagonals cannot cut an obstacle corner.
    pub fn route(&self, from: Point, to: Point) -> Option<Vec<Point>> {
        self.find_path(from, to, &[])
    }

    pub fn detour(&self, from: Point, to: Point, blockers: &[Point]) -> Option<Vec<Point>> {
        self.find_path(from, to, blockers)
    }

    fn find_path(&self, from: Point, to: Point, blockers: &[Point]) -> Option<Vec<Point>> {
        let passable = |i: usize| {
            let (x, y) = tile_point(i);
            self.walk[i]
                && blockers
                    .iter()
                    .all(|&(u, v)| (x - u).pow(2) + (y - v).pow(2) >= 64)
        };
        let start = cell(from).filter(|&i| self.walk[i])?;
        let goal = cell(to).filter(|&i| passable(i))?;
        if start == goal {
            return Some(vec![to]);
        }

        let (gx, gy) = tile_coords(goal);
        let heuristic = |x: i32, y: i32| {
            let dx = (x - gx).unsigned_abs();
            let dy = (y - gy).unsigned_abs();
            10 * dx.max(dy) + 4 * dx.min(dy)
        };
        let mut best = vec![u32::MAX; COUNT];
        let mut parent = vec![usize::MAX; COUNT];
        let mut open = BinaryHeap::new();
        best[start] = 0;
        let (x, y) = tile_coords(start);
        open.push(Reverse((heuristic(x, y), 0, start)));

        while let Some(Reverse((_, cost, current))) = open.pop() {
            if cost != best[current] {
                continue;
            }
            if current == goal {
                let mut cursor = current;
                let mut path = vec![to];
                while parent[cursor] != start {
                    cursor = parent[cursor];
                    path.push(tile_point(cursor));
                }
                path.reverse();
                return Some(if blockers.is_empty() {
                    self.simplify(from, path)
                } else {
                    path
                });
            }
            let (x, y) = tile_coords(current);
            for (dx, dy) in [
                (-1, 0),
                (0, -1),
                (1, 0),
                (0, 1),
                (-1, -1),
                (1, -1),
                (1, 1),
                (-1, 1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if !(0..COLS).contains(&nx) || !(0..ROWS).contains(&ny) {
                    continue;
                }
                let i = (ny * COLS + nx) as usize;
                let diagonal = dx != 0 && dy != 0;
                if !passable(i)
                    || diagonal
                        && !(passable((y * COLS + nx) as usize)
                            && passable((ny * COLS + x) as usize))
                {
                    continue;
                }
                let next = cost + if diagonal { 14 } else { 10 };
                if next < best[i] {
                    best[i] = next;
                    parent[i] = current;
                    open.push(Reverse((next + heuristic(nx, ny), next, i)));
                }
            }
        }
        None
    }

    fn simplify(&self, from: Point, path: Vec<Point>) -> Vec<Point> {
        let mut anchor = from;
        let mut result = Vec::new();
        let mut cursor = 0;
        while cursor < path.len() {
            let mut next = cursor;
            while next + 1 < path.len() && self.clear(anchor, path[next + 1]) {
                next += 1;
            }
            anchor = path[next];
            result.push(anchor);
            cursor = next + 1;
        }
        result
    }

    pub fn clear(&self, (x, y): Point, (u, v): Point) -> bool {
        let (dx, dy) = (u - x, v - y);
        let steps = dx.abs().max(dy.abs()).max(1);
        let mut previous = (x, y);
        for step in 0..=steps {
            let next = (x + dx * step / steps, y + dy * step / steps);
            if !self.contains(next)
                || (previous.0 / CELL != next.0 / CELL && previous.1 / CELL != next.1 / CELL)
                    && !(self.contains((previous.0, next.1)) && self.contains((next.0, previous.1)))
            {
                return false;
            }
            previous = next;
        }
        true
    }
}

fn tile_coords(i: usize) -> Point {
    (i as i32 % COLS, i as i32 / COLS)
}

fn tile_point(i: usize) -> Point {
    let (x, y) = tile_coords(i);
    (x * CELL + CELL / 2, y * CELL + CELL / 2)
}

fn cell((x, y): Point) -> Option<usize> {
    ((0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y))
        .then(|| ((y / CELL) * COLS + x / CELL) as usize)
}

fn distance_to_segment((x, y): Point, (ax, ay): Point, (bx, by): Point) -> f32 {
    let (u, v) = ((x - ax) as f32, (y - ay) as f32);
    let (dx, dy) = ((bx - ax) as f32, (by - ay) as f32);
    let projection = ((u * dx + v * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
    (u - projection * dx).powi(2) + (v - projection * dy).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_routes_keep_feet_off_visible_obstacles() {
        for (scene, floor, obstacle) in [
            (Scene::Town, (176, 202), (176, 226)),
            (Scene::Forest, (307, 190), (305, 168)),
            (Scene::Meadow, (350, 195), (357, 216)),
            (Scene::Snow, (176, 224), (152, 225)),
            (Scene::Snow, (381, 252), (357, 254)),
        ] {
            let nav = Nav::new(place(scene));
            assert!(nav.contains(floor), "{scene:?}: {floor:?}");
            assert!(!nav.contains(obstacle), "{scene:?}: {obstacle:?}");
        }
    }

    #[test]
    fn every_destination_connects_to_each_home() {
        for scene in Scene::ALL {
            let place = place(scene);
            let nav = Nav::new(place);
            for home in place.homes {
                for site in place.sites {
                    let route = nav
                        .route(home, site.at)
                        .unwrap_or_else(|| panic!("{scene:?}: {home:?} to {:?}", site.at));
                    let mut from = home;
                    for next in route {
                        assert!(nav.clear(from, next), "{scene:?}: {from:?} to {next:?}");
                        from = next;
                    }
                }
            }
        }
    }
}
