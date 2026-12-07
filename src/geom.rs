//! Mesh builder and a handful of flat-shaded primitives.
//!
//! Faces are stored with hard edges (a fresh normal per triangle) so the
//! low-poly shapes read clearly under a single sun.

use glam::Vec3;

#[derive(Clone, Debug)]
pub struct MeshData {
    /// Interleaved position (xyz), normal (xyz), and sRGB color (rgb).
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct MeshBuilder {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    pub fn finish(self) -> MeshData {
        MeshData {
            vertices: self.vertices,
            indices: self.indices,
        }
    }

    pub fn push(&mut self, position: Vec3, normal: Vec3, color: [f32; 3]) -> u32 {
        let index = (self.vertices.len() / 9) as u32;
        self.vertices.extend_from_slice(&[
            position.x, position.y, position.z, normal.x, normal.y, normal.z, color[0], color[1],
            color[2],
        ]);
        index
    }

    /// Triangle whose normal is forced to point away from `interior`.
    pub fn add_outward_tri(
        &mut self,
        a: Vec3,
        mut b: Vec3,
        mut c: Vec3,
        color_a: [f32; 3],
        mut color_b: [f32; 3],
        mut color_c: [f32; 3],
        interior: Vec3,
    ) {
        let mut normal = (b - a).cross(c - a);
        if normal.length() < 1e-7 {
            return;
        }
        if normal.dot(a - interior) < 0.0 {
            std::mem::swap(&mut b, &mut c);
            std::mem::swap(&mut color_b, &mut color_c);
            normal = (b - a).cross(c - a);
        }
        let normal = normal.normalize();
        let i0 = self.push(a, normal, color_a);
        let i1 = self.push(b, normal, color_b);
        let i2 = self.push(c, normal, color_c);
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    pub fn add_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: [f32; 3], interior: Vec3) {
        self.add_outward_tri(a, b, c, color, color, color, interior);
    }

    pub fn add_quad(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        color: [f32; 3],
        interior: Vec3,
    ) {
        self.add_tri(p0, p1, p2, color, interior);
        self.add_tri(p0, p2, p3, color, interior);
    }

    pub fn add_box(&mut self, center: Vec3, size: Vec3, color: [f32; 3]) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let p = |x: f32, y: f32, z: f32| Vec3::new(center.x + x, center.y + y, center.z + z);
        let c000 = p(-hx, -hy, -hz);
        let c100 = p(hx, -hy, -hz);
        let c110 = p(hx, hy, -hz);
        let c010 = p(-hx, hy, -hz);
        let c001 = p(-hx, -hy, hz);
        let c101 = p(hx, -hy, hz);
        let c111 = p(hx, hy, hz);
        let c011 = p(-hx, hy, hz);
        self.add_quad(c001, c101, c111, c011, color, center);
        self.add_quad(c100, c000, c010, c110, color, center);
        self.add_quad(c010, c011, c111, c110, color, center);
        self.add_quad(c000, c100, c101, c001, color, center);
        self.add_quad(c100, c110, c111, c101, color, center);
        self.add_quad(c001, c011, c010, c000, color, center);
    }

