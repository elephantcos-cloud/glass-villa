//! Time of day: a procedural sky (also used as the image-based light), sun or moon, lamps and glow.

use crate::{COMPACT, TIME_OF_DAY};
use crate::noise::{fbm, hash2, smooth};
use crate::textures::{Library, Mat};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, GlobalAmbientLight, Skybox};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use std::f32::consts::{PI, TAU};
use std::sync::atomic::Ordering;

#[derive(Component, Clone, Copy)]
pub enum LampKind {
    Outdoor,
    Fire,
    Interior,
    Pool,
}

/// Place a lamp; its brightness follows the time of day.
pub fn lamp(commands: &mut Commands, pos: Vec3, kind: LampKind) {
    let color = match kind {
        LampKind::Outdoor | LampKind::Interior => Color::linear_rgb(1.0, 0.62, 0.32),
        LampKind::Fire => Color::linear_rgb(1.0, 0.34, 0.08),
        LampKind::Pool => Color::linear_rgb(0.12, 0.7, 1.0),
    };
    // pool lights stop short of the glazing, which would otherwise show them as blue dots
    let range = match kind { LampKind::Pool => 3.6, _ => 9.0 };
    // a large radius keeps lamps from showing up in the glazing as hard white orbs
    commands.spawn((
        PointLight { color, intensity: 0.0, range, radius: 1.2, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(pos),
        kind,
        RenderLayers::layer(0).with(1),
    ));
}

/// Everything that changes between day, sunset and night.
struct Look {
    zenith: Vec3,
    mid: Vec3,
    horizon: Vec3,
    horizon_sun: Vec3,
    glow: Vec3,
    /// Direction of the sun or moon as painted on the sky.
    disk: Vec3,
    cloud_lit: Vec3,
    cloud_dark: Vec3,
    clouds: f32,
    trees: Vec3,
    ground: Vec3,
    /// Colour of the far distance: the fog on the lawn and the sky below the horizon share it.
    haze: Vec3,
    stars: f32,
    /// Direction, colour and illuminance of the shadow-casting light.
    light_dir: Vec3,
    light_color: Vec3,
    lux: f32,
    ambient: f32,
    /// interior, outdoor, fire and pool lamp output in lumens
    lamps: [f32; 4],
    /// LED strips, ceiling coves, lamp shades, pool lights, flames
    glow_strength: [f32; 5],
}

fn look(time: u32) -> Look {
    let v = Vec3::new;
    match time {
        0 => Look {
            zenith: v(0.085, 0.22, 0.62),
            mid: v(0.25, 0.46, 0.86),
            horizon: v(0.66, 0.77, 0.90),
            horizon_sun: v(0.86, 0.85, 0.80),
            glow: v(1.0, 0.92, 0.74),
            disk: v(0.45, 0.72, 0.52).normalize(),
            cloud_lit: v(1.12, 1.12, 1.12),
            cloud_dark: v(0.52, 0.60, 0.74),
            clouds: 0.85,
            trees: v(0.032, 0.065, 0.028),
            ground: v(0.11, 0.12, 0.07),
            haze: v(0.17, 0.23, 0.22),
            stars: 0.0,
            light_dir: v(0.45, 0.72, 0.52).normalize(),
            light_color: v(1.0, 0.91, 0.79),
            lux: 6800.0,
            ambient: 720.0,
            lamps: [5000.0, 0.0, 5000.0, 0.0],
            glow_strength: [0.45, 0.35, 0.5, 0.3, 3.0],
        },
        2 => Look {
            zenith: v(0.003, 0.006, 0.022),
            mid: v(0.007, 0.015, 0.048),
            horizon: v(0.028, 0.044, 0.088),
            horizon_sun: v(0.040, 0.060, 0.115),
            glow: v(0.16, 0.22, 0.36),
            disk: v(0.34, 0.27, -0.9).normalize(),
            cloud_lit: v(0.05, 0.066, 0.11),
            cloud_dark: v(0.007, 0.011, 0.024),
            clouds: 0.6,
            trees: v(0.003, 0.005, 0.007),
            ground: v(0.006, 0.008, 0.008),
            haze: v(0.009, 0.014, 0.022),
            stars: 1.0,
            light_dir: v(0.35, 0.6, 0.45).normalize(),
            light_color: v(0.45, 0.6, 1.0),
            lux: 320.0,
            ambient: 950.0,
            lamps: [210000.0, 46000.0, 70000.0, 60000.0],
            glow_strength: [8.0, 4.4, 7.0, 7.5, 9.0],
        },
        _ => Look {
            zenith: v(0.045, 0.088, 0.25),
            mid: v(0.25, 0.23, 0.42),
            horizon: v(0.76, 0.37, 0.31),
            horizon_sun: v(1.55, 0.62, 0.17),
            glow: v(1.0, 0.48, 0.16),
            disk: v(-0.78, 0.17, 0.52).normalize(),
            cloud_lit: v(1.2, 0.54, 0.31),
            cloud_dark: v(0.18, 0.12, 0.24),
            clouds: 1.0,
            trees: v(0.018, 0.02, 0.026),
            ground: v(0.075, 0.052, 0.036),
            haze: v(0.14, 0.085, 0.08),
            stars: 0.0,
            light_dir: v(-0.74, 0.24, 0.58).normalize(),
            light_color: v(1.0, 0.56, 0.26),
            lux: 6200.0,
            ambient: 850.0,
            lamps: [55000.0, 13000.0, 30000.0, 14000.0],
            glow_strength: [5.0, 3.0, 4.5, 3.6, 6.0],
        },
    }
}

/// Direction towards the sun or moon and its colour, for the water's glint.
pub fn sun(time: u32) -> (Vec3, Vec3) {
    let l = look(time);
    (l.light_dir, l.light_color * (l.lux / 1000.0))
}

fn sky(d: Vec3, l: &Look, with_disk: bool) -> Vec3 {
    let e = d.y;
    let flat = Vec2::new(d.x, d.z).normalize_or_zero();
    let sunward = flat.dot(Vec2::new(l.disk.x, l.disk.z).normalize_or_zero()).max(0.0);
    let horizon = l.horizon.lerp(l.horizon_sun, sunward * sunward * sunward);
    let mut col = horizon.lerp(l.mid, smooth(0.0, 0.2, e));
    col = col.lerp(l.zenith, smooth(0.12, 0.85, e));

    let sd = d.dot(l.disk).max(0.0);
    col += l.glow * (sd.powf(6.0) * 0.16 + sd.powf(64.0) * 0.4 + sd.powf(900.0) * 1.2);

    if e > 0.0 {
        // clouds live on a flat layer overhead, so they foreshorten towards the horizon
        let p = Vec2::new(d.x, d.z) / (e + 0.17);
        let (u, v) = (p.x * 0.24 + 0.37, p.y * 0.24 + 0.61);
        let n = fbm(u, v, 3, 5, 6, 7);
        let density = smooth(0.47, 0.7, n) * smooth(0.01, 0.1, e) * l.clouds;
        if density > 0.001 {
            let toward = fbm(u + l.disk.x * 0.025, v + l.disk.z * 0.025, 3, 5, 5, 7);
            let lit = ((n - toward) * 6.0 + 0.45).clamp(0.0, 1.0);
            let cloud = l.cloud_dark.lerp(l.cloud_lit, lit) + l.glow * sd.powf(8.0) * 0.35;
            col = col.lerp(cloud, density * 0.92);
        }
        if l.stars > 0.0 && e > 0.04 {
            let c = (d * 380.0).floor();
            let h = hash2(c.x as i32 + (c.y as i32) * 613, c.z as i32, 91);
            if h > 0.9984 {
                col += Vec3::splat((h - 0.9984) * 380.0 * (1.0 - density) * smooth(0.04, 0.2, e));
            }
        }
    }
    if with_disk && sd > 0.99975 {
        col = if l.stars > 0.0 { Vec3::new(1.5, 1.65, 1.95) } else { col + l.glow * 12.0 };
    }

    // a wooded skyline, then open ground below the horizon
    if e < 0.09 {
        let az = d.z.atan2(d.x) / TAU;
        let ridge = 0.008 + 0.05 * smooth(0.32, 0.75, fbm(az, 0.31, 23, 1, 5, 9)) + 0.014 * fbm(az, 0.77, 170, 1, 3, 4);
        if e < ridge + 0.004 {
            let leaves = fbm(az, e * 4.0, 420, 30, 2, 12);
            let haze = horizon * 0.22;
            let tree = l.trees * (0.6 + leaves) + haze * (1.0 - smooth(0.0, ridge, e)) * 0.7;
            col = tree.lerp(col, smooth(ridge - 0.004, ridge + 0.003, e));
        }
        if e < 0.0 {
            // the visible sky matches the fog; the light it casts still comes from the ground
            col = col.lerp(if with_disk { l.haze } else { l.ground }, smooth(0.0, 0.04, -e));
        }
    }
    col
}

/// World direction seen by texel `(u, v)` (each -1..1) of a cubemap face.
fn face_dir(face: usize, u: f32, v: f32) -> Vec3 {
    let c = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    // cubemaps are left-handed
    Vec3::new(c.x, c.y, -c.z).normalize()
}

fn texel_uv(i: usize, size: usize) -> f32 {
    (i as f32 + 0.5) / size as f32 * 2.0 - 1.0
}

/// Six square faces of linear colour.
struct Cube {
    size: usize,
    faces: Vec<Vec3>,
}

impl Cube {
    fn new(size: usize, f: impl Fn(Vec3) -> Vec3) -> Cube {
        let mut faces = Vec::with_capacity(6 * size * size);
        for face in 0..6 {
            for y in 0..size {
                for x in 0..size {
                    faces.push(f(face_dir(face, texel_uv(x, size), texel_uv(y, size))));
                }
            }
        }
        Cube { size, faces }
    }

    fn half(&self) -> Cube {
        let n = self.size / 2;
        let mut faces = Vec::with_capacity(6 * n * n);
        for face in 0..6 {
            let at = |x: usize, y: usize| self.faces[face * self.size * self.size + y * self.size + x];
            for y in 0..n {
                for x in 0..n {
                    faces.push((at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1)) * 0.25);
                }
            }
        }
        Cube { size: n, faces }
    }

    fn sample(&self, d: Vec3) -> Vec3 {
        let c = Vec3::new(d.x, d.y, -d.z);
        let a = c.abs();
        let (face, u, v) = if a.x >= a.y && a.x >= a.z {
            if c.x > 0.0 { (0, -c.z / a.x, -c.y / a.x) } else { (1, c.z / a.x, -c.y / a.x) }
        } else if a.y >= a.z {
            if c.y > 0.0 { (2, c.x / a.y, c.z / a.y) } else { (3, c.x / a.y, -c.z / a.y) }
        } else if c.z > 0.0 {
            (4, c.x / a.z, -c.y / a.z)
        } else {
            (5, -c.x / a.z, -c.y / a.z)
        };
        let s = self.size;
        let px = ((u * 0.5 + 0.5) * s as f32).clamp(0.0, s as f32 - 1.0) as usize;
        let py = ((v * 0.5 + 0.5) * s as f32).clamp(0.0, s as f32 - 1.0) as usize;
        self.faces[face * s * s + py * s + px]
    }
}

