//! Countryside layout: rolling ground, trees, a station, two tracks, and trains.

use glam::Vec3;

use crate::geom::{scale_color, MeshBuilder, MeshData};

pub use crate::geom::FOG_COLOR;

pub const TRACK_Z: [f32; 2] = [3.35, -3.35];
pub const HALF_GAUGE: f32 = 0.56;
const RAIL_TOP: f32 = 0.30;
const TRACK_MIN: f32 = -140.0;
const TRACK_MAX: f32 = 140.0;

/// Trains wrap inside this span, which sits inside the track mesh so a
/// consist never reaches the end of the rails. The wrap itself happens out
/// in the fog.
pub const LOOP_SPAN: f32 = 240.0;

#[derive(Clone, Copy)]
pub struct WheelSpec {
    pub local: Vec3,
    pub radius: f32,
}

pub struct TrainAsset {
    pub mesh: MeshData,
    pub wheels: Vec<WheelSpec>,
    pub chimney: Vec3,
}

pub struct World {
    pub ground: MeshData,
    pub props: MeshData,
    pub cloud: MeshData,
    pub wheel: MeshData,
    pub puff: MeshData,
    pub trains: [TrainAsset; 2],
}

pub fn build_world() -> World {
    let mut ground = MeshBuilder::new();
    add_ground(&mut ground);
    let mut props = MeshBuilder::new();
    add_tracks(&mut props);
    add_trees_and_flowers(&mut props);
    add_station(&mut props);
    add_signals(&mut props);

    let wheel = build_wheel();
    let mut puff = MeshBuilder::new();
    puff.add_sphere(Vec3::ZERO, 1.0, [0.78, 0.80, 0.82]);
    let mut cloud = MeshBuilder::new();
    let white = [0.98, 0.98, 0.99];
    let shade = [0.90, 0.93, 0.96];
    cloud.add_ellipsoid(Vec3::ZERO, Vec3::new(1.7, 0.62, 1.05), white);
    cloud.add_ellipsoid(
        Vec3::new(1.25, 0.12, 0.15),
        Vec3::new(1.05, 0.55, 0.85),
        shade,
    );
    cloud.add_ellipsoid(
        Vec3::new(-1.2, 0.05, -0.1),
        Vec3::new(0.95, 0.5, 0.8),
        white,
    );
    cloud.add_ellipsoid(
        Vec3::new(0.15, 0.32, -0.25),
        Vec3::new(0.75, 0.42, 0.65),
        shade,
    );

    let trains = [
        build_train(TrainPalette {
            boiler: [0.76, 0.22, 0.20],
            cabin: [0.82, 0.28, 0.22],
            roof: [0.45, 0.16, 0.14],
            car: [0.95, 0.92, 0.84],
            car_roof: [0.55, 0.24, 0.20],
            accent: [0.93, 0.78, 0.28],
        }),
        build_train(TrainPalette {
            boiler: [0.22, 0.38, 0.58],
            cabin: [0.18, 0.32, 0.50],
            roof: [0.12, 0.20, 0.32],
            car: [0.90, 0.78, 0.52],
            car_roof: [0.24, 0.36, 0.48],
            accent: [0.93, 0.93, 0.90],
        }),
    ];

    World {
        ground: ground.finish(),
        props: props.finish(),
        cloud: cloud.finish(),
        wheel: wheel.finish(),
        puff: puff.finish(),
        trains,
    }
}

pub fn terrain_height(x: f32, z: f32) -> f32 {
    let hills = (x * 0.035).sin() * 0.65
        + (z * 0.048).cos() * 0.42
        + (x * 0.013 + z * 0.02).sin() * 0.32
        + (x * 0.07).sin() * (z * 0.06).cos() * 0.16;
    // Keep a level corridor so the rails sit on the ground.
    let corridor = smoothstep(6.2, 13.0, z.abs());
    hills * corridor
}

fn terrain_normal(x: f32, z: f32) -> Vec3 {
    let e = 0.6;
    let left = terrain_height(x - e, z);
    let right = terrain_height(x + e, z);
    let down = terrain_height(x, z - e);
    let up = terrain_height(x, z + e);
    Vec3::new(left - right, 2.0 * e, down - up).normalize()
}

