//! Procedural PBR textures (colour, normal and roughness maps with mip chains) and the material library.

use crate::noise::{Rng, fbm, hash2, smooth};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};

/// Every surface type in the scene.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mat {
    Plaster,
    Concrete,
    Wood,
    DarkWood,
    Stone,
    Paving,
    Marble,
    Lawn,
    Gravel,
    Mosaic,
    Metal,
    Chrome,
    Glass,
    Fabric,
    FabricDark,
    Rug,
    Leaves,
    DarkLeaves,
    Frond,
    Blade,
    Bark,
    Rock,
    Screen,
    Books,
    // glowing things
    Led,
    CeilingGlow,
    Lamp,
    PoolLamp,
    Flame,
}

#[derive(Resource)]
pub struct Library {
    handles: Vec<(Mat, Handle<StandardMaterial>, f32)>,
}

impl Library {
    pub fn handle(&self, mat: Mat) -> Handle<StandardMaterial> {
        self.handles.iter().find(|h| h.0 == mat).expect("material").1.clone()
    }
    /// Size in metres covered by one repeat of each material's texture.
    pub fn tile_sizes(&self) -> Vec<(Mat, f32)> {
        self.handles.iter().map(|h| (h.0, h.2)).collect()
    }
}

struct Canvas {
    size: usize,
    color: Vec<[f32; 4]>,
    height: Vec<f32>,
    rough: Vec<f32>,
}

impl Canvas {
    fn new(size: usize, f: impl Fn(f32, f32) -> ([f32; 4], f32, f32)) -> Self {
        let mut c = Canvas { size, color: Vec::with_capacity(size * size), height: Vec::with_capacity(size * size), rough: Vec::with_capacity(size * size) };
        for y in 0..size {
            for x in 0..size {
                let (col, h, r) = f((x as f32 + 0.5) / size as f32, (y as f32 + 0.5) / size as f32);
                c.color.push(col);
                c.height.push(h);
                c.rough.push(r);
            }
        }
        c
    }
}

