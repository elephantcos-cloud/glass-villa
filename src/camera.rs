//! Orbit camera: drag to look around, scroll or pinch to zoom, plus preset views.

use crate::{AUTO_ORBIT, VIEW_REQUEST};
use bevy::camera::Hdr;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::light::cluster::ClusterConfig;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::Ordering;

#[derive(Component)]
pub struct MainCamera;

#[derive(Clone, Copy)]
struct Pose {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
}

const fn pose(yaw: f32, pitch: f32, distance: f32, target: Vec3) -> Pose {
    Pose { yaw: yaw * PI / 180.0, pitch: pitch * PI / 180.0, distance, target }
}

const VIEWS: [Pose; 6] = [
    pose(-30.0, 13.0, 29.0, Vec3::new(-1.0, 2.5, 1.0)),
    pose(-58.0, 8.0, 21.0, Vec3::new(-2.5, 2.1, 2.0)),
    pose(0.0, 8.0, 31.0, Vec3::new(-0.5, 2.8, 1.0)),
    pose(36.0, 12.0, 21.0, Vec3::new(5.0, 2.5, 0.0)),
    pose(-26.0, 46.0, 44.0, Vec3::new(-1.0, 1.0, 1.0)),
    pose(-13.0, 6.0, 12.5, Vec3::new(-4.2, 1.9, -1.8)),
];

#[derive(Resource)]
struct Orbit {
    now: Pose,
    goal: Pose,
    pointers: usize,
    centre: Vec2,
    spread: f32,
}

/// WebGL2 caps the per-view light index list, so use a coarse grid that cannot overflow it.
/// (The default grid does with this many lamps, which drops light from whole screen tiles.)
pub fn light_grid() -> ClusterConfig {
    ClusterConfig::FixedZ { total: 512, z_slices: 8, z_config: default(), dynamic_resizing: false }
}

pub struct OrbitPlugin;

impl Plugin for OrbitPlugin {
    fn build(&self, app: &mut App) {
        let mut start = VIEWS[0];
        start.yaw -= 0.35;
        start.distance += 7.0;
        app.insert_resource(Orbit { now: start, goal: VIEWS[0], pointers: 0, centre: Vec2::ZERO, spread: 0.0 })
            .add_systems(Startup, spawn_camera)
            .add_systems(Update, (steer, place).chain());
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom { intensity: 0.13, ..Bloom::NATURAL },
        Msaa::Sample4,
        Transform::default(),
        MainCamera,
        light_grid(),
        RenderLayers::layer(0).with(1),
    ));
}

fn steer(
    mut orbit: ResMut<Orbit>,
    time: Res<Time>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let requested = VIEW_REQUEST.swap(u32::MAX, Ordering::Relaxed) as usize;
    // 100 + n jumps to view n without the glide (used for checking renders)
    if let Some(view) = requested.checked_sub(100).and_then(|n| VIEWS.get(n)) {
        orbit.now = *view;
        orbit.goal = *view;
    }
    if let Some(view) = VIEWS.get(requested) {
        let mut goal = *view;
        // turn the short way round
        goal.yaw = orbit.now.yaw + (goal.yaw - orbit.now.yaw + PI).rem_euclid(TAU) - PI;
        orbit.goal = goal;
    }

    let mut points: Vec<Vec2> = touches.iter().map(|t| t.position()).collect();
    if points.is_empty() && buttons.pressed(MouseButton::Left) {
        points.extend(windows.single().ok().and_then(|w| w.cursor_position()));
    }
    let count = points.len();
    if count > 0 {
        let centre = points.iter().sum::<Vec2>() / count as f32;
        let spread = if count > 1 { points[0].distance(points[1]) } else { 0.0 };
        // ignore the jump when a finger is added or lifted
        if count == orbit.pointers {
            // measured against the window height, so dragging feels the same at any size
            let height = windows.single().map(|w| w.height()).unwrap_or(800.0).max(1.0);
            let delta = (centre - orbit.centre) / height;
            orbit.goal.yaw -= delta.x * 4.4;
            orbit.goal.pitch += delta.y * 3.0;
            if count > 1 && spread > 10.0 && orbit.spread > 10.0 {
                orbit.goal.distance *= orbit.spread / spread;
            }
        }
        orbit.centre = centre;
        orbit.spread = spread;
    }
    orbit.pointers = count;

    let notches = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y * 0.1,
        MouseScrollUnit::Pixel => scroll.delta.y * 0.0012,
    };
    orbit.goal.distance *= (-notches).clamp(-0.4, 0.4).exp();

    if AUTO_ORBIT.load(Ordering::Relaxed) && count == 0 {
        orbit.goal.yaw += time.delta_secs().min(0.1) * 0.1;
    }
    orbit.goal.pitch = orbit.goal.pitch.clamp(0.03, 1.35);
    orbit.goal.distance = orbit.goal.distance.clamp(7.0, 70.0);
}

fn place(
    mut orbit: ResMut<Orbit>,
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let k = 1.0 - (-time.delta_secs().min(0.05) * 4.5).exp();
    let goal = orbit.goal;
    let now = &mut orbit.now;
    now.yaw += (goal.yaw - now.yaw) * k;
    now.pitch += (goal.pitch - now.pitch) * k;
    now.distance += (goal.distance - now.distance) * k;
    now.target = now.target.lerp(goal.target, k);

    let aspect = windows.single().ok().map(|w| w.width() / w.height().max(1.0)).unwrap_or(1.6);
    // keep roughly the same horizontal view, and step back on tall phone screens
    let fov = (2.0 * ((50.0f32.to_radians() / 2.0).tan() / aspect).atan()).clamp(30f32.to_radians(), 58f32.to_radians());
    let back = if aspect < 1.2 { (1.2 / aspect).powf(0.43) } else { 1.0 };
    // on tall screens look down a little more, so house and pool fill more of the height
    let pitch = now.pitch + 0.24 * (1.0 - aspect).clamp(0.0, 0.6);
    let dir = Vec3::new(now.yaw.sin() * pitch.cos(), pitch.sin(), now.yaw.cos() * pitch.cos());
    let mut eye = now.target + dir * now.distance * back;
    eye.y = eye.y.max(0.7);
    for (mut transform, mut projection) in &mut cameras {
        *transform = Transform::from_translation(eye).looking_at(now.target, Vec3::Y);
        if let Projection::Perspective(p) = &mut *projection {
            p.fov = fov;
        }
    }
}
