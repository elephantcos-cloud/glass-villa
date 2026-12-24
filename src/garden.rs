//! Everything outside the walls: lawn, pool, deck, planting, driveway and fire pit.

use crate::geo::{Builder, POOL_MAX, POOL_MIN};
use crate::lighting::{LampKind, lamp};
use crate::noise::Rng;
use crate::textures::Mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn build(b: &mut Builder, commands: &mut Commands) {
    let mut rng = Rng::new(2026);
    lawn(b);
    pool(b, commands);
    deck(b);
    driveway(b);
    fire_pit(b, commands);
    boundary(b, &mut rng);
    planting(b, &mut rng);
    path_lights(b);
}

fn lawn(b: &mut Builder) {
    b.ground = true;
    b.solid = false;
    let (hx, hz) = ([POOL_MIN.x - 0.35, POOL_MAX.x + 0.35], [POOL_MIN.y - 0.35, POOL_MAX.y + 0.35]);
    // detailed lawn around the house, with a hole where the pool is
    b.ground_plane(Mat::Lawn, [-19.0, 19.0], [-12.0, hz[0]], 0.0, 0.5);
    b.ground_plane(Mat::Lawn, [-19.0, 19.0], [hz[1], 16.0], 0.0, 0.5);
    b.ground_plane(Mat::Lawn, [-19.0, hx[0]], hz, 0.0, 0.5);
    b.ground_plane(Mat::Lawn, [hx[1], 19.0], hz, 0.0, 0.5);
    // coarse lawn out to the horizon
    b.ground_plane(Mat::Lawn, [-420.0, 420.0], [-420.0, -12.0], 0.0, 10.0);
    b.ground_plane(Mat::Lawn, [-420.0, 420.0], [16.0, 420.0], 0.0, 10.0);
    b.ground_plane(Mat::Lawn, [-420.0, -19.0], [-12.0, 16.0], 0.0, 5.0);
    b.ground_plane(Mat::Lawn, [19.0, 420.0], [-12.0, 16.0], 0.0, 5.0);
    b.solid = true;
    b.ground = false;
}

fn pool(b: &mut Builder, commands: &mut Commands) {
    let (x0, x1, z0, z1) = (POOL_MIN.x, POOL_MAX.x, POOL_MIN.y, POOL_MAX.y);
    b.ground = true;
    b.block(Mat::Mosaic, [x0, x1], [-1.6, -1.45], [z0, z1]);
    b.block(Mat::Mosaic, [x0 - 0.35, x1 + 0.35], [-1.6, 0.12], [z0 - 0.35, z0]);
    b.block(Mat::Mosaic, [x0 - 0.35, x1 + 0.35], [-1.6, 0.12], [z1, z1 + 0.35]);
    b.block(Mat::Mosaic, [x0 - 0.35, x0], [-1.6, 0.12], [z0, z1]);
    b.block(Mat::Mosaic, [x1, x1 + 0.35], [-1.6, 0.12], [z0, z1]);
    // pale stone coping
    b.rbox(Mat::Paving, v(x0 - 0.45, 0.1, z0 - 0.45), v(x1 + 0.45, 0.2, z0 + 0.03), 0.025);
    b.rbox(Mat::Paving, v(x0 - 0.45, 0.1, z1 - 0.03), v(x1 + 0.45, 0.2, z1 + 0.45), 0.025);
    b.rbox(Mat::Paving, v(x0 - 0.45, 0.1, z0), v(x0 + 0.03, 0.2, z1), 0.025);
    b.rbox(Mat::Paving, v(x1 - 0.03, 0.1, z0), v(x1 + 0.45, 0.2, z1), 0.025);
    // entry steps
    for (i, inset) in [1.7, 1.15, 0.6].into_iter().enumerate() {
        let y = -1.45 + i as f32 * 0.4;
        b.block(Mat::Mosaic, [x1 - inset, x1], [y, y + 0.4], [z0, z1]);
    }
    b.solid = false;
    for x in [-8.0, -5.0, -2.0, 1.0] {
        b.tube(Mat::PoolLamp, v(x, -0.6, z0), v(x, -0.6, z0 + 0.025), 0.1, 0.1, 20);
        lamp(commands, v(x, -0.6, z0 + 0.7), LampKind::Pool);
    }
    b.solid = true;
    b.ground = false;
}