fn add_ground(mesh: &mut MeshBuilder) {
    let quads: i32 = 104;
    let step = 3.0;
    let extent = quads as f32 * step * 0.5;
    let count = (quads + 1) as usize;
    let mut ids = vec![0u32; count * count];
    for iz in 0..=quads {
        for ix in 0..=quads {
            let x = -extent + ix as f32 * step;
            let z = -extent + iz as f32 * step;
            let y = terrain_height(x, z);
            let color = ground_color(x, z, y);
            let id = mesh.push(Vec3::new(x, y, z), terrain_normal(x, z), color);
            ids[iz as usize * count + ix as usize] = id;
        }
    }
    for iz in 0..quads {
        for ix in 0..quads {
            let i00 = ids[iz as usize * count + ix as usize];
            let i10 = ids[iz as usize * count + ix as usize + 1];
            let i01 = ids[(iz as usize + 1) * count + ix as usize];
            let i11 = ids[(iz as usize + 1) * count + ix as usize + 1];
            // cross(+Z, +X) points up, so these triangles face the sky.
            mesh.indices
                .extend_from_slice(&[i00, i01, i10, i10, i01, i11]);
        }
    }
}

fn ground_color(x: f32, z: f32, height: f32) -> [f32; 3] {
    let n = hash2(x, z);
    let lush = [0.34, 0.62, 0.22];
    let mid = [0.46, 0.70, 0.28];
    let dry = [0.64, 0.68, 0.30];
    let mut color = if n < 0.55 {
        lerp(lush, mid, n / 0.55)
    } else {
        lerp(mid, dry, (n - 0.55) / 0.45)
    };
    let hill = (height * 0.45).clamp(0.0, 1.0);
    color = lerp(color, dry, hill * 0.35);
    let dist = (x * x + z * z).sqrt();
    let fade = smoothstep(90.0, 150.0, dist);
    lerp(color, [0.58, 0.66, 0.42], fade * 0.3)
}

fn add_tracks(mesh: &mut MeshBuilder) {
    let ballast = [0.62, 0.58, 0.52];
    let sleeper = [0.45, 0.32, 0.22];
    let rail = [0.32, 0.33, 0.36];
    let mid_x = (TRACK_MIN + TRACK_MAX) * 0.5;
    let length = TRACK_MAX - TRACK_MIN;
    for &z in &TRACK_Z {
        mesh.add_box(
            Vec3::new(mid_x, 0.07, z),
            Vec3::new(length, 0.14, 2.35),
            ballast,
        );
        let mut x = TRACK_MIN + 0.4;
        while x < TRACK_MAX {
            mesh.add_box(Vec3::new(x, 0.18, z), Vec3::new(0.18, 0.08, 1.85), sleeper);
            x += 0.78;
        }
        for side in [-1.0_f32, 1.0] {
            mesh.add_box(
                Vec3::new(mid_x, 0.25, z + side * HALF_GAUGE),
                Vec3::new(length, 0.10, 0.08),
                rail,
            );
        }
    }
}

fn add_trees_and_flowers(mesh: &mut MeshBuilder) {
    let mut rng = Rng(0x51_7A_00);
    let mut spots = Vec::new();
    let mut attempts = 0;
    while spots.len() < 34 && attempts < 900 {
        attempts += 1;
        let x = rng.range(-46.0, 46.0);
        let z = rng.range(-46.0, 46.0);
        if z.abs() < 7.4 {
            continue;
        }
        if spots
            .iter()
            .any(|&(px, pz): &(f32, f32)| (x - px).hypot(z - pz) < 4.4)
        {
            continue;
        }
        spots.push((x, z));
        add_tree(mesh, &mut rng, x, z);
    }

    for _ in 0..26 {
        let x = rng.range(-40.0, 40.0);
        let z = rng.range(-40.0, 40.0);
        if z.abs() < 6.6 || z.abs() > 16.0 {
            continue;
        }
        add_bush(mesh, &mut rng, x, z);
    }

    for _ in 0..90 {
        let x = rng.range(-38.0, 38.0);
        let z = rng.range(-38.0, 38.0);
        if on_track_bed(z) {
            continue;
        }
        add_flower(mesh, &mut rng, x, z);
    }

    for _ in 0..12 {
        let x = rng.range(-34.0, 34.0);
        let z = rng.range(-34.0, 34.0);
        if z.abs() < 7.2 {
            continue;
        }
        let y = terrain_height(x, z);
        mesh.add_ellipsoid(
            Vec3::new(x, y + 0.06, z),
            Vec3::new(
                rng.range(0.16, 0.42),
                rng.range(0.08, 0.18),
                rng.range(0.14, 0.32),
            ),
            scale_color([0.58, 0.56, 0.53], rng.range(0.85, 1.08)),
        );
    }
}

