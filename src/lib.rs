//! A luxury glass villa, generated entirely in Rust and rendered with Bevy (WebAssembly + WebGL2).
//! No model files or downloaded textures: geometry, textures and sky are all computed at start-up.

mod camera;
mod garden;
mod geo;
mod house;
mod lighting;
mod noise;
mod textures;
mod water;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use wasm_bindgen::prelude::*;

// The HTML buttons talk to the app through these.
pub(crate) static TIME_OF_DAY: AtomicU32 = AtomicU32::new(1); // 0 day, 1 sunset, 2 night
pub(crate) static VIEW_REQUEST: AtomicU32 = AtomicU32::new(u32::MAX);
pub(crate) static AUTO_ORBIT: AtomicBool = AtomicBool::new(false);
pub(crate) static FRAMES: AtomicU32 = AtomicU32::new(0);
/// Set for phones and tablets, which get smaller shadow maps.
pub(crate) static COMPACT: AtomicBool = AtomicBool::new(false);

#[wasm_bindgen]
pub fn set_time_of_day(index: u32) {
    TIME_OF_DAY.store(index.min(2), Ordering::Relaxed);
}

#[wasm_bindgen]
pub fn set_view(index: u32) {
    VIEW_REQUEST.store(index, Ordering::Relaxed);
}

#[wasm_bindgen]
pub fn set_auto_orbit(on: bool) {
    AUTO_ORBIT.store(on, Ordering::Relaxed);
}

/// Frames drawn so far; the page hides its loading screen once a few have appeared.
#[wasm_bindgen]
pub fn frames_drawn() -> u32 {
    FRAMES.load(Ordering::Relaxed)
}

#[wasm_bindgen]
pub fn start(compact: bool) {
    COMPACT.store(compact, Ordering::Relaxed);
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        canvas: Some("#villa".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .add_plugins((
            water::WaterPlugin,
            lighting::LightingPlugin,
            camera::OrbitPlugin,
        ))
        .add_systems(Startup, build_scene)
        .add_systems(Update, |_: Commands| {
            FRAMES.fetch_add(1, Ordering::Relaxed);
        })
        .run();
}

fn build_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let library = textures::Library::create(&mut materials, &mut images);
    let mut builder = geo::Builder::new(library.tile_sizes());
    house::build(&mut builder, &mut commands);
    garden::build(&mut builder, &mut commands);
    builder.bake_ambient_occlusion();
    builder.spawn(&mut commands, &mut meshes, &library);
    commands.insert_resource(library);
}