/// A sun lounger lying along x with its backrest towards -x.
pub fn lounger(b: &mut Builder, at: Vec3, yaw: f32) {
    b.at(at, yaw, |b| {
        b.block(Mat::DarkWood, [-0.95, 0.95], [0.17, 0.26], [-0.37, 0.37]);
        for x in [-0.82, 0.82] {
            for z in [-0.3, 0.3] {
                b.tube(Mat::Metal, v(x, 0.0, z), v(x, 0.18, z), 0.025, 0.025, 8);
            }
        }
        b.rbox(Mat::Fabric, v(-0.34, 0.25, -0.34), v(0.93, 0.37, 0.34), 0.055);
        b.at_tilted(v(-0.3, 0.31, 0.0), Quat::from_rotation_z(-0.72), |b| {
            b.rbox(Mat::Fabric, v(-0.72, -0.06, -0.34), v(0.0, 0.06, 0.34), 0.055);
        });
        b.rbox(Mat::FabricDark, v(0.35, 0.37, -0.27), v(0.68, 0.43, 0.27), 0.028);
    });
}

fn parasol(b: &mut Builder, at: Vec3) {
    b.tube(Mat::Metal, at, at + v(0.0, 0.05, 0.0), 0.34, 0.34, 20);
    b.tube(Mat::Chrome, at, at + v(0.0, 2.72, 0.0), 0.03, 0.03, 10);
    let apex = at + v(0.0, 2.72, 0.0);
    let cream = v(0.74, 0.69, 0.58);
    let n = 8;
    let rim = |i: usize| {
        let a = i as f32 / n as f32 * TAU;
        at + v(a.cos() * 1.55, 2.32, a.sin() * 1.55)
    };
    for i in 0..n {
        let (p, q) = (rim(i), rim(i + 1));
        let mid = (p + q) * 0.5;
        let side = (q - p).normalize();
        let out = (mid - at) * v(1.0, 0.0, 1.0);
        let normal = (out.normalize() * 0.28 + Vec3::Y).normalize();
        b.ribbon(Mat::Blade, &[apex, mid], side, &[0.004, (q - p).length() / 2.0], normal, [cream, cream * 0.92]);
        // hanging edge
        let drop = v(0.0, -0.09, 0.0);
        b.ribbon(Mat::Blade, &[mid, mid + drop], side, &[(q - p).length() / 2.0; 2], out.normalize(), [cream * 0.85; 2]);
        b.tube(Mat::Chrome, apex - v(0.0, 0.02, 0.0), p, 0.008, 0.008, 5);
    }
}

fn deck(b: &mut Builder) {
    b.ground = true;
    b.block(Mat::Wood, [4.45, 7.3], [0.0, 0.2], [3.6, 10.4]);
    b.ground = false;
    for z in [4.6, 6.1, 8.9] {
        lounger(b, v(5.8, 0.2, z), PI);
    }
    for z in [5.35, 8.1] {
        b.tube(Mat::Metal, v(6.55, 0.2, z), v(6.55, 0.62, z), 0.03, 0.03, 8);
        b.tube(Mat::Marble, v(6.55, 0.62, z), v(6.55, 0.66, z), 0.25, 0.25, 24);
        b.tube(Mat::Chrome, v(6.5, 0.66, z - 0.04), v(6.5, 0.82, z - 0.04), 0.035, 0.045, 10);
    }
    parasol(b, v(6.75, 0.2, 7.5));
}

fn driveway(b: &mut Builder) {
    b.ground = true;
    b.block(Mat::Paving, [7.65, 12.0], [-0.05, 0.035], [0.2, 90.0]);
    b.block(Mat::Gravel, [12.0, 12.7], [-0.05, 0.028], [0.2, 90.0]);
    b.block(Mat::Gravel, [7.3, 7.65], [-0.05, 0.028], [0.2, 90.0]);
    b.ground = false;
}