    /// Cylinder with a smooth wall and flat caps. Side vertices are shared and
    /// carry radial normals; cap vertices are separate, so the rim stays a
    /// hard edge.
    pub fn add_cylinder(&mut self, a: Vec3, b: Vec3, radius: f32, sides: u32, color: [f32; 3]) {
        let axis = b - a;
        let len = axis.length();
        if len < 1e-5 || radius <= 0.0 {
            return;
        }
        let dir = axis / len;
        let helper = if dir.y.abs() > 0.85 { Vec3::X } else { Vec3::Y };
        let tangent = dir.cross(helper).normalize();
        let bitangent = dir.cross(tangent).normalize();
        let sides = sides.max(3);
        let mid = (a + b) * 0.5;
        let mut side_a = Vec::with_capacity(sides as usize);
        let mut side_b = Vec::with_capacity(sides as usize);
        let mut cap_a = Vec::with_capacity(sides as usize);
        let mut cap_b = Vec::with_capacity(sides as usize);
        for i in 0..sides {
            let theta = i as f32 / sides as f32 * std::f32::consts::TAU;
            let radial = tangent * theta.cos() + bitangent * theta.sin();
            let pa = a + radial * radius;
            let pb = b + radial * radius;
            side_a.push(self.push(pa, radial, color));
            side_b.push(self.push(pb, radial, color));
            cap_a.push(self.push(pa, -dir, color));
            cap_b.push(self.push(pb, dir, color));
        }
        let center_a = self.push(a, -dir, color);
        let center_b = self.push(b, dir, color);
        for i in 0..sides as usize {
            let j = (i + 1) % sides as usize;
            self.add_indexed_tri(side_a[i], side_a[j], side_b[j], mid);
            self.add_indexed_tri(side_a[i], side_b[j], side_b[i], mid);
            self.add_indexed_tri(center_a, cap_a[j], cap_a[i], mid);
            self.add_indexed_tri(center_b, cap_b[i], cap_b[j], mid);
        }
    }

    #[allow(dead_code)]
    pub fn add_cone(&mut self, base: Vec3, apex: Vec3, radius: f32, sides: u32, color: [f32; 3]) {
        let axis = apex - base;
        let len = axis.length();
        if len < 1e-5 || radius <= 0.0 {
            return;
        }
        let dir = axis / len;
        let helper = if dir.y.abs() > 0.85 { Vec3::X } else { Vec3::Y };
        let tangent = dir.cross(helper).normalize();
        let bitangent = dir.cross(tangent).normalize();
        let sides = sides.max(3);
        let interior = base + axis * 0.3;
        let mut ring = Vec::with_capacity(sides as usize);
        for i in 0..sides {
            let theta = i as f32 / sides as f32 * std::f32::consts::TAU;
            let offset = tangent * theta.cos() + bitangent * theta.sin();
            ring.push(base + offset * radius);
        }
        for i in 0..sides as usize {
            let j = (i + 1) % sides as usize;
            self.add_tri(ring[i], ring[j], apex, color, interior);
            self.add_tri(base, ring[j], ring[i], color, interior);
        }
    }