fn on_track_bed(z: f32) -> bool {
    TRACK_Z.iter().any(|&tz| (z - tz).abs() < 1.45)
}

fn add_tree(mesh: &mut MeshBuilder, rng: &mut Rng, x: f32, z: f32) {
    let ground = terrain_height(x, z);
    let trunk = [0.46, 0.31, 0.20];
    let height = rng.range(1.1, 1.8);
    let radius = rng.range(0.09, 0.14);
    mesh.add_cylinder(
        Vec3::new(x, ground - 0.12, z),
        Vec3::new(x, ground + height, z),
        radius,
        6,
        trunk,
    );
    if rng.f32() < 0.46 {
        let foliage = scale_color([0.28, 0.48, 0.30], rng.range(0.85, 1.15));
        let mut y = ground + height * 0.55;
        let mut rad = rng.range(1.05, 1.45);
        for layer in 0..3 {
            let color = scale_color(foliage, 1.0 - layer as f32 * 0.08);
            mesh.add_smooth_cone(
                Vec3::new(x, y, z),
                Vec3::new(x, y + rad * 1.15, z),
                rad,
                14,
                color,
            );
            y += rad * 0.62;
            rad *= 0.68;
        }
    } else {
        let foliage = scale_color([0.36, 0.62, 0.28], rng.range(0.82, 1.12));
        let crown = ground + height + 0.15;
        mesh.add_smooth_ellipsoid(
            Vec3::new(x, crown + 0.55, z),
            Vec3::new(
                rng.range(0.75, 1.05),
                rng.range(0.6, 0.85),
                rng.range(0.7, 1.0),
            ),
            foliage,
        );
        mesh.add_smooth_ellipsoid(
            Vec3::new(x + 0.45, crown + 0.2, z + 0.1),
            Vec3::new(0.55, 0.48, 0.5),
            scale_color(foliage, 0.86),
        );
        mesh.add_smooth_ellipsoid(
            Vec3::new(x - 0.35, crown + 0.28, z - 0.2),
            Vec3::new(0.48, 0.42, 0.46),
            scale_color(foliage, 1.08),
        );
    }
}

fn add_bush(mesh: &mut MeshBuilder, rng: &mut Rng, x: f32, z: f32) {
    let y = terrain_height(x, z);
    let color = scale_color([0.34, 0.55, 0.26], rng.range(0.85, 1.1));
    mesh.add_smooth_ellipsoid(
        Vec3::new(x, y + 0.28, z),
        Vec3::new(rng.range(0.28, 0.48), 0.26, rng.range(0.26, 0.42)),
        color,
    );
}

fn add_flower(mesh: &mut MeshBuilder, rng: &mut Rng, x: f32, z: f32) {
    let y = terrain_height(x, z);
    let palette = [
        [0.90, 0.45, 0.55],
        [0.95, 0.82, 0.28],
        [0.96, 0.95, 0.90],
        [0.72, 0.46, 0.78],
    ];
    let color = palette[(rng.f32() * palette.len() as f32) as usize % palette.len()];
    mesh.add_sphere(Vec3::new(x, y + 0.16, z), rng.range(0.07, 0.11), color);
    mesh.add_cylinder(
        Vec3::new(x, y, z),
        Vec3::new(x, y + 0.14, z),
        0.015,
        4,
        [0.30, 0.48, 0.24],
    );
}

/// Along-track extent of the main platform, on the far side of the railway.
const STATION_X0: f32 = -8.0;
const STATION_X1: f32 = 8.0;

struct SignalPlace {
    x: f32,
    z: f32,
    /// +1 or -1: the way the lamp faces, toward approaching trains.
    face_x: f32,
    track_z: f32,
}

/// One signal per road, on the outer side of its own track, upstream of the
/// station in the direction trains approach.
fn signal_places() -> [SignalPlace; 2] {
    let beside = 1.9;
    [
        // This road runs toward +X, so trains approach from the -X end.
        SignalPlace {
            x: STATION_X0 - 4.5,
            z: TRACK_Z[0] + beside,
            face_x: -1.0,
            track_z: TRACK_Z[0],
        },
        // The other road runs toward -X, so trains approach from the +X end.
        SignalPlace {
            x: STATION_X1 + 6.5,
            z: TRACK_Z[1] - beside,
            face_x: 1.0,
            track_z: TRACK_Z[1],
        },
    ]
}