fn fire_pit(b: &mut Builder, commands: &mut Commands) {
    let c = v(-15.2, 0.0, 5.4);
    b.ground = true;
    b.solid = false;
    b.tube(Mat::Gravel, c, c + v(0.0, 0.03, 0.0), 2.75, 2.75, 48);
    b.tube(Mat::Paving, v(-12.45, 0.0, 3.4), v(-12.45, 0.045, 3.4), 0.42, 0.42, 20);
    b.tube(Mat::Paving, v(-12.95, 0.0, 4.15), v(-12.95, 0.045, 4.15), 0.38, 0.38, 20);
    b.solid = true;
    b.ground = false;
    b.tube(Mat::Concrete, c, c + v(0.0, 0.42, 0.0), 0.72, 0.8, 36);
    b.occlude(c - v(0.6, 0.0, 0.6), c + v(0.6, 0.4, 0.6));
    b.solid = false;
    b.tube(Mat::Screen, c + v(0.0, 0.42, 0.0), c + v(0.0, 0.435, 0.0), 0.6, 0.6, 36);
    let mut rng = Rng::new(5);
    for _ in 0..26 {
        let (a, r) = (rng.next() * TAU, rng.next().sqrt() * 0.36);
        let h = rng.range(0.06, 0.24) * (1.0 - r);
        b.blob(Mat::Flame, c + v(a.cos() * r, 0.44 + h, a.sin() * r), v(0.04, h, 0.04), 0.6, 8);
    }
    b.solid = true;
    lamp(commands, c + v(0.0, 0.95, 0.0), LampKind::Fire);
    for angle in [PI, 1.5 * PI, 2.0 * PI] {
        let pos = c + v(angle.cos(), 0.0, angle.sin()) * 1.9;
        let d = c - pos;
        b.at(pos, d.x.atan2(d.z), |b| {
            b.block(Mat::DarkWood, [-0.82, 0.82], [0.0, 0.22], [-0.36, 0.3]);
            b.rbox(Mat::Fabric, v(-0.84, 0.21, -0.36), v(0.84, 0.44, 0.36), 0.08);
            b.rbox(Mat::Fabric, v(-0.84, 0.36, -0.48), v(0.84, 0.88, -0.24), 0.09);
            b.at(v(-0.5, 0.6, -0.16), 0.3, |b| b.rbox(Mat::FabricDark, v(-0.22, -0.17, -0.07), v(0.22, 0.17, 0.07), 0.065));
        });
    }
}

fn unit(rng: &mut Rng) -> Vec3 {
    let z = rng.range(-1.0, 1.0);
    let a = rng.next() * TAU;
    let r = (1.0 - z * z).max(0.0).sqrt();
    v(r * a.cos(), z, r * a.sin())
}

/// Scatter leaf cards through an ellipsoid. Shared outward normals make the mass shade softly.
fn foliage(b: &mut Builder, rng: &mut Rng, mat: Mat, centre: Vec3, radii: Vec3, cards: usize, size: f32) {
    for _ in 0..cards {
        let dir = unit(rng);
        let depth = rng.range(0.25, 1.0).sqrt();
        let pos = centre + dir * radii * depth;
        let right = (unit(rng) + dir * 0.2).normalize();
        let up = right.cross(unit(rng)).normalize_or(right.any_orthonormal_vector());
        let s = size * rng.range(0.75, 1.25);
        let normal = (dir + Vec3::Y * 0.45).normalize_or(Vec3::Y);
        let light = (0.42 + 0.62 * depth * (0.55 + 0.45 * dir.y)) * rng.range(0.82, 1.2);
        let warm = rng.range(0.9, 1.15);
        b.card(mat, pos, right * s, up * s, normal, v(light * warm, light, light * 0.9));
    }
}

fn tree(b: &mut Builder, rng: &mut Rng, at: Vec3, height: f32, radius: f32, mat: Mat, cards: usize) {
    let trunk = radius * 0.075 + 0.05;
    let fork = at + v(rng.range(-0.15, 0.15), height - radius * 1.25, rng.range(-0.15, 0.15));
    b.solid = false;
    b.tube(Mat::Bark, at, fork, trunk * 1.25, trunk * 0.8, 10);
    let centre = at + v(0.0, height - radius * 0.72, 0.0);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + rng.next();
        let tip = centre + v(a.cos() * radius * 0.6, rng.range(-0.1, 0.55) * radius, a.sin() * radius * 0.6);
        b.tube(Mat::Bark, fork, tip, trunk * 0.55, 0.015, 7);
    }
    b.solid = true;
    // several overlapping clumps give a less spherical outline
    foliage(b, rng, mat, centre, v(radius, radius * 0.72, radius), cards / 2, radius * 0.2);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + rng.next();
        let c = centre + v(a.cos() * radius * 0.62, rng.range(-0.25, 0.5) * radius, a.sin() * radius * 0.62);
        foliage(b, rng, mat, c, Vec3::splat(radius * 0.5), cards / 10, radius * 0.18);
    }
    b.occlude(at - v(trunk, 0.0, trunk), at + v(trunk, 1.0, trunk));
}

