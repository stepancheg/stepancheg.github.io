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

/// Along-track extent of the main platform, including the stair run at the
/// end farthest from the usual camera.
const STATION_X0: f32 = -15.2;
const STATION_X1: f32 = 8.0;
/// Canopy stops short of the footbridge so the stairs never enter the roof.
const CANOPY_X0: f32 = -5.6;
const CANOPY_X1: f32 = 6.4;
const BRIDGE_X: f32 = -12.3;
const LANDING_HALF_X: f32 = 1.15;
const FLIGHT_STEPS: i32 = 9;
const FLIGHT_RUN: f32 = 0.46;
/// Rear of a train must pass this far beyond the station before the signal clears.
const BLOCK_CLEAR: f32 = 68.0;

struct SignalPlace {
    x: f32,
    z: f32,
    /// +1 or -1: the way the lamp faces, toward approaching trains.
    face_x: f32,
    track_z: f32,
}

/// Distant homes, platform homes, and starters. Every post stands on the
/// outer side of its own road. Homes face arriving trains; starters stand
/// just beyond the departure end of the platform.
fn signal_places() -> Vec<SignalPlace> {
    let beside = 1.9;
    let mut places = Vec::new();
    let near_z = TRACK_Z[0] + beside;
    // Road running toward +X.
    places.push(SignalPlace {
        x: -32.0,
        z: near_z,
        face_x: -1.0,
        track_z: TRACK_Z[0],
    });
    places.push(SignalPlace {
        x: STATION_X0 - 1.5,
        z: near_z,
        face_x: -1.0,
        track_z: TRACK_Z[0],
    });
    places.push(SignalPlace {
        x: STATION_X1 + 1.8,
        z: near_z,
        face_x: -1.0,
        track_z: TRACK_Z[0],
    });
    let far_z = TRACK_Z[1] - beside;
    // Road running toward -X.
    places.push(SignalPlace {
        x: 34.0,
        z: far_z,
        face_x: 1.0,
        track_z: TRACK_Z[1],
    });
    places.push(SignalPlace {
        x: STATION_X1 + 1.8,
        z: far_z,
        face_x: 1.0,
        track_z: TRACK_Z[1],
    });
    places.push(SignalPlace {
        x: STATION_X0 - 1.5,
        z: far_z,
        face_x: 1.0,
        track_z: TRACK_Z[1],
    });
    places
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

    // Main platform on the outer side of the far road. Deep enough that the
    // building sits back and the canopy covers a real apron in front of it.
    let track = TRACK_Z[1];
    let platform_top = 0.62;
    let inner_z = track - 1.45;
    let depth = 5.1;
    let platform_z = inner_z - depth * 0.5;
    let platform_x = (STATION_X0 + STATION_X1) * 0.5;
    mesh.add_box(
        Vec3::new(platform_x, platform_top * 0.5, platform_z),
        Vec3::new(STATION_X1 - STATION_X0, platform_top, depth),
        stone,
    );
    mesh.add_box(
        Vec3::new(platform_x, platform_top + 0.045, inner_z - 0.08),
        Vec3::new(STATION_X1 - STATION_X0 + 0.08, 0.1, 0.2),
        coping,
    );

    // Two-storey brick building, set back on the platform.
    let bx = -0.6;
    let bz = inner_z - 1.85 - 1.15;
    let bw = 7.0;
    let bd = 2.3;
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
            16,
            [0.4, 0.2, 0.16],
        );
    }

    // Canopy on cast-iron columns, over the open apron. It ends well before
    // the footbridge stairs.
    let canopy_y = platform_top + 2.55;
    let canopy_z = (inner_z - 1.7 + inner_z + 0.05) * 0.5;
    let canopy_depth = (inner_z + 0.05) - (inner_z - 1.75);
    mesh.add_box(
        Vec3::new((CANOPY_X0 + CANOPY_X1) * 0.5, canopy_y, canopy_z),
        Vec3::new(CANOPY_X1 - CANOPY_X0, 0.1, canopy_depth),
        slate,
    );
    let col_z = inner_z - 0.55;
    for col_x in [-4.4_f32, -1.8, 0.8, 3.4, 5.6] {
        mesh.add_cylinder(
            Vec3::new(col_x, platform_top, col_z),
            Vec3::new(col_x, canopy_y - 0.05, col_z),
            0.055,
            16,
            iron,
        );
        mesh.add_box(
            Vec3::new(col_x, canopy_y - 0.08, col_z),
            Vec3::new(0.16, 0.08, 0.16),
            iron,
        );
    }
    add_sawtooth_valance(
        mesh,
        CANOPY_X0 + 0.15,
        CANOPY_X1 - 0.15,
        canopy_y - 0.05,
        inner_z + 0.02,
        0.4,
        0.26,
        iron,
    );

    // Lamp, bench, and a name board on the open part of the platform,
    // in front of the building and back from the coping.
    let lamp_x = -2.4;
    let lamp_z = inner_z - 0.85;
    mesh.add_cylinder(
        Vec3::new(lamp_x, platform_top, lamp_z),
        Vec3::new(lamp_x, platform_top + 2.15, lamp_z),
        0.045,
        16,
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
    // Sitters look toward +Z, which is the rails on this side of the line.
    add_bench(
        mesh,
        Vec3::new(-3.8, platform_top, inner_z - 1.15),
        wood,
        iron,
        1.0,
    );
    // Name board, facing the rails.
    let board_z = inner_z - 0.95;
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

/// `look_z` is +1 when sitters face +Z and -1 when they face -Z. The back is
/// on the opposite side, toward the outer edge of the platform.
fn add_bench(mesh: &mut MeshBuilder, origin: Vec3, wood: [f32; 3], iron: [f32; 3], look_z: f32) {
    mesh.add_box(
        origin + Vec3::new(0.0, 0.42, 0.0),
        Vec3::new(1.35, 0.08, 0.42),
        wood,
    );
    mesh.add_box(
        origin + Vec3::new(0.0, 0.68, -look_z * 0.16),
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
    // The span and both flights sit past the -X end of the canopy, on
    // landings of their own, so nothing passes through the roof.
    let deck_y = 4.72;
    let half_w = 0.85;
    let far_z = TRACK_Z[1] - 3.55;
    let near_z = TRACK_Z[0] + 3.55;
    let tread = [0.68, 0.64, 0.58];
    let steps = FLIGHT_STEPS;
    let run = FLIGHT_RUN;
    let rise = (deck_y - 0.62) / (steps - 1) as f32;

    // Landings at each end. Flights meet the outer (+X) face and stop there,
    // so treads, rails and the span do not occupy the same space.
    let landing_z_half = 0.9;
    for z in [far_z, near_z] {
        mesh.add_box(
            Vec3::new(BRIDGE_X, deck_y, z),
            Vec3::new(LANDING_HALF_X * 2.0, 0.12, landing_z_half * 2.0),
            slate,
        );
    }
    let span_z0 = far_z + landing_z_half;
    let span_z1 = near_z - landing_z_half;
    let span_mid_z = (span_z0 + span_z1) * 0.5;
    mesh.add_box(
        Vec3::new(BRIDGE_X, deck_y, span_mid_z),
        Vec3::new(half_w * 2.0, 0.12, span_z1 - span_z0),
        slate,
    );
    mesh.add_box(
        Vec3::new(BRIDGE_X, deck_y + 1.42, span_mid_z),
        Vec3::new(half_w * 2.0 + 0.12, 0.08, span_z1 - span_z0),
        slate,
    );
    add_lattice_side(
        mesh,
        BRIDGE_X - half_w,
        span_z0,
        span_z1,
        deck_y,
        deck_y + 1.28,
        iron,
    );
    add_lattice_side(
        mesh,
        BRIDGE_X + half_w,
        span_z0,
        span_z1,
        deck_y,
        deck_y + 1.28,
        iron,
    );

    let top_center = BRIDGE_X + LANDING_HALF_X + run * 0.5;
    let start_x = top_center + (steps - 1) as f32 * run;
    add_railed_flight(
        mesh,
        Vec3::new(start_x, 0.62, far_z),
        -Vec3::X,
        steps,
        rise,
        run,
        half_w * 2.0 - 0.2,
        tread,
        iron,
    );
    add_railed_flight(
        mesh,
        Vec3::new(start_x, 0.62, near_z),
        -Vec3::X,
        steps,
        rise,
        run,
        half_w * 2.0 - 0.2,
        tread,
        iron,
    );

    // Brick piers carry the landings and the ends of the span. A central
    // pier stands in the wide gap between the roads, clear of both trains.
    let brick = [0.52, 0.24, 0.18];
    let cap = [0.84, 0.82, 0.76];
    let deck_bottom = deck_y - 0.06;
    let platform_top = 0.62;
    for z in [far_z, near_z] {
        for sx in [-0.82_f32, 0.82] {
            for sz in [-0.58_f32, 0.58] {
                add_brick_pier(
                    mesh,
                    BRIDGE_X + sx,
                    z + sz,
                    platform_top,
                    deck_bottom,
                    brick,
                    cap,
                    iron,
                );
            }
        }
    }
    add_brick_pier(mesh, BRIDGE_X, 0.0, 0.0, deck_bottom, brick, cap, iron);

    // Stringers rest on a stool at the foot and a pier halfway up the flight.
    let stringer = (half_w * 2.0 - 0.2) * 0.5 - 0.04;
    let mid_step = (steps / 2) as f32;
    for z_center in [far_z, near_z] {
        for side in [-1.0_f32, 1.0] {
            let z = z_center + side * stringer;
            add_brick_pier(
                mesh,
                start_x,
                z,
                platform_top,
                platform_top + 0.28,
                brick,
                cap,
                iron,
            );
            let x = start_x - mid_step * run;
            let y_top = platform_top + mid_step * rise + 0.05;
            add_brick_pier(mesh, x, z, platform_top, y_top, brick, cap, iron);
        }
    }

    // The opposite platform runs the full length of the station platform.
    // The footbridge landing and stairs already sit on its far end.
    let near_inner = TRACK_Z[0] + 1.45;
    let near_depth = 5.1;
    let near_center_z = near_inner + near_depth * 0.5;
    let near_len = STATION_X1 - STATION_X0;
    let near_mid_x = (STATION_X0 + STATION_X1) * 0.5;
    let platform_top = 0.62;
    mesh.add_box(
        Vec3::new(near_mid_x, platform_top * 0.5, near_center_z),
        Vec3::new(near_len, platform_top, near_depth),
        stone,
    );
    mesh.add_box(
        Vec3::new(near_mid_x, platform_top + 0.045, near_inner + 0.08),
        Vec3::new(near_len + 0.08, 0.1, 0.2),
        coping,
    );

    let canopy_y = platform_top + 2.55;
    let canopy_depth = 1.8;
    let canopy_z = near_inner + canopy_depth * 0.5 - 0.05;
    mesh.add_box(
        Vec3::new((CANOPY_X0 + CANOPY_X1) * 0.5, canopy_y, canopy_z),
        Vec3::new(CANOPY_X1 - CANOPY_X0, 0.1, canopy_depth),
        slate,
    );
    let col_z = near_inner + 0.55;
    for col_x in [-4.4_f32, -1.8, 0.8, 3.4, 5.6] {
        mesh.add_cylinder(
            Vec3::new(col_x, platform_top, col_z),
            Vec3::new(col_x, canopy_y - 0.05, col_z),
            0.055,
            16,
            iron,
        );
        mesh.add_box(
            Vec3::new(col_x, canopy_y - 0.08, col_z),
            Vec3::new(0.16, 0.08, 0.16),
            iron,
        );
    }
    add_sawtooth_valance(
        mesh,
        CANOPY_X0 + 0.15,
        CANOPY_X1 - 0.15,
        canopy_y - 0.05,
        near_inner - 0.02,
        0.4,
        0.26,
        iron,
    );
    let wood = [0.46, 0.30, 0.18];
    // Sitters look toward -Z, the rails; their backs are toward the field.
    add_bench(
        mesh,
        Vec3::new(2.2, platform_top, near_inner + 1.15),
        wood,
        iron,
        -1.0,
    );
    let lamp_x = -1.6;
    let lamp_z = near_inner + 0.9;
    mesh.add_cylinder(
        Vec3::new(lamp_x, platform_top, lamp_z),
        Vec3::new(lamp_x, platform_top + 2.15, lamp_z),
        0.045,
        16,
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
}

fn add_brick_pier(
    mesh: &mut MeshBuilder,
    x: f32,
    z: f32,
    y0: f32,
    y1: f32,
    brick: [f32; 3],
    cap: [f32; 3],
    iron: [f32; 3],
) {
    let height = (y1 - y0).max(0.2);
    let slim = height < 0.6;
    let shaft = if slim { 0.22 } else { 0.34 };
    mesh.add_box(
        Vec3::new(x, y0 + 0.08, z),
        Vec3::new(shaft + 0.16, 0.16, shaft + 0.16),
        cap,
    );
    mesh.add_box(
        Vec3::new(x, y0 + 0.08 + (height - 0.28) * 0.5, z),
        Vec3::new(shaft, (height - 0.28).max(0.08), shaft),
        brick,
    );
    if height > 1.5 {
        let band_y = y0 + height * 0.55;
        mesh.add_box(
            Vec3::new(x, band_y, z),
            Vec3::new(shaft + 0.08, 0.12, shaft + 0.08),
            cap,
        );
    }
    mesh.add_box(
        Vec3::new(x, y1 - 0.08, z),
        Vec3::new(shaft + 0.18, 0.14, shaft + 0.18),
        cap,
    );
    mesh.add_box(
        Vec3::new(x, y1 - 0.01, z),
        Vec3::new(shaft + 0.05, 0.06, shaft + 0.28),
        iron,
    );
}

fn add_lattice_side(
    mesh: &mut MeshBuilder,
    x: f32,
    z0: f32,
    z1: f32,
    y0: f32,
    y1: f32,
    iron: [f32; 3],
) {
    let posts = 8;
    for i in 0..=posts {
        let z = z0 + (z1 - z0) * (i as f32 / posts as f32);
        mesh.add_cylinder(Vec3::new(x, y0, z), Vec3::new(x, y1, z), 0.035, 5, iron);
        if i < posts {
            let z_next = z0 + (z1 - z0) * ((i + 1) as f32 / posts as f32);
            add_beam(
                mesh,
                Vec3::new(x, y0 + 0.15, z),
                Vec3::new(x, y1 - 0.12, z_next),
                0.025,
                iron,
            );
            add_beam(
                mesh,
                Vec3::new(x, y1 - 0.12, z),
                Vec3::new(x, y0 + 0.15, z_next),
                0.025,
                iron,
            );
        }
    }
    add_beam(mesh, Vec3::new(x, y1, z0), Vec3::new(x, y1, z1), 0.04, iron);
    add_beam(
        mesh,
        Vec3::new(x, y0 + 0.55, z0),
        Vec3::new(x, y0 + 0.55, z1),
        0.03,
        iron,
    );
}

fn add_railed_flight(
    mesh: &mut MeshBuilder,
    start: Vec3,
    direction: Vec3,
    steps: i32,
    rise: f32,
    run: f32,
    width: f32,
    tread: [f32; 3],
    iron: [f32; 3],
) {
    let dir = direction.normalize();
    let side = dir.cross(Vec3::Y).normalize();
    let half = width * 0.5;
    for step in 0..steps {
        let top = start.y + step as f32 * rise;
        let at = start + dir * (step as f32 * run);
        mesh.add_box(
            Vec3::new(at.x, top - 0.05, at.z),
            if dir.x.abs() > 0.5 {
                Vec3::new(run * 0.96, 0.1, width)
            } else {
                Vec3::new(width, 0.1, run * 0.96)
            },
            tread,
        );
    }
    let top = start + dir * ((steps - 1) as f32 * run) + Vec3::Y * ((steps - 1) as f32 * rise);
    for sign in [-1.0_f32, 1.0] {
        let offset = side * (half - 0.04) * sign;
        add_beam(
            mesh,
            start + offset + Vec3::Y * 0.15,
            top + offset + Vec3::Y * 0.15,
            0.035,
            iron,
        );
        add_beam(
            mesh,
            start + offset + Vec3::Y * 0.95,
            top + offset + Vec3::Y * 0.95,
            0.04,
            iron,
        );
        for step in (0..steps).step_by(2) {
            let at = start + dir * (step as f32 * run) + Vec3::Y * (step as f32 * rise);
            mesh.add_cylinder(at + offset, at + offset + Vec3::Y * 0.95, 0.03, 5, iron);
        }
    }
}

fn add_beam(mesh: &mut MeshBuilder, a: Vec3, b: Vec3, half: f32, color: [f32; 3]) {
    let axis = b - a;
    let len = axis.length();
    if len < 1e-4 {
        return;
    }
    let dir = axis / len;
    let helper = if dir.y.abs() > 0.85 { Vec3::X } else { Vec3::Y };
    let u = dir.cross(helper).normalize() * half;
    let v = dir.cross(u.normalize()).normalize() * half;
    let c = [
        a - u - v,
        a + u - v,
        a + u + v,
        a - u + v,
        b - u - v,
        b + u - v,
        b + u + v,
        b - u + v,
    ];
    let mid = (a + b) * 0.5;
    mesh.add_quad(c[0], c[1], c[2], c[3], color, mid);
    mesh.add_quad(c[5], c[4], c[7], c[6], color, mid);
    mesh.add_quad(c[4], c[5], c[1], c[0], color, mid);
    mesh.add_quad(c[2], c[6], c[7], c[3], color, mid);
    mesh.add_quad(c[1], c[5], c[6], c[2], color, mid);
    mesh.add_quad(c[4], c[0], c[3], c[7], color, mid);
}

/// Nose and tail of a consist, in the locomotive's forward direction.
pub const TRAIN_NOSE: f32 = 2.2;
pub const TRAIN_TAIL: f32 = 11.6;

pub struct BlockSignal {
    pub lamp: Vec3,
    pub signal_x: f32,
    pub clear_x: f32,
    /// +1 if trains on this road travel toward +X.
    pub direction: f32,
    pub track_z: f32,
}

pub fn block_signals() -> Vec<BlockSignal> {
    signal_places()
        .into_iter()
        .map(|signal| {
            let direction = -signal.face_x;
            BlockSignal {
                lamp: Vec3::new(signal.x + signal.face_x * 0.18, 2.5, signal.z),
                signal_x: signal.x,
                clear_x: direction * BLOCK_CLEAR,
                direction,
                track_z: signal.track_z,
            }
        })
        .collect()
}

pub struct TrainRun {
    pub direction: f32,
    pub track_z: f32,
    /// World x of the locomotive origin while the train is dwelling.
    pub stop_x: f32,
    pub cruise: f32,
    pub dwell: f32,
    pub brake: f32,
    pub accel: f32,
    /// Shifts this road's clock so the two trains do not keep the same rhythm.
    pub phase: f32,
}

pub struct RunProfile {
    pub brake_time: f32,
    pub accel_time: f32,
    pub cruise_time: f32,
    pub period: f32,
}

pub fn train_runs() -> [TrainRun; 2] {
    [
        TrainRun {
            direction: 1.0,
            track_z: TRACK_Z[0],
            stop_x: 0.6,
            cruise: 7.2,
            dwell: 5.5,
            brake: 24.0,
            accel: 18.0,
            phase: 0.0,
        },
        TrainRun {
            direction: -1.0,
            track_z: TRACK_Z[1],
            stop_x: -2.4,
            cruise: 8.7,
            dwell: 3.4,
            brake: 28.0,
            accel: 22.0,
            phase: 13.0,
        },
    ]
}

pub fn run_profile(run: &TrainRun) -> RunProfile {
    let brake_time = 2.0 * run.brake / run.cruise;
    let accel_time = 2.0 * run.accel / run.cruise;
    let cruise_time = (LOOP_SPAN - run.brake - run.accel) / run.cruise;
    RunProfile {
        brake_time,
        accel_time,
        cruise_time,
        period: run.dwell + brake_time + accel_time + cruise_time,
    }
}

/// Distance travelled in the direction of travel since the stop point,
/// counting whole laps. It stays constant during the dwell.
pub fn distance_travelled(run: &TrainRun, time: f32) -> f32 {
    let profile = run_profile(run);
    let t = time + run.phase;
    let laps = t.div_euclid(profile.period);
    let into = t.rem_euclid(profile.period);
    laps * LOOP_SPAN + forward_from_stop(run, &profile, into)
}

pub fn train_origin_x(run: &TrainRun, time: f32) -> f32 {
    let profile = run_profile(run);
    let into = (time + run.phase).rem_euclid(profile.period);
    let delta = forward_from_stop(run, &profile, into);
    wrap_centered(run.stop_x + run.direction * delta)
}

fn forward_from_stop(run: &TrainRun, profile: &RunProfile, mut t: f32) -> f32 {
    if t < run.dwell {
        return 0.0;
    }
    t -= run.dwell;
    if t < profile.accel_time {
        let tau = t / profile.accel_time;
        return run.accel * (tau - (std::f32::consts::PI * tau).sin() / std::f32::consts::PI);
    }
    t -= profile.accel_time;
    let cruise_dist = LOOP_SPAN - run.brake - run.accel;
    if t < profile.cruise_time {
        return run.accel + run.cruise * t;
    }
    t -= profile.cruise_time;
    let tau = (t / profile.brake_time).clamp(0.0, 1.0);
    run.accel
        + cruise_dist
        + run.brake * (tau + (std::f32::consts::PI * tau).sin() / std::f32::consts::PI)
}

fn wrap_centered(x: f32) -> f32 {
    let half = LOOP_SPAN * 0.5;
    (x + half).rem_euclid(LOOP_SPAN) - half
}

/// Danger from the moment the front passes the signal until the rear has
/// cleared the block, a long way past the station.
pub fn block_occupied(front: f32, rear: f32, signal_x: f32, clear_x: f32, direction: f32) -> bool {
    if direction > 0.0 {
        front >= signal_x && rear < clear_x
    } else {
        front <= signal_x && rear > clear_x
    }
}

fn add_signals(mesh: &mut MeshBuilder) {
    let post = [0.2, 0.21, 0.24];
    let head = [0.1, 0.11, 0.13];
    for signal in signal_places() {
        debug_assert!((signal.z - signal.track_z).abs() > 1.4);
        mesh.add_cylinder(
            Vec3::new(signal.x, 0.0, signal.z),
            Vec3::new(signal.x, 2.45, signal.z),
            0.055,
            16,
            post,
        );
        mesh.add_box(
            Vec3::new(signal.x, 2.4, signal.z),
            Vec3::new(0.2, 0.62, 0.34),
            head,
        );
        // Hood only. The lamp itself is drawn each frame so it can change colour.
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
        28,
        palette.boiler,
    );
    mesh.add_cylinder(
        Vec3::new(0.35, 1.02, 0.0),
        Vec3::new(0.48, 1.02, 0.0),
        0.43,
        28,
        scale_color(palette.boiler, 0.75),
    );
    mesh.add_smooth_ellipsoid(
        Vec3::new(0.55, 1.40, 0.0),
        Vec3::splat(0.13),
        scale_color(palette.boiler, 0.7),
    );
    // Nose and headlamp.
    mesh.add_cylinder(
        Vec3::new(1.65, 0.92, 0.0),
        Vec3::new(2.05, 0.78, 0.0),
        0.28,
        24,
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
        24,
        [0.20, 0.18, 0.18],
    );
    mesh.add_cylinder(
        Vec3::new(chimney.x, chimney.y - 0.08, 0.0),
        Vec3::new(chimney.x, chimney.y + 0.06, 0.0),
        0.15,
        24,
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
        28,
        tire,
    );
    mesh.add_cylinder(
        Vec3::new(0.0, 0.0, -0.20),
        Vec3::new(0.0, 0.0, 0.20),
        0.42,
        24,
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
                assert!(signal.face_x < 0.0, "lamp faces trains coming from -X");
            } else {
                assert!(signal.face_x > 0.0, "lamp faces trains coming from +X");
            }
        }
        let signals = signal_places();
        assert!(signals.iter().any(|s| s.track_z > 0.0 && s.x < STATION_X0));
        assert!(signals.iter().any(|s| s.track_z > 0.0 && s.x > STATION_X1));
        assert!(signals.iter().any(|s| s.track_z < 0.0 && s.x > STATION_X1));
        assert!(signals.iter().any(|s| s.track_z < 0.0 && s.x < STATION_X0));
    }

    #[test]
    fn trains_dwell_on_different_clocks_and_the_starter_clears() {
        let runs = train_runs();
        let periods: Vec<f32> = runs.iter().map(|run| run_profile(run).period).collect();
        assert!(
            (periods[0] - periods[1]).abs() > 2.0,
            "the two roads should not share a period"
        );
        let up = runs.iter().find(|run| run.direction > 0.0).unwrap();
        let x = train_origin_x(up, 1.0);
        assert!(
            (x - up.stop_x).abs() < 0.02,
            "train should be stopped, at {x}"
        );
        let front = x + TRAIN_NOSE;
        let rear = x - TRAIN_TAIL;
        let starter = block_signals()
            .into_iter()
            .find(|s| s.direction > 0.0 && s.signal_x > STATION_X1)
            .unwrap();
        let home = block_signals()
            .into_iter()
            .find(|s| s.direction > 0.0 && s.signal_x < STATION_X0 && s.signal_x > -20.0)
            .unwrap();
        assert!(
            !block_occupied(front, rear, starter.signal_x, starter.clear_x, 1.0),
            "starter should be clear while the train is at the platform"
        );
        assert!(block_occupied(
            front,
            rear,
            home.signal_x,
            home.clear_x,
            1.0
        ));
        // A moment before the stop the train is still moving in.
        let earlier = train_origin_x(up, -0.4);
        assert!(earlier < up.stop_x);
    }

    #[test]
    fn footbridge_stairs_stay_clear_of_the_canopy() {
        let top = BRIDGE_X + LANDING_HALF_X + FLIGHT_RUN * 0.5;
        let start = top + (FLIGHT_STEPS - 1) as f32 * FLIGHT_RUN;
        let flight_max_x = start + FLIGHT_RUN * 0.5;
        assert!(
            flight_max_x < CANOPY_X0 - 1.0,
            "stairs ({flight_max_x}) overlap the canopy ({CANOPY_X0})"
        );
        assert!(BRIDGE_X + LANDING_HALF_X < CANOPY_X0 - 1.0);
        // Both flights, including the landing, sit on the full-length platforms.
        let flight_min_x = BRIDGE_X - LANDING_HALF_X;
        assert!(flight_min_x > STATION_X0);
        assert!(flight_max_x < STATION_X1);
    }

    #[test]
    fn footbridge_piers_stay_clear_of_both_trains() {
        // Piers sit on the platforms and in the wide space between the roads.
        // A train's body stays within about 0.7 of its track centre.
        let far_z = TRACK_Z[1] - 3.55;
        let near_z = TRACK_Z[0] + 3.55;
        let pier_z = [
            far_z - 0.58,
            far_z + 0.58,
            near_z - 0.58,
            near_z + 0.58,
            0.0,
        ];
        for z in pier_z {
            for track in TRACK_Z {
                assert!(
                    (z - track).abs() > 1.6,
                    "pier at z={z} is too close to the road at {track}"
                );
            }
        }
    }

    #[test]
    fn signal_holds_red_until_the_train_clears_the_block() {
        let signal = block_signals()
            .into_iter()
            .find(|s| s.direction > 0.0)
            .unwrap();
        let ahead = signal.signal_x - 3.0;
        assert!(!block_occupied(
            ahead,
            ahead - TRAIN_TAIL - TRAIN_NOSE,
            signal.signal_x,
            signal.clear_x,
            signal.direction,
        ));
        let just_past = signal.signal_x + 1.5;
        assert!(block_occupied(
            just_past,
            just_past - 14.0,
            signal.signal_x,
            signal.clear_x,
            signal.direction,
        ));
        let rear = signal.clear_x + 2.0;
        assert!(!block_occupied(
            rear + 14.0,
            rear,
            signal.signal_x,
            signal.clear_x,
            signal.direction,
        ));
    }
}
