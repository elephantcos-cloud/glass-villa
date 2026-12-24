//! The villa itself: two storeys with flat cantilevered roofs, full-height glazing and a furnished interior.

use crate::geo::Builder;
use crate::lighting::{LampKind, lamp};
use crate::textures::Mat;
use bevy::prelude::*;

pub const FLOOR: f32 = 0.32;
const SLAB1: [f32; 2] = [3.55, 3.95];
const ROOF: [f32; 2] = [7.15, 7.5];

pub fn build(b: &mut Builder, commands: &mut Commands) {
    ground_floor(b, commands);
    living_room(b, commands);
    first_floor_slab(b, commands);
    upper_floor(b, commands);
    roof(b);
    entrance_and_garage(b, commands);
    balconies(b);
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Glazed wall in the XY plane at depth `z`, with slim dark frames. `skip` lists open bays.
fn glazing(b: &mut Builder, x: [f32; 2], y: [f32; 2], z: f32, bays: usize, skip: &[usize]) {
    let w = (x[1] - x[0]) / bays as f32;
    b.solid = false;
    b.block(Mat::Metal, x, [y[0], y[0] + 0.07], [z - 0.06, z + 0.05]);
    b.block(Mat::Metal, x, [y[1] - 0.07, y[1]], [z - 0.06, z + 0.05]);
    for i in 0..=bays {
        let px = x[0] + w * i as f32;
        b.block(Mat::Metal, [px - 0.03, px + 0.03], y, [z - 0.06, z + 0.05]);
    }
    let (cy, hy) = ((y[0] + y[1]) / 2.0, (y[1] - y[0]) / 2.0 - 0.05);
    for i in 0..bays {
        if !skip.contains(&i) {
            let cx = x[0] + w * (i as f32 + 0.5);
            b.quad(Mat::Glass, v(cx, cy, z), v(w / 2.0 - 0.03, 0.0, 0.0), v(0.0, hy, 0.0));
        }
    }
    b.solid = true;
}

/// A pane of glass balustrade with a steel handrail, running from `a` to `c`.
fn balustrade(b: &mut Builder, a: Vec3, c: Vec3, out: Vec3) {
    let len = (c - a).length();
    let dir = (c - a) / len;
    let n = (len / 1.6).ceil() as usize;
    let step = len / n as f32;
    b.solid = false;
    for i in 0..n {
        let mid = a + dir * step * (i as f32 + 0.5);
        let right = if dir.cross(Vec3::Y).dot(out) > 0.0 { dir } else { -dir };
        b.quad(Mat::Glass, mid + Vec3::Y * 0.52, right * (step / 2.0 - 0.02), v(0.0, 0.48, 0.0));
    }
    for i in 0..=n {
        let p = a + dir * step * i as f32;
        b.tube(Mat::Chrome, p, p + Vec3::Y * 1.06, 0.018, 0.018, 8);
    }
    b.tube(Mat::Chrome, a + Vec3::Y * 1.07, c + Vec3::Y * 1.07, 0.028, 0.028, 10);
    b.solid = true;
}

/// Framed dark windows on a wall whose outer face is at depth `z` and looks towards -z.
fn rear_windows(b: &mut Builder, spans: &[[f32; 2]], y: [f32; 2], z: f32) {
    b.solid = false;
    for &[x0, x1] in spans {
        b.block(Mat::Screen, [x0, x1], y, [z - 0.012, z]);
        let mid = (x0 + x1) / 2.0;
        for x in [x0, mid, x1] {
            b.block(Mat::Metal, [x - 0.03, x + 0.03], [y[0] - 0.03, y[1] + 0.03], [z - 0.05, z]);
        }
        b.block(Mat::Metal, [x0, x1], [y[0] - 0.03, y[0] + 0.03], [z - 0.05, z]);
        b.block(Mat::Metal, [x0, x1], [y[1] - 0.03, y[1] + 0.03], [z - 0.05, z]);
        b.block(Mat::Concrete, [x0 - 0.08, x1 + 0.08], [y[0] - 0.11, y[0] - 0.03], [z - 0.12, z]);
    }
    b.solid = true;
}

fn ground_floor(b: &mut Builder, commands: &mut Commands) {
    // terrace paving and the marble floor laid over it
    b.ground = true;
    b.block(Mat::Paving, [-12.4, 7.0], [-0.05, 0.18], [-6.4, 4.2]);
    b.ground = false;
    b.block(Mat::Marble, [-10.9, 3.8], [0.18, FLOOR], [-5.7, 1.5]);

    b.block(Mat::Plaster, [-10.9, 4.1], [FLOOR, SLAB1[0]], [-6.0, -5.7]);
    rear_windows(b, &[[-9.6, -7.4], [-5.6, -3.4], [-1.4, 0.8], [2.2, 3.4]], [1.2, 2.7], -6.0);
    // travertine feature wall
    b.block(Mat::Stone, [-11.5, -10.9], [0.0, 4.45], [-6.2, 2.7]);
    b.block(Mat::Concrete, [-11.55, -10.85], [4.45, 4.55], [-6.25, 2.75]);
    b.block(Mat::Plaster, [3.8, 4.1], [FLOOR, SLAB1[0]], [-5.7, 1.5]);

    glazing(b, [-10.9, 3.8], [FLOOR, SLAB1[0]], 1.45, 6, &[3]);
    // the sliding door, parked behind its neighbour
    glazing(b, [-5.9, -3.45], [FLOOR + 0.02, SLAB1[0] - 0.02], 1.34, 1, &[]);

    // soft curtains at both ends
    b.solid = false;
    for (start, count) in [(-10.75, 8), (2.95, 6)] {
        for i in 0..count {
            let x = start + i as f32 * 0.13;
            let z = 1.14 + if i % 2 == 0 { 0.05 } else { -0.03 };
            b.tube(Mat::Fabric, v(x, FLOOR + 0.04, z), v(x, SLAB1[0] - 0.06, z), 0.085, 0.07, 10);
        }
    }
    b.solid = true;

    // slim steel columns under the overhang
    for x in [-9.9, 4.6] {
        b.tube(Mat::Metal, v(x, 0.18, 3.45), v(x, SLAB1[0], 3.45), 0.07, 0.07, 16);
    }
    lamp(commands, v(-10.55, 2.2, 2.35), LampKind::Outdoor);
}

fn chair(b: &mut Builder, at: Vec3, yaw: f32) {
    b.at(at, yaw, |b| {
        b.rbox(Mat::FabricDark, v(-0.27, 0.43, -0.25), v(0.27, 0.53, 0.27), 0.045);
        b.rbox(Mat::FabricDark, v(-0.27, 0.56, -0.29), v(0.27, 0.98, -0.19), 0.045);
        for x in [-0.22, 0.22] {
            for z in [-0.22, 0.22] {
                b.tube(Mat::Metal, v(x * 1.12, 0.0, z * 1.12), v(x, 0.45, z), 0.016, 0.02, 8);
            }
        }
    });
}

fn sofa_piece(b: &mut Builder, min: Vec3, max: Vec3) {
    b.rbox(Mat::Fabric, min, max, 0.09);
}

fn living_room(b: &mut Builder, commands: &mut Commands) {
    let f = FLOOR;
    b.block(Mat::Rug, [-9.7, -5.6], [f, f + 0.015], [-4.3, -0.5]);

    // fireplace set into the stone wall
    b.block(Mat::Metal, [-10.9, -10.72], [f + 0.35, f + 1.15], [-4.0, -1.0]);
    b.block(Mat::Screen, [-10.72, -10.70], [f + 0.45, f + 1.05], [-3.85, -1.15]);
    for i in 0..15 {
        let z = -3.6 + i as f32 * 0.165;
        let h = 0.09 + ((i * 7) % 5) as f32 * 0.028;
        b.blob(Mat::Flame, v(-10.69, f + 0.5 + h, z), v(0.018, h, 0.045), 0.5, 8);
    }
    b.block(Mat::Concrete, [-10.9, -10.35], [f, f + 0.3], [-4.4, -0.6]);
    lamp(commands, v(-10.2, f + 0.8, -2.5), LampKind::Fire);

    // L-shaped sofa facing the fire
    sofa_piece(b, v(-7.0, f + 0.1, -4.3), v(-5.9, f + 0.42, -0.9));
    sofa_piece(b, v(-6.2, f + 0.3, -4.3), v(-5.85, f + 0.92, -0.9));
    sofa_piece(b, v(-9.0, f + 0.1, -4.6), v(-5.9, f + 0.42, -3.6));
    sofa_piece(b, v(-9.0, f + 0.3, -4.75), v(-5.85, f + 0.92, -4.4));
    for i in 0..3 {
        let z = -3.6 + i as f32 * 0.9;
        sofa_piece(b, v(-6.95, f + 0.4, z), v(-6.15, f + 0.56, z + 0.86));
        sofa_piece(b, v(-6.35, f + 0.52, z + 0.05), v(-6.08, f + 0.98, z + 0.8));
    }
    for i in 0..2 {
        let x = -8.95 + i as f32 * 1.0;
        sofa_piece(b, v(x, f + 0.4, -4.45), v(x + 0.96, f + 0.56, -3.65));
    }
    b.at(v(-8.4, f + 0.75, -4.25), 0.35, |b| b.rbox(Mat::FabricDark, v(-0.27, -0.22, -0.08), v(0.27, 0.22, 0.08), 0.08));
    b.at(v(-6.4, f + 0.75, -1.3), -1.2, |b| b.rbox(Mat::Rug, v(-0.27, -0.22, -0.08), v(0.27, 0.22, 0.08), 0.08));

    // coffee table
    b.block(Mat::Marble, [-8.6, -7.6], [f + 0.33, f + 0.39], [-3.1, -1.7]);
    b.block(Mat::DarkWood, [-8.45, -7.75], [f, f + 0.33], [-2.75, -2.05]);
    b.blob(Mat::Chrome, v(-8.1, f + 0.5, -2.2), v(0.11, 0.11, 0.11), 0.0, 16);
    b.block(Mat::Books, [-8.35, -8.0], [f + 0.39, f + 0.45], [-2.95, -2.65]);

    // dining table, chairs and linear pendant
    b.block(Mat::Marble, [-3.6, -0.8], [f + 0.71, f + 0.77], [-3.3, -2.1]);
    for x in [-3.1, -1.3] {
        b.block(Mat::DarkWood, [x - 0.06, x + 0.06], [f, f + 0.71], [-3.05, -2.35]);
    }
    for i in 0..3 {
        let x = -3.1 + i as f32 * 0.9;
        chair(b, v(x, f, -3.55), 0.0);
        chair(b, v(x, f, -1.85), std::f32::consts::PI);
    }
    b.solid = false;
    b.block(Mat::Metal, [-3.2, -1.2], [2.28, 2.35], [-2.76, -2.64]);
    b.block(Mat::Lamp, [-3.16, -1.24], [2.255, 2.28], [-2.74, -2.66]);
    for x in [-2.9, -1.5] {
        b.tube(Mat::Metal, v(x, 2.35, -2.7), v(x, SLAB1[0], -2.7), 0.006, 0.006, 6);
    }
    b.solid = true;
    lamp(commands, v(-2.2, 2.1, -2.7), LampKind::Interior);

    // kitchen: tall units, island and stools
    b.block(Mat::DarkWood, [3.15, 3.8], [f, 3.0], [-5.7, -1.6]);
    for z in [-4.7, -3.6, -2.6] {
        b.block(Mat::Chrome, [3.12, 3.15], [1.3, 2.2], [z, z + 0.035]);
    }
    b.block(Mat::DarkWood, [1.05, 2.0], [f, f + 0.9], [-4.5, -1.9]);
    b.block(Mat::Marble, [0.9, 2.05], [f + 0.9, f + 0.97], [-4.6, -1.8]);
    for z in [-4.0, -3.2, -2.4] {
        b.tube(Mat::Chrome, v(0.6, f, z), v(0.6, f + 0.62, z), 0.025, 0.025, 10);
        b.tube(Mat::Fabric, v(0.6, f + 0.62, z), v(0.6, f + 0.7, z), 0.19, 0.19, 18);
    }
    for z in [-3.9, -2.5] {
        b.blob(Mat::Lamp, v(1.5, 2.35, z), v(0.14, 0.14, 0.14), 0.0, 18);
        b.tube(Mat::Metal, v(1.5, 2.48, z), v(1.5, SLAB1[0], z), 0.006, 0.006, 6);
    }
    lamp(commands, v(1.3, 2.6, -2.8), LampKind::Interior);

    // floating stair against the back wall
    for i in 0..15 {
        let x = -0.1 - i as f32 * 0.29;
        let y = f + 0.2 + i as f32 * 0.205;
        b.block(Mat::Wood, [x - 0.3, x], [y - 0.07, y], [-5.7, -4.75]);
    }
    b.tube(Mat::Chrome, v(-0.1, f + 1.15, -4.78), v(-4.3, f + 4.0, -4.78), 0.025, 0.025, 8);

    // artwork and shelves on the back wall
    b.block(Mat::Metal, [-8.6, -6.4], [1.5, 3.0], [-5.7, -5.66]);
    b.block(Mat::Rug, [-8.52, -6.48], [1.58, 2.92], [-5.66, -5.65]);
    for y in [1.2, 1.75, 2.3, 2.85] {
        b.block(Mat::DarkWood, [-10.7, -9.3], [y, y + 0.04], [-5.7, -5.38]);
        b.block(Mat::Books, [-10.6, -9.9], [y + 0.04, y + 0.36], [-5.65, -5.45]);
    }

    // floor lamp
    b.tube(Mat::Metal, v(-9.9, f, -0.3), v(-9.9, f + 1.55, -0.3), 0.018, 0.018, 8);
    b.tube(Mat::Lamp, v(-9.9, f + 1.45, -0.3), v(-9.9, f + 1.78, -0.3), 0.21, 0.15, 24);
    lamp(commands, v(-9.6, 2.0, -0.6), LampKind::Interior);

    // recessed ceiling light
    b.solid = false;
    for z in [-4.6, 0.3] {
        b.block(Mat::CeilingGlow, [-10.2, 3.2], [SLAB1[0] - 0.015, SLAB1[0]], [z, z + 0.07]);
    }
    b.solid = true;
    lamp(commands, v(-7.4, 3.0, -2.4), LampKind::Interior);
    lamp(commands, v(-0.2, 3.0, -0.8), LampKind::Interior);
}

fn first_floor_slab(b: &mut Builder, commands: &mut Commands) {
    b.rbox(Mat::Plaster, v(-11.9, SLAB1[0], -6.4), v(5.4, SLAB1[1], 3.9), 0.035);
    // timber soffit under the cantilever, with a concealed light strip and downlights
    b.block(Mat::Wood, [-10.85, 5.2], [SLAB1[0] - 0.035, SLAB1[0]], [1.55, 3.68]);
    b.solid = false;
    b.block(Mat::Led, [-11.75, 5.25], [SLAB1[0] - 0.04, SLAB1[0] - 0.005], [3.74, 3.8]);
    for i in 0..7 {
        let x = -9.0 + i as f32 * 2.15;
        b.tube(Mat::Lamp, v(x, SLAB1[0] - 0.045, 2.6), v(x, SLAB1[0] - 0.035, 2.6), 0.07, 0.07, 14);
    }
    b.solid = true;
    for x in [-7.0, -1.0, 3.5] {
        lamp(commands, v(x, 3.0, 2.7), LampKind::Outdoor);
    }
}

fn upper_floor(b: &mut Builder, commands: &mut Commands) {
    let (lo, hi) = (SLAB1[1], ROOF[0]);
    b.block(Mat::Wood, [-6.3, 8.9], [lo, lo + 0.03], [-5.9, 1.15]);
    b.block(Mat::Plaster, [-6.6, 9.2], [lo, hi], [-6.2, -5.9]);
    rear_windows(b, &[[-5.6, -3.2], [-2.0, 0.4], [1.9, 2.8], [5.8, 8.2]], [4.9, 6.45], -6.2);
    b.block(Mat::Plaster, [-6.6, -6.3], [lo, hi], [-5.9, 1.4]);
    b.block(Mat::Plaster, [8.9, 9.2], [lo, hi], [-5.9, 1.4]);
    // side cladding in vertical timber
    for i in 0..36 {
        let z = -6.15 + i as f32 * 0.21;
        b.solid = false;
        b.block(Mat::Wood, [-6.66, -6.6], [lo, hi], [z, z + 0.14]);
        b.block(Mat::Wood, [9.2, 9.26], [lo, hi], [z, z + 0.14]);
        b.solid = true;
    }

    // front wall around three openings
    for x in [[-6.6, -5.8], [0.4, 1.0], [4.4, 5.2], [8.5, 9.2]] {
        b.block(Mat::Plaster, x, [lo, hi], [1.1, 1.4]);
    }
    for x in [[-5.8, 0.4], [1.0, 4.4], [5.2, 8.5]] {
        b.block(Mat::Plaster, x, [lo, lo + 0.18], [1.1, 1.4]);
        b.block(Mat::Plaster, x, [6.85, hi], [1.1, 1.4]);
    }
    glazing(b, [-5.8, 0.4], [lo + 0.18, 6.85], 1.2, 3, &[]);
    glazing(b, [1.0, 4.4], [lo + 0.18, 6.85], 1.2, 2, &[]);
    glazing(b, [5.2, 8.5], [lo + 0.18, 6.85], 1.2, 2, &[]);

    // projecting white picture frame around the main bedroom window
    b.block(Mat::Plaster, [-6.15, -5.8], [lo, hi], [1.4, 2.15]);
    b.block(Mat::Plaster, [0.4, 0.75], [lo, hi], [1.4, 2.15]);
    b.block(Mat::Plaster, [-5.8, 0.4], [6.85, hi], [1.4, 2.15]);
    // dark frame for the study
    b.block(Mat::Metal, [5.05, 5.2], [lo + 0.05, 6.98], [1.4, 1.8]);
    b.block(Mat::Metal, [8.5, 8.65], [lo + 0.05, 6.98], [1.4, 1.8]);
    b.block(Mat::Metal, [5.2, 8.5], [6.85, 6.98], [1.4, 1.8]);
    // vertical timber fins that screen the stair hall
    b.solid = false;
    for i in 0..15 {
        let x = 0.98 + i as f32 * 0.246;
        b.block(Mat::Wood, [x, x + 0.075], [lo, hi], [1.45, 1.75]);
    }
    b.solid = true;

    // interior walls
    b.block(Mat::Plaster, [0.65, 0.8], [lo, hi], [-5.9, 1.1]);
    b.block(Mat::Plaster, [4.8, 4.95], [lo, hi], [-5.9, -0.8]);

    // main bedroom
    let f = lo + 0.03;
    b.block(Mat::Rug, [-4.9, -0.9], [f, f + 0.012], [-3.4, 0.3]);
    b.block(Mat::DarkWood, [-4.3, -1.5], [f, f + 0.32], [-4.6, -2.0]);
    b.rbox(Mat::Fabric, v(-4.2, f + 0.3, -4.5), v(-1.6, f + 0.6, -2.1), 0.09);
    b.rbox(Mat::FabricDark, v(-4.22, f + 0.55, -2.9), v(-1.58, f + 0.66, -2.05), 0.05);
    for x in [-3.95, -2.75] {
        b.rbox(Mat::Fabric, v(x, f + 0.58, -4.4), v(x + 0.9, f + 0.8, -3.9), 0.1);
    }
    b.block(Mat::DarkWood, [-5.3, -0.5], [f, f + 1.5], [-4.85, -4.65]);
    for x in [-4.95, -0.95] {
        b.block(Mat::DarkWood, [x - 0.1, x + 0.3], [f, f + 0.45], [-4.55, -4.15]);
        b.tube(Mat::Lamp, v(x + 0.1, f + 0.6, -4.35), v(x + 0.1, f + 0.9, -4.35), 0.14, 0.1, 16);
        b.tube(Mat::Chrome, v(x + 0.1, f + 0.45, -4.35), v(x + 0.1, f + 0.6, -4.35), 0.02, 0.02, 8);
    }
    b.block(Mat::Metal, [-4.0, -1.8], [5.7, 6.6], [-5.9, -5.86]);
    b.block(Mat::Rug, [-3.94, -1.86], [5.76, 6.54], [-5.86, -5.85]);
    // study
    b.block(Mat::Wood, [5.6, 7.8], [f + 0.73, f + 0.78], [-2.0, -1.1]);
    for x in [5.7, 7.7] {
        b.block(Mat::Metal, [x - 0.03, x + 0.03], [f, f + 0.73], [-1.9, -1.2]);
    }
    chair(b, v(6.7, f, -0.55), std::f32::consts::PI);
    b.block(Mat::DarkWood, [5.4, 8.6], [f, f + 2.4], [-5.9, -5.5]);
    for y in [0.5, 1.1, 1.7] {
        b.block(Mat::Books, [5.6, 8.4], [f + y, f + y + 0.34], [-5.5, -5.47]);
    }
    b.solid = false;
    for x in [[-5.6, 0.2], [1.3, 4.2], [5.5, 8.3]] {
        b.block(Mat::CeilingGlow, x, [hi - 0.015, hi], [0.4, 0.47]);
        b.block(Mat::CeilingGlow, x, [hi - 0.015, hi], [-4.0, -3.93]);
    }
    b.solid = true;
    for x in [-2.8, 2.7, 6.8] {
        lamp(commands, v(x, 6.4, -1.6), LampKind::Interior);
    }
}

fn roof(b: &mut Builder) {
    b.rbox(Mat::Plaster, v(-7.3, ROOF[0], -6.8), v(10.0, ROOF[1], 2.55), 0.035);
    b.block(Mat::Wood, [-7.15, 9.85], [ROOF[0] - 0.035, ROOF[0]], [1.45, 2.4]);
    b.solid = false;
    b.block(Mat::Led, [-7.15, 9.85], [ROOF[0] - 0.04, ROOF[0] - 0.005], [2.42, 2.48]);
    b.solid = true;
    b.block(Mat::Gravel, [-6.9, 9.6], [ROOF[1], ROOF[1] + 0.025], [-6.4, 2.15]);
    // solar panels
    for i in 0..5 {
        let x = -5.6 + i as f32 * 1.75;
        b.at_tilted(v(x, ROOF[1] + 0.22, -3.6), Quat::from_rotation_x(0.22), |b| {
            b.block(Mat::Metal, [0.0, 1.55], [-0.04, 0.0], [-1.0, 1.0]);
            b.block(Mat::Screen, [0.05, 1.5], [0.0, 0.012], [-0.95, 0.95]);
        });
    }
}

fn entrance_and_garage(b: &mut Builder, commands: &mut Commands) {
    let top = SLAB1[0];
    // flat roof over both, which also shelters the front door
    b.rbox(Mat::Plaster, v(5.4, SLAB1[0], -6.4), v(12.7, SLAB1[1], 1.75), 0.035);

    // entrance: timber wall with a tall pivot door
    b.block(Mat::DarkWood, [4.1, 5.05], [0.0, top], [0.3, 0.6]);
    b.block(Mat::DarkWood, [6.55, 7.2], [0.0, top], [0.3, 0.6]);
    b.block(Mat::DarkWood, [5.05, 6.55], [3.1, top], [0.3, 0.6]);
    b.block(Mat::Wood, [5.07, 6.53], [FLOOR, 3.08], [0.36, 0.44]);
    b.tube(Mat::Chrome, v(5.3, 1.0, 0.52), v(5.3, 2.5, 0.52), 0.028, 0.028, 12);
    for y in [1.15, 2.35] {
        b.tube(Mat::Chrome, v(5.3, y, 0.44), v(5.3, y, 0.52), 0.012, 0.012, 8);
    }
    b.solid = false;
    for i in 0..5 {
        let x = 4.14 + i as f32 * 0.19;
        b.block(Mat::Wood, [x, x + 0.09], [0.18, top], [0.6, 0.67]);
    }
    for i in 0..3 {
        let x = 6.6 + i as f32 * 0.2;
        b.block(Mat::Wood, [x, x + 0.09], [0.18, top], [0.6, 0.67]);
    }
    b.solid = true;
    b.block(Mat::Stone, [4.7, 6.9], [0.18, 0.26], [0.6, 1.7]);
    b.block(Mat::Lamp, [6.82, 6.92], [1.7, 2.5], [0.67, 0.72]);
    lamp(commands, v(5.8, 3.0, 1.2), LampKind::Outdoor);

    // garage
    b.block(Mat::Concrete, [7.2, 7.6], [0.0, top], [0.1, 0.7]);
    b.block(Mat::Concrete, [12.0, 12.4], [0.0, top], [-6.0, 0.7]);
    b.block(Mat::Concrete, [7.6, 12.0], [3.05, top], [0.1, 0.7]);
    b.block(Mat::Concrete, [4.1, 12.0], [0.0, top], [-6.2, -5.9]);
    b.block(Mat::Metal, [7.6, 12.0], [0.0, 3.05], [0.15, 0.22]);
    for i in 0..12 {
        let y = 0.03 + i as f32 * 0.251;
        b.block(Mat::DarkWood, [7.64, 11.96], [y, y + 0.232], [0.22, 0.29]);
    }
    for x in [7.4, 12.2] {
        b.block(Mat::Metal, [x - 0.07, x + 0.07], [1.9, 2.4], [0.7, 0.8]);
        b.block(Mat::Lamp, [x - 0.045, x + 0.045], [1.86, 1.9], [0.72, 0.79]);
    }
    lamp(commands, v(9.8, 2.8, 1.5), LampKind::Outdoor);
}

fn balconies(b: &mut Builder) {
    let y = SLAB1[1];
    b.block(Mat::Wood, [-11.75, -6.7], [y, y + 0.035], [-6.2, 3.75]);
    b.block(Mat::Wood, [-6.7, 5.25], [y, y + 0.035], [1.45, 3.75]);
    let y = y + 0.035;
    balustrade(b, v(-11.82, y, 3.82), v(5.32, y, 3.82), Vec3::Z);
    balustrade(b, v(-11.82, y, -6.3), v(-11.82, y, 3.82), Vec3::NEG_X);
    balustrade(b, v(5.32, y, 1.7), v(5.32, y, 3.82), Vec3::X);
    // loungers and a low table on the roof terrace
    for z in [-1.2, 0.6] {
        b.rbox(Mat::Fabric, v(-10.6, y + 0.18, z), v(-8.9, y + 0.36, z + 0.75), 0.07);
        b.block(Mat::DarkWood, [-10.55, -8.95], [y, y + 0.18], [z + 0.05, z + 0.7]);
        b.at_tilted(v(-10.0, y + 0.33, z + 0.375), Quat::from_rotation_z(-0.8), |b| {
            b.rbox(Mat::Fabric, v(-0.75, -0.07, -0.37), v(0.0, 0.07, 0.37), 0.06);
        });
    }
    chair(b, v(-4.4, y, 2.7), 0.35);
    chair(b, v(-2.7, y, 2.7), -0.35);
    b.tube(Mat::Marble, v(-3.55, y + 0.5, 2.75), v(-3.55, y + 0.55, 2.75), 0.32, 0.32, 24);
    b.tube(Mat::Metal, v(-3.55, y, 2.75), v(-3.55, y + 0.5, 2.75), 0.03, 0.03, 8);
}
