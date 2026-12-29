//! How far a fighter can walk, and a camera see, from the middle of an arena: the disc's collision files are not decoded,
//! so it is measured on what the arena shows.
use ok_tao_feng_converter::arena::{Arena, hidden, intact};
use ok_tao_feng_converter::model::V3;

type Triangle = [V3; 3];
pub const WAYS: usize = 32;
/// Metres a fighter gets from the middle, and a camera.
const WALK: f32 = 9.;
const SIGHT: f32 = 14.;
const STEP: f32 = 0.25;

pub struct Room {
    pub middle: V3,
    /// Metres each way from the middle, the first towards +z, the next turning to +x.
    pub walk: Vec<f32>,
    pub sight: Vec<f32>,
}

/// What an arena shows before anything breaks, with x mirrored as the converter's files have it.
pub fn solid(a: &Arena) -> Vec<Triangle> {
    let shown = a.batches.iter().filter(|b| {
        let object = &a.objects[b.object];
        !hidden(object, &a.textures[b.texture]) && !intact(object).1
    });
    let corners = shown.flat_map(|b| b.corners.as_chunks::<3>().0);
    corners.map(|t| [0, 1, 2].map(|i| t[i].pos()).map(|[x, y, z]| [-x, y, z])).collect()
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Where a ray meets a triangle, from either side.
fn meets(&[a, b, c]: &Triangle, from: V3, way: V3) -> Option<f32> {
    let (e, f) = (sub(b, a), sub(c, a));
    let p = cross(way, f);
    let area = dot(e, p);
    if area.abs() < 1e-7 {
        return None;
    }
    let s = sub(from, a);
    let u = dot(s, p) / area;
    let q = cross(s, e);
    let v = dot(way, q) / area;
    let inside = u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002;
    Some(dot(f, q) / area).filter(|t| inside && *t > 0.)
}

pub fn measure(all: &[Triangle], start: V3) -> Option<Room> {
    let near = |t: &&Triangle| t.iter().any(|p| (p[0] - start[0]).hypot(p[2] - start[2]) < 60.);
    let all: Vec<&Triangle> = all.iter().filter(near).collect();
    let nearest = |from: V3, way: V3| all.iter().filter_map(|t| meets(t, from, way)).fold(f32::MAX, f32::min);
    let flat: Vec<&Triangle> = all
        .iter()
        .filter(|t| {
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            n[1].abs() > 0.7 * dot(n, n).sqrt()
        })
        .copied()
        .collect();
    let floor = |x: f32, z: f32| {
        let down = flat.iter().filter_map(|t| meets(t, [x, start[1] + 0.6, z], [0., -1., 0.])).fold(f32::MAX, f32::min);
        (down < 2.).then_some(start[1] + 0.6 - down)
    };
    let middle = [start[0], floor(start[0], start[2])?, start[2]];
    let (mut walk, mut sight) = (vec![], vec![]);
    for k in 0..WAYS {
        let (x, z) = (k as f32 / WAYS as f32 * std::f32::consts::TAU).sin_cos();
        let clear = |heights: &[f32]| {
            heights.iter().map(|h| nearest([middle[0], middle[1] + h, middle[2]], [x, 0., z])).fold(f32::MAX, f32::min)
        };
        let steps = (1..=(WALK / STEP) as usize).take_while(|&n| {
            let at = n as f32 * STEP;
            floor(middle[0] + x * at, middle[2] + z * at).is_some_and(|y| (y - middle[1]).abs() < 0.3)
        });
        walk.push((steps.count() as f32 * STEP).min(clear(&[0.45, 0.9, 1.4]) - 0.35).max(0.));
        sight.push((clear(&[1.1, 1.5, 1.9]) - 0.3).clamp(0., SIGHT));
    }
    Some(Room { middle, walk: smooth(&walk), sight: smooth(&sight) })
}

/// Without what stands alone in one direction, and without steps: a body or a camera that goes round must not jump.
/// shortcut: one can walk through a thin post, until the disc's collision files are decoded.
fn smooth(ways: &[f32]) -> Vec<f32> {
    let n = ways.len();
    let mut out: Vec<f32> = (0..n)
        .map(|k| {
            let mut near = [n - 2, n - 1, 0, 1, 2].map(|d| ways[(k + d) % n]);
            near.sort_by(f32::total_cmp);
            near[2]
        })
        .collect();
    for k in (0..2 * n).chain((0..2 * n).rev()) {
        let least = out[(k + 1) % n].min(out[(k + n - 1) % n]) + 1.;
        out[k % n] = out[k % n].min(least);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_and_the_end_of_the_floor() {
        // a floor of 12 x 8 m at 5 m height with a wall 2 m ahead (+z)
        let square = |a: V3, b: V3, c: V3, d: V3| [[a, b, c], [a, c, d]];
        let floor = square([-6., 5., -4.], [6., 5., -4.], [6., 5., 4.], [-6., 5., 4.]);
        let wall = square([-6., 5., 2.], [6., 5., 2.], [6., 8., 2.], [-6., 8., 2.]);
        let room = measure(&[floor, wall].concat(), [0., 5.2, 0.]).unwrap();
        assert!((room.middle[1] - 5.).abs() < 1e-3);
        let near = |a: f32, b: f32| (a - b).abs() < 0.3;
        assert!(near(room.walk[0], 1.65) && near(room.walk[WAYS / 4], 6.) && near(room.walk[WAYS / 2], 4.));
        assert!(near(room.sight[0], 1.7) && room.sight[WAYS / 2] == SIGHT);
        let smoothed = smooth(&[[9.; 5].as_slice(), &[1.], &[9.; 9], &[3.; 6]].concat());
        assert_eq!((smoothed[5], smoothed[17], smoothed[14], smoothed[13]), (9., 3., 4., 5.));
        assert!(measure(&wall, [0., 5., 0.]).is_none());
    }
}