fn to_bytes(px: &[[f32; 4]]) -> Vec<u8> {
    px.iter().flat_map(|p| p.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect()
}

/// Builds a full mip chain; without it, fine patterns shimmer at a distance.
pub fn image_with_mips(size: usize, mut level: Vec<[f32; 4]>, srgb: bool, cutout: bool, images: &mut Assets<Image>) -> Handle<Image> {
    let mut data = to_bytes(&level);
    let mut s = size;
    let mut mips = 1;
    while s > 1 {
        let n = s / 2;
        let mut next = Vec::with_capacity(n * n);
        for y in 0..n {
            for x in 0..n {
                let mut sum = [0.0f32; 4];
                let mut weight = 0.0;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = level[(y * 2 + dy) * s + x * 2 + dx];
                    let w = if cutout { p[3].max(0.02) } else { 1.0 };
                    for c in 0..3 {
                        sum[c] += p[c] * w;
                    }
                    sum[3] += p[3] * 0.25;
                    weight += w;
                }
                for c in 0..3 {
                    sum[c] /= weight;
                }
                next.push(sum);
            }
        }
        level = next;
        s = n;
        mips += 1;
        let mut bytes_level = level.clone();
        if cutout {
            // keep cut-out foliage from thinning away in small mips
            for p in &mut bytes_level {
                p[3] *= 1.0 + 0.22 * (mips - 1) as f32;
            }
        }
        data.extend(to_bytes(&bytes_level));
    }
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut image = Image::new_uninit(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = mips;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    images.add(image)
}

fn normal_map(c: &Canvas, strength: f32) -> Vec<[f32; 4]> {
    let s = c.size;
    let h = |x: usize, y: usize| c.height[(y % s) * s + (x % s)];
    let mut out = Vec::with_capacity(s * s);
    for y in 0..s {
        for x in 0..s {
            let dx = (h(x + 1, y) - h(x + s - 1, y)) * strength;
            let dy = (h(x, y + 1) - h(x, y + s - 1)) * strength;
            let n = Vec3::new(-dx, -dy, 1.0).normalize();
            out.push([n.x * 0.5 + 0.5, n.y * 0.5 + 0.5, n.z * 0.5 + 0.5, 1.0]);
        }
    }
    out
}

struct Maps {
    color: Handle<Image>,
    normal: Handle<Image>,
    rough: Handle<Image>,
}

fn maps(c: Canvas, strength: f32, images: &mut Assets<Image>) -> Maps {
    let normal = normal_map(&c, strength);
    let rough: Vec<[f32; 4]> = c.rough.iter().map(|&r| [0.0, r, 0.0, 1.0]).collect();
    Maps {
        color: image_with_mips(c.size, c.color, true, false, images),
        normal: image_with_mips(c.size, normal, false, false, images),
        rough: image_with_mips(c.size, rough, false, false, images),
    }
}

fn rgb(r: f32, g: f32, b: f32) -> [f32; 4] {
    [r / 255.0, g / 255.0, b / 255.0, 1.0]
}
fn shade(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}
fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// Boards running along u.
fn wood(boards: i32, base: [f32; 4], dark: [f32; 4]) -> Canvas {
    Canvas::new(512, move |u, v| {
        let row = (v * boards as f32).floor() as i32;
        let fv = (v * boards as f32).fract();
        let offset = hash2(row, 7, 3);
        let uu = (u + offset).fract();
        let end = (uu * 512.0).min((1.0 - uu) * 512.0);
        let gap = smooth(0.0, 0.07, fv.min(1.0 - fv)) * smooth(0.3, 1.6, end);
        let warp = fbm(u, v, 3, 6, 3, 11 + row as u32) * 1.6;
        let grain = fbm(u, v + warp * 0.012, 4, 96, 4, 5 + row as u32);
        let ring = ((fv * 3.0 + warp * 2.2) * std::f32::consts::PI * 2.0).sin() * 0.5 + 0.5;
        let tint = 0.82 + hash2(row, 1, 9) * 0.34;
        let t = (smooth(0.35, 0.68, grain) * 0.8 + ring * 0.2).clamp(0.0, 1.0);
        let col = shade(mix(base, dark, t), tint * (0.28 + 0.72 * gap));
        (col, gap * 0.6 + grain * 0.12, 0.45 + grain * 0.2)
    })
}

/// Ashlar courses of honed travertine.
fn travertine() -> Canvas {
    Canvas::new(512, |u, v| {
        const COURSES: f32 = 8.0;
        let row = (v * COURSES).floor() as i32;
        let fv = (v * COURSES).fract();
        let count = 2 + (hash2(row, 2, 21) * 2.0) as i32;
        let uu = u + hash2(row, 5, 8);
        let col_i = (uu * count as f32).floor() as i32;
        let fu = (uu * count as f32).fract();
        let joint = smooth(0.0, 0.05, fv.min(1.0 - fv)) * smooth(0.0, 0.006 * count as f32, fu.min(1.0 - fu));
        let id = hash2(col_i.rem_euclid(count), row, 4);
        let vein = fbm(u, v + fbm(u, v, 4, 4, 3, 2) * 0.05, 3, 40, 4, 31);
        let pore = smooth(0.68, 0.76, fbm(u, v, 48, 140, 2, 77));
        let cloud = fbm(u, v, 6, 6, 4, 40 + (id * 50.0) as u32);
        let base = mix(rgb(214.0, 196.0, 168.0), rgb(176.0, 152.0, 122.0), smooth(0.38, 0.66, vein));
        let k = (0.86 + id * 0.24 + (cloud - 0.5) * 0.22) * (1.0 - pore * 0.28) * (0.55 + 0.45 * joint);
        // rough joints, so their edges do not glint under lamps at night
        (shade(base, k), joint * 0.8 - pore * 0.35 + cloud * 0.2, 0.66 + pore * 0.28 + (1.0 - joint) * 0.34)
    })
}

/// Large rectangular tiles with fine grout.
fn tiles(nx: i32, ny: i32, a: [f32; 4], b: [f32; 4], grout: f32, rough: f32, veins: f32) -> Canvas {
    Canvas::new(512, move |u, v| {
        let (ix, iy) = ((u * nx as f32).floor() as i32, (v * ny as f32).floor() as i32);
        let (fx, fy) = ((u * nx as f32).fract(), (v * ny as f32).fract());
        let edge = smooth(0.0, grout * nx as f32, fx.min(1.0 - fx)) * smooth(0.0, grout * ny as f32, fy.min(1.0 - fy));
        let id = hash2(ix, iy, 13);
        let cloud = fbm(u, v, 5, 5, 5, 3 + (id * 90.0) as u32);
        let speck = fbm(u, v, 128, 128, 2, 17);
        let warp = fbm(u, v, 3, 3, 5, 55);
        let vein = 1.0 - smooth(0.0, 0.035, (fbm(u + warp * 0.35, v - warp * 0.2, 3, 3, 5, 66) - 0.5).abs());
        let base = mix(a, b, smooth(0.35, 0.65, cloud));
        let base = mix(base, rgb(122.0, 118.0, 112.0), vein * veins * smooth(0.3, 0.7, fbm(u, v, 6, 6, 3, 8)));
        let k = (0.93 + id * 0.12 + (speck - 0.5) * 0.16) * (0.6 + 0.4 * edge);
        (shade(base, k), edge * 0.7 + speck * 0.12, rough + (1.0 - edge) * 0.3 + (cloud - 0.5) * 0.12)
    })
}

fn noisy(base: [f32; 4], other: [f32; 4], blot: i32, grain: f32, rough: f32, seed: u32) -> Canvas {
    Canvas::new(512, move |u, v| {
        let big = fbm(u, v, blot, blot, 5, seed);
        let fine = fbm(u, v, 128, 128, 2, seed + 9);
        let col = shade(mix(base, other, smooth(0.35, 0.68, big)), 1.0 + (fine - 0.5) * grain);
        (col, fine * 0.5 + big * 0.2, rough)
    })
}

fn lawn() -> Canvas {
    let size = 512;
    let mut c = Canvas::new(size, |u, v| {
        let big = fbm(u, v, 4, 4, 4, 90);
        (shade(mix(rgb(52.0, 82.0, 25.0), rgb(78.0, 108.0, 36.0), big), 0.85), 0.0, 0.92)
    });
    let mut rng = Rng::new(4);
    for _ in 0..26_000 {
        let (mut x, mut y) = (rng.next() * size as f32, rng.next() * size as f32);
        let a = rng.range(0.0, std::f32::consts::TAU);
        let tone = rng.next();
        let col = mix(rgb(56.0, 96.0, 26.0), rgb(128.0, 156.0, 62.0), tone * tone);
        for step in 0..9 {
            let i = (y as usize % size) * size + (x as usize % size);
            c.color[i] = shade(col, 0.75 + step as f32 * 0.045);
            c.height[i] = step as f32 * 0.08;
            x = (x + a.cos() + size as f32) % size as f32;
            y = (y + a.sin() + size as f32) % size as f32;
        }
    }
    c
}

fn gravel() -> Canvas {
    let size = 512;
    let mut c = Canvas::new(size, |u, v| (shade(rgb(120.0, 112.0, 100.0), 0.8 + fbm(u, v, 64, 64, 3, 6) * 0.4), 0.0, 0.95));
    let mut rng = Rng::new(12);
    for _ in 0..5200 {
        let (cx, cy, r) = (rng.next() * size as f32, rng.next() * size as f32, rng.range(2.5, 7.0));
        let tone = rng.range(0.6, 1.35);
        let col = if rng.next() < 0.3 { rgb(188.0, 176.0, 156.0) } else { rgb(142.0, 134.0, 122.0) };
        let ri = r as i32 + 1;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                let d = ((dx * dx + dy * dy) as f32).sqrt() / r;
                if d < 1.0 {
                    let i = ((cy as i32 + dy).rem_euclid(size as i32) as usize) * size + (cx as i32 + dx).rem_euclid(size as i32) as usize;
                    c.color[i] = shade(col, tone * (1.05 - d * 0.35));
                    c.height[i] = (1.0 - d * d).sqrt() * 1.4;
                }
            }
        }
    }
    c
}