/// Lambertian convolution for diffuse ambient light.
fn irradiance(source: &Cube, size: usize) -> Cube {
    let mut samples = Vec::with_capacity(source.faces.len());
    let s = source.size;
    for face in 0..6 {
        for y in 0..s {
            for x in 0..s {
                let (u, v) = (texel_uv(x, s), texel_uv(y, s));
                let solid = 4.0 / (s * s) as f32 / (1.0 + u * u + v * v).powf(1.5);
                samples.push((face_dir(face, u, v), source.faces[face * s * s + y * s + x] * solid / PI));
            }
        }
    }
    Cube::new(size, |n| samples.iter().fold(Vec3::ZERO, |sum, (d, l)| sum + *l * n.dot(*d).max(0.0)))
}

/// GGX prefilter: mip level `m` holds reflections for roughness `m / (levels - 1)`.
fn specular_chain(base: Cube) -> Vec<Cube> {
    const SAMPLES: u32 = 48;
    let mut boxed = vec![base];
    while boxed.last().is_some_and(|c| c.size > 1) {
        let next = boxed.last().expect("level").half();
        boxed.push(next);
    }
    let levels = boxed.len();
    let mut out = Vec::with_capacity(levels);
    out.push(Cube { size: boxed[0].size, faces: boxed[0].faces.clone() });
    for m in 1..levels {
        let rough = m as f32 / (levels - 1) as f32;
        let a = rough * rough;
        let source = &boxed[m.min(levels - 3)];
        let size = boxed[m].size;
        out.push(Cube::new(size, |n| {
            let t = n.any_orthonormal_vector();
            let b = n.cross(t);
            let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
            for i in 0..SAMPLES {
                let x1 = (i as f32 + 0.5) / SAMPLES as f32;
                let x2 = i.reverse_bits() as f32 / 4_294_967_296.0;
                let cos = ((1.0 - x2) / (1.0 + (a * a - 1.0) * x2)).sqrt();
                let sin = (1.0 - cos * cos).max(0.0).sqrt();
                let h = t * (sin * (TAU * x1).cos()) + b * (sin * (TAU * x1).sin()) + n * cos;
                let l = h * (2.0 * n.dot(h)) - n;
                let w = n.dot(l);
                if w > 0.0 {
                    sum += source.sample(l) * w;
                    weight += w;
                }
            }
            sum / weight.max(0.001)
        }));
    }
    out
}