fn cypress(b: &mut Builder, rng: &mut Rng, at: Vec3, height: f32, radius: f32) {
    b.solid = false;
    b.tube(Mat::Bark, at, at + v(0.0, height * 0.6, 0.0), 0.09, 0.04, 8);
    b.solid = true;
    for _ in 0..(height * 75.0) as usize {
        let k = rng.next();
        let r = radius * (PI * (0.1 + k * 0.88)).sin().powf(0.75) * rng.range(0.55, 1.0);
        let a = rng.next() * TAU;
        let out = v(a.cos(), 0.0, a.sin());
        let pos = at + out * r + v(0.0, 0.2 + k * height, 0.0);
        let right = out.cross(Vec3::Y).normalize() * 0.16;
        let up = (Vec3::Y + out * 0.35).normalize() * 0.27;
        let light = rng.range(0.6, 1.1);
        b.card(Mat::DarkLeaves, pos, right, up, (out + Vec3::Y * 0.4).normalize(), Vec3::splat(light));
    }
}

fn palm(b: &mut Builder, rng: &mut Rng, at: Vec3, height: f32, lean: Vec3) {
    b.solid = false;
    let point = |k: f32| at + lean * k * k + v(0.0, height * k, 0.0);
    let rings = 22;
    for i in 0..rings {
        let (k0, k1) = (i as f32 / rings as f32, (i + 1) as f32 / rings as f32);
        let r = 0.19 - 0.07 * k0;
        b.tube(Mat::Bark, point(k0), point(k1), r, r * 1.16, 10);
    }
    let top = point(1.0);
    b.blob(Mat::Bark, top, v(0.24, 0.34, 0.24), 0.3, 12);
    for i in 0..18 {
        let a = i as f32 * 2.39996 + rng.range(-0.2, 0.2);
        let dir = v(a.cos(), 0.0, a.sin());
        let side = Vec3::Y.cross(dir).normalize();
        let len = rng.range(2.3, 3.1);
        let rise = if i < 6 { rng.range(1.1, 1.5) } else { rng.range(0.45, 0.95) };
        let droop = rng.range(0.85, 1.15);
        let spine: Vec<Vec3> = (0..8)
            .map(|s| {
                let t = s as f32 / 7.0;
                top + dir * len * t * (1.0 - 0.18 * t) + v(0.0, len * 0.62 * (rise * t - droop * t * t), 0.0)
            })
            .collect();
        let widths = [0.08, 0.42, 0.6, 0.66, 0.6, 0.48, 0.32, 0.08];
        let light = rng.range(0.8, 1.2);
        b.ribbon(Mat::Frond, &spine, side, &widths, (Vec3::Y + dir * 0.35).normalize(), [Vec3::splat(light * 0.75), Vec3::splat(light * 1.1)]);
    }
    b.solid = true;
    b.occlude(at - v(0.15, 0.0, 0.15), at + v(0.15, 1.2, 0.15));
}

fn shrub(b: &mut Builder, rng: &mut Rng, at: Vec3, r: f32, mat: Mat) {
    foliage(b, rng, mat, at + v(0.0, r * 0.6, 0.0), v(r, r * 0.75, r), (r * 120.0) as usize + 18, r * 0.32);
    if r > 0.3 {
        b.occlude(at - v(r * 0.45, 0.0, r * 0.45), at + v(r * 0.45, r * 0.8, r * 0.45));
    }
}