fn mosaic() -> Canvas {
    Canvas::new(512, |u, v| {
        const N: f32 = 24.0;
        let (ix, iy) = ((u * N) as i32, (v * N) as i32);
        let (fx, fy) = ((u * N).fract(), (v * N).fract());
        let edge = smooth(0.02, 0.1, fx.min(1.0 - fx)) * smooth(0.02, 0.1, fy.min(1.0 - fy));
        let id = hash2(ix, iy, 2);
        let tile = mix(rgb(38.0, 128.0, 150.0), rgb(116.0, 196.0, 202.0), id * id);
        (mix(rgb(190.0, 205.0, 205.0), tile, edge), edge, 0.18 + (1.0 - edge) * 0.6)
    })
}

fn weave(base: [f32; 4]) -> Canvas {
    Canvas::new(256, move |u, v| {
        let t = ((u * 96.0 * std::f32::consts::TAU).sin() * (v * 96.0 * std::f32::consts::TAU).sin()) * 0.5 + 0.5;
        let n = fbm(u, v, 64, 64, 3, 70);
        (shade(base, 0.86 + t * 0.12 + (n - 0.5) * 0.3), t * 0.5 + n * 0.4, 0.95)
    })
}

fn rug() -> Canvas {
    Canvas::new(512, |u, v| {
        let border = (u.min(1.0 - u)).min(v.min(1.0 - v));
        let n = fbm(u, v, 96, 96, 3, 14);
        let wave = fbm(u, v, 5, 5, 4, 15);
        let mut col = mix(rgb(176.0, 164.0, 146.0), rgb(92.0, 86.0, 82.0), smooth(0.5, 0.62, wave));
        if border > 0.05 && border < 0.075 {
            col = rgb(70.0, 58.0, 46.0);
        }
        (shade(col, 0.85 + n * 0.3), n, 0.98)
    })
}

