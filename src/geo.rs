//! Mesh building: rounded boxes, tubes and foliage cards, merged by material, with baked ambient occlusion.

use crate::noise::hash2;
use crate::textures::{Library, Mat};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Things at or below ground level are not drawn by the pool's mirror camera.
pub const GROUND_LAYER: usize = 1;

pub const POOL_MIN: Vec2 = Vec2::new(-10.0, 4.6);
pub const POOL_MAX: Vec2 = Vec2::new(4.0, 9.4);

#[derive(Default)]
struct Bucket {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    tan: Vec<[f32; 4]>,
    col: Vec<[f32; 4]>,
    bake: Vec<bool>,
    idx: Vec<u32>,
}

pub struct Builder {
    buckets: HashMap<(Mat, bool), Bucket>,
    occluders: Vec<(Vec3, Vec3)>,
    tiles: Vec<(Mat, f32)>,
    xf: Transform,
    pub ground: bool,
    pub solid: bool,
    pub tint: Vec3,
}

impl Builder {
    pub fn new(tiles: Vec<(Mat, f32)>) -> Self {
        Builder { buckets: HashMap::new(), occluders: Vec::new(), tiles, xf: Transform::IDENTITY, ground: false, solid: true, tint: Vec3::ONE }
    }

    fn tile(&self, mat: Mat) -> f32 {
        self.tiles.iter().find(|t| t.0 == mat).map(|t| t.1).unwrap_or(1.0)
    }