fn half_float(v: f32) -> u16 {
    let bits = v.clamp(0.0, 60000.0).to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    if exponent <= 0 { 0 } else { ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16 }
}

/// Upload cubemap mip levels, largest first, as an HDR cube texture.
fn cube_image(levels: &[Cube], images: &mut Assets<Image>) -> Handle<Image> {
    let mut data = Vec::new();
    for face in 0..6 {
        for level in levels {
            let n = level.size * level.size;
            for c in &level.faces[face * n..(face + 1) * n] {
                for value in [c.x, c.y, c.z, 1.0] {
                    data.extend_from_slice(&half_float(value).to_le_bytes());
                }
            }
        }
    }
    let size = levels[0].size as u32;
    let mut image = Image::new_uninit(
        Extent3d { width: size, height: size, depth_or_array_layers: 6 },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data = Some(data);
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    images.add(image)
}

#[derive(Clone)]
struct SkyImages {
    skybox: Handle<Image>,
    diffuse: Handle<Image>,
    specular: Handle<Image>,
}

fn make_sky(l: &Look, images: &mut Assets<Image>) -> SkyImages {
    let skybox = Cube::new(512, |d| sky(d, l, true));
    let small = Cube::new(128, |d| sky(d, l, false));
    let diffuse = irradiance(&small.half().half(), 16);
    SkyImages {
        skybox: cube_image(&[skybox], images),
        diffuse: cube_image(&[diffuse], images),
        specular: cube_image(&specular_chain(small), images),
    }
}

#[derive(Component)]
struct Sun;

pub struct LightingPlugin;

impl Plugin for LightingPlugin {
    fn build(&self, app: &mut App) {
        let size = if COMPACT.load(Ordering::Relaxed) { 2048 } else { 4096 };
        app.insert_resource(DirectionalLightShadowMap { size })
            .insert_resource(GlobalAmbientLight { brightness: 0.0, ..default() })
            .add_systems(Startup, spawn_sun)
            .add_systems(Update, apply_time_of_day);
    }
}

fn spawn_sun(mut commands: Commands) {
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, shadow_depth_bias: 0.04, shadow_normal_bias: 1.4, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 0.5, maximum_distance: 80.0, ..default() }.build(),
        Transform::default(),
        Sun,
        RenderLayers::layer(0).with(1),
    ));
}