/// A clump of curved blades: ornamental grass, or lavender when given a purple tip.
fn tuft(b: &mut Builder, rng: &mut Rng, at: Vec3, height: f32, blades: usize, base: Vec3, tip: Vec3) {
    for _ in 0..blades {
        let a = rng.next() * TAU;
        let dir = v(a.cos(), 0.0, a.sin());
        let side = Vec3::Y.cross(dir).normalize();
        let h = height * rng.range(0.6, 1.15);
        let bend = rng.range(0.15, 0.7);
        let root = at + dir * rng.next() * height * 0.18;
        let spine = [
            root,
            root + dir * h * bend * 0.18 + v(0.0, h * 0.58, 0.0),
            root + dir * h * bend * 0.6 + v(0.0, h * (1.02 - bend * 0.3), 0.0),
        ];
        let w = 0.006 + height * 0.008;
        let normal = (Vec3::Y * 0.8 + dir * 0.45).normalize();
        let k = rng.range(0.75, 1.25);
        b.ribbon(Mat::Blade, &spine, side, &[w, w * 0.75, 0.001], normal, [base * k, tip * k]);
    }
}

fn rock(b: &mut Builder, rng: &mut Rng, at: Vec3, r: f32) {
    let radius = v(r * rng.range(0.9, 1.4), r * rng.range(0.55, 0.85), r * rng.range(0.8, 1.2));
    b.blob(Mat::Rock, at + v(0.0, radius.y * 0.55, 0.0), radius, 0.38, 16);
    b.occlude(at - radius * 0.55, at + radius * 0.55);
}

fn boundary(b: &mut Builder, rng: &mut Rng) {
    b.block(Mat::Concrete, [-20.0, 20.0], [0.0, 1.9], [-11.7, -11.35]);
    b.block(Mat::Metal, [-20.05, 20.05], [1.9, 1.97], [-11.75, -11.3]);
    // clipped hedge along the wall
    let mut x = -19.6;
    while x < 19.6 {
        foliage(b, rng, Mat::DarkLeaves, v(x, 0.62, -10.85), v(0.5, 0.62, 0.42), 46, 0.2);
        x += 0.62;
    }
    b.occlude(v(-19.8, 0.0, -11.2), v(19.8, 1.0, -10.6));
}