/// A spray of individual leaves with a transparent background.
fn leaf_cluster(seed: u64, base: [f32; 4], light: [f32; 4]) -> Vec<[f32; 4]> {
    let size = 256usize;
    let mut px = vec![[base[0] * 0.7, base[1] * 0.7, base[2] * 0.7, 0.0]; size * size];
    let mut rng = Rng::new(seed);
    for _ in 0..170 {
        let a = rng.range(0.0, std::f32::consts::TAU);
        let rad = rng.next().sqrt() * size as f32 * 0.4;
        let (cx, cy) = (size as f32 / 2.0 + a.cos() * rad, size as f32 / 2.0 + a.sin() * rad);
        let dir = a + rng.range(-1.1, 1.1);
        let (len, wid) = (rng.range(13.0, 22.0), rng.range(5.0, 8.5));
        let col = mix(base, light, rng.next());
        let (ca, sa) = (dir.cos(), dir.sin());
        let r = len as i32 + 1;
        for dy in -r..=r {
            for dx in -r..=r {
                let lx = (dx as f32 * ca + dy as f32 * sa) / len;
                let ly = (-(dx as f32) * sa + dy as f32 * ca) / wid;
                if lx.abs() < 1.0 && ly.abs() < (1.0 - lx * lx) {
                    let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                    if x >= 0 && y >= 0 && (x as usize) < size && (y as usize) < size {
                        let midrib = if ly.abs() < 0.09 { 1.22 } else { 1.0 };
                        let side = if ly > 0.0 { 1.08 } else { 0.9 };
                        let mut c = shade(col, midrib * side);
                        c[3] = 1.0;
                        px[y as usize * size + x as usize] = c;
                    }
                }
            }
        }
    }
    px
}