fn add_station(mesh: &mut MeshBuilder) {
    let brick = [0.62, 0.30, 0.22];
    let brick_dark = [0.48, 0.22, 0.18];
    let yellow = [0.78, 0.64, 0.38];
    let slate = [0.30, 0.34, 0.40];
    let stone = [0.74, 0.71, 0.66];
    let coping = [0.91, 0.89, 0.83];
    let iron = [0.16, 0.17, 0.19];
    let wood = [0.46, 0.30, 0.18];
    let window = [0.62, 0.78, 0.84];
    let door = [0.32, 0.18, 0.12];
    let board = [0.93, 0.90, 0.80];

    // Main platform on the outer side of the far road (the side opposite the
    // old halt, which sat outside the near road).
    let track = TRACK_Z[1];
    let platform_z = track - 2.45;
    let platform_top = 0.58;
    mesh.add_box(
        Vec3::new(0.0, platform_top * 0.5, platform_z),
        Vec3::new(STATION_X1 - STATION_X0, platform_top, 2.5),
        stone,
    );
    // Pale platform edge, on the side facing the rails.
    mesh.add_box(
        Vec3::new(0.0, platform_top + 0.04, platform_z + 1.18),
        Vec3::new(STATION_X1 - STATION_X0 + 0.06, 0.1, 0.18),
        coping,
    );

    // Two-storey brick building, set back on the platform.
    let bx = -1.4;
    let bz = platform_z - 0.35;
    let bw = 6.6;
    let bd = 1.85;
    let bh = 3.15;
    let by = platform_top + bh * 0.5;
    mesh.add_box(Vec3::new(bx, by, bz), Vec3::new(bw, bh, bd), brick);
    // Yellow brick string courses and corner quoins.
    mesh.add_box(
        Vec3::new(bx, platform_top + 1.15, bz),
        Vec3::new(bw + 0.08, 0.28, bd + 0.08),
        yellow,
    );
    mesh.add_box(
        Vec3::new(bx, platform_top + 2.45, bz),
        Vec3::new(bw + 0.08, 0.22, bd + 0.08),
        yellow,
    );
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            mesh.add_box(
                Vec3::new(bx + sx * (bw * 0.5), by, bz + sz * (bd * 0.5)),
                Vec3::new(0.28, bh + 0.04, 0.28),
                yellow,
            );
        }
    }
    // Windows and a door on the rail side of the building (+Z).
    let face_z = bz + bd * 0.5 + 0.04;
    for (wx, wy) in [
        (-2.1, 2.35),
        (-0.5, 2.35),
        (1.2, 2.35),
        (-2.1, 1.15),
        (1.2, 1.15),
    ] {
        mesh.add_box(
            Vec3::new(bx + wx, platform_top + wy, face_z),
            Vec3::new(0.7, 0.85, 0.08),
            brick_dark,
        );
        mesh.add_box(
            Vec3::new(bx + wx, platform_top + wy, face_z + 0.04),
            Vec3::new(0.48, 0.62, 0.06),
            window,
        );
    }
    mesh.add_box(
        Vec3::new(bx + 0.2, platform_top + 0.85, face_z),
        Vec3::new(0.85, 1.6, 0.08),
        door,
    );

    // Pitched slate roof with a ridge along the platform.
    let y_eave = platform_top + bh - 0.05;
    let y_ridge = y_eave + 1.25;
    add_gable_roof(
        mesh,
        bx - bw * 0.5 - 0.25,
        bx + bw * 0.5 + 0.25,
        bz - bd * 0.5 - 0.28,
        bz + bd * 0.5 + 0.22,
        y_eave,
        y_ridge,
        slate,
    );
    // Chimney stacks and pots.
    for cx in [bx - 2.2, bx + 2.0] {
        mesh.add_box(
            Vec3::new(cx, y_ridge + 0.45, bz),
            Vec3::new(0.42, 1.15, 0.42),
            brick,
        );
        mesh.add_box(
            Vec3::new(cx, y_ridge + 1.05, bz),
            Vec3::new(0.5, 0.12, 0.5),
            brick_dark,
        );
        mesh.add_cylinder(
            Vec3::new(cx, y_ridge + 1.05, bz),
            Vec3::new(cx, y_ridge + 1.4, bz),
            0.1,
            6,
            [0.4, 0.2, 0.16],
        );
    }

    // Canopy on cast-iron columns, over the platform edge.
    let canopy_y = platform_top + 2.45;
    let canopy_z = platform_z + 0.72;
    mesh.add_box(
        Vec3::new(0.2, canopy_y, canopy_z),
        Vec3::new(13.6, 0.1, 1.55),
        slate,
    );
    for col_x in [-6.0_f32, -3.2, -0.4, 2.4, 5.2] {
        mesh.add_cylinder(
            Vec3::new(col_x, platform_top, canopy_z + 0.45),
            Vec3::new(col_x, canopy_y - 0.05, canopy_z + 0.45),
            0.055,
            6,
            iron,
        );
        // A small capital where the column meets the canopy.
        mesh.add_box(
            Vec3::new(col_x, canopy_y - 0.08, canopy_z + 0.45),
            Vec3::new(0.16, 0.08, 0.16),
            iron,
        );
    }
    add_sawtooth_valance(
        mesh,
        -6.5,
        6.9,
        canopy_y - 0.05,
        canopy_z + 0.78,
        0.42,
        0.28,
        iron,
    );

    // Lamp, bench, and a name board on the open part of the platform,
    // in front of the building and back from the coping.
    let lamp_x = -2.55;
    let lamp_z = platform_z + 0.82;
    mesh.add_cylinder(
        Vec3::new(lamp_x, platform_top, lamp_z),
        Vec3::new(lamp_x, platform_top + 2.15, lamp_z),
        0.045,
        6,
        iron,
    );
    mesh.add_box(
        Vec3::new(lamp_x, platform_top + 2.28, lamp_z),
        Vec3::new(0.28, 0.22, 0.28),
        [0.95, 0.84, 0.45],
    );
    mesh.add_box(
        Vec3::new(lamp_x, platform_top + 2.42, lamp_z),
        Vec3::new(0.36, 0.06, 0.36),
        iron,
    );
    add_bench(
        mesh,
        Vec3::new(-4.3, platform_top, platform_z + 0.72),
        wood,
        iron,
    );
    // Name board, facing the rails.
    let board_z = platform_z + 0.95;
    mesh.add_cylinder(
        Vec3::new(1.15, platform_top, board_z),
        Vec3::new(1.15, platform_top + 1.35, board_z),
        0.04,
        5,
        iron,
    );
    mesh.add_cylinder(
        Vec3::new(2.7, platform_top, board_z),
        Vec3::new(2.7, platform_top + 1.35, board_z),
        0.04,
        5,
        iron,
    );
    mesh.add_box(
        Vec3::new(1.92, platform_top + 1.45, board_z),
        Vec3::new(1.95, 0.72, 0.08),
        brick_dark,
    );
    mesh.add_box(
        Vec3::new(1.92, platform_top + 1.45, board_z + 0.05),
        Vec3::new(1.68, 0.5, 0.05),
        board,
    );

    add_footbridge(mesh, iron, stone, coping, slate);
}

