//! Mesh builder and a handful of flat-shaded primitives.
//!
//! Faces are stored with hard edges (a fresh normal per triangle) so the
//! low-poly shapes read clearly under a single sun.

use glam::Vec3;

/// Position, normal, sRGB color, specular strength, diffuse wrap, material id.
pub const VERTEX_FLOATS: usize = 12;

#[derive(Clone, Debug)]
pub struct MeshData {
    /// Interleaved position (xyz), normal (xyz), sRGB color (rgb), specular, wrap.
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct MeshBuilder {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
    /// Specular strength copied into vertices pushed after this is set.
    pub specular: f32,
    /// Diffuse wrap copied into vertices pushed after this is set.
    pub wrap: f32,
    /// 0 is ordinary paint. 1 marks coach window glass.
    pub material: f32,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            specular: 0.0,
            wrap: 0.0,
            material: 0.0,
        }
    }

    pub fn finish(self) -> MeshData {
        MeshData {
            vertices: self.vertices,
            indices: self.indices,
        }
    }

    pub fn push(&mut self, position: Vec3, normal: Vec3, color: [f32; 3]) -> u32 {
        self.push_shaded(position, normal, color, self.specular, self.wrap)
    }

    fn push_shaded(
        &mut self,
        position: Vec3,
        normal: Vec3,
        color: [f32; 3],
        specular: f32,
        wrap: f32,
    ) -> u32 {
        let index = (self.vertices.len() / VERTEX_FLOATS) as u32;
        self.vertices.extend_from_slice(&[
            position.x,
            position.y,
            position.z,
            normal.x,
            normal.y,
            normal.z,
            color[0],
            color[1],
            color[2],
            specular,
            wrap,
            self.material,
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

    /// Box whose edges follow three axes. `size` is the full edge length on each.
    pub fn add_oriented_box(
        &mut self,
        center: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        axis_z: Vec3,
        size: Vec3,
        color: [f32; 3],
    ) {
        let ax = axis_x.normalize() * size.x * 0.5;
        let ay = axis_y.normalize() * size.y * 0.5;
        let az = axis_z.normalize() * size.z * 0.5;
        let p = |sx: f32, sy: f32, sz: f32| center + ax * sx + ay * sy + az * sz;
        let c000 = p(-1.0, -1.0, -1.0);
        let c100 = p(1.0, -1.0, -1.0);
        let c110 = p(1.0, 1.0, -1.0);
        let c010 = p(-1.0, 1.0, -1.0);
        let c001 = p(-1.0, -1.0, 1.0);
        let c101 = p(1.0, -1.0, 1.0);
        let c111 = p(1.0, 1.0, 1.0);
        let c011 = p(-1.0, 1.0, 1.0);
        self.add_quad(c001, c101, c111, c011, color, center);
        self.add_quad(c100, c000, c010, c110, color, center);
        self.add_quad(c010, c011, c111, c110, color, center);
        self.add_quad(c000, c100, c101, c001, color, center);
        self.add_quad(c100, c110, c111, c101, color, center);
        self.add_quad(c001, c011, c010, c000, color, center);
    }

    /// Surface of revolution about Y. `t = 0` is `bottom`, `t = 1` is the top.
    /// Radius and colour are sampled along that span so a skirt can flare and
    /// change shade without a stack of creased cones.
    pub fn add_lathe_y(
        &mut self,
        bottom: Vec3,
        height: f32,
        bands: u32,
        sides: u32,
        radius_at: impl Fn(f32) -> f32,
        color_at: impl Fn(f32) -> [f32; 3],
    ) {
        let bands = bands.max(1);
        let sides = sides.max(3);
        let mut rings: Vec<Vec<u32>> = Vec::with_capacity(bands as usize + 1);
        for b in 0..=bands {
            let t = b as f32 / bands as f32;
            let y = bottom.y + height * t;
            let radius = radius_at(t).max(1e-4);
            let t0 = (t - 0.5 / bands as f32).clamp(0.0, 1.0);
            let t1 = (t + 0.5 / bands as f32).clamp(0.0, 1.0);
            let dy = height * (t1 - t0);
            let slope = if dy.abs() < 1e-5 {
                0.0
            } else {
                -(radius_at(t1) - radius_at(t0)) / dy
            };
            let color = color_at(t);
            let mut ring = Vec::with_capacity(sides as usize);
            for s in 0..sides {
                let theta = s as f32 / sides as f32 * std::f32::consts::TAU;
                let radial = Vec3::new(theta.cos(), 0.0, theta.sin());
                let normal = Vec3::new(radial.x, slope, radial.z).normalize();
                ring.push(self.push(
                    Vec3::new(bottom.x + radial.x * radius, y, bottom.z + radial.z * radius),
                    normal,
                    color,
                ));
            }
            rings.push(ring);
        }
        let mid = bottom + Vec3::Y * (height * 0.5);
        let n = sides as usize;
        for band in 0..bands as usize {
            for j in 0..n {
                let j1 = (j + 1) % n;
                let a = rings[band][j];
                let b = rings[band][j1];
                let c = rings[band + 1][j];
                let d = rings[band + 1][j1];
                self.add_indexed_tri(a, b, d, mid);
                self.add_indexed_tri(a, d, c, mid);
            }
        }
        let bottom_c = self.push(bottom, -Vec3::Y, color_at(0.0));
        let top = bottom + Vec3::Y * height;
        let top_c = self.push(top, Vec3::Y, color_at(1.0));
        let last = rings.len() - 1;
        for j in 0..n {
            let j1 = (j + 1) % n;
            self.add_indexed_tri(bottom_c, rings[0][j1], rings[0][j], mid);
            self.add_indexed_tri(top_c, rings[last][j], rings[last][j1], mid);
        }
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

    /// Smooth ellipsoid clipped to a flat base, for a cumulus lump.
    /// Vertices below `base_y` sit on that plane and point downward.
    pub fn add_cumulus_lump(
        &mut self,
        center: Vec3,
        radii: Vec3,
        base_y: f32,
        color: [f32; 3],
    ) {
        let stacks = 10u32;
        let slices = 22u32;
        let place = |dir: Vec3| -> (Vec3, Vec3) {
            let mut position =
                center + Vec3::new(dir.x * radii.x, dir.y * radii.y, dir.z * radii.z);
            let mut normal = Vec3::new(dir.x / radii.x, dir.y / radii.y, dir.z / radii.z);
            if position.y < base_y {
                position.y = base_y;
                normal = Vec3::new(normal.x * 0.25, -1.0, normal.z * 0.25);
            }
            (position, normal.normalize())
        };
        let (np, nn) = place(Vec3::Y);
        let (sp, sn) = place(-Vec3::Y);
        let north = self.push(np, nn, color);
        let south = self.push(sp, sn, color);
        let mut rings: Vec<Vec<u32>> = Vec::with_capacity(stacks as usize - 1);
        for i in 1..stacks {
            let phi = i as f32 / stacks as f32 * std::f32::consts::PI;
            let mut ring = Vec::with_capacity(slices as usize);
            for j in 0..slices {
                let theta = j as f32 / slices as f32 * std::f32::consts::TAU;
                let dir = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                let (position, normal) = place(dir);
                ring.push(self.push(position, normal, color));
            }
            rings.push(ring);
        }
        let n = slices as usize;
        for j in 0..n {
            let j1 = (j + 1) % n;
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

    /// Truncated cone. Side normals are shared around each ring.
    pub fn add_smooth_frustum(
        &mut self,
        bottom: Vec3,
        top: Vec3,
        radius_bottom: f32,
        radius_top: f32,
        sides: u32,
        color: [f32; 3],
    ) {
        let axis = top - bottom;
        let height = axis.length();
        if height < 1e-5 || radius_bottom <= 0.0 || radius_top <= 0.0 {
            return;
        }
        let dir = axis / height;
        let helper = if dir.y.abs() > 0.85 { Vec3::X } else { Vec3::Y };
        let tangent = dir.cross(helper).normalize();
        let bitangent = dir.cross(tangent).normalize();
        let sides = sides.max(3);
        let slope = radius_bottom - radius_top;
        let mut bot = Vec::with_capacity(sides as usize);
        let mut crown = Vec::with_capacity(sides as usize);
        for i in 0..sides {
            let theta = i as f32 / sides as f32 * std::f32::consts::TAU;
            let radial = tangent * theta.cos() + bitangent * theta.sin();
            let normal = (radial * height + dir * slope).normalize();
            bot.push(self.push(bottom + radial * radius_bottom, normal, color));
            crown.push(self.push(top + radial * radius_top, normal, color));
        }
        let mid = (bottom + top) * 0.5;
        for i in 0..sides as usize {
            let j = (i + 1) % sides as usize;
            self.add_indexed_tri(bot[i], bot[j], crown[j], mid);
            self.add_indexed_tri(bot[i], crown[j], crown[i], mid);
        }
        let bc = self.push(bottom, -dir, color);
        let tc = self.push(top, dir, color);
        for i in 0..sides as usize {
            let j = (i + 1) % sides as usize;
            self.add_indexed_tri(bc, bot[j], bot[i], mid);
            self.add_indexed_tri(tc, crown[i], crown[j], mid);
        }
    }

    /// Capsule from `start` to `end`, including the rounded caps. `start` and
    /// `end` are the centres of the hemispheres.
    pub fn add_smooth_capsule(&mut self, start: Vec3, end: Vec3, radius: f32, color: [f32; 3]) {
        let axis = end - start;
        let span = axis.length();
        if span < 1e-4 || radius <= 1e-4 {
            return;
        }
        let dir = axis / span;
        let helper = if dir.y.abs() > 0.85 { Vec3::X } else { Vec3::Y };
        let u = dir.cross(helper).normalize();
        let v = dir.cross(u).normalize();
        let sides = 10u32;
        let hemi = 3i32;
        let mut rings: Vec<Vec<u32>> = Vec::new();
        for i in 1..=hemi {
            let phi = std::f32::consts::PI
                - (i as f32 / hemi as f32) * std::f32::consts::FRAC_PI_2;
            rings.push(self.capsule_ring(start, dir, u, v, radius, phi, sides, color));
        }
        for i in 0..hemi {
            let phi = std::f32::consts::FRAC_PI_2
                - (i as f32 / hemi as f32) * std::f32::consts::FRAC_PI_2;
            rings.push(self.capsule_ring(end, dir, u, v, radius, phi, sides, color));
        }
        let interior = (start + end) * 0.5;
        let start_tip = self.push(start - dir * radius, -dir, color);
        let end_tip = self.push(end + dir * radius, dir, color);
        let n = sides as usize;
        let last_i = rings.len() - 1;
        for j in 0..n {
            let j1 = (j + 1) % n;
            let a = rings[0][j];
            let b = rings[0][j1];
            let c = rings[last_i][j];
            let d = rings[last_i][j1];
            self.add_indexed_tri(start_tip, a, b, interior);
            self.add_indexed_tri(end_tip, d, c, interior);
        }
        for band in 0..rings.len() - 1 {
            for j in 0..n {
                let j1 = (j + 1) % n;
                let a = rings[band][j];
                let b = rings[band][j1];
                let c = rings[band + 1][j];
                let d = rings[band + 1][j1];
                self.add_indexed_tri(a, b, d, interior);
                self.add_indexed_tri(a, d, c, interior);
            }
        }
    }

    fn capsule_ring(
        &mut self,
        center: Vec3,
        dir: Vec3,
        u: Vec3,
        v: Vec3,
        radius: f32,
        phi: f32,
        sides: u32,
        color: [f32; 3],
    ) -> Vec<u32> {
        let along = phi.cos() * radius;
        let radial = phi.sin() * radius;
        let mut ring = Vec::with_capacity(sides as usize);
        for i in 0..sides {
            let theta = i as f32 / sides as f32 * std::f32::consts::TAU;
            let side = u * theta.cos() + v * theta.sin();
            let normal = (dir * phi.cos() + side * phi.sin()).normalize();
            ring.push(self.push(center + dir * along + side * radial, normal, color));
        }
        ring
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

    /// A leafy crown: the same shared-vertex ellipsoid, pulled a little out of
    /// round, with soft normals and a darker underside.
    pub fn add_foliage_ellipsoid(&mut self, center: Vec3, radii: Vec3, color: [f32; 3]) {
        let stacks = 10u32;
        let slices = 16u32;
        let north_dir = Vec3::Y;
        let south_dir = -Vec3::Y;
        let north = self.push_shaded(
            center + Vec3::Y * radii.y * (1.0 + 0.04 * foliage_noise(0.0, 1.0, 0.0)),
            (Vec3::Y + foliage_jitter(north_dir) * 0.2).normalize(),
            foliage_color(color, north_dir),
            0.0,
            FOLIAGE_WRAP,
        );
        let south = self.push_shaded(
            center - Vec3::Y * radii.y * (1.0 + 0.04 * foliage_noise(0.0, -1.0, 0.0)),
            (-Vec3::Y + foliage_jitter(south_dir) * 0.2).normalize(),
            foliage_color(color, south_dir),
            0.0,
            FOLIAGE_WRAP,
        );
        let mut rings: Vec<Vec<u32>> = Vec::with_capacity(stacks as usize - 1);
        for i in 1..stacks {
            let phi = i as f32 / stacks as f32 * std::f32::consts::PI;
            let mut ring = Vec::with_capacity(slices as usize);
            for j in 0..slices {
                let theta = j as f32 / slices as f32 * std::f32::consts::TAU;
                let dir = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
                let lump = 1.0 + 0.055 * foliage_noise(dir.x, dir.y, dir.z);
                let local = Vec3::new(dir.x * radii.x, dir.y * radii.y, dir.z * radii.z);
                let base = Vec3::new(dir.x / radii.x, dir.y / radii.y, dir.z / radii.z).normalize();
                let normal = (base + foliage_jitter(dir) * 0.28).normalize();
                ring.push(self.push_shaded(
                    center + local * lump,
                    normal,
                    foliage_color(color, dir),
                    0.0,
                    FOLIAGE_WRAP,
                ));
            }
            rings.push(ring);
        }
        let n = slices as usize;
        for j in 0..n {
            let j1 = (j + 1) % n;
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

    /// One lump of a broadleaf crown. Vertices are nudged by a seeded noise so the
/// outline is irregular. The normal is mostly the blob's own, bent a little
/// toward the crown so neighbouring lumps light as one mass.
pub fn add_crown_blob(
    &mut self,
    center: Vec3,
    radii: Vec3,
    crown: Vec3,
    crown_radius: f32,
    color: [f32; 3],
    seed: f32,
    ground_y: f32,
    top_y: f32,
    phase: f32,
    lod: bool,
) {
    let stacks = if lod { 3 } else { 5 };
    let slices = if lod { 5 } else { 8 };
    let amp = if lod { 0.10 } else { 0.18 };
    let span = (top_y - ground_y).max(0.4);
    let push_vert = |mesh: &mut Self, dir: Vec3| {
        let nse = foliage_noise(dir.x + seed, dir.y * 1.3, dir.z - seed);
        let lump = 1.0 + amp * nse;
        let local = Vec3::new(dir.x * radii.x, dir.y * radii.y, dir.z * radii.z) * lump;
        let position = center + local;
        let blob_n = Vec3::new(dir.x / radii.x, dir.y / radii.y, dir.z / radii.z).normalize();
        let crown_n = (position - crown).normalize_or_zero();
        let normal = (blob_n * 0.42 + crown_n * 0.58).normalize();
        let radial = ((position - crown).length() / crown_radius.max(0.25)).clamp(0.0, 1.15);
        let under = (1.0 - dir.y).clamp(0.0, 2.0) * 0.5;
        let ao = (0.40 + 0.62 * radial) * (1.0 - 0.34 * under);
        let tint = scale_color(color, ao.clamp(0.32, 1.18));
        let height = ((position.y - ground_y) / span).clamp(0.0, 1.0);
        // Specular holds the wind weight, wrap holds the per-tree phase.
        // The shader treats material 5 as foliage and ignores those as gloss.
        let saved_mat = mesh.material;
        let saved_spec = mesh.specular;
        let saved_wrap = mesh.wrap;
        mesh.material = 5.0;
        mesh.specular = height;
        mesh.wrap = phase;
        let index = mesh.push(position, normal, tint);
        mesh.material = saved_mat;
        mesh.specular = saved_spec;
        mesh.wrap = saved_wrap;
        index
    };
    let north = push_vert(self, Vec3::Y);
    let south = push_vert(self, -Vec3::Y);
    let mut rings: Vec<Vec<u32>> = Vec::new();
    for i in 1..stacks {
        let phi = i as f32 / stacks as f32 * std::f32::consts::PI;
        let mut ring = Vec::new();
        for j in 0..slices {
            let theta = j as f32 / slices as f32 * std::f32::consts::TAU;
            let dir = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            ring.push(push_vert(self, dir));
        }
        rings.push(ring);
    }
    let n = slices as usize;
    for j in 0..n {
        let j1 = (j + 1) % n;
        self.add_indexed_tri(north, rings[0][j1], rings[0][j], center);
        if rings.len() > 0 {
            let last = rings.len() - 1;
            self.add_indexed_tri(south, rings[last][j], rings[last][j1], center);
        }
    }
    for band in 0..rings.len().saturating_sub(1) {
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

/// A conifer tier. The silhouette wobbles, and the lower edge is darker.
    pub fn add_foliage_cone(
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
            let lump = 1.0 + 0.06 * foliage_noise(theta.cos(), 0.15, theta.sin());
            let position = base + radial * radius * lump + dir * (height * 0.04 * lump);
            let normal = (radial * height - dir * radius
                + foliage_jitter(radial + dir * 0.2) * (radius * 0.35))
                .normalize();
            ring.push(self.push_shaded(
                position,
                normal,
                foliage_color(color, radial * 0.85 - dir * 0.35),
                0.0,
                FOLIAGE_WRAP,
            ));
        }
        let interior = base + dir * (height * 0.3);
        for i in 0..sides as usize {
            let j = (i + 1) % sides as usize;
            let slant = self.normal_of(ring[i]) + self.normal_of(ring[j]);
            let apex_index = self.push_shaded(
                apex + tangent * (radius * 0.03 * foliage_noise(0.2, 1.0, i as f32)),
                slant.normalize(),
                foliage_color(color, dir),
                0.0,
                FOLIAGE_WRAP,
            );
            self.add_indexed_tri(ring[i], ring[j], apex_index, interior);
        }
    }

    fn normal_of(&self, index: u32) -> Vec3 {
        let o = index as usize * VERTEX_FLOATS;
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
        let o = index as usize * VERTEX_FLOATS;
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

const FOLIAGE_WRAP: f32 = 0.42;

fn foliage_noise(x: f32, y: f32, z: f32) -> f32 {
    let ix = (x * 19.0).round() as i32;
    let iy = (y * 19.0).round() as i32;
    let iz = (z * 19.0).round() as i32;
    let mut n = ix
        .wrapping_mul(374761393)
        .wrapping_add(iy.wrapping_mul(668265263))
        .wrapping_add(iz.wrapping_mul(1_440_671_489));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n & 0x00ff_ffff) as f32 / 16_777_215.0 * 2.0 - 1.0
}

fn foliage_jitter(dir: Vec3) -> Vec3 {
    Vec3::new(
        foliage_noise(dir.y, dir.z, dir.x),
        foliage_noise(dir.z, dir.x, dir.y),
        foliage_noise(dir.x + 1.7, dir.y, dir.z),
    )
}

/// Lighter on the crown, darker underneath and toward the trunk.
fn foliage_color(color: [f32; 3], dir: Vec3) -> [f32; 3] {
    let n = dir.normalize_or_zero();
    let top = n.y * 0.5 + 0.5;
    let rim = n.x.hypot(n.z).clamp(0.0, 1.0);
    let shade = 0.55 + 0.22 * rim + 0.38 * top;
    scale_color(color, shade)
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
                let o = index as usize * VERTEX_FLOATS;
                Vec3::new(mesh.vertices[o], mesh.vertices[o + 1], mesh.vertices[o + 2])
            };
            let stored = {
                let o = tri[0] as usize * VERTEX_FLOATS;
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
            let o = tri[0] as usize * VERTEX_FLOATS;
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
        for chunk in mesh.vertices.chunks(VERTEX_FLOATS) {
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
        mesh.add_foliage_ellipsoid(center, Vec3::new(1.2, 0.8, 1.0), [0.2, 0.6, 0.3]);
        mesh.add_foliage_cone(
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(-2.0, 2.2, 0.0),
            1.0,
            12,
            [0.2, 0.5, 0.25],
        );
        let mesh = mesh.finish();
        let vertex_count = mesh.vertices.len() / VERTEX_FLOATS;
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
                let o = *index as usize * VERTEX_FLOATS;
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
        let mut colors = Vec::new();
        let mut displaced = false;
        for index in 0..vertex_count {
            let o = index * VERTEX_FLOATS;
            assert!(mesh.vertices[o + 9] == 0.0, "leaves are not shiny");
            assert!(mesh.vertices[o + 10] > 0.2, "leaves wrap the diffuse");
            colors.push((
                mesh.vertices[o + 6],
                mesh.vertices[o + 7],
                mesh.vertices[o + 8],
            ));
            let position = Vec3::new(mesh.vertices[o], mesh.vertices[o + 1], mesh.vertices[o + 2]);
            if index < vertex_count / 2 {
                let radial = position - center;
                let on_shell = Vec3::new(radial.x / 1.2, radial.y / 0.8, radial.z / 1.0).length();
                if (on_shell - 1.0).abs() > 0.02 {
                    displaced = true;
                }
            }
        }
        let darkest = colors.iter().map(|c| c.1).fold(f32::MAX, f32::min);
        let lightest = colors.iter().map(|c| c.1).fold(0.0_f32, f32::max);
        assert!(
            lightest > darkest + 0.05,
            "foliage should be lighter on top than underneath"
        );
        assert!(displaced, "the crown should not be a perfect ellipsoid");
    }
}