/// One palm frond: a stem along v with leaflets to either side.
fn frond() -> Vec<[f32; 4]> {
    let size = 512usize;
    let mut px = vec![[0.15, 0.25, 0.06, 0.0]; size * size];
    let mut rng = Rng::new(33);
    let mut put = |x: f32, y: f32, c: [f32; 4]| {
        if x >= 0.0 && y >= 0.0 && x < size as f32 && y < size as f32 {
            px[y as usize * size + x as usize] = c;
        }
    };
    for i in 0..58 {
        let t = i as f32 / 58.0;
        let y0 = 12.0 + t * 470.0;
        let len = 235.0 * (std::f32::consts::PI * (0.08 + t * 0.88)).sin().powf(0.6);
        for side in [-1.0f32, 1.0] {
            let col = mix(rgb(46.0, 82.0, 22.0), rgb(116.0, 140.0, 48.0), rng.next());
            let lift = rng.range(0.34, 0.52);
            let steps = len as i32 * 2;
            for s in 0..steps {
                let k = s as f32 / steps as f32;
                let x = 256.0 + side * k * len;
                let y = y0 + k * len * lift + k * k * 22.0;
                let w = 6.0 * (1.0 - k).powf(0.55) + 0.8;
                for o in -(w as i32)..=(w as i32) {
                    put(x, y + o as f32, shade(col, if o == 0 { 1.3 } else { 0.95 + 0.1 * (o as f32 / w) }));
                }
            }
        }
    }
    for y in 0..500 {
        for o in -3..=3 {
            put(256.0 + o as f32, y as f32, rgb(128.0, 118.0, 58.0));
        }
    }
    px
}

fn books() -> Canvas {
    Canvas::new(256, |u, v| {
        let i = (u * 32.0) as i32;
        let fu = (u * 32.0).fract();
        let palette = [rgb(150.0, 60.0, 44.0), rgb(52.0, 70.0, 96.0), rgb(206.0, 196.0, 176.0), rgb(60.0, 90.0, 70.0), rgb(40.0, 40.0, 44.0), rgb(176.0, 132.0, 70.0)];
        let col = palette[(hash2(i, 0, 5) * 6.0) as usize % 6];
        let top = 0.1 + hash2(i, 1, 6) * 0.3;
        let k = if v < top { 0.12 } else { 0.75 + 0.25 * smooth(0.0, 0.2, fu.min(1.0 - fu)) };
        (shade(col, k), 0.0, 0.8)
    })
}