fn add_gable_roof(
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    y_eave: f32,
    y_ridge: f32,
    color: [f32; 3],
) {
    let z_ridge = (z0 + z1) * 0.5;
    let a0 = Vec3::new(x0, y_eave, z0);
    let a1 = Vec3::new(x1, y_eave, z0);
    let b0 = Vec3::new(x0, y_eave, z1);
    let b1 = Vec3::new(x1, y_eave, z1);
    let r0 = Vec3::new(x0, y_ridge, z_ridge);
    let r1 = Vec3::new(x1, y_ridge, z_ridge);
    // Interior sits under the roof so the slopes face the sky and the gables
    // face out along the platform.
    let interior = Vec3::new((x0 + x1) * 0.5, y_eave - 0.6, z_ridge);
    mesh.add_tri(a0, a1, r1, color, interior);
    mesh.add_tri(a0, r1, r0, color, interior);
    mesh.add_tri(b1, b0, r0, color, interior);
    mesh.add_tri(b1, r0, r1, color, interior);
    mesh.add_tri(a0, r0, b0, color, interior);
    mesh.add_tri(b1, r1, a1, color, interior);
}

fn add_sawtooth_valance(
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    y: f32,
    z: f32,
    pitch: f32,
    drop: f32,
    color: [f32; 3],
) {
    let mut x = x0;
    while x + pitch <= x1 + 0.001 {
        let a = Vec3::new(x, y, z);
        let b = Vec3::new(x + pitch, y, z);
        let c = Vec3::new(x + pitch * 0.5, y - drop, z);
        // Both sides, so the fretwork reads from the platform and the train.
        mesh.add_tri(a, b, c, color, c + Vec3::Z);
        mesh.add_tri(a, c, b, color, c - Vec3::Z);
        x += pitch;
    }
}