    /// Run `f` with everything it builds moved to `at` and turned by `yaw` radians.
    pub fn at(&mut self, at: Vec3, yaw: f32, f: impl FnOnce(&mut Builder)) {
        let old = self.xf;
        self.xf = old.mul_transform(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)));
        f(self);
        self.xf = old;
    }

    /// Like `at`, but with any rotation (for tilted panels and lounger backs).
    pub fn at_tilted(&mut self, at: Vec3, rotation: Quat, f: impl FnOnce(&mut Builder)) {
        let old = self.xf;
        self.xf = old.mul_transform(Transform::from_translation(at).with_rotation(rotation));
        f(self);
        self.xf = old;
    }

    /// A flat, upward-facing grid at height `y`, used for lawns.
    pub fn ground_plane(&mut self, mat: Mat, x: [f32; 2], z: [f32; 2], y: f32, cell: f32) {
        let tile = self.tile(mat);
        let nx = ((x[1] - x[0]) / cell).ceil().max(1.0) as usize;
        let nz = ((z[1] - z[0]) / cell).ceil().max(1.0) as usize;
        let mut ids = Vec::with_capacity((nx + 1) * (nz + 1));
        for j in 0..=nz {
            for i in 0..=nx {
                let p = Vec3::new(x[0] + (x[1] - x[0]) * i as f32 / nx as f32, y, z[0] + (z[1] - z[0]) * j as f32 / nz as f32);
                // broad patches of lighter and darker growth
                let k = 0.86 + 0.28 * crate::noise::fbm((p.x + 200.0) / 400.0, (p.z + 200.0) / 400.0, 48, 48, 3, 61);
                ids.push(self.vertex(mat, p, Vec3::Y, p.xz() / tile, Vec4::new(1.0, 0.0, 0.0, -1.0), self.tint * k, true));
            }
        }
        let row = nx + 1;
        for j in 0..nz {
            for i in 0..nx {
                let a = ids[j * row + i];
                let b = ids[j * row + i + 1];
                let c = ids[(j + 1) * row + i];
                let d = ids[(j + 1) * row + i + 1];
                self.index(mat, [a, c, b]);
                self.index(mat, [b, c, d]);
            }
        }
    }

    fn vertex(&mut self, mat: Mat, p: Vec3, n: Vec3, uv: Vec2, tangent: Vec4, color: Vec3, bake: bool) -> u32 {
        let p = self.xf.transform_point(p);
        let n = self.xf.rotation * n;
        let t = self.xf.rotation * tangent.truncate();
        let b = self.buckets.entry((mat, self.ground)).or_default();
        b.pos.push(p.to_array());
        b.nor.push(n.to_array());
        b.uv.push(uv.to_array());
        b.tan.push([t.x, t.y, t.z, tangent.w]);
        b.col.push([color.x, color.y, color.z, 1.0]);
        b.bake.push(bake);
        (b.pos.len() - 1) as u32
    }

    fn index(&mut self, mat: Mat, tri: [u32; 3]) {
        self.buckets.entry((mat, self.ground)).or_default().idx.extend_from_slice(&tri);
    }

    pub fn occlude(&mut self, min: Vec3, max: Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for i in 0..8 {
            let c = Vec3::new(if i & 1 == 0 { min.x } else { max.x }, if i & 2 == 0 { min.y } else { max.y }, if i & 4 == 0 { min.z } else { max.z });
            let w = self.xf.transform_point(c);
            lo = lo.min(w);
            hi = hi.max(w);
        }
        self.occluders.push((lo, hi));
    }

    /// A box with edges rounded by radius `r`, subdivided finely enough to hold baked shading.
    pub fn rbox(&mut self, mat: Mat, min: Vec3, max: Vec3, r: f32) {
        let c = (min + max) * 0.5;
        let h = (max - min) * 0.5;
        let r = r.min(h.min_element() * 0.98).max(0.0);
        let cell = if h.max_element() > 20.0 { 2.0 } else { 0.42 };
        if self.solid && h.max_element() > 0.12 {
            self.occlude(min, max);
        }
        let coords = |half: f32| {
            let inner = half - r;
            let steps = ((2.0 * inner / cell).ceil() as usize).clamp(1, 90);
            let mut v = Vec::with_capacity(steps + 5);
            if r > 0.0 {
                v.push(-half);
                if r > 0.045 {
                    v.push(-half + r * 0.45);
                }
            }
            for i in 0..=steps {
                v.push(-inner + 2.0 * inner * i as f32 / steps as f32);
            }
            if r > 0.0 {
                if r > 0.045 {
                    v.push(half - r * 0.45);
                }
                v.push(half);
            }
            v
        };
        let tile = self.tile(mat);
        // (normal, direction of texture u, direction of texture v)
        let faces = [
            (Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y),
            (Vec3::Y, Vec3::X, Vec3::Z),
            (Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z),
            (Vec3::Z, Vec3::X, Vec3::NEG_Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::NEG_Y),
        ];
        for (n, t, b) in faces {
            if n == Vec3::NEG_Y && min.y <= 0.001 && self.xf.translation.y.abs() < 0.001 {
                continue;
            }
            let (hn, ht, hb) = (h.dot(n.abs()), h.dot(t.abs()), h.dot(b.abs()));
            let (us, vs) = (coords(ht), coords(hb));
            let w = n.cross(t).dot(b).signum();
            let mut ids = Vec::with_capacity(us.len() * vs.len());
            for &v in &vs {
                for &u in &us {
                    let local = n * hn + t * u + b * v;
                    let inner = local.clamp(-(h - Vec3::splat(r)), h - Vec3::splat(r));
                    let d = local - inner;
                    let normal = if r > 0.0 { d.normalize_or(n) } else { n };
                    let p = if r > 0.0 { inner + normal * r } else { local };
                    let world = c + local;
                    let uv = Vec2::new(world.dot(t), world.dot(b)) / tile;
                    ids.push(self.vertex(mat, c + p, normal, uv, t.extend(w), self.tint, true));
                }
            }
            let flip = t.cross(b).dot(n) < 0.0;
            let nu = us.len();
            for j in 0..vs.len() - 1 {
                for i in 0..nu - 1 {
                    let (a, bb, cc, d) = (ids[j * nu + i], ids[j * nu + i + 1], ids[(j + 1) * nu + i], ids[(j + 1) * nu + i + 1]);
                    if flip {
                        self.index(mat, [a, cc, bb]);
                        self.index(mat, [bb, cc, d]);
                    } else {
                        self.index(mat, [a, bb, cc]);
                        self.index(mat, [bb, d, cc]);
                    }
                }
            }
        }
    }

    /// Box from coordinate ranges with a small architectural edge radius.
    pub fn block(&mut self, mat: Mat, x: [f32; 2], y: [f32; 2], z: [f32; 2]) {
        self.rbox(mat, Vec3::new(x[0], y[0], z[0]), Vec3::new(x[1], y[1], z[1]), 0.012);
    }

    /// A single rectangle, centred at `c`, spanned by half-vectors `right` and `up`.
    pub fn quad(&mut self, mat: Mat, c: Vec3, right: Vec3, up: Vec3) {
        let n = right.cross(up).normalize();
        let tile = self.tile(mat);
        let t = right.normalize();
        let w = n.cross(t).dot(-up).signum();
        let mut ids = [0u32; 4];
        for (k, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            let p = c + right * sx + up * sy;
            let uv = Vec2::new(p.dot(t), -p.dot(up.normalize())) / tile;
            ids[k] = self.vertex(mat, p, n, uv, t.extend(w), self.tint, false);
        }
        self.index(mat, [ids[0], ids[1], ids[2]]);
        self.index(mat, [ids[0], ids[2], ids[3]]);
    }

    /// Tapered cylinder between two points.
    pub fn tube(&mut self, mat: Mat, p0: Vec3, p1: Vec3, r0: f32, r1: f32, seg: usize) {
        let axis = (p1 - p0).normalize();
        let side = axis.any_orthonormal_vector();
        let other = axis.cross(side);
        let tile = self.tile(mat);
        let len = (p1 - p0).length();
        let mut ids = Vec::new();
        for (end, (p, r)) in [(p0, r0), (p1, r1)].into_iter().enumerate() {
            for i in 0..=seg {
                let a = i as f32 / seg as f32 * TAU;
                let n = side * a.cos() + other * a.sin();
                let t = -side * a.sin() + other * a.cos();
                let uv = Vec2::new(a * r0.max(r1) / tile, end as f32 * len / tile);
                ids.push(self.vertex(mat, p + n * r, n, uv, t.extend(1.0), self.tint, true));
            }
        }
        let row = seg + 1;
        for i in 0..seg {
            self.index(mat, [ids[i], ids[i + 1], ids[row + i]]);
            self.index(mat, [ids[i + 1], ids[row + i + 1], ids[row + i]]);
        }
        for (p, r, n) in [(p0, r0, -axis), (p1, r1, axis)] {
            if r < 0.001 {
                continue;
            }
            let centre = self.vertex(mat, p, n, Vec2::ZERO, side.extend(1.0), self.tint, true);
            let ring: Vec<u32> = (0..=seg)
                .map(|i| {
                    let a = i as f32 / seg as f32 * TAU;
                    let o = (side * a.cos() + other * a.sin()) * r;
                    self.vertex(mat, p + o, n, o.xz() / tile, side.extend(1.0), self.tint, true)
                })
                .collect();
            for i in 0..seg {
                if n == axis {
                    self.index(mat, [centre, ring[i], ring[i + 1]]);
                } else {
                    self.index(mat, [centre, ring[i + 1], ring[i]]);
                }
            }
        }
    }

    /// Lumpy ellipsoid, used for stones, flames and lamp globes.
    pub fn blob(&mut self, mat: Mat, c: Vec3, radius: Vec3, lump: f32, seg: usize) {
        let rows = seg * 2 / 3;
        let tile = self.tile(mat);
        let mut ids = Vec::new();
        for j in 0..=rows {
            let phi = j as f32 / rows as f32 * PI;
            for i in 0..=seg {
                let th = i as f32 / seg as f32 * TAU;
                let d = Vec3::new(phi.sin() * th.cos(), phi.cos(), -phi.sin() * th.sin());
                let k = 1.0 + lump * (hash2((i % seg) as i32 + (c.x * 31.0) as i32, j as i32 + (c.z * 57.0) as i32, 5) - 0.5) * if j == 0 || j == rows { 0.0 } else { 1.0 };
                let p = c + d * radius * k;
                let n = (d / radius).normalize();
                let t = Vec3::new(-th.sin(), 0.0, -th.cos());
                let uv = Vec2::new(th * radius.x, phi * radius.y) / tile;
                ids.push(self.vertex(mat, p, n, uv, t.extend(1.0), self.tint, true));
            }
        }
        let row = seg + 1;
        for j in 0..rows {
            for i in 0..seg {
                let a = ids[j * row + i];
                let b = ids[j * row + i + 1];
                let cc = ids[(j + 1) * row + i];
                let d = ids[(j + 1) * row + i + 1];
                self.index(mat, [a, cc, b]);
                self.index(mat, [b, cc, d]);
            }
        }
    }

    /// A textured leaf card. `normal` is shared by all four corners so a canopy shades like a soft volume.
    pub fn card(&mut self, mat: Mat, c: Vec3, right: Vec3, up: Vec3, normal: Vec3, color: Vec3) {
        let mut ids = [0u32; 4];
        for (k, (sx, sy)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            let uv = Vec2::new((sx + 1.0) * 0.5, (1.0 - sy) * 0.5);
            ids[k] = self.vertex(mat, c + right * sx + up * sy, normal, uv, right.normalize().extend(1.0), color, false);
        }
        self.index(mat, [ids[0], ids[1], ids[2]]);
        self.index(mat, [ids[0], ids[2], ids[3]]);
    }

    /// A strip through `spine` points, `widths` wide, textured along its length (palm fronds, grass blades).
    pub fn ribbon(&mut self, mat: Mat, spine: &[Vec3], side: Vec3, widths: &[f32], normal: Vec3, colors: [Vec3; 2]) {
        let n = spine.len();
        let mut ids = Vec::with_capacity(n * 2);
        for i in 0..n {
            let k = i as f32 / (n - 1) as f32;
            let col = colors[0].lerp(colors[1], k);
            for (s, u) in [(-1.0, 0.0), (1.0, 1.0)] {
                ids.push(self.vertex(mat, spine[i] + side * s * widths[i], normal, Vec2::new(u, k), side.extend(1.0), col, false));
            }
        }
        for i in 0..n - 1 {
            let a = i * 2;
            self.index(mat, [ids[a], ids[a + 1], ids[a + 2]]);
            self.index(mat, [ids[a + 1], ids[a + 3], ids[a + 2]]);
        }
    }

    /// Darken vertices that have geometry close in front of them, which grounds objects and deepens corners.
    pub fn bake_ambient_occlusion(&mut self) {
        const REACH: f32 = 1.7;
        const RAYS: usize = 28;
        const CELL: f32 = 2.0;
        let cell_of = |v: f32| (v / CELL).floor() as i32;
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, (lo, hi)) in self.occluders.iter().enumerate() {
            for x in cell_of(lo.x - REACH).max(-20)..=cell_of(hi.x + REACH).min(20) {
                for z in cell_of(lo.z - REACH).max(-20)..=cell_of(hi.z + REACH).min(20) {
                    grid.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
        // cosine-weighted directions around +Z
        let rays: Vec<Vec3> = (0..RAYS)
            .map(|i| {
                let u = (i as f32 + 0.5) / RAYS as f32;
                let r = u.sqrt();
                let a = i as f32 * 2.399963;
                Vec3::new(r * a.cos(), r * a.sin(), (1.0 - u).sqrt())
            })
            .collect();
        let empty = Vec::new();
        let mut near: Vec<(Vec3, Vec3)> = Vec::new();
        for bucket in self.buckets.values_mut() {
            for v in 0..bucket.pos.len() {
                if !bucket.bake[v] {
                    continue;
                }
                let n = Vec3::from(bucket.nor[v]);
                let p = Vec3::from(bucket.pos[v]) + n * 0.02;
                near.clear();
                for &i in grid.get(&(cell_of(p.x), cell_of(p.z))).unwrap_or(&empty) {
                    let (lo, hi) = self.occluders[i as usize];
                    let gap = (lo - p).max(p - hi).max(Vec3::ZERO);
                    let inside = p.cmpge(lo).all() && p.cmple(hi).all();
                    if gap.length_squared() < REACH * REACH && !inside {
                        near.push((lo, hi));
                    }
                }
                let t = n.any_orthonormal_vector();
                let b = n.cross(t);
                let in_pool = p.x > POOL_MIN.x && p.x < POOL_MAX.x && p.z > POOL_MIN.y && p.z < POOL_MAX.y;
                let mut blocked = 0.0;
                for r in &rays {
                    let d = t * r.x + b * r.y + n * r.z;
                    let inv = d.recip();
                    let mut best = REACH;
                    if d.y < -0.01 && p.y > 0.0 && !in_pool {
                        best = best.min(-p.y / d.y);
                    }
                    for &(lo, hi) in &near {
                        let t0 = (lo - p) * inv;
                        let t1 = (hi - p) * inv;
                        let enter = t0.min(t1).max_element();
                        let exit = t0.max(t1).min_element();
                        if enter > 0.0 && enter <= exit && enter < best {
                            best = enter;
                        }
                    }
                    blocked += 1.0 - (best / REACH).sqrt();
                }
                let ao = (1.0 - 1.35 * blocked / RAYS as f32).clamp(0.28, 1.0);
                for c in 0..3 {
                    bucket.col[v][c] *= ao;
                }
            }
        }
    }

    pub fn spawn(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, library: &Library) {
        for ((mat, ground), b) in self.buckets {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, b.pos);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, b.nor);
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, b.uv);
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, b.tan);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, b.col);
            mesh.insert_indices(Indices::U32(b.idx));
            let layer = if ground { RenderLayers::layer(GROUND_LAYER) } else { RenderLayers::layer(0) };
            let mut e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(library.handle(mat)), layer));
            match mat {
                Mat::Glass => {
                    e.insert(NotShadowCaster);
                }
                Mat::Led | Mat::CeilingGlow | Mat::Lamp | Mat::PoolLamp | Mat::Flame => {
                    e.insert((NotShadowCaster, NotShadowReceiver));
                }
                _ => {}
            }
        }
    }
}