impl Library {
    pub fn create(materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Library {
        let mut handles = Vec::new();
        let mut add = |m: Mat, tile: f32, mat: StandardMaterial, materials: &mut Assets<StandardMaterial>| {
            handles.push((m, materials.add(mat), tile));
        };
        let textured = |maps: Maps, metallic: f32, reflectance: f32| StandardMaterial {
            base_color_texture: Some(maps.color),
            normal_map_texture: Some(maps.normal),
            metallic_roughness_texture: Some(maps.rough),
            perceptual_roughness: 1.0,
            metallic,
            reflectance,
            ..default()
        };
        let flat = |r: f32, g: f32, b: f32, rough: f32, metallic: f32| StandardMaterial {
            base_color: Color::srgb_u8(r as u8, g as u8, b as u8),
            perceptual_roughness: rough,
            metallic,
            ..default()
        };

        let m = maps(noisy(rgb(236.0, 232.0, 224.0), rgb(224.0, 219.0, 210.0), 5, 0.09, 0.85, 1), 1.4, images);
        add(Mat::Plaster, 2.0, textured(m, 0.0, 0.3), materials);
        let m = maps(noisy(rgb(150.0, 147.0, 141.0), rgb(116.0, 114.0, 110.0), 4, 0.22, 0.75, 2), 1.6, images);
        add(Mat::Concrete, 2.5, textured(m, 0.0, 0.35), materials);
        let m = maps(wood(14, rgb(186.0, 126.0, 74.0), rgb(116.0, 70.0, 38.0)), 2.2, images);
        add(Mat::Wood, 2.0, textured(m, 0.0, 0.35), materials);
        let m = maps(wood(8, rgb(82.0, 56.0, 40.0), rgb(40.0, 27.0, 20.0)), 1.6, images);
        add(Mat::DarkWood, 2.0, textured(m, 0.0, 0.45), materials);
        let m = maps(travertine(), 1.5, images);
        add(Mat::Stone, 2.4, textured(m, 0.0, 0.3), materials);
        let m = maps(tiles(2, 4, rgb(188.0, 182.0, 171.0), rgb(166.0, 160.0, 150.0), 0.003, 0.62, 0.12), 2.0, images);
        add(Mat::Paving, 2.4, textured(m, 0.0, 0.4), materials);
        let m = maps(tiles(2, 2, rgb(232.0, 228.0, 220.0), rgb(208.0, 204.0, 197.0), 0.0012, 0.12, 0.85), 0.6, images);
        add(Mat::Marble, 2.4, textured(m, 0.0, 0.5), materials);
        let m = maps(lawn(), 1.2, images);
        add(Mat::Lawn, 3.5, textured(m, 0.0, 0.12), materials);
        let m = maps(gravel(), 2.0, images);
        add(Mat::Gravel, 1.6, textured(m, 0.0, 0.25), materials);
        let m = maps(mosaic(), 1.5, images);
        add(Mat::Mosaic, 1.2, textured(m, 0.0, 0.6), materials);
        add(Mat::Metal, 1.0, flat(34.0, 35.0, 37.0, 0.36, 0.85), materials);
        add(Mat::Chrome, 1.0, flat(214.0, 216.0, 220.0, 0.14, 1.0), materials);
        add(
            Mat::Glass,
            1.0,
            StandardMaterial {
                // premultiplied: a faint tint behind, full-strength reflections on top
                base_color: Color::linear_rgba(0.008, 0.016, 0.022, 0.3),
                perceptual_roughness: 0.035,
                reflectance: 1.0,
                alpha_mode: AlphaMode::Premultiplied,
                ..default()
            },
            materials,
        );
        let m = maps(weave(rgb(226.0, 217.0, 201.0)), 1.2, images);
        add(Mat::Fabric, 0.8, textured(m, 0.0, 0.2), materials);
        let m = maps(weave(rgb(70.0, 80.0, 86.0)), 1.2, images);
        add(Mat::FabricDark, 0.8, textured(m, 0.0, 0.2), materials);
        let m = maps(rug(), 0.8, images);
        add(Mat::Rug, 4.0, textured(m, 0.0, 0.1), materials);

        let foliage = |tex: Handle<Image>| StandardMaterial {
            base_color_texture: Some(tex),
            perceptual_roughness: 0.75,
            reflectance: 0.2,
            alpha_mode: AlphaMode::Mask(0.45),
            cull_mode: None,
            ..default()
        };
        let t = image_with_mips(256, leaf_cluster(8, rgb(54.0, 92.0, 30.0), rgb(128.0, 158.0, 62.0)), true, true, images);
        add(Mat::Leaves, 1.0, foliage(t), materials);
        let t = image_with_mips(256, leaf_cluster(19, rgb(26.0, 58.0, 28.0), rgb(66.0, 104.0, 46.0)), true, true, images);
        add(Mat::DarkLeaves, 1.0, foliage(t), materials);
        let t = image_with_mips(512, frond(), true, true, images);
        add(Mat::Frond, 1.0, foliage(t), materials);
        add(Mat::Blade, 1.0, StandardMaterial { cull_mode: None::<Face>, ..flat(255.0, 255.0, 255.0, 0.8, 0.0) }, materials);
        let m = maps(noisy(rgb(124.0, 100.0, 76.0), rgb(78.0, 62.0, 48.0), 12, 0.5, 0.95, 40), 4.0, images);
        add(Mat::Bark, 0.7, textured(m, 0.0, 0.2), materials);
        let m = maps(noisy(rgb(138.0, 132.0, 122.0), rgb(94.0, 90.0, 84.0), 5, 0.35, 0.85, 50), 4.0, images);
        add(Mat::Rock, 1.2, textured(m, 0.0, 0.3), materials);
        add(Mat::Screen, 1.0, flat(8.0, 10.0, 14.0, 0.1, 0.3), materials);
        let m = maps(books(), 0.0, images);
        add(Mat::Books, 1.0, textured(m, 0.0, 0.2), materials);

        // Emissive values are filled in by the lighting system for each time of day.
        for glow in [Mat::Led, Mat::CeilingGlow, Mat::Lamp, Mat::PoolLamp, Mat::Flame] {
            add(glow, 1.0, flat(230.0, 220.0, 205.0, 0.5, 0.0), materials);
        }
        Library { handles }
    }
}