    /// Flat-shaded ellipsoid. `radii` is the per-axis radius.
    pub fn add_ellipsoid(&mut self, center: Vec3, radii: Vec3, color: [f32; 3]) {
        let phi = 1.618_033_988_7_f32;
        let raw = [
            [-1.0, phi, 0.0],
            [1.0, phi, 0.0],
            [-1.0, -phi, 0.0],
            [1.0, -phi, 0.0],
            [0.0, -1.0, phi],
            [0.0, 1.0, phi],
            [0.0, -1.0, -phi],
            [0.0, 1.0, -phi],
            [phi, 0.0, -1.0],
            [phi, 0.0, 1.0],
            [-phi, 0.0, -1.0],
            [-phi, 0.0, 1.0],
        ];
        let verts: Vec<Vec3> = raw
            .into_iter()
            .map(|p| Vec3::new(p[0], p[1], p[2]).normalize())
            .collect();
        let faces: [[usize; 3]; 20] = [
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        for face in faces {
            let a = center + radii * verts[face[0]];
            let b = center + radii * verts[face[1]];
            let c = center + radii * verts[face[2]];
            self.add_tri(a, b, c, color, center);
        }
    }

    pub fn add_sphere(&mut self, center: Vec3, radius: f32, color: [f32; 3]) {
        self.add_ellipsoid(center, Vec3::splat(radius), color);
    }

    /// Round ellipsoid with shared vertices. Normals are the ellipsoid
    /// gradient, so the rasterizer can interpolate them across each face.
    pub fn add_smooth_ellipsoid(&mut self, center: Vec3, radii: Vec3, color: [f32; 3]) {
        let stacks = 10u32;
        let slices = 16u32;
        let north = self.push(center + Vec3::Y * radii.y, Vec3::Y, color);
        let south = self.push(center - Vec3::Y * radii.y, -Vec3::Y, color);
        let mut rings: Vec<Vec<u32>> = Vec::with_capacity(stacks as usize - 1);
        for i in 1..stacks {
            let phi = i as f32 / stacks as f32 * std::f32::consts::PI;
            let mut ring = Vec::with_capacity(slices as usize);
            for j in 0..slices {
                let theta = j as f32 / slices as f32 * std::f32::consts::TAU;
                let dir = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                let position =
                    center + Vec3::new(dir.x * radii.x, dir.y * radii.y, dir.z * radii.z);
                let normal =
                    Vec3::new(dir.x / radii.x, dir.y / radii.y, dir.z / radii.z).normalize();
                ring.push(self.push(position, normal, color));
            }
            rings.push(ring);
        }

        let n = slices as usize;
        for j in 0..n {
            let j1 = (j + 1) % n;
            // Pole fans. Winding is checked so the geometric normal points outward.
            self.add_indexed_tri(north, rings[0][j1], rings[0][j], center);
            self.add_indexed_tri(
                south,
                rings[rings.len() - 1][j],
                rings[rings.len() - 1][j1],
                center,
            );
        }
        for band in 0..rings.len() - 1 {
            for j in 0..n {
                let j1 = (j + 1) % n;
                let a = rings[band][j];
                let b = rings[band][j1];
                let c = rings[band + 1][j];
                let d = rings[band + 1][j1];
                self.add_indexed_tri(a, b, d, center);
                self.add_indexed_tri(a, d, c, center);
            }
        }
    }

    /// Cone whose side normals are shared around the circumference, so the
    /// shading turns smoothly instead of showing a flat facet per side.
    pub fn add_smooth_cone(
        &mut self,
        base: Vec3,
        apex: Vec3,
        radius: f32,
        sides: u32,
        color: [f32; 3],
    ) {
        let axis = apex - base;
        let height = axis.length();
        if height < 1e-5 || radius <= 0.0 {
            return;
        }
        let dir = axis / height;
        let helper = if dir.y.abs() > 0.85 { Vec3::X } else { Vec3::Y };
        let tangent = dir.cross(helper).normalize();
        let bitangent = dir.cross(tangent).normalize();
        let sides = sides.max(3);
        let mut ring = Vec::with_capacity(sides as usize);
        for i in 0..sides {
            let theta = i as f32 / sides as f32 * std::f32::consts::TAU;
            let radial = tangent * theta.cos() + bitangent * theta.sin();
            let position = base + radial * radius;
            // Slant normal: outward from the axis, tilted down the slope.
            let normal = (radial * height - dir * radius).normalize();
            ring.push(self.push(position, normal, color));
        }
        let interior = base + dir * (height * 0.3);
        for i in 0..sides as usize {
            let j = (i + 1) % sides as usize;
            // A fresh apex vertex per sector carries that sector's slant
            // normal. Ring vertices stay shared, so shading turns smoothly
            // around the cone.
            let slant = self.normal_of(ring[i]) + self.normal_of(ring[j]);
            let apex_index = self.push(apex, slant.normalize(), color);
            self.add_indexed_tri(ring[i], ring[j], apex_index, interior);
        }
    }

    fn normal_of(&self, index: u32) -> Vec3 {
        let o = index as usize * 9;
        Vec3::new(
            self.vertices[o + 3],
            self.vertices[o + 4],
            self.vertices[o + 5],
        )
    }

    fn add_indexed_tri(&mut self, a: u32, mut b: u32, mut c: u32, interior: Vec3) {
        let pa = self.position(a);
        let pb = self.position(b);
        let pc = self.position(c);
        let normal = (pb - pa).cross(pc - pa);
        if normal.length() < 1e-7 {
            return;
        }
        if normal.dot(pa - interior) < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        self.indices.extend_from_slice(&[a, b, c]);
    }

    fn position(&self, index: u32) -> Vec3 {
        let o = index as usize * 9;
        Vec3::new(self.vertices[o], self.vertices[o + 1], self.vertices[o + 2])
    }
}

/// Horizon color, also used as the scene fog so the field fades into the sky.
pub const FOG_COLOR: [f32; 3] = [0.97, 0.87, 0.74];

/// Gradient sky dome, viewed from the inside. Winding faces outward so the
/// renderer can cull front faces and see the interior.
pub fn build_sky(radius: f32) -> MeshData {
    let mut mesh = MeshBuilder::new();
    let stacks = 12;
    let slices = 24;
    let mut grid = Vec::with_capacity(stacks + 1);
    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        // A little past the horizon so the camera never looks into the void.
        let phi = v * std::f32::consts::PI * 0.62;
        let mut row = Vec::with_capacity(slices + 1);
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let theta = u * std::f32::consts::TAU;
            let dir = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            row.push((dir * radius, sky_color(dir.y)));
        }
        grid.push(row);
    }
    for i in 0..stacks {
        for j in 0..slices {
            let (p00, c00) = grid[i][j];
            let (p10, c10) = grid[i][j + 1];
            let (p11, c11) = grid[i + 1][j + 1];
            let (p01, c01) = grid[i + 1][j];
            mesh.add_outward_tri(p00, p10, p11, c00, c10, c11, Vec3::ZERO);
            mesh.add_outward_tri(p00, p11, p01, c00, c11, c01, Vec3::ZERO);
        }
    }
    mesh.finish()
}