fn add_bench(mesh: &mut MeshBuilder, origin: Vec3, wood: [f32; 3], iron: [f32; 3]) {
    mesh.add_box(
        origin + Vec3::new(0.0, 0.42, 0.0),
        Vec3::new(1.35, 0.08, 0.42),
        wood,
    );
    mesh.add_box(
        origin + Vec3::new(0.0, 0.68, -0.16),
        Vec3::new(1.35, 0.42, 0.06),
        wood,
    );
    for sx in [-0.55_f32, 0.55] {
        mesh.add_box(
            origin + Vec3::new(sx, 0.22, 0.0),
            Vec3::new(0.06, 0.4, 0.36),
            iron,
        );
    }
}

fn add_footbridge(
    mesh: &mut MeshBuilder,
    iron: [f32; 3],
    stone: [f32; 3],
    coping: [f32; 3],
    slate: [f32; 3],
) {
    // Span above both roads. Stairs climb along each platform to the deck.
    let deck_y = 4.25;
    let span_x = 6.6;
    let far_z = TRACK_Z[1] - 2.15;
    let near_z = TRACK_Z[0] + 2.35;
    mesh.add_box(
        Vec3::new(span_x, deck_y, (far_z + near_z) * 0.5),
        Vec3::new(1.55, 0.12, near_z - far_z + 1.4),
        slate,
    );
    for side in [-0.7_f32, 0.7] {
        mesh.add_box(
            Vec3::new(span_x + side, deck_y + 0.42, (far_z + near_z) * 0.5),
            Vec3::new(0.06, 0.65, near_z - far_z + 1.1),
            iron,
        );
    }
    add_stairs(
        mesh,
        Vec3::new(3.36, 0.58, far_z),
        Vec3::X,
        10,
        0.41,
        0.36,
        1.2,
        [0.62, 0.58, 0.52],
    );
    // Short platform on the outer side of the near road, under the far end.
    mesh.add_box(
        Vec3::new(span_x + 1.6, 0.28, near_z),
        Vec3::new(5.0, 0.56, 2.15),
        stone,
    );
    mesh.add_box(
        Vec3::new(span_x + 1.6, 0.6, near_z - 1.0),
        Vec3::new(5.06, 0.1, 0.16),
        coping,
    );
    add_stairs(
        mesh,
        Vec3::new(span_x + 9.0 * 0.36, 0.56, near_z),
        -Vec3::X,
        10,
        0.41,
        0.36,
        1.2,
        [0.62, 0.58, 0.52],
    );
}

fn add_stairs(
    mesh: &mut MeshBuilder,
    start: Vec3,
    direction: Vec3,
    steps: i32,
    rise: f32,
    run: f32,
    width: f32,
    color: [f32; 3],
) {
    let dir = direction.normalize();
    for step in 0..steps {
        let along = dir * (step as f32 * run);
        let top = start.y + step as f32 * rise;
        let center = Vec3::new(start.x, 0.0, start.z) + along + Vec3::Y * (top - rise * 0.5);
        // The stairs used here run along X or along Z, never diagonally.
        let size = if dir.x.abs() > 0.5 {
            Vec3::new(run, rise, width)
        } else {
            Vec3::new(width, rise, run)
        };
        mesh.add_box(center, size, color);
    }
}

fn add_signals(mesh: &mut MeshBuilder) {
    let post = [0.2, 0.21, 0.24];
    let head = [0.1, 0.11, 0.13];
    let lamp = [0.72, 0.14, 0.12];
    for signal in signal_places() {
        debug_assert!((signal.z - signal.track_z).abs() > 1.4);
        mesh.add_cylinder(
            Vec3::new(signal.x, 0.0, signal.z),
            Vec3::new(signal.x, 2.45, signal.z),
            0.055,
            6,
            post,
        );
        mesh.add_box(
            Vec3::new(signal.x, 2.4, signal.z),
            Vec3::new(0.2, 0.62, 0.34),
            head,
        );
        // Lamp and hood on the face the driver sees.
        mesh.add_box(
            Vec3::new(signal.x + signal.face_x * 0.14, 2.48, signal.z),
            Vec3::new(0.08, 0.16, 0.16),
            lamp,
        );
        mesh.add_box(
            Vec3::new(signal.x + signal.face_x * 0.18, 2.64, signal.z),
            Vec3::new(0.18, 0.05, 0.24),
            head,
        );
    }
}

