//! Pool water: rippled, fresnel-blended, with a true planar reflection from a mirrored camera.

use crate::camera::{MainCamera, light_grid};
use crate::geo::{GROUND_LAYER, POOL_MAX, POOL_MIN};
use crate::noise::fbm;
use crate::textures::image_with_mips;
use crate::{TIME_OF_DAY, lighting};
use bevy::asset::embedded_asset;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::NotShadowCaster;
use bevy::math::reflection_matrix;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;
use std::sync::atomic::Ordering;

const LEVEL: f32 = 0.05;

#[derive(ShaderType, Debug, Clone, Copy)]
struct WaterParams {
    /// x: time in seconds
    info: Vec4,
    /// body colour and how opaque it is
    tint: Vec4,
    sun_dir: Vec4,
    sun_color: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct WaterMaterial {
    #[uniform(0)]
    params: WaterParams,
    #[texture(1)]
    #[sampler(2)]
    reflection: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    ripples: Handle<Image>,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://villa/water.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
struct MirrorCamera;

#[derive(Resource)]
struct Water {
    material: Handle<WaterMaterial>,
    size: UVec2,
}

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(Startup, spawn_water)
            .add_systems(PostUpdate, (mirror, animate).before(TransformSystems::Propagate));
    }
}

fn ripple_map(images: &mut Assets<Image>) -> Handle<Image> {
    const SIZE: usize = 256;
    let height: Vec<f32> = (0..SIZE * SIZE)
        .map(|i| fbm((i % SIZE) as f32 / SIZE as f32, (i / SIZE) as f32 / SIZE as f32, 7, 7, 4, 71))
        .collect();
    let at = |x: usize, y: usize| height[(y % SIZE) * SIZE + x % SIZE];
    let pixels = (0..SIZE * SIZE)
        .map(|i| {
            let (x, y) = (i % SIZE, i / SIZE);
            let dx = (at(x + 1, y) - at(x + SIZE - 1, y)) * 9.0;
            let dy = (at(x, y + 1) - at(x, y + SIZE - 1)) * 9.0;
            let n = Vec3::new(-dx, -dy, 1.0).normalize() * 0.5 + 0.5;
            [n.x, n.y, n.z, 1.0]
        })
        .collect();
    image_with_mips(SIZE, pixels, false, false, images)
}

fn target(size: UVec2, images: &mut Assets<Image>) -> Handle<Image> {
    images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba16Float, None))
}

fn spawn_water(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let size = UVec2::new(640, 360);
    let reflection = target(size, &mut images);
    let material = materials.add(WaterMaterial {
        params: WaterParams { info: Vec4::ZERO, tint: Vec4::ZERO, sun_dir: Vec4::Y, sun_color: Vec4::ZERO },
        reflection: reflection.clone(),
        ripples: ripple_map(&mut images),
    });
    let (extent, centre) = (POOL_MAX - POOL_MIN, (POOL_MAX + POOL_MIN) * 0.5);
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(extent.x, extent.y))),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(centre.x, LEVEL, centre.y),
        RenderLayers::layer(GROUND_LAYER),
        NotShadowCaster,
    ));
    commands.spawn((
        Camera3d::default(),
        Camera { order: -1, invert_culling: true, ..default() },
        RenderTarget::Image(reflection.into()),
        Hdr,
        Tonemapping::None,
        Msaa::Off,
        Transform::default(),
        MirrorCamera,
        light_grid(),
        RenderLayers::layer(0),
    ));
    commands.insert_resource(Water { material, size });
}

/// Keep the mirrored camera in step with the main one, at half the window resolution.
fn mirror(
    mut water: ResMut<Water>,
    windows: Query<&Window, With<PrimaryWindow>>,
    main: Query<(&Transform, &Projection), (With<MainCamera>, Without<MirrorCamera>)>,
    mut mirrors: Query<(&mut Transform, &mut Projection, &mut RenderTarget), With<MirrorCamera>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Ok(window), Ok((eye, lens))) = (windows.single(), main.single()) else { return };
    let size = (window.physical_size() / 2).max(UVec2::splat(16));
    for (mut transform, mut projection, mut render_target) in &mut mirrors {
        let flip = Mat4::from_translation(Vec3::Y * 2.0 * LEVEL) * Mat4::from_mat3a(reflection_matrix(Vec3::Y));
        *transform = Transform::from_matrix(flip * eye.to_matrix());
        *projection = lens.clone();
        if size != water.size {
            let image = target(size, &mut images);
            if let Some(mut material) = materials.get_mut(&water.material) {
                material.reflection = image.clone();
                *render_target = RenderTarget::Image(image.into());
                water.size = size;
            }
        }
    }
}

fn animate(time: Res<Time>, water: Res<Water>, mut materials: ResMut<Assets<WaterMaterial>>) {
    let Some(mut material) = materials.get_mut(&water.material) else { return };
    let index = TIME_OF_DAY.load(Ordering::Relaxed);
    let (dir, color) = lighting::sun(index);
    let tint = match index {
        0 => Vec4::new(0.02, 0.2, 0.26, 0.34),
        2 => Vec4::new(0.004, 0.09, 0.13, 0.3),
        _ => Vec4::new(0.012, 0.09, 0.12, 0.34),
    };
    material.params = WaterParams { info: Vec4::new(time.elapsed_secs_wrapped(), 0.0, 0.0, 0.0), tint, sun_dir: dir.extend(0.0), sun_color: color.extend(0.0) };
}