fn planting(b: &mut Builder, rng: &mut Rng) {
    // garden trees
    for (x, z, h, r, mat) in [
        (-17.5, -7.5, 7.2, 2.7, Mat::Leaves),
        (-12.6, -9.0, 8.4, 2.9, Mat::DarkLeaves),
        (-4.5, -9.4, 9.6, 3.0, Mat::Leaves),
        (3.0, -9.2, 9.0, 2.8, Mat::DarkLeaves),
        (15.8, -7.8, 8.0, 3.0, Mat::Leaves),
        (17.0, -0.5, 6.0, 2.3, Mat::DarkLeaves),
        (-19.0, 1.0, 5.6, 2.2, Mat::Leaves),
    ] {
        tree(b, rng, v(x, 0.0, z), h, r, mat, 1100);
    }
    for i in 0..6 {
        let h = 4.6 + rng.range(-0.3, 0.6);
        cypress(b, rng, v(9.4 + i as f32 * 1.25, 0.0, -9.6), h, 0.52);
    }
    for i in 0..3 {
        let h = 4.2 + rng.range(-0.3, 0.6);
        cypress(b, rng, v(-10.6 + i as f32 * 1.2, 0.0, -9.6), h, 0.48);
    }
    palm(b, rng, v(-13.7, 0.0, -2.8), 5.8, v(-0.9, 0.0, 0.4));
    palm(b, rng, v(-14.6, 0.0, 0.4), 4.6, v(-1.1, 0.0, 0.3));
    palm(b, rng, v(14.6, 0.0, 2.4), 5.4, v(0.9, 0.0, 0.5));
    palm(b, rng, v(15.2, 0.0, 9.5), 4.4, v(0.8, 0.0, -0.3));

    // planter beside the terrace
    b.block(Mat::Concrete, [-12.45, -11.85], [0.18, 0.62], [-5.8, 0.6]);
    for i in 0..9 {
        shrub(b, rng, v(-12.15, 0.55, -5.45 + i as f32 * 0.7), 0.36, if i % 3 == 0 { Mat::Leaves } else { Mat::DarkLeaves });
    }
    // planting beside the deck and drive
    for (x, z, r) in [(7.0, 2.4, 0.42), (7.0, 3.1, 0.3), (13.3, 1.0, 0.7), (13.5, 2.6, 0.5), (13.3, 4.4, 0.62), (13.6, 6.3, 0.45), (13.4, 8.0, 0.58), (13.5, 11.5, 0.5), (13.4, 13.6, 0.7)] {
        shrub(b, rng, v(x, 0.0, z), r, Mat::Leaves);
    }
    for (x, z, r) in [(-12.4, -7.6, 0.8), (-9.0, -7.8, 0.7), (-17.6, 9.0, 0.75), (-18.0, 3.4, 0.9), (12.9, -2.0, 0.8), (13.4, -4.0, 1.0)] {
        shrub(b, rng, v(x, 0.0, z), r, Mat::DarkLeaves);
    }

    // lavender and grasses framing the pool
    let green = v(0.045, 0.11, 0.02);
    let mut x = -10.2;
    while x < 4.0 {
        let z = 10.55 + rng.range(-0.1, 0.25);
        tuft(b, rng, v(x, 0.0, z), 0.42, 46, v(0.05, 0.09, 0.035), v(0.2, 0.1, 0.36));
        x += rng.range(0.42, 0.62);
    }
    let mut z = 4.6;
    while z < 10.0 {
        let x = -10.95 + rng.range(-0.1, 0.1);
        tuft(b, rng, v(x, 0.0, z), 0.72, 70, green, v(0.36, 0.38, 0.12));
        z += 0.68;
    }
    for (x, z) in [(-17.2, 7.6), (-13.4, 8.2), (-12.6, 7.4), (7.0, 11.0), (6.2, 11.3), (5.2, 11.0)] {
        tuft(b, rng, v(x, 0.0, z), 0.8, 80, green, v(0.45, 0.34, 0.14));
    }
    for (x, z, r) in [(-12.0, 8.6, 0.32), (-11.5, 9.6, 0.2), (-17.9, 6.2, 0.42), (-17.0, 2.6, 0.3), (7.0, 11.8, 0.24)] {
        rock(b, rng, v(x, 0.0, z), r);
    }

    // short blades that give the near lawn some texture
    b.ground = true;
    for _ in 0..1500 {
        let x = rng.range(-18.0, 7.0);
        let z = rng.range(11.2, 18.0);
        let k = rng.range(0.8, 1.2);
        tuft(b, rng, v(x, 0.0, z), 0.085, 4, v(0.04, 0.095, 0.012) * k, v(0.16, 0.27, 0.05) * k);
    }
    b.ground = false;

    // distant tree belt
    for i in 0..70 {
        let a = i as f32 / 70.0 * TAU + rng.range(-0.03, 0.03);
        let d = rng.range(36.0, 66.0);
        let (x, z) = (a.cos() * d, a.sin() * d);
        // keep the view from the front open
        if z > 14.0 && x.abs() < 40.0 {
            continue;
        }
        let r = rng.range(2.4, 4.4);
        let mat = if i % 3 == 0 { Mat::Leaves } else { Mat::DarkLeaves };
        b.solid = false;
        b.tube(Mat::Bark, v(x, 0.0, z), v(x, r * 1.2, z), 0.22, 0.14, 6);
        b.solid = true;
        foliage(b, rng, mat, v(x, r * 1.35, z), v(r, r * 1.05, r), 170, r * 0.3);
    }
}

fn path_lights(b: &mut Builder) {
    let mut posts: Vec<Vec3> = (0..5).map(|i| v(-9.4 + i as f32 * 3.2, 0.0, 11.3)).collect();
    posts.extend((0..5).map(|i| v(12.35, 0.0, 2.0 + i as f32 * 3.3)));
    b.solid = false;
    for p in posts {
        b.tube(Mat::Metal, p, p + v(0.0, 0.46, 0.0), 0.045, 0.045, 10);
        b.tube(Mat::Lamp, p + v(0.0, 0.46, 0.0), p + v(0.0, 0.53, 0.0), 0.047, 0.047, 10);
        b.tube(Mat::Metal, p + v(0.0, 0.53, 0.0), p + v(0.0, 0.57, 0.0), 0.075, 0.06, 12);
    }
    b.solid = true;
}