struct TrainPalette {
    boiler: [f32; 3],
    cabin: [f32; 3],
    roof: [f32; 3],
    car: [f32; 3],
    car_roof: [f32; 3],
    accent: [f32; 3],
}

fn build_train(palette: TrainPalette) -> TrainAsset {
    let mut mesh = MeshBuilder::new();
    let dark = [0.18, 0.17, 0.18];
    let window = [0.72, 0.88, 0.92];
    let loco_radius = 0.26;
    let car_radius = 0.21;

    // Chassis and boiler. The model origin is on the ground under the locomotive.
    mesh.add_box(Vec3::new(0.15, 0.62, 0.0), Vec3::new(3.5, 0.22, 1.02), dark);
    mesh.add_cylinder(
        Vec3::new(-0.15, 1.02, 0.0),
        Vec3::new(1.65, 1.02, 0.0),
        0.40,
        10,
        palette.boiler,
    );
    mesh.add_cylinder(
        Vec3::new(0.35, 1.02, 0.0),
        Vec3::new(0.48, 1.02, 0.0),
        0.43,
        10,
        scale_color(palette.boiler, 0.75),
    );
    mesh.add_sphere(
        Vec3::new(0.55, 1.40, 0.0),
        0.13,
        scale_color(palette.boiler, 0.7),
    );
    // Nose and headlamp.
    mesh.add_cylinder(
        Vec3::new(1.65, 0.92, 0.0),
        Vec3::new(2.05, 0.78, 0.0),
        0.28,
        8,
        scale_color(palette.boiler, 0.9),
    );
    mesh.add_box(
        Vec3::new(2.12, 1.02, 0.0),
        Vec3::new(0.14, 0.18, 0.18),
        [0.99, 0.88, 0.42],
    );
    mesh.add_box(
        Vec3::new(1.95, 0.46, 0.0),
        Vec3::new(0.16, 0.22, 0.95),
        dark,
    );
    mesh.add_box(Vec3::new(1.15, 0.50, 0.0), Vec3::new(0.7, 0.16, 0.7), dark);

    let chimney = Vec3::new(1.15, 1.72, 0.0);
    mesh.add_cylinder(
        Vec3::new(chimney.x, 1.28, 0.0),
        chimney,
        0.10,
        8,
        [0.20, 0.18, 0.18],
    );
    mesh.add_cylinder(
        Vec3::new(chimney.x, chimney.y - 0.08, 0.0),
        Vec3::new(chimney.x, chimney.y + 0.06, 0.0),
        0.15,
        8,
        [0.15, 0.14, 0.14],
    );

    // Cabin.
    mesh.add_box(
        Vec3::new(-0.95, 1.12, 0.0),
        Vec3::new(1.25, 1.20, 0.92),
        palette.cabin,
    );
    mesh.add_box(
        Vec3::new(-0.95, 1.78, 0.0),
        Vec3::new(1.45, 0.12, 1.08),
        palette.roof,
    );
    mesh.add_box(
        Vec3::new(-0.95, 1.22, 0.48),
        Vec3::new(0.62, 0.42, 0.06),
        window,
    );
    mesh.add_box(
        Vec3::new(-0.95, 1.22, -0.48),
        Vec3::new(0.62, 0.42, 0.06),
        window,
    );
    mesh.add_box(
        Vec3::new(-0.32, 1.22, 0.0),
        Vec3::new(0.06, 0.42, 0.55),
        window,
    );
    mesh.add_box(
        Vec3::new(-0.15, 0.78, 0.0),
        Vec3::new(0.10, 0.12, 0.84),
        palette.accent,
    );

    let mut wheels = Vec::new();
    for &x in &[1.25_f32, 0.25, -1.05] {
        for &side in &[-1.0_f32, 1.0] {
            wheels.push(WheelSpec {
                local: Vec3::new(x, RAIL_TOP + loco_radius, side * HALF_GAUGE),
                radius: loco_radius,
            });
        }
    }

    // Three carriages trailing behind the locomotive (local -X).
    for i in 0..3 {
        let cx = -3.55 - i as f32 * 3.25;
        mesh.add_box(Vec3::new(cx, 0.58, 0.0), Vec3::new(2.7, 0.16, 0.98), dark);
        mesh.add_box(
            Vec3::new(cx, 1.05, 0.0),
            Vec3::new(2.65, 0.92, 0.86),
            palette.car,
        );
        mesh.add_box(
            Vec3::new(cx, 1.56, 0.0),
            Vec3::new(2.8, 0.12, 0.98),
            palette.car_roof,
        );
        mesh.add_box(
            Vec3::new(cx, 0.78, 0.0),
            Vec3::new(2.66, 0.10, 0.90),
            palette.accent,
        );
        for &dx in &[-0.65_f32, 0.55] {
            for &side in &[-1.0_f32, 1.0] {
                mesh.add_box(
                    Vec3::new(cx + dx, 1.12, side * 0.45),
                    Vec3::new(0.46, 0.36, 0.05),
                    window,
                );
            }
        }
        for &dx in &[-0.85_f32, 0.85] {
            for &side in &[-1.0_f32, 1.0] {
                wheels.push(WheelSpec {
                    local: Vec3::new(cx + dx, RAIL_TOP + car_radius, side * HALF_GAUGE),
                    radius: car_radius,
                });
            }
        }
    }

    TrainAsset {
        mesh: mesh.finish(),
        wheels,
        chimney,
    }
}