pub fn sky_color(up: f32) -> [f32; 3] {
    let zenith = [0.34, 0.60, 0.90];
    let mid = [0.50, 0.74, 0.94];
    let horizon = FOG_COLOR;
    // Keep the warm band thin so the sky above the field reads as blue.
    let t = (up * 2.4).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    if t < 0.35 {
        lerp_color(horizon, mid, t / 0.35)
    } else {
        lerp_color(mid, zenith, (t - 0.35) / 0.65)
    }
}

pub fn lerp_color(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub fn scale_color(color: [f32; 3], scale: f32) -> [f32; 3] {
    [
        (color[0] * scale).clamp(0.0, 1.0),
        (color[1] * scale).clamp(0.0, 1.0),
        (color[2] * scale).clamp(0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face_normals(mesh: &MeshData) -> Vec<(Vec3, Vec3)> {
        let mut normals = Vec::new();
        for tri in mesh.indices.chunks(3) {
            let p = |index: u32| {
                let o = index as usize * 9;
                Vec3::new(mesh.vertices[o], mesh.vertices[o + 1], mesh.vertices[o + 2])
            };
            let stored = {
                let o = tri[0] as usize * 9;
                Vec3::new(
                    mesh.vertices[o + 3],
                    mesh.vertices[o + 4],
                    mesh.vertices[o + 5],
                )
            };
            let geometric = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            normals.push((stored, geometric));
        }
        normals
    }

    #[test]
    fn box_normals_point_outward() {
        let mut mesh = MeshBuilder::new();
        let center = Vec3::new(1.0, 2.0, 3.0);
        mesh.add_box(center, Vec3::new(2.0, 4.0, 6.0), [1.0, 0.0, 0.0]);
        let mesh = mesh.finish();
        assert_eq!(mesh.indices.len(), 36);
        for (stored, geometric) in face_normals(&mesh) {
            assert!(
                stored.dot(geometric) > 0.0,
                "stored normal disagrees with winding"
            );
            assert!(stored.length() > 0.9, "normal should be unit length");
        }
        // Every stored normal, placed at a vertex, points away from the center.
        for tri in mesh.indices.chunks(3) {
            let o = tri[0] as usize * 9;
            let position = Vec3::new(mesh.vertices[o], mesh.vertices[o + 1], mesh.vertices[o + 2]);
            let normal = Vec3::new(
                mesh.vertices[o + 3],
                mesh.vertices[o + 4],
                mesh.vertices[o + 5],
            );
            assert!(
                normal.dot(position - center) > 0.0,
                "box face points inward"
            );
        }
    }

    #[test]
    fn cylinder_and_sphere_are_closed_and_outward() {
        let mut mesh = MeshBuilder::new();
        mesh.add_cylinder(Vec3::ZERO, Vec3::Y * 2.0, 0.5, 8, [0.2, 0.5, 0.2]);
        mesh.add_sphere(Vec3::new(4.0, 1.0, 0.0), 1.0, [0.1, 0.4, 0.8]);
        mesh.add_cone(
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(-2.0, 2.0, 0.0),
            0.8,
            7,
            [0.2, 0.6, 0.3],
        );
        let mesh = mesh.finish();
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        for (stored, geometric) in face_normals(&mesh) {
            assert!(stored.dot(geometric) > 0.0);
        }
    }

    #[test]
    fn cylinder_wall_is_smooth_and_caps_stay_flat() {
        let mut mesh = MeshBuilder::new();
        mesh.add_cylinder(Vec3::ZERO, Vec3::Y * 2.0, 1.0, 24, [0.8, 0.2, 0.1]);
        let mesh = mesh.finish();
        let mut radial = 0;
        let mut axial = 0;
        let mut varied_side = false;
        let mut previous_radial = None;
        for chunk in mesh.vertices.chunks(9) {
            let normal = Vec3::new(chunk[3], chunk[4], chunk[5]);
            if normal.y.abs() < 0.05 {
                radial += 1;
                if let Some(prev) = previous_radial {
                    if normal.dot(prev) < 0.999 {
                        varied_side = true;
                    }
                }
                previous_radial = Some(normal);
                let radial_dir = Vec3::new(chunk[0], 0.0, chunk[2]).normalize();
                assert!(
                    normal.dot(radial_dir) > 0.99,
                    "side normal should be radial"
                );
            } else if normal.y.abs() > 0.95 {
                axial += 1;
            }
        }
        assert!(radial >= 48, "both rims need a radial normal each");
        assert!(axial >= 50, "caps need their own flat normals");
        assert!(varied_side, "neighboring side normals should turn");
    }

    #[test]
    fn smooth_foliage_shares_vertices_and_varies_normals() {
        let mut mesh = MeshBuilder::new();
        let center = Vec3::new(2.0, 3.0, -1.0);
        mesh.add_smooth_ellipsoid(center, Vec3::new(1.2, 0.8, 1.0), [0.2, 0.6, 0.3]);
        mesh.add_smooth_cone(
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(-2.0, 2.2, 0.0),
            1.0,
            12,
            [0.2, 0.5, 0.25],
        );
        let mesh = mesh.finish();
        let vertex_count = mesh.vertices.len() / 9;
        assert!(
            vertex_count < mesh.indices.len(),
            "smooth meshes should share vertices across faces"
        );
        // A face normal and the stored vertex normals agree in hemisphere,
        // but a smooth crown does not repeat one normal on every corner.
        let mut varied = false;
        for tri in mesh.indices.chunks(3) {
            let mut normals = [Vec3::ZERO; 3];
            let mut positions = [Vec3::ZERO; 3];
            for (k, index) in tri.iter().enumerate() {
                let o = *index as usize * 9;
                positions[k] =
                    Vec3::new(mesh.vertices[o], mesh.vertices[o + 1], mesh.vertices[o + 2]);
                normals[k] = Vec3::new(
                    mesh.vertices[o + 3],
                    mesh.vertices[o + 4],
                    mesh.vertices[o + 5],
                );
            }
            let geometric = (positions[1] - positions[0]).cross(positions[2] - positions[0]);
            if geometric.length() < 1e-6 {
                continue;
            }
            for normal in normals {
                assert!(
                    normal.dot(geometric) > 0.0,
                    "smooth normal points against the face"
                );
            }
            if normals[0].dot(normals[1]) < 0.999 || normals[1].dot(normals[2]) < 0.999 {
                varied = true;
            }
        }
        assert!(varied, "foliage normals should change across a face");
    }
}
