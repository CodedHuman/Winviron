use super::{Canvas, Color, HEIGHT, SCALE, WIDTH, raster, scenes::Point};

/// A shallow oblique projection with the ground-level front edge as its anchor.
pub(super) struct Oblique {
    pub at: Point,
    pub depth: i32,
}

impl Oblique {
    pub fn point(&self, x: i32, y: i32, height: i32) -> Point {
        (
            (self.at.0 + x) * SCALE + (self.depth - y) * SCALE / 4,
            (self.at.1 + y) * SCALE - height * SCALE * 4 / 5,
        )
    }
}

/// Rasterizes a textured planar face. Texture coordinates are interpolated
/// across each row, including on the angled sides of the object.
pub(super) fn surface<const N: usize>(
    c: &mut Canvas,
    points: [Point; N],
    texture: [Point; N],
    color: impl Fn(i32, i32) -> Color,
) {
    let vertices = points.map(|(x, y)| (raster(x), raster(y)));
    let top = vertices.iter().map(|v| v.1).min().unwrap_or(0).max(0);
    let bottom = vertices.iter().map(|v| v.1).max().unwrap_or(0).min(HEIGHT);
    for y in top..bottom {
        let mut hits = [(0, 0, 0); N];
        let mut count = 0;
        for i in 0..N {
            let j = (i + 1) % N;
            let (ax, ay) = vertices[i];
            let (bx, by) = vertices[j];
            if !(ay.min(by)..ay.max(by)).contains(&y) {
                continue;
            }
            let (au, av) = texture[i];
            let (bu, bv) = texture[j];
            let lerp = |a, b| a + (b - a) * (y - ay) / (by - ay);
            hits[count] = (lerp(ax, bx), lerp(au, bu), lerp(av, bv));
            count += 1;
        }
        if count < 2 {
            continue;
        }
        hits[..count].sort_unstable_by_key(|hit| hit.0);
        for &[(x0, u0, v0), (x1, u1, v1)] in hits[..count].as_chunks::<2>().0 {
            let span = (x1 - x0).max(1);
            let row = (y * WIDTH) as usize;
            for x in x0.max(0)..=x1.min(WIDTH - 1) {
                let u = u0 + (u1 - u0) * (x - x0) / span;
                let v = v0 + (v1 - v0) * (x - x0) / span;
                c.pixels[row + x as usize] = color(u, v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_wall_projects_to_a_visible_plane() {
        let view = Oblique {
            at: (10, 10),
            depth: 20,
        };
        let (ax, ay) = view.point(12, 20, 0);
        let (bx, by) = view.point(12, 20, 10);
        let (cx, cy) = view.point(12, 0, 10);
        assert_eq!(ax, bx, "upright posts should stay vertical");
        assert!(
            ay > by && by > cy && cx > bx,
            "the side must occupy its own screen area"
        );
    }
}