fn build_wheel() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let tire = [0.14, 0.14, 0.15];
    let hub = [0.55, 0.56, 0.58];
    // Unit radius along Z; the renderer scales by the real wheel radius.
    mesh.add_cylinder(
        Vec3::new(0.0, 0.0, -0.16),
        Vec3::new(0.0, 0.0, 0.16),
        1.0,
        10,
        tire,
    );
    mesh.add_cylinder(
        Vec3::new(0.0, 0.0, -0.20),
        Vec3::new(0.0, 0.0, 0.20),
        0.42,
        8,
        hub,
    );
    mesh
}

struct Rng(u32);

impl Rng {
    fn f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.f32()
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash2(x: f32, z: f32) -> f32 {
    let ix = (x * 2.0).floor() as i32;
    let iz = (z * 2.0).floor() as i32;
    let mut n = ix
        .wrapping_mul(374761393)
        .wrapping_add(iz.wrapping_mul(668265263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corridor_under_the_tracks_is_flat() {
        for &z in &TRACK_Z {
            let h = terrain_height(10.0, z);
            assert!(h.abs() < 1e-4, "track bed should be level, got {h}");
        }
        assert!(terrain_height(0.0, 30.0).abs() > 0.05);
    }

    #[test]
    fn ground_faces_upward() {
        let world = build_world();
        let mesh = &world.ground;
        let tri = &mesh.indices[..3];
        let p = |index: u32| {
            let o = index as usize * 9;
            glam::Vec3::new(mesh.vertices[o], mesh.vertices[o + 1], mesh.vertices[o + 2])
        };
        let normal = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
        assert!(normal.y > 0.0, "ground should face the sky, got {normal}");
    }

    #[test]
    fn world_has_geometry_and_both_trains_have_wheels() {
        let world = build_world();
        assert!(world.ground.indices.len() > 1_000);
        assert!(world.props.indices.len() > 1_000);
        assert!(!world.cloud.indices.is_empty());
        assert!(!world.wheel.indices.is_empty());
        for train in &world.trains {
            assert!(train.mesh.indices.len() > 100);
            assert!(train.wheels.len() >= 12);
            assert!(train.chimney.y > 1.0);
        }
    }

    #[test]
    fn signals_stand_beside_their_own_road_on_the_approach() {
        for signal in signal_places() {
            let across = signal.z - signal.track_z;
            assert!(
                across.abs() > 1.5 && across.abs() < 2.6,
                "signal should stand beside its track, not on it"
            );
            assert!(
                across.signum() == signal.track_z.signum(),
                "signal should be on the outer side, not between the roads"
            );
            if signal.track_z > 0.0 {
                assert!(signal.x < STATION_X0, "approach is before the station");
                assert!(signal.face_x < 0.0, "lamp faces trains coming from -X");
            } else {
                assert!(signal.x > STATION_X1);
                assert!(signal.face_x > 0.0, "lamp faces trains coming from +X");
            }
        }
    }
}