#[allow(clippy::too_many_arguments)]
fn apply_time_of_day(
    mut commands: Commands,
    mut cache: Local<[Option<SkyImages>; 3]>,
    mut applied: Local<Option<u32>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    library: Option<Res<Library>>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut lamps: Query<(&mut PointLight, &LampKind)>,
    cameras: Query<Entity, With<Camera3d>>,
    new_cameras: Query<Entity, Added<Camera3d>>,
) {
    let time = TIME_OF_DAY.load(Ordering::Relaxed).min(2);
    let changed = *applied != Some(time);
    if !changed && new_cameras.is_empty() {
        return;
    }
    let Some(library) = library else { return };
    *applied = Some(time);
    let l = look(time);
    let sky = cache[time as usize].get_or_insert_with(|| make_sky(&l, &mut images)).clone();

    for entity in &cameras {
        commands.entity(entity).insert((
            Skybox { image: Some(sky.skybox.clone()), brightness: 1000.0, ..default() },
            EnvironmentMapLight { diffuse_map: sky.diffuse.clone(), specular_map: sky.specular.clone(), intensity: l.ambient, ..default() },
            DistanceFog {
                color: Color::linear_rgb(l.haze.x, l.haze.y, l.haze.z),
                falloff: FogFalloff::Linear { start: 55.0, end: 260.0 },
                ..default()
            },
        ));
    }
    for (mut light, mut transform) in &mut suns {
        light.color = Color::linear_rgb(l.light_color.x, l.light_color.y, l.light_color.z);
        light.illuminance = l.lux;
        *transform = Transform::from_translation(l.light_dir * 40.0).looking_at(Vec3::ZERO, Vec3::Y);
    }
    for (mut light, kind) in &mut lamps {
        light.intensity = l.lamps[match kind {
            LampKind::Interior => 0,
            LampKind::Outdoor => 1,
            LampKind::Fire => 2,
            LampKind::Pool => 3,
        }];
    }
    let glows = [
        (Mat::Led, Vec3::new(1.0, 0.62, 0.3)),
        (Mat::CeilingGlow, Vec3::new(1.0, 0.7, 0.42)),
        (Mat::Lamp, Vec3::new(1.0, 0.66, 0.36)),
        (Mat::PoolLamp, Vec3::new(0.3, 0.85, 1.0)),
        (Mat::Flame, Vec3::new(1.0, 0.3, 0.035)),
    ];
    for (i, (mat, color)) in glows.into_iter().enumerate() {
        if let Some(mut material) = materials.get_mut(&library.handle(mat)) {
            let c = color * l.glow_strength[i];
            material.base_color = Color::linear_rgb(color.x * 0.25, color.y * 0.25, color.z * 0.25);
            material.emissive = LinearRgba::rgb(c.x, c.y, c.z);
        }
    }
}
