//! Countryside layout: rolling ground, trees, a station, two tracks, and trains.
//! Each road carries a passenger train that calls at the halt and a longer
//! freight that runs through, waiting at a red block signal when it must.

use glam::Vec3;

use crate::geom::{scale_color, MeshBuilder, MeshData};

pub use crate::geom::FOG_COLOR;

pub const HALF_GAUGE: f32 = 0.34;
/// Narrower than the old 1.12, so the toy bodies overhang the rails.
pub const GAUGE: f32 = HALF_GAUGE * 2.0;
const RAIL_TOP: f32 = 0.30;
/// Coach and locomotive body. About 1.85 times the gauge.
pub const COACH_WIDTH: f32 = 1.25;
pub const COACH_HALF: f32 = COACH_WIDTH * 0.5;
/// Solebar, eaves, and the top of the door's lower panel. Figures are
/// sized from these so a person reads correctly beside the stock.
pub const COACH_BODY_BOTTOM: f32 = 0.59;
pub const COACH_BODY_TOP: f32 = 1.51;
pub const COACH_WINDOW_Y: f32 = 1.12;
pub const COACH_WINDOW_HALF: f32 = 0.18;
pub const COACH_SILL: f32 = COACH_WINDOW_Y - COACH_WINDOW_HALF;
/// Goods wagons, a little narrower than the coaches.
pub const WAGON_WIDTH: f32 = 1.15;
pub const WAGON_HALF: f32 = WAGON_WIDTH * 0.5;
/// Buffer centres, 1.2 times the gauge apart.
pub const BUFFER_HALF: f32 = 0.6 * GAUGE;
/// Pre-widening platform height. It sits just under the top of the solebar.
pub const PLATFORM_TOP: f32 = 0.62;
/// Slab faces on the rail side. The platforms stay here; the rails move.
pub const PLATFORM_NEAR_EDGE: f32 = 2.35;
pub const PLATFORM_FAR_EDGE: f32 = -2.35;
/// The coping stone stands this far toward the rails past the slab face.
const COPING_OVERHANG: f32 = 0.02;
/// Gap from that stone face to the coach side, at platform height.
pub const PLATFORM_CLEARANCE: f32 = 0.05;
pub const PLATFORM_DEPTH: f32 = 5.1;
/// Footbridge deck centre. The slab is 0.12 thick, so the soffit is 0.06
/// below this and clears the chimney (1.72) by about 0.74.
pub const DECK_Y: f32 = 2.52;
/// Each road is pulled out to its own platform. The coach and the cab are
/// the widest stock at platform height (0.625); the footplate, cylinders,
/// steps and wagons are narrower. The gap below is from the coping stone.
const TRACK_TO_SLAB: f32 = COACH_HALF + PLATFORM_CLEARANCE + COPING_OVERHANG;
pub const TRACK_Z: [f32; 2] = [
    PLATFORM_NEAR_EDGE - TRACK_TO_SLAB,
    PLATFORM_FAR_EDGE + TRACK_TO_SLAB,
];
/// Centres through the whole loop. A flare only at the station would leave
/// the rigid rakes off the rails, so the wider spacing runs the full line.
pub const TRACK_SPACING: f32 = TRACK_Z[0] - TRACK_Z[1];

pub fn platform_inner_edge(track_z: f32) -> f32 {
    if track_z >= 0.0 {
        PLATFORM_NEAR_EDGE
    } else {
        PLATFORM_FAR_EDGE
    }
}

fn platform_center_z(track_z: f32) -> f32 {
    platform_inner_edge(track_z) + track_z.signum() * PLATFORM_DEPTH * 0.5
}
const TRACK_MIN: f32 = -140.0;
const TRACK_MAX: f32 = 140.0;

/// Trains wrap inside this span, which sits inside the track mesh so a
/// consist never reaches the end of the rails. The wrap itself happens out
/// in the fog.
pub const LOOP_SPAN: f32 = 240.0;

/// The simulation repeats on this period, measured from the Unix epoch.
/// On load the stateful traffic and smoke are integrated from the start of
/// the current cycle up to "now", in fixed steps, so a refresh or a second
/// tab shows the same trains, signals, wagon order, and smoke.
pub const SIM_CYCLE: f32 = 360.0;

/// Fold seconds since the Unix epoch into `[0, SIM_CYCLE)`.
pub fn cycle_offset(unix_seconds: f64) -> f32 {
    let cycle = SIM_CYCLE as f64;
    if !unix_seconds.is_finite() {
        return 0.0;
    }
    let wrapped = unix_seconds.rem_euclid(cycle);
    if !wrapped.is_finite() {
        return 0.0;
    }
    let offset = (wrapped as f32).clamp(0.0, SIM_CYCLE);
    if offset >= SIM_CYCLE {
        0.0
    } else {
        offset
    }
}

#[derive(Clone, Copy)]
pub struct WheelSpec {
    pub local: Vec3,
    pub radius: f32,
}

pub struct WagonAsset {
    pub mesh: MeshData,
    pub wheels: Vec<WheelSpec>,
    pub brake: bool,
}

pub struct TrainAsset {
    pub mesh: MeshData,
    pub wheels: Vec<WheelSpec>,
    pub chimney: Vec3,
    pub track_z: f32,
    pub direction: f32,
    /// Which road, matching `train_runs` / `freight_specs`.
    pub road: usize,
    pub service: Service,
    pub nose: f32,
    pub tail: f32,
    /// Freight wagons, in catalogue order. The drawn order is shuffled per lap.
    pub wagons: Vec<WagonAsset>,
}

pub struct World {
    pub ground: MeshData,
    pub props: MeshData,
    pub station_glass: MeshData,
    pub cloud: MeshData,
    pub wheel: MeshData,
    pub puff: MeshData,
    pub trains: [TrainAsset; 4],
}

/// Where the booking-hall lamp hangs, shared by the mesh and the warm glow.
pub fn booking_lamp() -> Vec3 {
    let m = station_metrics();
    m.lamp
}

struct StationMetrics {
    bx: f32,
    bz: f32,
    bw: f32,
    bd: f32,
    bh: f32,
    door_x: f32,
    front_z: f32,
    back_z: f32,
    floor_y: f32,
    lamp: Vec3,
}

/// Three equal bays. The middle one is the door, and both floors use it.
fn station_bay_x(door_x: f32) -> [f32; 3] {
    const PITCH: f32 = 2.15;
    [door_x - PITCH, door_x, door_x + PITCH]
}

fn station_metrics() -> StationMetrics {
    let inner = platform_inner_edge(TRACK_Z[1]);
    let bx = -0.6;
    let bz = inner - 1.85 - 1.15;
    let bw = 7.0;
    let bd = 2.3;
    let bh = 3.15;
    let door_x = bx + 0.2;
    let floor_y = PLATFORM_TOP;
    StationMetrics {
        bx,
        bz,
        bw,
        bd,
        bh,
        door_x,
        front_z: bz + bd * 0.5,
        back_z: bz - bd * 0.5,
        floor_y,
        lamp: Vec3::new(door_x, floor_y + 2.2, bz),
    }
}

/// One fair-weather cumulus. The index picks a different lump layout.
pub fn cumulus_mesh(index: u32) -> MeshData {
    let mut mesh = MeshBuilder::new();
    let mut rng = Rng(0xC10D_5EED ^ index.wrapping_mul(0x9E37_79B1));
    let base = 0.0;
    let lumps = 6 + (index % 5);
    let white = [0.97, 0.97, 0.98];
    for i in 0..lumps {
        let wide = i == 0;
        let ang = rng.range(0.0, std::f32::consts::TAU);
        let reach = if wide { 0.0 } else { rng.range(0.25, 1.2) };
        let rx = if wide {
            rng.range(0.95, 1.2)
        } else {
            rng.range(0.36, 0.78)
        };
        let ry = if wide {
            rng.range(0.72, 0.98)
        } else {
            rng.range(0.42, 0.9)
        };
        let rz = if wide {
            rng.range(0.72, 0.98)
        } else {
            rng.range(0.3, 0.66)
        };
        // Cut only the lower portion, so the shared base is flat and the
        // rest of each lump stays a rounded top.
        let sit = if wide { 0.42 } else { rng.range(0.38, 0.72) };
        let center = Vec3::new(
            reach * ang.cos(),
            base + ry * sit,
            reach * ang.sin() * 0.72,
        );
        mesh.add_cumulus_lump(center, Vec3::new(rx, ry, rz), base, white);
    }
    mesh.finish()
}

pub fn build_world() -> World {
    let mut ground = MeshBuilder::new();
    add_ground(&mut ground);
    let mut props = MeshBuilder::new();
    let mut station_glass = MeshBuilder::new();
    add_tracks(&mut props);
    add_trees_and_flowers(&mut props);
    add_station(&mut props, &mut station_glass);
    add_town(&mut props);
    add_river(&mut props);
    add_farmstead(&mut props, &mut station_glass);
    add_signals(&mut props);

    let wheel = build_wheel();
    let mut puff = MeshBuilder::new();
    puff.add_smooth_ellipsoid(Vec3::ZERO, Vec3::ONE, [0.82, 0.84, 0.86]);
    let cloud = cumulus_mesh(0);

    let trains = [
        build_passenger(
            TrainPalette {
                boiler: [0.76, 0.22, 0.20],
                cabin: [0.82, 0.28, 0.22],
                roof: [0.45, 0.16, 0.14],
                car: [0.95, 0.92, 0.84],
                car_roof: [0.55, 0.24, 0.20],
                accent: [0.93, 0.78, 0.28],
            },
            0,
            TRACK_Z[0],
            1.0,
        ),
        build_passenger(
            TrainPalette {
                boiler: [0.22, 0.38, 0.58],
                cabin: [0.18, 0.32, 0.50],
                roof: [0.12, 0.20, 0.32],
                car: [0.90, 0.78, 0.52],
                car_roof: [0.24, 0.36, 0.48],
                accent: [0.93, 0.93, 0.90],
            },
            1,
            TRACK_Z[1],
            -1.0,
        ),
        build_freight(
            TrainPalette {
                boiler: [0.18, 0.32, 0.22],
                cabin: [0.14, 0.26, 0.18],
                roof: [0.10, 0.12, 0.11],
                car: [0.0, 0.0, 0.0],
                car_roof: [0.0, 0.0, 0.0],
                accent: [0.86, 0.72, 0.28],
            },
            0,
            TRACK_Z[0],
            1.0,
        ),
        build_freight(
            TrainPalette {
                boiler: [0.16, 0.16, 0.17],
                cabin: [0.22, 0.12, 0.12],
                roof: [0.08, 0.08, 0.09],
                car: [0.0, 0.0, 0.0],
                car_roof: [0.0, 0.0, 0.0],
                accent: [0.72, 0.18, 0.14],
            },
            1,
            TRACK_Z[1],
            -1.0,
        ),
    ];

    World {
        ground: ground.finish(),
        props: props.finish(),
        station_glass: station_glass.finish(),
        cloud,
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
    // The streets behind the station sit on a level plot. The mask fades
    // back into the field so there is no cliff at the edge of the town.
    let town_x = 1.0 - smoothstep(44.0, 58.0, x.abs());
    let town_near = smoothstep(-13.0, -17.5, z);
    let town_far = 1.0 - smoothstep(-50.0, -62.0, z);
    let town = town_x * town_near * town_far;
    // The plot around the station is held at the same level as the platform
    // base, so the plinth is neither buried in the rise toward the town nor
    // left standing over a gap. It fades out before the open fields.
    let pad = station_pad(x, z);
    let base = hills * corridor * (1.0 - town) * (1.0 - pad);
    // The river is cut out of the ground. The rails stay at their own height.
    base - valley_drop(x, z)
}

/// Centre of the river. At the tracks it sits under the three-arch bridge.
pub fn river_x(z: f32) -> f32 {
    let wave = (z * 0.018).sin() * 8.0 + (z * 0.007 + 0.6).sin() * 4.2;
    let at_tracks = (0.6_f32).sin() * 4.2;
    -70.0 + wave - at_tracks
}

fn valley_drop(x: f32, z: f32) -> f32 {
    let dx = (x - river_x(z)).abs();
    let t = 1.0 - smoothstep(3.4, 14.0, dx);
    let bowl = t * t * (3.0 - 2.0 * t);
    bowl * 1.12
}

fn on_river(x: f32, z: f32) -> bool {
    (x - river_x(z)).abs() < 7.5
}

/// 1 on the level ground around the station building and its forecourt.
fn station_pad(x: f32, z: f32) -> f32 {
    let across = 1.0 - smoothstep(8.5, 15.5, (x + 0.6).abs());
    let from_platform = smoothstep(-5.8, -7.4, z);
    let into_town = 1.0 - smoothstep(-17.0, -21.5, z);
    across * from_platform * into_town
}

/// Forecourt paving and the path that joins it to the high street.
fn on_station_approach(x: f32, z: f32) -> bool {
    let m = station_metrics();
    let court = (x - m.door_x).abs() < 4.6 && z < -7.2 && z > -13.5;
    let path = (x - m.door_x).abs() < 2.4 && z <= -12.2 && z > -15.2;
    court || path
}

fn in_town(x: f32, z: f32) -> bool {
    x.abs() < 58.0 && z < -12.5 && z > -62.0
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

fn field_cell(x: f32, z: f32) -> (i32, i32) {
    let warp_x = (z * 0.031).sin() * 7.0;
    let warp_z = (x * 0.027).sin() * 6.0;
    (
        ((x + warp_x) / 26.0).floor() as i32,
        ((z + warp_z) / 22.0).floor() as i32,
    )
}

fn ground_color(x: f32, z: f32, height: f32) -> [f32; 3] {
    let (fx, fz) = field_cell(x, z);
    let id = hash2(fx as f32 * 3.1, fz as f32 * 2.7);
    let pasture = [0.29, 0.40, 0.22];
    let rough = [0.33, 0.41, 0.20];
    let cool = [0.25, 0.37, 0.26];
    let hay = [0.46, 0.42, 0.24];
    let plough = [0.40, 0.30, 0.18];
    let mut color = if id < 0.52 {
        lerp(pasture, rough, id / 0.52)
    } else if id < 0.74 {
        lerp(rough, cool, (id - 0.52) / 0.22)
    } else if id < 0.88 {
        hay
    } else {
        plough
    };
    // A slow swell inside the field. No fine hash, so the colour does not shimmer.
    let drift = ((x * 0.04).sin() * (z * 0.035).cos()) * 0.5 + 0.5;
    color = lerp(color, [0.34, 0.42, 0.22], drift * 0.16);
    let hill = (height.abs() * 0.4).clamp(0.0, 1.0);
    color = lerp(color, [0.44, 0.42, 0.26], hill * 0.22);
    let dist = (x * x + z * z).sqrt();
    let fade = smoothstep(90.0, 150.0, dist);
    lerp(color, [0.50, 0.54, 0.38], fade * 0.32)
}

fn add_tracks(mesh: &mut MeshBuilder) {
    let ballast = [0.62, 0.58, 0.52];
    let sleeper = [0.45, 0.32, 0.22];
    let rail = [0.32, 0.33, 0.36];
    let mid_x = (TRACK_MIN + TRACK_MAX) * 0.5;
    let length = TRACK_MAX - TRACK_MIN;
    // Each road keeps its own bed. The six-foot is the gap between them,
    // which widened when the rails moved out to the platforms.
    let ballast_width = 1.8 * GAUGE + 0.35;
    let sleeper_width = 1.8 * GAUGE;
    for &z in &TRACK_Z {
        mesh.add_box(
            Vec3::new(mid_x, 0.07, z),
            Vec3::new(length, 0.14, ballast_width),
            ballast,
        );
        let mut x = TRACK_MIN + 0.4;
        while x < TRACK_MAX {
            mesh.add_box(
                Vec3::new(x, 0.18, z),
                Vec3::new(0.12, 0.06, sleeper_width),
                sleeper,
            );
            x += 0.48;
        }
        mesh.specular = 0.045;
        for side in [-1.0_f32, 1.0] {
            mesh.add_box(
                Vec3::new(mid_x, 0.27, z + side * HALF_GAUGE),
                Vec3::new(length, 0.06, 0.05),
                rail,
            );
        }
        mesh.specular = 0.0;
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
        if z.abs() < 7.4 || in_town(x, z) || on_station_approach(x, z) {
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
        if z.abs() < 6.6 || z.abs() > 16.0 || in_town(x, z) || on_station_approach(x, z) {
            continue;
        }
        add_bush(mesh, &mut rng, x, z);
    }

    for _ in 0..90 {
        let x = rng.range(-38.0, 38.0);
        let z = rng.range(-38.0, 38.0);
        if on_track_bed(z) || in_town(x, z) || on_station_approach(x, z) {
            continue;
        }
        add_flower(mesh, &mut rng, x, z);
    }

    for _ in 0..12 {
        let x = rng.range(-34.0, 34.0);
        let z = rng.range(-34.0, 34.0);
        if z.abs() < 7.2 || in_town(x, z) || on_station_approach(x, z) {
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
    add_horizon_woods(mesh);
}

/// Ground the lane, the river and the farm will occupy, so the new planting
/// does not have to be moved when those arrive.
fn reserved_ground(x: f32, z: f32) -> bool {
    if z.abs() < 8.0 || in_town(x, z) || on_station_approach(x, z) {
        return true;
    }
    if on_river(x, z) {
        return true;
    }
    if (x - 26.0).abs() < 8.0 && z < -16.0 && z > -44.0 {
        return true;
    }
    if on_country_lane(x, z) {
        return true;
    }
    if (-8.0..18.0).contains(&x) && (-92.0..-60.0).contains(&z) {
        return true;
    }
    false
}

fn add_horizon_woods(mesh: &mut MeshBuilder) {
    let mut rng = Rng(0x0A55_EED);
    let woods = [(-78.0, 48.0), (62.0, 55.0), (-48.0, 88.0), (18.0, -108.0), (88.0, -36.0)];
    for &(cx, cz) in &woods {
        for _ in 0..9 {
            let x = cx + rng.range(-11.0, 11.0);
            let z = cz + rng.range(-9.0, 9.0);
            if reserved_ground(x, z) {
                continue;
            }
            add_broadleaf(mesh, &mut rng, x, z, true);
        }
    }
    // A few hedgerows in the open fields, with a tree every so often.
    add_hedgerow(mesh, &mut rng, -36.0, 18.0, -36.0, 42.0);
    add_hedgerow(mesh, &mut rng, 40.0, 22.0, 72.0, 22.0);
    add_hedgerow(mesh, &mut rng, -55.0, -28.0, -55.0, 22.0);
    add_field_hedges(mesh);
}

fn add_field_hedges(mesh: &mut MeshBuilder) {
    let mut rng = Rng(0xF1E1_D500);
    let hedge = [0.15, 0.28, 0.14];
    let mut x = -96.0_f32;
    while x < 96.0 {
        let mut z = -108.0_f32;
        while z < 108.0 {
            let here = field_cell(x, z);
            if field_cell(x + 8.0, z) != here && !reserved_ground(x + 4.0, z) {
                let y = terrain_height(x + 4.0, z);
                mesh.add_foliage_ellipsoid(
                    Vec3::new(x + 4.0, y + 0.30, z),
                    Vec3::new(0.48, rng.range(0.26, 0.40), 0.36),
                    scale_color(hedge, rng.range(0.9, 1.08)),
                );
            }
            if field_cell(x, z + 8.0) != here && !reserved_ground(x, z + 4.0) {
                let y = terrain_height(x, z + 4.0);
                mesh.add_foliage_ellipsoid(
                    Vec3::new(x, y + 0.30, z + 4.0),
                    Vec3::new(0.36, rng.range(0.26, 0.40), 0.48),
                    scale_color(hedge, rng.range(0.9, 1.08)),
                );
            }
            z += 8.0;
        }
        x += 8.0;
    }
}

fn add_hedgerow(mesh: &mut MeshBuilder, rng: &mut Rng, x0: f32, z0: f32, x1: f32, z1: f32) {
    let hedge = [0.18, 0.32, 0.16];
    let span = Vec3::new(x1 - x0, 0.0, z1 - z0);
    let length = span.length().max(0.5);
    let dir = span / length;
    let mut t = 0.4;
    let mut n = 0;
    while t < length - 0.3 {
        let x = x0 + dir.x * t;
        let z = z0 + dir.z * t;
        t += rng.range(0.7, 1.15);
        n += 1;
        if reserved_ground(x, z) {
            continue;
        }
        let y = terrain_height(x, z);
        mesh.add_foliage_ellipsoid(
            Vec3::new(x, y + 0.28, z),
            Vec3::new(0.42, rng.range(0.28, 0.42), 0.36),
            scale_color(hedge, rng.range(0.85, 1.1)),
        );
        if n % 5 == 0 {
            add_tree(mesh, rng, x, z);
        }
    }
}

/// A place a tap can stand. The box is the tappable volume; trains are not
/// boxes, so a tap on a train hits the spot behind it.
pub struct Visit {
    pub name: &'static str,
    pub min: Vec3,
    pub max: Vec3,
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub hint: Vec3,
}

pub fn overview_view() -> (Vec3, f32, f32, f32) {
    (Vec3::new(-2.4, 2.2, -2.6), 0.18, 0.30, 34.0)
}

pub fn visits() -> [Visit; 7] {
        // The slab centre sits inside the building. Stand on the apron.
        let up_z = platform_inner_edge(TRACK_Z[1]) - 0.95;
        let down_z = platform_center_z(TRACK_Z[0]);
    let deck = DECK_Y + 0.2;
    [
        Visit {
            name: "up platform",
            min: Vec3::new(-14.0, 0.55, up_z - 2.4),
            max: Vec3::new(8.0, 2.3, up_z + 2.4),
            target: Vec3::new(-1.6, 1.05, up_z),
            yaw: 1.35,
            pitch: 0.16,
            distance: 5.2,
            hint: Vec3::new(-1.6, PLATFORM_TOP + 0.04, up_z),
        },
        Visit {
            name: "down platform",
            min: Vec3::new(-14.0, 0.55, down_z - 2.4),
            max: Vec3::new(8.0, 2.3, down_z + 2.4),
            target: Vec3::new(1.2, 1.05, down_z),
            yaw: -1.2,
            pitch: 0.16,
            distance: 5.2,
            hint: Vec3::new(1.2, PLATFORM_TOP + 0.04, down_z),
        },
        Visit {
            name: "footbridge",
            min: Vec3::new(BRIDGE_X - 1.3, deck - 0.4, -5.4),
            max: Vec3::new(BRIDGE_X + 1.3, deck + 1.3, 5.4),
            target: Vec3::new(BRIDGE_X, deck + 0.35, 0.0),
            yaw: 0.15,
            pitch: 0.28,
            distance: 8.5,
            hint: Vec3::new(BRIDGE_X, deck + 0.08, 0.0),
        },
        Visit {
            name: "stairs",
            min: Vec3::new(-11.3, 0.4, 3.2),
            max: Vec3::new(-7.6, 2.7, 5.8),
            target: Vec3::new(-9.6, 1.55, 4.45),
            yaw: -1.15,
            pitch: 0.38,
            distance: 7.5,
            hint: Vec3::new(-9.2, 1.15, 4.45),
        },
        Visit {
            name: "forecourt",
            min: Vec3::new(-5.2, 0.0, -14.2),
            max: Vec3::new(4.2, 2.6, -6.3),
            target: Vec3::new(-0.4, 1.35, -9.2),
            yaw: 3.1,
            pitch: 0.24,
            distance: 9.0,
            hint: Vec3::new(-0.4, 0.08, -10.2),
        },
        Visit {
            name: "village",
            min: Vec3::new(-22.0, 0.0, -19.6),
            max: Vec3::new(22.0, 2.2, -14.0),
            target: Vec3::new(2.0, 1.4, -16.8),
            yaw: 1.55,
            pitch: 0.22,
            distance: 12.0,
            hint: Vec3::new(2.0, 0.08, -16.8),
        },
        Visit {
            name: "lineside",
            min: Vec3::new(9.0, 0.0, 2.6),
            max: Vec3::new(18.0, 2.4, 5.6),
            target: Vec3::new(13.0, 1.15, 4.0),
            yaw: 1.6,
            pitch: 0.2,
            distance: 7.0,
            hint: Vec3::new(13.0, 0.06, 4.0),
        },
    ]
}

/// Closest visit volume the ray enters. `None` is open country or sky.
pub fn visit_hit(origin: Vec3, dir: Vec3) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (index, spot) in visits().iter().enumerate() {
        if let Some(t) = ray_aabb(origin, dir, spot.min, spot.max) {
            if t > 0.2 && best.map(|(_, prev)| t < prev).unwrap_or(true) {
                best = Some((index, t));
            }
        }
    }
    best.map(|(index, _)| index)
}

fn ray_aabb(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = 1.0e6_f32;
    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        if d.abs() < 1e-6 {
            if o < min[axis] || o > max[axis] {
                return None;
            }
            continue;
        }
        let mut t1 = (min[axis] - o) / d;
        let mut t2 = (max[axis] - o) / d;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }
    if tmax < 0.0 {
        None
    } else if tmin >= 0.0 {
        Some(tmin)
    } else {
        Some(tmax)
    }
}

pub fn hint_ring() -> crate::geom::MeshData {
    let mut mesh = MeshBuilder::new();
    let warm = [1.0, 0.94, 0.82];
    let n = 28;
    for i in 0..n {
        let a0 = i as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let inner = 0.62;
        let p = |a: f32, r: f32| Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        mesh.add_quad(
            p(a0, inner),
            p(a1, inner),
            p(a1, 1.0),
            p(a0, 1.0),
            warm,
            Vec3::new(0.0, -1.0, 0.0),
        );
    }
    mesh.finish()
}

fn on_track_bed(z: f32) -> bool {
    // Both roads, their ballast, and the six-foot between them.
    let reach = TRACK_Z[0].abs().max(TRACK_Z[1].abs()) + 1.45;
    z.abs() < reach
}

fn add_tree(mesh: &mut MeshBuilder, rng: &mut Rng, x: f32, z: f32) {
    if rng.f32() >= 0.46 {
        add_broadleaf(mesh, rng, x, z, false);
        return;
    }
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
    let foliage = scale_color([0.28, 0.48, 0.30], rng.range(0.85, 1.15));
    let mut y = ground + height * 0.55;
    let mut rad = rng.range(1.05, 1.45);
    for layer in 0..3 {
        let color = scale_color(foliage, 1.0 - layer as f32 * 0.08);
        mesh.add_foliage_cone(
            Vec3::new(x, y, z),
            Vec3::new(x, y + rad * 1.15, z),
            rad,
            14,
            color,
        );
        y += rad * 0.62;
        rad *= 0.68;
    }
}

fn add_broadleaf(mesh: &mut MeshBuilder, rng: &mut Rng, x: f32, z: f32, lod: bool) {
    let ground = terrain_height(x, z);
    let scale = rng.range(0.8, 1.25);
    let lean = Vec3::new(rng.range(-0.12, 0.12), 0.0, rng.range(-0.08, 0.08));
    let phase = rng.f32();
    let greens = [
        [0.30, 0.46, 0.20],
        [0.36, 0.52, 0.24],
        [0.26, 0.40, 0.18],
        [0.42, 0.50, 0.16],
        [0.24, 0.42, 0.30],
    ];
    let foliage = scale_color(greens[(rng.f32() * 5.0) as usize % 5], rng.range(0.88, 1.08));
    let trunk = [0.40, 0.28, 0.18];
    let height = rng.range(1.15, if lod { 2.2 } else { 2.6 }) * scale;
    let trunk_h = height * rng.range(0.38, 0.52);
    let base_r = rng.range(0.10, 0.16) * scale;
    let fork = Vec3::new(x, ground + trunk_h * 0.72, z) + lean * trunk_h;
    let crown_r = rng.range(0.7, 1.15) * scale * if lod { 1.35 } else { 1.0 };
    let crown = Vec3::new(x, ground + trunk_h + crown_r * 0.35, z) + lean * height;
    let top_y = crown.y + crown_r;

    let saved_mat = mesh.material;
    let saved_spec = mesh.specular;
    let saved_wrap = mesh.wrap;
    mesh.material = 5.0;
    mesh.wrap = phase;
    mesh.specular = 0.08;
    mesh.add_smooth_cone(
        Vec3::new(x, ground + 0.02, z),
        Vec3::new(x, ground + trunk_h * 0.28, z) + lean * 0.15,
        base_r * 1.9,
        if lod { 6 } else { 8 },
        trunk,
    );
    mesh.specular = 0.28;
    mesh.add_cylinder(
        Vec3::new(x, ground + trunk_h * 0.22, z),
        fork,
        base_r * 0.72,
        if lod { 6 } else { 8 },
        trunk,
    );
    let limbs = if lod { 2 } else { 2 + (rng.f32() > 0.45) as i32 };
    mesh.specular = 0.45;
    for _ in 0..limbs {
        let ang = rng.range(0.0, std::f32::consts::TAU);
        let reach = crown_r * rng.range(0.35, 0.7);
        let tip = crown
            + Vec3::new(ang.cos() * reach, rng.range(-0.1, 0.35) * crown_r, ang.sin() * reach);
        mesh.add_smooth_cone(tip, fork, base_r * 0.28, 6, scale_color(trunk, 0.85));
    }
    mesh.material = saved_mat;
    mesh.specular = saved_spec;
    mesh.wrap = saved_wrap;

    let blobs = if lod {
        3
    } else {
        4 + (rng.f32() * 3.0) as i32
    };
    for i in 0..blobs {
        let ang = rng.range(0.0, std::f32::consts::TAU);
        let dist = if i == 0 { 0.0 } else { crown_r * rng.range(0.15, 0.55) };
        let center = crown
            + Vec3::new(ang.cos() * dist, rng.range(-0.25, 0.35) * crown_r, ang.sin() * dist);
        mesh.add_crown_blob(
            center,
            Vec3::new(
                crown_r * rng.range(0.45, 0.75),
                crown_r * rng.range(0.38, 0.62),
                crown_r * rng.range(0.42, 0.7),
            ),
            crown,
            crown_r,
            foliage,
            rng.f32() * 8.0,
            ground,
            top_y,
            phase,
            lod,
        );
    }
}

fn add_bush(mesh: &mut MeshBuilder, rng: &mut Rng, x: f32, z: f32) {
    let y = terrain_height(x, z);
    let color = scale_color([0.34, 0.55, 0.26], rng.range(0.85, 1.1));
    mesh.add_foliage_ellipsoid(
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
pub const STATION_X0: f32 = -15.2;
pub const STATION_X1: f32 = 8.0;
/// Canopy stops short of the footbridge so the stairs never enter the roof.
const CANOPY_X0: f32 = -5.6;
const CANOPY_X1: f32 = 6.4;
pub const BRIDGE_X: f32 = -12.3;
pub const LANDING_HALF_X: f32 = 1.15;
/// 18 risers. The walking surface is the top of the deck slab, 0.06 above
/// `DECK_Y`, so each riser is (2.58 − 0.62) / 18 ≈ 0.109.
pub const FLIGHT_STEPS: i32 = 19;
/// Going. With the riser above, the pitch is about 33°.
pub const FLIGHT_RUN: f32 = 0.170;
/// Landing centre, out from the slab face onto the platform. The landings
/// stay put when the rails move; this is where they already stood.
pub const BRIDGE_LANDING: f32 = 2.10;

pub fn bridge_landing_z(track_z: f32) -> f32 {
    platform_inner_edge(track_z) + track_z.signum() * BRIDGE_LANDING
}
pub const CANOPY_COLUMNS_X: [f32; 5] = [-4.4, -1.8, 0.8, 3.4, 5.6];
/// An outer signal whose next post is most of a circuit away protects only
/// this far. A starter's section ends at the next outer post, which is closer.
const BLOCK_CLEAR: f32 = 68.0;
/// The station-end pair stays where the home stood before it was shifted
/// outward. The outer post beyond that pair, on both roads, is this much
/// further from the station than that distant used to be.
const OUTER_EXTRA: f32 = 10.0;
const WEST_END_X: f32 = STATION_X0 - 1.5;
const EAST_END_X: f32 = STATION_X1 + 1.8;
/// Outer block posts, one position for both roads. The approach road reads
/// it as the distant; the departure road reads it as the block beyond the starter.
const WEST_OUTER_X: f32 = -32.0 - OUTER_EXTRA;
const EAST_OUTER_X: f32 = 34.0 + OUTER_EXTRA;
/// How far short of a red post a train stops.
const SIGNAL_STAND_OFF: f32 = 3.2;

struct SignalPlace {
    x: f32,
    z: f32,
    /// +1 or -1: the way the lamp faces, toward approaching trains.
    face_x: f32,
    track_z: f32,
}

/// Each road has the same four posts: an outer signal on the approach, the
/// home, the starter, and an outer signal beyond the starter. The two outer
/// positions are shared, so both tracks carry a post there. Every post stands
/// on the left of its own road and faces that road's trains.
fn signal_places() -> Vec<SignalPlace> {
    let beside = 1.9;
    let mut places = Vec::new();
    let near_z = TRACK_Z[0] + beside;
    // Road running toward +X. Left is +Z. Order is the order trains meet them.
    for x in [WEST_OUTER_X, WEST_END_X, EAST_END_X, EAST_OUTER_X] {
        places.push(SignalPlace {
            x,
            z: near_z,
            face_x: -1.0,
            track_z: TRACK_Z[0],
        });
    }
    let far_z = TRACK_Z[1] - beside;
    // Road running toward -X. Left is -Z. Trains meet the east outer first.
    for x in [EAST_OUTER_X, EAST_END_X, WEST_END_X, WEST_OUTER_X] {
        places.push(SignalPlace {
            x,
            z: far_z,
            face_x: 1.0,
            track_z: TRACK_Z[1],
        });
    }
    places
}

#[derive(Clone, Copy)]
struct Opening {
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
}

fn add_pierced_wall(
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    z: f32,
    thick: f32,
    holes: &[Opening],
    color: [f32; 3],
) {
    let mut holes = holes.to_vec();
    holes.sort_by(|a, b| a.x0.partial_cmp(&b.x0).unwrap_or(std::cmp::Ordering::Equal));
    let mut cursor = x0;
    for hole in &holes {
        if hole.x0 > cursor + 0.02 {
            mesh.add_box(
                Vec3::new((cursor + hole.x0) * 0.5, (y0 + y1) * 0.5, z),
                Vec3::new(hole.x0 - cursor, y1 - y0, thick),
                color,
            );
        }
        if hole.y0 > y0 + 0.02 {
            mesh.add_box(
                Vec3::new((hole.x0 + hole.x1) * 0.5, (y0 + hole.y0) * 0.5, z),
                Vec3::new(hole.x1 - hole.x0, hole.y0 - y0, thick),
                color,
            );
        }
        if y1 > hole.y1 + 0.02 {
            mesh.add_box(
                Vec3::new((hole.x0 + hole.x1) * 0.5, (hole.y1 + y1) * 0.5, z),
                Vec3::new(hole.x1 - hole.x0, y1 - hole.y1, thick),
                color,
            );
        }
        cursor = hole.x1.max(cursor);
    }
    if x1 > cursor + 0.02 {
        mesh.add_box(
            Vec3::new((cursor + x1) * 0.5, (y0 + y1) * 0.5, z),
            Vec3::new(x1 - cursor, y1 - y0, thick),
            color,
        );
    }
}

fn add_swung_leaf(
    mesh: &mut MeshBuilder,
    hinge: Vec3,
    closed: Vec3,
    yaw: f32,
    width: f32,
    height: f32,
    color: [f32; 3],
) {
    let (s, c) = yaw.sin_cos();
    let along = Vec3::new(closed.x * c + closed.z * s, 0.0, -closed.x * s + closed.z * c);
    let normal = Vec3::new(-along.z, 0.0, along.x);
    let center = hinge + along * (width * 0.5);
    mesh.add_oriented_box(
        center,
        along,
        Vec3::Y,
        normal,
        Vec3::new(width, height, 0.045),
        color,
    );
    // A raised panel, so the leaf reads as a door rather than a plank.
    mesh.add_oriented_box(
        center + normal * 0.012,
        along,
        Vec3::Y,
        normal,
        Vec3::new(width * 0.72, height * 0.72, 0.02),
        scale_color(color, 0.82),
    );
}

fn add_segmental_arch(
    mesh: &mut MeshBuilder,
    x: f32,
    spring_y: f32,
    z: f32,
    face: f32,
    width: f32,
    stone: [f32; 3],
) {
    let saved = mesh.material;
    let radius = width * 0.55;
    let voussoirs = 7;
    mesh.material = 3.4;
    for i in 0..voussoirs {
        let a = std::f32::consts::PI * (i as f32 + 0.5) / voussoirs as f32;
        let px = x + radius * a.cos();
        let py = spring_y + radius * a.sin() * 0.55;
        // Keyed a little into the wall and standing proud of it, so the
        // voussoir does not share a face with the brick.
        mesh.add_box(
            Vec3::new(px, py, z + face * 0.015),
            Vec3::new(0.16, 0.14, 0.06),
            [0.52, 0.18, 0.13],
        );
    }
    mesh.material = 0.0;
    mesh.add_box(
        Vec3::new(x, spring_y + radius * 0.58, z + face * 0.03),
        Vec3::new(0.18, 0.22, 0.07),
        stone,
    );
    mesh.material = saved;
}

fn add_sash_opening(
    mesh: &mut MeshBuilder,
    glass: &mut MeshBuilder,
    x: f32,
    y: f32,
    z_outer: f32,
    face: f32,
    w: f32,
    h: f32,
    stone: [f32; 3],
    frame: [f32; 3],
) {
    let hw = w * 0.5;
    let hh = h * 0.5;
    mesh.material = 0.0;
    mesh.add_box(
        Vec3::new(x, y - hh - 0.04, z_outer + face * 0.03),
        Vec3::new(w + 0.16, 0.08, 0.10),
        stone,
    );
    add_segmental_arch(mesh, x, y + hh - 0.02, z_outer, face, w, stone);
    let bar = [0.16, 0.16, 0.17];
    mesh.specular = 0.15;
    mesh.add_box(
        Vec3::new(x, y, z_outer + face * 0.02),
        Vec3::new(0.035, h, 0.04),
        bar,
    );
    mesh.add_box(
        Vec3::new(x, y, z_outer + face * 0.02),
        Vec3::new(w, 0.035, 0.04),
        bar,
    );
    mesh.specular = 0.0;
    mesh.add_box(
        Vec3::new(x, y, z_outer + face * 0.015),
        Vec3::new(w + 0.06, 0.04, 0.05),
        frame,
    );
    let _ = frame;
    glass.material = 1.35;
    glass.specular = 0.55;
    let gz = z_outer + face * 0.01;
    let c = Vec3::new(x, y, gz);
    glass.add_quad(
        c + Vec3::new(-hw + 0.02, -hh + 0.02, 0.0),
        c + Vec3::new(hw - 0.02, -hh + 0.02, 0.0),
        c + Vec3::new(hw - 0.02, hh - 0.02, 0.0),
        c + Vec3::new(-hw + 0.02, hh - 0.02, 0.0),
        [0.10, 0.13, 0.16],
        c - Vec3::new(0.0, 0.0, face),
    );
    glass.material = 0.0;
    glass.specular = 0.0;
}

/// A lettered board. `normal` points out of the lettered face, `right` runs
/// along the text toward the viewer's right.
#[derive(Clone, Copy)]
pub struct SignBoard {
    pub center: Vec3,
    pub normal: Vec3,
    pub right: Vec3,
    pub width: f32,
    pub height: f32,
}

/// Station name over the forecourt entrance, above the porch cornice.
pub fn entrance_board() -> SignBoard {
    let m = station_metrics();
    SignBoard {
        center: Vec3::new(m.door_x, m.floor_y + 2.68, m.back_z - 0.98),
        normal: Vec3::new(0.0, 0.0, -1.0),
        right: Vec3::new(-1.0, 0.0, 0.0),
        width: 2.36,
        height: 0.52,
    }
}

/// Booking-office fascia over the ticket window, and the way out to the trains.
pub fn hall_signs() -> [SignBoard; 2] {
    let m = station_metrics();
    let y0 = m.floor_y;
    let counter = Vec3::new(m.door_x + 1.35, y0 + 0.52, m.bz);
    // The window frame's outer face is 0.21 toward the hall from the counter centre.
    let window_face_x = counter.x - 0.21;
    let window_top = counter.y + 0.895;
    let inset = 0.20;
    let lining = 0.04;
    let room_face_z = m.front_z - inset - lining * 0.5;
    [
        SignBoard {
            center: Vec3::new(window_face_x - 0.04, window_top + 0.15, counter.z),
            normal: Vec3::new(-1.0, 0.0, 0.0),
            right: Vec3::Z,
            width: 0.88,
            height: 0.16,
        },
        SignBoard {
            center: Vec3::new(m.door_x, y0 + 1.70 + 0.16, room_face_z - 0.04),
            normal: Vec3::new(0.0, 0.0, -1.0),
            right: Vec3::new(-1.0, 0.0, 0.0),
            width: 1.16,
            height: 0.14,
        },
    ]
}

fn add_framed_sign(mesh: &mut MeshBuilder, board: &SignBoard) {
    let normal = board.normal.normalize();
    let right = board.right.normalize();
    let green = [31.0 / 255.0, 94.0 / 255.0, 58.0 / 255.0];
    let cream = [0.93, 0.90, 0.82];
    let depth = 0.04;
    // Moulding sits a little behind the panel, so the two faces do not meet.
    mesh.add_oriented_box(
        board.center - normal * 0.010,
        right,
        Vec3::Y,
        normal,
        Vec3::new(board.width + 0.06, board.height + 0.06, depth),
        cream,
    );
    mesh.add_oriented_box(
        board.center,
        right,
        Vec3::Y,
        normal,
        Vec3::new(board.width, board.height, depth),
        green,
    );
}

fn add_station_shell(
    mesh: &mut MeshBuilder,
    glass: &mut MeshBuilder,
    brick: [f32; 3],
    _brick_dark: [f32; 3],
    yellow: [f32; 3],
    stone: [f32; 3],
    iron: [f32; 3],
    wood: [f32; 3],
    door_paint: [f32; 3],
) {
    let m = station_metrics();
    let x0 = m.bx - m.bw * 0.5;
    let x1 = m.bx + m.bw * 0.5;
    let y0 = m.floor_y;
    let y1 = m.floor_y + m.bh;
    let thick = 0.16;
    let door_half = 0.50;
    let door_y0 = y0 + 0.02;
    let door_y1 = y0 + 1.70;
    let opening = Opening {
        x0: m.door_x - door_half,
        x1: m.door_x + door_half,
        y0: door_y0,
        y1: door_y1,
    };
    mesh.material = 3.0;
    // Same three centres on both elevations, so each upper window sits on
    // the door or window below it.
    let bays = station_bay_x(m.door_x);
    // Platform-side sashes, same openings as the glass drawn on that face.
    let front_low = |cx: f32| Opening {
        x0: cx - 0.33,
        x1: cx + 0.33,
        y0: y0 + 0.75,
        y1: y0 + 1.55,
    };
    let front_up = |cx: f32| Opening {
        x0: cx - 0.33,
        x1: cx + 0.33,
        y0: y0 + 1.95,
        y1: y0 + 2.75,
    };
    // Split at the door head so an upper sash above the door does not share
    // an x-range with the doorway in one wall.
    add_pierced_wall(
        mesh,
        x0,
        x1,
        y0,
        y0 + 1.85,
        m.front_z - thick * 0.5,
        thick,
        &[front_low(bays[0]), opening, front_low(bays[2])],
        brick,
    );
    add_pierced_wall(
        mesh,
        x0,
        x1,
        y0 + 1.85,
        y1,
        m.front_z - thick * 0.5,
        thick,
        &[front_up(bays[0]), front_up(bays[1]), front_up(bays[2])],
        brick,
    );
    let win_w = 0.70;
    let lower = |cx: f32| Opening {
        x0: cx - win_w * 0.5,
        x1: cx + win_w * 0.5,
        y0: y0 + 0.55,
        y1: y0 + 1.85,
    };
    let upper = |cx: f32| Opening {
        x0: cx - 0.32,
        x1: cx + 0.32,
        y0: y0 + 2.15,
        y1: y0 + 3.00,
    };
    let back_low_y1 = y0 + 2.05;
    add_pierced_wall(
        mesh,
        x0,
        x1,
        y0,
        back_low_y1,
        m.back_z + thick * 0.5,
        thick,
        &[lower(bays[0]), opening, lower(bays[2])],
        brick,
    );
    add_pierced_wall(
        mesh,
        x0,
        x1,
        back_low_y1,
        y1,
        m.back_z + thick * 0.5,
        thick,
        &[upper(bays[0]), upper(bays[1]), upper(bays[2])],
        brick,
    );
    mesh.add_box(
        Vec3::new(x0 + thick * 0.5, (y0 + y1) * 0.5, m.bz),
        Vec3::new(thick, y1 - y0, m.bd - thick),
        brick,
    );
    mesh.add_box(
        Vec3::new(x1 - thick * 0.5, (y0 + y1) * 0.5, m.bz),
        Vec3::new(thick, y1 - y0, m.bd - thick),
        brick,
    );

    // Plinth and string courses stay on the outside, and stop at the doors.
    let plinth = scale_color(brick, 0.72);
    mesh.material = 3.15;
    let door_gap = (opening.x0 - 0.05, opening.x1 + 0.05);
    let win_gap = |cx: f32, half: f32| (cx - half, cx + half);
    // Bottom of the course sits a couple of centimetres into the platform
    // so the plinth meets the paving with no crack and no shared face.
    add_course(
        mesh, x0, x1, m.back_z, m.front_z, y0 + 0.16, 0.44, 0.045, &[door_gap], plinth,
    );
    mesh.material = 3.0;
    add_course(
        mesh,
        x0,
        x1,
        m.back_z,
        m.front_z,
        y0 + 1.15,
        0.22,
        0.032,
        &[
            win_gap(bays[0], 0.42),
            door_gap,
            win_gap(bays[2], 0.42),
        ],
        yellow,
    );
    add_course(
        mesh,
        x0,
        x1,
        m.back_z,
        m.front_z,
        y0 + 2.45,
        0.18,
        0.032,
        &[
            win_gap(bays[0], 0.40),
            win_gap(bays[1], 0.40),
            win_gap(bays[2], 0.40),
        ],
        yellow,
    );

    // Both doors swing inward, into the same hall.
    let leaf_h = door_y1 - door_y0;
    let leaf_w = door_half - 0.03;
    let leaf_y = (door_y0 + door_y1) * 0.5;
    let paint = scale_color(door_paint, 0.85);
    mesh.material = 0.0;
    // Platform side: inward is -Z.
    add_swung_leaf(
        mesh,
        Vec3::new(opening.x0, leaf_y, m.front_z - thick - 0.02),
        Vec3::X,
        1.15,
        leaf_w,
        leaf_h,
        paint,
    );
    add_swung_leaf(
        mesh,
        Vec3::new(opening.x1, leaf_y, m.front_z - thick - 0.02),
        -Vec3::X,
        -1.15,
        leaf_w,
        leaf_h,
        paint,
    );
    // Forecourt side: inward is +Z.
    add_swung_leaf(
        mesh,
        Vec3::new(opening.x0, leaf_y, m.back_z + thick + 0.02),
        Vec3::X,
        -1.15,
        leaf_w,
        leaf_h,
        paint,
    );
    add_swung_leaf(
        mesh,
        Vec3::new(opening.x1, leaf_y, m.back_z + thick + 0.02),
        -Vec3::X,
        1.15,
        leaf_w,
        leaf_h,
        paint,
    );
    add_lintel(
        mesh,
        Vec3::new(m.door_x, door_y1 + 0.06, m.front_z + 0.045),
        1.0,
        true,
        door_half * 2.0,
    );

    let frame = [0.90, 0.88, 0.82];
    for cx in [bays[0], bays[2]] {
        add_sash_opening(
            mesh,
            glass,
            cx,
            y0 + 1.20,
            m.back_z,
            -1.0,
            win_w,
            1.30,
            stone,
            frame,
        );
    }
    for cx in bays {
        add_sash_opening(
            mesh,
            glass,
            cx,
            y0 + 2.58,
            m.back_z,
            -1.0,
            0.64,
            0.85,
            stone,
            frame,
        );
    }

    // Projecting porch on the forecourt side, with steps down off the platform.
    let porch_z = m.back_z - 0.55;
    mesh.material = 0.0;
    for sx in [-1.05_f32, 1.05] {
        mesh.add_box(
            Vec3::new(m.door_x + sx, y0 + 0.95, porch_z),
            Vec3::new(0.28, 1.90, 0.28),
            stone,
        );
    }
    add_segmental_arch(mesh, m.door_x, door_y1 - 0.05, porch_z, -1.0, 1.7, stone);
    mesh.add_box(
        Vec3::new(m.door_x, y0 + 2.28, porch_z),
        Vec3::new(2.5, 0.16, 0.70),
        stone,
    );
    // Name board, just above and in front of the cornice.
    add_framed_sign(mesh, &entrance_board());
    // A few iron columns under the cornice, the small porte-cochere.
    mesh.specular = 0.08;
    for sx in [-0.85_f32, 0.85] {
        mesh.add_cylinder(
            Vec3::new(m.door_x + sx, y0, m.back_z - 0.85),
            Vec3::new(m.door_x + sx, y0 + 2.18, m.back_z - 0.85),
            0.045,
            12,
            iron,
        );
    }
    mesh.specular = 0.0;
    // Steps from the platform edge down toward the forecourt.
    let step_rise = 0.155;
    let step_run = 0.30;
    for i in 0..4 {
        let top = y0 - i as f32 * step_rise;
        let z = m.back_z - 1.15 - i as f32 * step_run;
        mesh.add_box(
            Vec3::new(m.door_x, top - step_rise * 0.5, z),
            Vec3::new(2.3, step_rise, step_run * 0.96),
            stone,
        );
    }

    add_booking_hall(mesh, &m, opening, wood, stone);
    mesh.material = 0.0;
}

/// A band on the outside of the four walls. `project` is how far the outer
/// face stands proud of the brick; a little of the band is buried in the
/// wall so the two faces are not the same plane.
fn add_course(
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    y: f32,
    height: f32,
    project: f32,
    gaps: &[(f32, f32)],
    color: [f32; 3],
) {
    let embed = 0.025;
    let span = project + embed;
    // Centre sits `shift` outward of the wall face.
    let shift = (project - embed) * 0.5;
    let z_mid = (z0 + z1) * 0.5;
    let side_len = (z1 - z0) - 0.20;
    mesh.add_box(
        Vec3::new(x0 - shift, y, z_mid),
        Vec3::new(span, height, side_len),
        color,
    );
    mesh.add_box(
        Vec3::new(x1 + shift, y, z_mid),
        Vec3::new(span, height, side_len),
        color,
    );
    let mut gaps = gaps.to_vec();
    gaps.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    // Back face is z0 (outward −Z); front face is z1 (outward +Z).
    for (face, outward) in [(z0, -1.0_f32), (z1, 1.0)] {
        let edge = face + outward * shift;
        let mut cursor = x0;
        for (a, b) in &gaps {
            if *a > cursor + 0.04 {
                mesh.add_box(
                    Vec3::new((cursor + *a) * 0.5, y, edge),
                    Vec3::new(*a - cursor, height, span),
                    color,
                );
            }
            cursor = (*b).max(cursor);
        }
        if x1 > cursor + 0.04 {
            mesh.add_box(
                Vec3::new((cursor + x1) * 0.5, y, edge),
                Vec3::new(x1 - cursor, height, span),
                color,
            );
        }
    }
}

fn add_booking_hall(
    mesh: &mut MeshBuilder,
    m: &StationMetrics,
    door: Opening,
    wood: [f32; 3],
    stone: [f32; 3],
) {
    let inset = 0.20;
    let ix0 = m.bx - m.bw * 0.5 + inset;
    let ix1 = m.bx + m.bw * 0.5 - inset;
    let iz0 = m.back_z + inset;
    let iz1 = m.front_z - inset;
    let y0 = m.floor_y + 0.04;
    let cream = [0.80, 0.76, 0.64];
    let green = [0.38, 0.48, 0.40];
    let dado = y0 + 1.05;
    mesh.material = 0.0;
    // Boards, just above the platform slab so the two faces do not fight.
    mesh.add_box(
        Vec3::new(m.bx, y0, m.bz),
        Vec3::new(m.bw - 0.5, 0.04, m.bd - 0.5),
        [0.52, 0.36, 0.24],
    );
    // Painted walls, gapped at both doors.
    let lining = 0.04;
    let door_low = Opening {
        y1: dado,
        ..door
    };
    let door_high = Opening {
        y0: dado,
        y1: door.y1,
        ..door
    };
    let sash = |cx: f32, y_a: f32, y_b: f32| Opening {
        x0: cx - 0.33,
        x1: cx + 0.33,
        y0: y_a,
        y1: y_b,
    };
    let bays = station_bay_x(m.door_x);
    let front_low = [
        sash(bays[0], m.floor_y + 0.75, m.floor_y + 1.55),
        door_low,
        sash(bays[2], m.floor_y + 0.75, m.floor_y + 1.55),
    ];
    let front_up = [
        sash(bays[0], m.floor_y + 1.95, m.floor_y + 2.75),
        sash(bays[1], m.floor_y + 1.95, m.floor_y + 2.75),
        sash(bays[2], m.floor_y + 1.95, m.floor_y + 2.75),
    ];
    let back_low = [
        sash(bays[0], m.floor_y + 0.55, m.floor_y + 1.85),
        door_low,
        sash(bays[2], m.floor_y + 0.55, m.floor_y + 1.85),
    ];
    let back_up = [
        sash(bays[0], m.floor_y + 2.15, m.floor_y + 3.00),
        sash(bays[1], m.floor_y + 2.15, m.floor_y + 3.00),
        sash(bays[2], m.floor_y + 2.15, m.floor_y + 3.00),
    ];
    add_pierced_wall(mesh, ix0, ix1, y0, dado, iz1, lining, &front_low, cream);
    add_pierced_wall(
        mesh,
        ix0,
        ix1,
        dado - 0.012,
        m.floor_y + 1.88,
        iz1,
        lining,
        &[door_high],
        green,
    );
    add_pierced_wall(
        mesh,
        ix0,
        ix1,
        m.floor_y + 1.88,
        y0 + 2.86,
        iz1,
        lining,
        &front_up,
        green,
    );
    add_pierced_wall(mesh, ix0, ix1, y0, dado, iz0, lining, &back_low, cream);
    add_pierced_wall(
        mesh,
        ix0,
        ix1,
        dado - 0.012,
        m.floor_y + 2.02,
        iz0,
        lining,
        &[door_high],
        green,
    );
    add_pierced_wall(
        mesh,
        ix0,
        ix1,
        m.floor_y + 2.02,
        y0 + 2.86,
        iz0,
        lining,
        &back_up,
        green,
    );
    mesh.add_box(
        Vec3::new(ix0, (y0 + dado) * 0.5, m.bz),
        Vec3::new(lining, dado - y0, iz1 - iz0),
        cream,
    );
    mesh.add_box(
        Vec3::new(ix0, dado + 0.64, m.bz),
        Vec3::new(lining, 1.32, iz1 - iz0),
        green,
    );
    mesh.add_box(
        Vec3::new(ix1, (y0 + dado) * 0.5, m.bz),
        Vec3::new(lining, dado - y0, iz1 - iz0),
        cream,
    );
    mesh.add_box(
        Vec3::new(ix1, dado + 0.64, m.bz),
        Vec3::new(lining, 1.32, iz1 - iz0),
        green,
    );
    // Ticket window in the right-hand wall, set proud of the paint.
    let counter = Vec3::new(m.door_x + 1.35, y0 + 0.52, m.bz);
    mesh.add_box(counter, Vec3::new(0.42, 1.00, 1.15), wood);
    mesh.add_box(
        counter + Vec3::new(-0.18, 0.62, 0.0),
        Vec3::new(0.06, 0.55, 0.72),
        [0.20, 0.16, 0.13],
    );
    mesh.add_box(
        counter + Vec3::new(-0.22, 0.62, 0.0),
        Vec3::new(0.02, 0.38, 0.52),
        [0.16, 0.20, 0.22],
    );
    for board in hall_signs() {
        add_framed_sign(mesh, &board);
    }
    // Bench along the other side.
    add_bench(
        mesh,
        Vec3::new(m.door_x - 1.45, m.floor_y, m.bz + 0.15),
        wood,
        [0.16, 0.16, 0.17],
        1.0,
    );
    // Clock and a notice, on the forecourt wall beside the rear door,
    // so they show through the platform doorway.
    mesh.add_cylinder(
        Vec3::new(m.door_x + 1.15, y0 + 1.85, iz0 + 0.05),
        Vec3::new(m.door_x + 1.15, y0 + 1.85, iz0 + 0.12),
        0.16,
        16,
        [0.93, 0.90, 0.82],
    );
    mesh.add_box(
        Vec3::new(m.door_x - 1.2, y0 + 1.7, iz0 + 0.07),
        Vec3::new(0.55, 0.7, 0.03),
        [0.15, 0.32, 0.22],
    );
    // Shade around the lamp. The bulb itself is drawn emissive each frame.
    mesh.add_cylinder(
        m.lamp + Vec3::Y * 0.02,
        m.lamp + Vec3::Y * 0.16,
        0.16,
        12,
        [0.72, 0.58, 0.36],
    );
    let _ = stone;
}

fn add_station(mesh: &mut MeshBuilder, glass: &mut MeshBuilder) {
    let brick = [0.62, 0.30, 0.22];
    let brick_dark = [0.48, 0.22, 0.18];
    let yellow = [0.78, 0.64, 0.38];
    let slate = [0.30, 0.34, 0.40];
    let stone = [0.74, 0.71, 0.66];
    let coping = [0.91, 0.89, 0.83];
    let iron = [0.16, 0.17, 0.19];
    let wood = [0.46, 0.30, 0.18];
    let door = [0.32, 0.18, 0.12];

    // Main platform on the outer side of the far road. Deep enough that the
    // building sits back and the canopy covers a real apron in front of it.
    let track = TRACK_Z[1];
    let platform_top = PLATFORM_TOP;
    let inner_z = platform_inner_edge(track);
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

    // Two-storey brick building, hollow so both doors open into one hall.
    let metrics = station_metrics();
    let bx = metrics.bx;
    let bz = metrics.bz;
    let bw = metrics.bw;
    let bd = metrics.bd;
    let bh = metrics.bh;
    let by = platform_top + bh * 0.5;
    add_station_shell(
        mesh, glass, brick, brick_dark, yellow, stone, iron, wood, door,
    );
    mesh.material = 3.0;
    // Quoins stand 4 cm proud of both faces, clear of the string course.
    for sx in [-1.0_f32, 1.0] {
        for sz in [-1.0_f32, 1.0] {
            mesh.add_box(
                Vec3::new(
                    bx + sx * (bw * 0.5 + 0.02),
                    by,
                    bz + sz * (bd * 0.5 + 0.02),
                ),
                Vec3::new(0.24, bh + 0.02, 0.24),
                yellow,
            );
        }
    }
    // Platform sashes, the same transparent glazing as the forecourt side.
    let wall_face = bz + bd * 0.5;
    let sash_frame = [0.90, 0.88, 0.82];
    mesh.material = 0.0;
    let bays = station_bay_x(metrics.door_x);
    for (i, &x) in bays.iter().enumerate() {
        add_sash_opening(
            mesh,
            glass,
            x,
            platform_top + 2.35,
            wall_face,
            1.0,
            0.66,
            0.80,
            stone,
            sash_frame,
        );
        if i != 1 {
            add_sash_opening(
                mesh,
                glass,
                x,
                platform_top + 1.15,
                wall_face,
                1.0,
                0.66,
                0.80,
                stone,
                sash_frame,
            );
        }
    }
    // A shelf in the corner, so the left-hand platform window looks into a room.
    let shelf_x = bx - bw * 0.5 + 0.55;
    let shelf_z = bz + 0.15;
    for sy in [0.55_f32, 0.95, 1.35] {
        mesh.add_box(
            Vec3::new(shelf_x, platform_top + sy, shelf_z),
            Vec3::new(0.55, 0.035, 0.28),
            wood,
        );
    }
    mesh.add_box(
        Vec3::new(shelf_x, platform_top + 0.95, shelf_z - 0.12),
        Vec3::new(0.50, 1.70, 0.04),
        scale_color(wood, 0.75),
    );

    // Pitched slate roof with a ridge along the platform.
    mesh.material = 2.0;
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
        Some(brick),
    );
    mesh.material = 3.0;
    // Stacks sit in the piers between the bays, clear of the windows.
    let stacks = station_bay_x(metrics.door_x);
    for cx in [(stacks[0] + stacks[1]) * 0.5, (stacks[1] + stacks[2]) * 0.5] {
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
    mesh.material = 0.0;

    // Canopy on cast-iron columns, over the open apron. It ends well before
    // the footbridge stairs.
    let canopy_y = platform_top + 2.55;
    let canopy_z = (inner_z - 1.7 + inner_z + 0.05) * 0.5;
    let canopy_depth = (inner_z + 0.05) - (inner_z - 1.75);
    // Corrugated iron, the usual sheet for a small Southern canopy.
    mesh.material = 4.0;
    mesh.add_box(
        Vec3::new((CANOPY_X0 + CANOPY_X1) * 0.5, canopy_y, canopy_z),
        Vec3::new(CANOPY_X1 - CANOPY_X0, 0.1, canopy_depth),
        [0.58, 0.60, 0.58],
    );
    mesh.material = 0.0;
    let col_z = inner_z - 0.55;
    mesh.specular = 0.04;
    for col_x in CANOPY_COLUMNS_X {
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
    add_station_clock(mesh, &station_clocks()[0]);

    // Lamp, bench, and a name board on the open part of the platform,
    // in front of the building and back from the coping. The lamp sits in a
    // gap between canopy columns, off the clock's line, so it does not hide
    // the dial when you look along the platform.
    let lamp_x = 2.1;
    let lamp_z = inner_z - 0.55;
    mesh.add_cylinder(
        Vec3::new(lamp_x, platform_top, lamp_z),
        Vec3::new(lamp_x, platform_top + 1.55, lamp_z),
        0.04,
        16,
        iron,
    );
    mesh.specular = 0.0;
    mesh.add_box(
        Vec3::new(lamp_x, platform_top + 1.66, lamp_z),
        Vec3::new(0.22, 0.16, 0.22),
        [0.95, 0.84, 0.45],
    );
    mesh.specular = 0.04;
    mesh.add_box(
        Vec3::new(lamp_x, platform_top + 1.76, lamp_z),
        Vec3::new(0.28, 0.045, 0.28),
        iron,
    );
    mesh.specular = 0.0;
    // Sitters look toward +Z, which is the rails on this side of the line.
    add_bench(
        mesh,
        Vec3::new(-3.8, platform_top, inner_z - 1.15),
        wood,
        iron,
        1.0,
    );
    add_nameboards(mesh);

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
    gable: Option<[f32; 3]>,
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
    if let Some(gable_color) = gable {
        let saved = mesh.material;
        mesh.material = 3.0;
        mesh.add_tri(a0, r0, b0, gable_color, interior);
        mesh.add_tri(b1, r1, a1, gable_color, interior);
        mesh.material = saved;
    } else {
        mesh.add_tri(a0, r0, b0, color, interior);
        mesh.add_tri(b1, r1, a1, color, interior);
    }
    // A ridge-tile cap, only on roofs that asked for the slate material.
    if (mesh.material - 2.0).abs() < 0.15 {
        let saved = mesh.material;
        mesh.material = 2.5;
        mesh.add_box(
            Vec3::new((x0 + x1) * 0.5, y_ridge + 0.055, z_ridge),
            Vec3::new((x1 - x0).abs() + 0.08, 0.11, 0.38),
            scale_color(color, 0.78),
        );
        mesh.material = saved;
    }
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

/// A running-in board. The lettered face is a textured quad drawn separately;
/// this mesh is the plain body and the posts, so the back stays unlettered.
/// `face` is +1 when that face points toward +Z.
pub struct NameboardFace {
    pub center: Vec3,
    /// +1 toward +Z, -1 toward -Z.
    pub face: f32,
}

pub const NAMEBOARD_W: f32 = 4.2;
pub const NAMEBOARD_H: f32 = 0.62;

pub fn nameboard_faces() -> [NameboardFace; 2] {
    let y = PLATFORM_TOP + 1.72;
    let set_back = 1.35;
    [
        NameboardFace {
            center: Vec3::new(
                4.6,
                y,
                platform_inner_edge(TRACK_Z[1]) + TRACK_Z[1].signum() * set_back,
            ),
            face: 1.0,
        },
        NameboardFace {
            center: Vec3::new(
                4.6,
                y,
                platform_inner_edge(TRACK_Z[0]) + TRACK_Z[0].signum() * set_back,
            ),
            face: -1.0,
        },
    ]
}

fn add_nameboards(mesh: &mut MeshBuilder) {
    for board in nameboard_faces() {
        add_nameboard(mesh, board.center);
    }
}

fn add_nameboard(mesh: &mut MeshBuilder, center: Vec3) {
    let green = [31.0 / 255.0, 94.0 / 255.0, 58.0 / 255.0];
    let post = [0.10, 0.11, 0.12];
    let platform_top = PLATFORM_TOP;
    mesh.add_box(center, Vec3::new(NAMEBOARD_W, NAMEBOARD_H, 0.055), green);
    let board_bottom = center.y - NAMEBOARD_H * 0.5;
    for sx in [-NAMEBOARD_W * 0.36, NAMEBOARD_W * 0.36] {
        let post_top = board_bottom + 0.03;
        mesh.add_box(
            Vec3::new(center.x + sx, (platform_top + post_top) * 0.5, center.z),
            Vec3::new(0.09, post_top - platform_top, 0.09),
            post,
        );
    }
}

fn add_bench(mesh: &mut MeshBuilder, origin: Vec3, wood: [f32; 3], iron: [f32; 3], look_z: f32) {
    // Seat top at 0.22, about knee height for a 0.78 figure.
    mesh.add_box(
        origin + Vec3::new(0.0, 0.20, 0.0),
        Vec3::new(1.05, 0.04, 0.32),
        wood,
    );
    mesh.add_box(
        origin + Vec3::new(0.0, 0.36, -look_z * 0.12),
        Vec3::new(1.05, 0.28, 0.035),
        wood,
    );
    for sx in [-0.42_f32, 0.42] {
        mesh.add_box(
            origin + Vec3::new(sx, 0.10, 0.0),
            Vec3::new(0.035, 0.20, 0.26),
            iron,
        );
    }
}

/// Shallow segmental corrugated roof on the span only. The stairs stay open.
fn add_span_roof(mesh: &mut MeshBuilder, x_center: f32, z0: f32, z1: f32, eaves_y: f32, half_w: f32) {
    let rise = 0.24;
    let half = half_w + 0.12;
    let cols = 8;
    let rows = 12;
    let saved = mesh.material;
    mesh.material = 4.0;
    let sheet = [0.55, 0.57, 0.55];
    for j in 0..rows {
        let za = z0 + (z1 - z0) * (j as f32 / rows as f32);
        let zb = z0 + (z1 - z0) * ((j + 1) as f32 / rows as f32);
        for i in 0..cols {
            let ta = -1.0 + 2.0 * (i as f32 / cols as f32);
            let tb = -1.0 + 2.0 * ((i + 1) as f32 / cols as f32);
            let ya = eaves_y + rise * (1.0 - ta * ta);
            let yb = eaves_y + rise * (1.0 - tb * tb);
            let xa = x_center + ta * half;
            let xb = x_center + tb * half;
            mesh.add_quad(
                Vec3::new(xa, ya, za),
                Vec3::new(xb, yb, za),
                Vec3::new(xb, yb, zb),
                Vec3::new(xa, ya, zb),
                sheet,
                Vec3::new(x_center, eaves_y - 2.0, (za + zb) * 0.5),
            );
        }
    }
    mesh.material = 0.0;
    let green = [0.13, 0.28, 0.18];
    let gutter = [0.16, 0.17, 0.18];
    for sign in [-1.0_f32, 1.0] {
        let x = x_center + sign * half;
        mesh.add_box(
            Vec3::new(x, eaves_y - 0.05, (z0 + z1) * 0.5),
            Vec3::new(0.045, 0.18, z1 - z0 + 0.06),
            green,
        );
        mesh.add_cylinder(
            Vec3::new(x, eaves_y - 0.15, z0),
            Vec3::new(x, eaves_y - 0.15, z1),
            0.032,
            8,
            gutter,
        );
    }
    mesh.material = saved;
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
    // Soffit is deck_y − 0.06, about 0.74 above the chimney.
    let deck_y = DECK_Y;
    let half_w = 0.85;
    let far_z = bridge_landing_z(TRACK_Z[1]);
    let near_z = bridge_landing_z(TRACK_Z[0]);
    let tread = [0.68, 0.64, 0.58];
    let steps = FLIGHT_STEPS;
    let run = FLIGHT_RUN;
    let walk = deck_y + 0.06;
    let rise = (walk - PLATFORM_TOP) / (steps - 1) as f32;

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
    add_span_roof(mesh, BRIDGE_X, span_z0, span_z1, deck_y + 1.30, half_w);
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
    add_bridge_parapets(mesh, deck_y, far_z, near_z, span_z0, span_z1, half_w);

    let top_center = BRIDGE_X + LANDING_HALF_X + run * 0.5;
    let start_x = top_center + (steps - 1) as f32 * run;
    add_railed_flight(
        mesh,
        Vec3::new(start_x, PLATFORM_TOP, far_z),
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
        Vec3::new(start_x, PLATFORM_TOP, near_z),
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
    let platform_top = PLATFORM_TOP;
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
    // The span springs from the platform piers. The six-foot is wide, and
    // the girders already clear both roads without a pier between them.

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
            let y_top = platform_top + mid_step * rise - 0.04;
            add_brick_pier(mesh, x, z, platform_top, y_top, brick, cap, iron);
        }
    }

    // The opposite platform runs the full length of the station platform.
    // The footbridge landing and stairs already sit on its far end.
    let near_inner = platform_inner_edge(TRACK_Z[0]);
    let near_depth = PLATFORM_DEPTH;
    let near_center_z = near_inner + near_depth * 0.5;
    let near_len = STATION_X1 - STATION_X0;
    let near_mid_x = (STATION_X0 + STATION_X1) * 0.5;
    let platform_top = PLATFORM_TOP;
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
    mesh.material = 4.0;
    mesh.add_box(
        Vec3::new((CANOPY_X0 + CANOPY_X1) * 0.5, canopy_y, canopy_z),
        Vec3::new(CANOPY_X1 - CANOPY_X0, 0.1, canopy_depth),
        [0.58, 0.60, 0.58],
    );
    mesh.material = 0.0;
    let col_z = near_inner + 0.55;
    for col_x in CANOPY_COLUMNS_X {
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
    add_station_clock(mesh, &station_clocks()[1]);
    // Clear of the new clock (x = -3.1) and of the canopy columns.
    let lamp_x = 4.5;
    let lamp_z = near_inner + 0.55;
    mesh.add_cylinder(
        Vec3::new(lamp_x, platform_top, lamp_z),
        Vec3::new(lamp_x, platform_top + 1.55, lamp_z),
        0.04,
        16,
        iron,
    );
    mesh.add_box(
        Vec3::new(lamp_x, platform_top + 1.66, lamp_z),
        Vec3::new(0.22, 0.16, 0.22),
        [0.95, 0.84, 0.45],
    );
    mesh.add_box(
        Vec3::new(lamp_x, platform_top + 1.76, lamp_z),
        Vec3::new(0.28, 0.045, 0.28),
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
    let saved = mesh.material;
    mesh.add_box(
        Vec3::new(x, y0 + 0.08, z),
        Vec3::new(shaft + 0.16, 0.16, shaft + 0.16),
        cap,
    );
    mesh.material = 3.0;
    mesh.add_box(
        Vec3::new(x, y0 + 0.08 + (height - 0.28) * 0.5, z),
        Vec3::new(shaft, (height - 0.28).max(0.08), shaft),
        brick,
    );
    mesh.material = saved;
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
    let saved = mesh.specular;
    mesh.specular = 0.04;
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
    mesh.specular = saved;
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
    // Step 0 is the platform and the last riser lands on the deck slab,
    // so neither of those treads is drawn. The rails still run the full climb.
    for step in 1..steps - 1 {
        let top = start.y + step as f32 * rise;
        let at = start + dir * (step as f32 * run);
        // A thin tread, so the riser face stays visible at this small rise.
        // The top of the box is `top`, which is where a foot lands.
        mesh.add_box(
            Vec3::new(at.x, top - 0.016, at.z),
            if dir.x.abs() > 0.5 {
                Vec3::new(run * 0.92, 0.032, width)
            } else {
                Vec3::new(width, 0.032, run * 0.92)
            },
            tread,
        );
    }
    let top = start + dir * ((steps - 1) as f32 * run) + Vec3::Y * ((steps - 1) as f32 * rise);
    let paint = bridge_green();
    // Stringer tucked under the nosings. The handrail stands outside it.
    for sign in [-1.0_f32, 1.0] {
        let offset = side * (half - 0.06) * sign;
        add_beam(
            mesh,
            start + offset - Vec3::Y * 0.04,
            top + offset - Vec3::Y * 0.04,
            0.028,
            iron,
        );
    }
    add_flight_handrails(mesh, start, dir, side, steps, rise, run, half, paint);
}

/// 0.9 m above the nosing, at the 0.779 figure scale.
const HANDRAIL_HEIGHT: f32 = 0.40;

fn bridge_green() -> [f32; 3] {
    [0.13, 0.28, 0.18]
}

/// Double-sided bracket clock under the main platform canopy. Dials face
/// along the platform. The bottom of the case stays above a person's head.
#[derive(Clone, Copy)]
pub struct StationClock {
    pub center: Vec3,
    /// Dial radius. The case and bezel sit just inside and outside this.
    pub radius: f32,
    /// Distance from `center` to each dial face, along ±X.
    pub face: f32,
}

pub fn station_clock() -> StationClock {
    station_clocks()[0]
}

/// Main (far) platform first, then the opposite platform. Both hang under
/// their canopy, just off the column line, between posts.
pub fn station_clocks() -> [StationClock; 2] {
    let far = platform_inner_edge(TRACK_Z[1]);
    let near = platform_inner_edge(TRACK_Z[0]);
    let center = |z: f32| StationClock {
        center: Vec3::new(-3.1, PLATFORM_TOP + 1.16, z),
        radius: 0.20,
        face: 0.072,
    };
    [center(far - 0.88), center(near + 0.88)]
}

fn add_station_clock(mesh: &mut MeshBuilder, clock: &StationClock) {
    let c = clock.center;
    let iron = [0.12, 0.13, 0.14];
    let case = [0.08, 0.13, 0.10];
    let saved = mesh.specular;
    mesh.specular = 0.08;
    let half = 0.042;
    mesh.add_cylinder(
        c - Vec3::X * half,
        c + Vec3::X * half,
        clock.radius * 0.86,
        28,
        case,
    );
    for sign in [-1.0_f32, 1.0] {
        let neck = c + Vec3::X * sign * (half - 0.004);
        let rim = c + Vec3::X * sign * (clock.face - 0.010);
        mesh.add_cylinder(neck, rim, clock.radius * 1.06, 28, [0.06, 0.07, 0.08]);
    }
    let soffit = PLATFORM_TOP + 2.50;
    let plate = Vec3::new(c.x, soffit - 0.025, c.z);
    mesh.add_box(plate, Vec3::new(0.20, 0.04, 0.20), iron);
    let rod_top = plate - Vec3::Y * 0.03;
    let rod_bot = Vec3::new(c.x, c.y + clock.radius * 1.06 + 0.02, c.z);
    mesh.add_cylinder(rod_top, rod_bot, 0.016, 12, iron);
    for sz in [-0.07_f32, 0.07] {
        mesh.add_cylinder(
            Vec3::new(c.x, plate.y - 0.01, c.z + sz),
            Vec3::new(c.x, rod_bot.y + 0.22, c.z),
            0.009,
            8,
            iron,
        );
    }
    mesh.specular = saved;
}

fn add_newel(mesh: &mut MeshBuilder, foot: Vec3, top_y: f32, color: [f32; 3]) {
    let cap = foot + Vec3::Y * (top_y - foot.y);
    mesh.add_cylinder(foot, cap, 0.026, 10, color);
    mesh.add_smooth_ellipsoid(cap + Vec3::Y * 0.03, Vec3::splat(0.034), color);
}

/// Both sides of one flight. The top rail stays 0.40 above each nosing, so it
/// follows the 33° pitch. Lattice diagonals match the span, set a little
/// outside the posts so the bars do not share a centre line.
fn add_flight_handrails(
    mesh: &mut MeshBuilder,
    start: Vec3,
    dir: Vec3,
    side: Vec3,
    steps: i32,
    rise: f32,
    run: f32,
    half: f32,
    color: [f32; 3],
) {
    let saved = mesh.specular;
    mesh.specular = 0.06;
    for sign in [-1.0_f32, 1.0] {
        // Flush with the tread end, just outside it, on the stringer line.
        let across = side * (half + STAIR_RAIL_OUTSET) * sign;
        let nosing = |step: i32| start + dir * (step as f32 * run) + Vec3::Y * (step as f32 * rise);
        let low = nosing(0) + across;
        let high = nosing(steps - 1) + across;
        add_newel(mesh, low, low.y + HANDRAIL_HEIGHT + 0.06, color);
        add_newel(mesh, high, high.y + HANDRAIL_HEIGHT + 0.06, color);
        mesh.add_cylinder(
            low + Vec3::Y * HANDRAIL_HEIGHT,
            high + Vec3::Y * HANDRAIL_HEIGHT,
            0.016,
            12,
            color,
        );
        mesh.add_cylinder(
            low + Vec3::Y * 0.10,
            high + Vec3::Y * 0.10,
            0.010,
            10,
            color,
        );
        let outward = side * sign * 0.014;
        for step in 1..steps - 1 {
            let at = nosing(step) + across;
            mesh.add_cylinder(
                at + Vec3::Y * 0.08,
                at + Vec3::Y * (HANDRAIL_HEIGHT - 0.01),
                0.009,
                8,
                color,
            );
            if step + 1 < steps {
                let next = nosing(step + 1) + across;
                mesh.add_cylinder(
                    at + outward + Vec3::Y * 0.12,
                    next + outward + Vec3::Y * (HANDRAIL_HEIGHT - 0.04),
                    0.007,
                    6,
                    color,
                );
                mesh.add_cylinder(
                    at + outward + Vec3::Y * (HANDRAIL_HEIGHT - 0.04),
                    next + outward + Vec3::Y * 0.12,
                    0.007,
                    6,
                    color,
                );
            }
        }
    }
    mesh.specular = saved;
}

/// Rail centre sits just outside the tread end. Shared with the landing
/// opening so the flight, landing and span rails meet.
const STAIR_RAIL_OUTSET: f32 = 0.02;

/// Parapet just inside the span truss, and the same balustrade around every
/// open edge of both landings. Openings only where the stairs and the span
/// join the deck.
fn add_bridge_parapets(
    mesh: &mut MeshBuilder,
    deck_y: f32,
    far_z: f32,
    near_z: f32,
    span_z0: f32,
    span_z1: f32,
    half_w: f32,
) {
    let color = bridge_green();
    let walk = deck_y + 0.06;
    let saved = mesh.specular;
    mesh.specular = 0.06;
    // Inside the truss posts (they stand at ±half_w), clear of the iron.
    let span_x = half_w - 0.11;
    let panels = 8;
    for sign in [-1.0_f32, 1.0] {
        let x = BRIDGE_X + sign * span_x;
        let diag_x = x - sign * 0.028;
        add_level_rails(mesh, Vec3::new(x, 0.0, span_z0), Vec3::new(x, 0.0, span_z1), walk, color);
        for i in 0..=panels {
            let z = span_z0 + (span_z1 - span_z0) * (i as f32 / panels as f32);
            if i == 0 || i == panels {
                add_newel(mesh, Vec3::new(x, walk - 0.02, z), walk + HANDRAIL_HEIGHT + 0.05, color);
            } else {
                mesh.add_cylinder(
                    Vec3::new(x, walk - 0.02, z),
                    Vec3::new(x, walk + HANDRAIL_HEIGHT, z),
                    0.011,
                    8,
                    color,
                );
            }
            if i < panels {
                let z2 = span_z0 + (span_z1 - span_z0) * ((i + 1) as f32 / panels as f32);
                mesh.add_cylinder(
                    Vec3::new(diag_x, walk + 0.05, z),
                    Vec3::new(diag_x, walk + HANDRAIL_HEIGHT - 0.03, z2),
                    0.007,
                    6,
                    color,
                );
                mesh.add_cylinder(
                    Vec3::new(diag_x, walk + HANDRAIL_HEIGHT - 0.03, z),
                    Vec3::new(diag_x, walk + 0.05, z2),
                    0.007,
                    6,
                    color,
                );
            }
        }
    }
    let stair_half = (half_w * 2.0 - 0.2) * 0.5 + STAIR_RAIL_OUTSET;
    let stair_x = BRIDGE_X + LANDING_HALF_X + FLIGHT_RUN * 0.5;
    for z_center in [far_z, near_z] {
        add_landing_balustrade(mesh, z_center, span_x, stair_half, stair_x, walk, color);
    }
    mesh.specular = saved;
}

fn add_level_rails(
    mesh: &mut MeshBuilder,
    from: Vec3,
    to: Vec3,
    walk: f32,
    color: [f32; 3],
) {
    let y = walk + HANDRAIL_HEIGHT;
    let mid = walk + 0.16;
    mesh.add_cylinder(
        Vec3::new(from.x, y, from.z),
        Vec3::new(to.x, y, to.z),
        0.016,
        10,
        color,
    );
    mesh.add_cylinder(
        Vec3::new(from.x, mid, from.z),
        Vec3::new(to.x, mid, to.z),
        0.010,
        8,
        color,
    );
}

fn add_landing_balustrade(
    mesh: &mut MeshBuilder,
    z_center: f32,
    span_x: f32,
    stair_half: f32,
    stair_x: f32,
    walk: f32,
    color: [f32; 3],
) {
    let margin = 0.05;
    let x_west = BRIDGE_X - LANDING_HALF_X + margin;
    let x_east = BRIDGE_X + LANDING_HALF_X - margin;
    let outward = z_center.signum();
    let z_outer = z_center + outward * (0.9 - margin);
    // The inner edge is the span joint, so this rail meets the span parapet.
    let z_inner = z_center - outward * 0.9;
    let rail_top = walk + HANDRAIL_HEIGHT + 0.05;
    let foot = walk - 0.02;
    add_newel(mesh, Vec3::new(x_west, foot, z_outer), rail_top, color);
    add_newel(mesh, Vec3::new(x_east, foot, z_outer), rail_top, color);
    add_newel(mesh, Vec3::new(x_west, foot, z_inner), rail_top, color);
    add_newel(mesh, Vec3::new(x_east, foot, z_inner), rail_top, color);
    for sign in [-1.0_f32, 1.0] {
        add_newel(
            mesh,
            Vec3::new(x_east, foot, z_center + sign * stair_half),
            rail_top,
            color,
        );
    }
    // Outer long edge, the side away from the span.
    add_level_rails(
        mesh,
        Vec3::new(x_west, 0.0, z_outer),
        Vec3::new(x_east, 0.0, z_outer),
        walk,
        color,
    );
    add_infill(
        mesh,
        Vec3::new(x_west, 0.0, z_outer),
        Vec3::new(x_east, 0.0, z_outer),
        walk,
        -outward,
        color,
    );
    // West end, no opening.
    add_level_rails(
        mesh,
        Vec3::new(x_west, 0.0, z_outer),
        Vec3::new(x_west, 0.0, z_inner),
        walk,
        color,
    );
    add_infill(
        mesh,
        Vec3::new(x_west, 0.0, z_outer),
        Vec3::new(x_west, 0.0, z_inner),
        walk,
        -1.0,
        color,
    );
    // East end, open only between the two stair rails.
    let mut gaps = [z_center - stair_half, z_center + stair_half];
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut z_ends = [z_outer, z_inner];
    z_ends.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    add_level_rails(
        mesh,
        Vec3::new(x_east, 0.0, z_ends[0]),
        Vec3::new(x_east, 0.0, gaps[0]),
        walk,
        color,
    );
    add_infill(
        mesh,
        Vec3::new(x_east, 0.0, z_ends[0]),
        Vec3::new(x_east, 0.0, gaps[0]),
        walk,
        1.0,
        color,
    );
    add_level_rails(
        mesh,
        Vec3::new(x_east, 0.0, gaps[1]),
        Vec3::new(x_east, 0.0, z_ends[1]),
        walk,
        color,
    );
    add_infill(
        mesh,
        Vec3::new(x_east, 0.0, gaps[1]),
        Vec3::new(x_east, 0.0, z_ends[1]),
        walk,
        1.0,
        color,
    );
    // Short returns out to the stair newels, so the flight rail is continuous.
    for sign in [-1.0_f32, 1.0] {
        let z = z_center + sign * stair_half;
        add_level_rails(
            mesh,
            Vec3::new(x_east, 0.0, z),
            Vec3::new(stair_x, 0.0, z),
            walk,
            color,
        );
    }
    // Shoulders beside the span mouth.
    for x_span in [BRIDGE_X - span_x, BRIDGE_X + span_x] {
        let x_end = if x_span < BRIDGE_X { x_west } else { x_east };
        add_level_rails(
            mesh,
            Vec3::new(x_span, 0.0, z_inner),
            Vec3::new(x_end, 0.0, z_inner),
            walk,
            color,
        );
        add_infill(
            mesh,
            Vec3::new(x_span, 0.0, z_inner),
            Vec3::new(x_end, 0.0, z_inner),
            walk,
            outward,
            color,
        );
    }
}

fn add_infill(
    mesh: &mut MeshBuilder,
    from: Vec3,
    to: Vec3,
    walk: f32,
    outward_sign: f32,
    color: [f32; 3],
) {
    let delta = to - from;
    let len = delta.length();
    if len < 0.12 {
        return;
    }
    let dir = delta / len;
    let side = Vec3::new(-dir.z, 0.0, dir.x) * outward_sign * 0.02;
    let bays = (len / 0.38).round().max(1.0) as i32;
    for i in 0..bays {
        let a = from + dir * (len * i as f32 / bays as f32);
        let b = from + dir * (len * (i + 1) as f32 / bays as f32);
        if i > 0 {
            mesh.add_cylinder(
                Vec3::new(a.x, walk - 0.02, a.z),
                Vec3::new(a.x, walk + HANDRAIL_HEIGHT, a.z),
                0.010,
                8,
                color,
            );
        }
        mesh.add_cylinder(
            Vec3::new(a.x, walk + 0.05, a.z) + side,
            Vec3::new(b.x, walk + HANDRAIL_HEIGHT - 0.03, b.z) + side,
            0.007,
            6,
            color,
        );
        mesh.add_cylinder(
            Vec3::new(a.x, walk + HANDRAIL_HEIGHT - 0.03, a.z) + side,
            Vec3::new(b.x, walk + 0.05, b.z) + side,
            0.007,
            6,
            color,
        );
    }
}

fn add_beam(mesh: &mut MeshBuilder, a: Vec3, b: Vec3, half: f32, color: [f32; 3]) {
    let saved = mesh.specular;
    mesh.specular = 0.04;
    let axis = b - a;
    let len = axis.length();
    if len < 1e-4 {
        mesh.specular = saved;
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
    mesh.specular = saved;
}

/// Nose and tail of a passenger consist, in the locomotive's forward direction.
pub const TRAIN_NOSE: f32 = 2.2;
pub const TRAIN_TAIL: f32 = 15.1;
/// Freight rakes are a locomotive plus six wagons, brake van at the rear.
pub const FREIGHT_TAIL: f32 = 24.7;
/// Local position of the chimney lip. Smoke is spawned just above it.
pub const LOCO_CHIMNEY: Vec3 = Vec3::new(1.15, 1.72, 0.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Passenger,
    Freight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effort {
    Idle,
    Accelerating,
    Cruising,
    Braking,
}

pub struct BlockSignal {
    pub lamp: Vec3,
    pub signal_x: f32,
    pub clear_x: f32,
    /// +1 if trains on this road travel toward +X.
    pub direction: f32,
    pub track_z: f32,
}

/// Where this signal's own section ends. The home clears at the starter, and
/// the starter clears at the outer block signal beyond it. An outer signal
/// whose next post is most of a lap away protects only `BLOCK_CLEAR`.
fn section_end(x: f32, track_z: f32, direction: f32) -> f32 {
    let next = signal_places()
        .into_iter()
        .filter(|place| (place.track_z - track_z).abs() < 0.2 && (place.x - x).abs() > 0.4)
        .min_by(|a, b| {
            let da = forward_delta(x, a.x, direction);
            let db = forward_delta(x, b.x, direction);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|place| place.x)
        .expect("every signal has another post on its road");
    let dist = forward_delta(x, next, direction);
    if dist > BLOCK_CLEAR {
        wrap_centered(x + direction * BLOCK_CLEAR)
    } else {
        next
    }
}

pub fn block_signals() -> Vec<BlockSignal> {
    signal_places()
        .into_iter()
        .map(|signal| {
            let direction = -signal.face_x;
            BlockSignal {
                lamp: Vec3::new(signal.x + signal.face_x * 0.18, 2.5, signal.z),
                signal_x: signal.x,
                clear_x: section_end(signal.x, signal.track_z, direction),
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

/// Locomotive origin that puts the midpoint of the whole rake on the
/// platform midpoint. Each road still brakes over its own distance and
/// arrives exactly here.
pub fn centred_stop_x(direction: f32) -> f32 {
    let platform = (STATION_X0 + STATION_X1) * 0.5;
    let mid_from_origin = (TRAIN_NOSE - TRAIN_TAIL) * 0.5;
    platform - direction * mid_from_origin
}

pub fn train_runs() -> [TrainRun; 2] {
    [
        TrainRun {
            direction: 1.0,
            track_z: TRACK_Z[0],
            stop_x: centred_stop_x(1.0),
            cruise: 8.0,
            // Period is exactly 45 s (eight to the cycle) in f32, so the
            // timetable does not slip when the clock folds.
            dwell: 9.75,
            brake: 24.0,
            accel: 18.0,
            phase: 0.0,
        },
        TrainRun {
            direction: -1.0,
            track_z: TRACK_Z[1],
            stop_x: centred_stop_x(-1.0),
            cruise: 10.0,
            // Period is exactly 36 s (ten to the cycle) in f32.
            dwell: 7.0,
            brake: 30.0,
            accel: 20.0,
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

pub struct TrainMotion {
    pub x: f32,
    pub speed: f32,
    pub effort: Effort,
}

pub fn passenger_motion(run: &TrainRun, time: f32) -> TrainMotion {
    let profile = run_profile(run);
    let into = (time + run.phase).rem_euclid(profile.period);
    let (delta, speed, effort) = sample_leg(run, &profile, into);
    TrainMotion {
        x: wrap_centered(run.stop_x + run.direction * delta),
        speed,
        effort,
    }
}

pub fn train_origin_x(run: &TrainRun, time: f32) -> f32 {
    passenger_motion(run, time).x
}

fn forward_from_stop(run: &TrainRun, profile: &RunProfile, t: f32) -> f32 {
    sample_leg(run, profile, t).0
}

fn sample_leg(run: &TrainRun, profile: &RunProfile, mut t: f32) -> (f32, f32, Effort) {
    if t < run.dwell {
        return (0.0, 0.0, Effort::Idle);
    }
    t -= run.dwell;
    if t < profile.accel_time {
        let tau = t / profile.accel_time;
        let dist = run.accel * (tau - (std::f32::consts::PI * tau).sin() / std::f32::consts::PI);
        let speed = run.cruise * (1.0 - (std::f32::consts::PI * tau).cos()) * 0.5;
        return (dist, speed, Effort::Accelerating);
    }
    t -= profile.accel_time;
    let cruise_dist = LOOP_SPAN - run.brake - run.accel;
    if t < profile.cruise_time {
        return (run.accel + run.cruise * t, run.cruise, Effort::Cruising);
    }
    t -= profile.cruise_time;
    let tau = (t / profile.brake_time).clamp(0.0, 1.0);
    let dist = run.accel
        + cruise_dist
        + run.brake * (tau + (std::f32::consts::PI * tau).sin() / std::f32::consts::PI);
    let speed = run.cruise * (1.0 + (std::f32::consts::PI * tau).cos()) * 0.5;
    (dist, speed, Effort::Braking)
}

/// Freight cruise sits between the passenger's average speed and its cruise
/// speed, and the two roads use different values so the timings stay irregular.
pub struct FreightSpec {
    pub direction: f32,
    pub track_z: f32,
    pub cruise: f32,
    pub accel: f32,
    pub nose: f32,
    pub tail: f32,
}

pub fn freight_specs() -> [FreightSpec; 2] {
    [
        FreightSpec {
            direction: 1.0,
            track_z: TRACK_Z[0],
            cruise: 6.15,
            accel: 1.7,
            nose: TRAIN_NOSE,
            tail: FREIGHT_TAIL,
        },
        FreightSpec {
            direction: -1.0,
            track_z: TRACK_Z[1],
            cruise: 8.35,
            accel: 1.55,
            nose: TRAIN_NOSE,
            tail: FREIGHT_TAIL,
        },
    ]
}

#[derive(Clone, Copy)]
pub struct FreightState {
    pub x: f32,
    pub speed: f32,
    pub travelled: f32,
    /// Increments only when the locomotive wraps at the hidden end of the loop.
    pub lap: u32,
    pub effort: Effort,
}

pub fn initial_freight(road: usize) -> FreightState {
    let spec = &freight_specs()[road];
    // Both freights start short of an outer signal. The up one is held at
    // the home during the opening dwell; the down one meets a later red.
    // Chosen so a full cycle of the timetable brings the freight back to this
    // spot. The lap count still advances only at the hidden wrap.
    // A full cycle returns each freight to this pose, so the clock fold
    // does not jump it. Road 1 is part-way through pulling away.
    let (x, speed, effort) = if road == 0 {
        (-96.027, spec.cruise, Effort::Cruising)
    } else {
        (10.5, 4.0, Effort::Accelerating)
    };
    FreightState {
        x,
        speed,
        travelled: 0.0,
        lap: 0,
        effort,
    }
}

/// The timetable step would put this passenger past a red that still has the
/// freight in front of it. Homes and starters both count.
fn passenger_held(
    run: &TrainRun,
    motion: &TrainMotion,
    freight: FreightState,
    spec: &FreightSpec,
) -> bool {
    let front = motion.x + run.direction * TRAIN_NOSE;
    let f_front = freight.x + spec.direction * spec.nose;
    let f_rear = freight.x - spec.direction * spec.tail;
    for signal in block_signals() {
        if (signal.track_z - run.track_z).abs() > 0.2 || signal.direction != run.direction {
            continue;
        }
        if !block_occupied(
            f_front,
            f_rear,
            signal.signal_x,
            signal.clear_x,
            signal.direction,
        ) {
            continue;
        }
        let stand = signal.signal_x - run.direction * SIGNAL_STAND_OFF;
        let past_stand = forward_delta(stand, front, run.direction);
        let freight_ahead = forward_delta(front, f_rear, run.direction) < 100.0;
        if past_stand > 0.0 && past_stand < 90.0 && freight_ahead {
            return true;
        }
    }
    false
}

/// How far `to` lies ahead of `from` in the direction of travel, in `[0, LOOP_SPAN)`.
fn forward_delta(from: f32, to: f32, direction: f32) -> f32 {
    (direction * (to - from)).rem_euclid(LOOP_SPAN)
}

fn step_freight(
    state: &mut FreightState,
    spec: &FreightSpec,
    passenger: &TrainRun,
    time: f32,
    dt: f32,
) {
    let motion = passenger_motion(passenger, time);
    let p_front = motion.x + spec.direction * TRAIN_NOSE;
    let p_rear = motion.x - spec.direction * TRAIN_TAIL;
    let front = state.x + spec.direction * spec.nose;

    // Nearest place the front must not pass: a red signal's stand-off, or a
    // gap behind the passenger when that train is ahead on this road.
    let mut stop_dist: Option<f32> = None;
    let mut consider = |dist: f32| {
        if dist >= 0.0 && dist < 180.0 {
            stop_dist = Some(stop_dist.map(|have| have.min(dist)).unwrap_or(dist));
        }
    };
    const FOLLOW_GAP: f32 = 8.0;
    for signal in block_signals() {
        if (signal.track_z - spec.track_z).abs() > 0.2 || signal.direction * spec.direction < 0.0 {
            continue;
        }
        let occupied = block_occupied(
            p_front,
            p_rear,
            signal.signal_x,
            signal.clear_x,
            signal.direction,
        );
        if !occupied {
            continue;
        }
        let stand_x = signal.signal_x - spec.direction * SIGNAL_STAND_OFF;
        consider(forward_delta(front, stand_x, spec.direction));
    }
    let rear_limit = p_rear - spec.direction * FOLLOW_GAP;
    consider(forward_delta(front, rear_limit, spec.direction));

    let comfortable = 1.15_f32;
    let before = state.speed;
    if let Some(dist) = stop_dist {
        let safe = (2.0 * comfortable * dist.max(0.0)).sqrt();
        if dist < 0.08 || state.speed > safe + 0.05 {
            let needed = state.speed * state.speed / (2.0 * dist.max(0.2));
            let decel = needed.clamp(comfortable, 3.4);
            state.speed = (state.speed - decel * dt).max(0.0);
        } else if state.speed < spec.cruise.min(safe) {
            state.speed = (state.speed + spec.accel * dt).min(spec.cruise.min(safe));
        }
        let travel = state.speed * dt;
        if travel >= dist {
            move_freight(state, spec.direction, dist.max(0.0));
            state.travelled += dist.max(0.0);
            state.speed = 0.0;
            state.effort = Effort::Idle;
            keep_apart(state, spec, motion.x);
            return;
        }
    } else if state.speed < spec.cruise {
        state.speed = (state.speed + spec.accel * dt).min(spec.cruise);
    }
    let travel = state.speed * dt;
    move_freight(state, spec.direction, travel);
    state.travelled += travel;
    keep_apart(state, spec, motion.x);
    state.effort = if state.speed < 0.22 {
        Effort::Idle
    } else if state.speed < before - 0.02 {
        Effort::Braking
    } else if state.speed < spec.cruise - 0.35 {
        Effort::Accelerating
    } else {
        Effort::Cruising
    };
}

/// Last-resort shove so a discrete step cannot leave the freight inside the
/// passenger's rake. The signal stop is what normally keeps them apart.
fn keep_apart(state: &mut FreightState, spec: &FreightSpec, passenger_x: f32) {
    let passenger = consist_span(passenger_x, spec.direction, TRAIN_NOSE, TRAIN_TAIL);
    for _ in 0..6 {
        let freight = consist_span(state.x, spec.direction, spec.nose, spec.tail);
        if !spans_overlap(passenger, freight, 0.0) {
            return;
        }
        move_freight(state, spec.direction, -0.75);
        state.speed = 0.0;
        state.effort = Effort::Idle;
    }
}

/// World position just above the chimney cap. Independent of any model matrix
/// so a puff spawned here can stay behind when the train moves on.
pub fn chimney_world(x: f32, track_z: f32, direction: f32) -> Vec3 {
    let along = if direction >= 0.0 {
        LOCO_CHIMNEY.x
    } else {
        -LOCO_CHIMNEY.x
    };
    Vec3::new(x + along, LOCO_CHIMNEY.y + 0.18, track_z)
}

/// Driving-wheel radius. A two-cylinder engine chuffs four times a turn.
const LOCO_WHEEL_R: f32 = 0.26;

fn emission_rate(speed: f32, effort: Effort) -> f32 {
    // Idle and braking are a thin continuous wisp, about three times the old
    // trickle. Working steam is emitted per wheel beat instead.
    match effort {
        Effort::Idle => 1.7,
        Effort::Braking => 0.9 + speed * 0.12,
        Effort::Accelerating | Effort::Cruising => 0.0,
    }
}

fn puffs_per_chuff(effort: Effort) -> u32 {
    match effort {
        Effort::Accelerating => 3,
        Effort::Cruising => 1,
        Effort::Idle | Effort::Braking => 0,
    }
}

fn puff_vigor(effort: Effort) -> f32 {
    match effort {
        Effort::Idle => 0.28,
        Effort::Accelerating => 1.0,
        Effort::Cruising => 0.42,
        Effort::Braking => 0.34,
    }
}

fn puff_life(effort: Effort) -> f32 {
    match effort {
        Effort::Accelerating => 5.2,
        Effort::Cruising => 6.6,
        Effort::Idle => 3.6,
        Effort::Braking => 4.2,
    }
}

/// Radius and opacity of one puff. It starts about as wide as the chimney
/// and grows to a little under four times that, while the alpha falls so the
/// same smoke occupies more air.
pub fn puff_appearance(age: f32, life: f32, vigor: f32) -> (f32, f32) {
    let u = (age / life.max(0.001)).clamp(0.0, 1.0);
    let vigor = vigor.clamp(0.0, 1.0);
    let start = 0.22;
    let end = start * (3.25 + 0.55 * vigor);
    let grow = 1.0 - (1.0 - u).powf(1.35);
    let scale = start + (end - start) * grow;
    let alpha = (0.18 + 0.32 * vigor) * (start / scale).powf(1.15) * (1.0 - u * u);
    (scale, alpha.max(0.0))
}

struct Puff {
    position: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    vigor: f32,
    track_z: f32,
    alive: bool,
}

struct Emitter {
    acc: f32,
    cursor: usize,
    /// Driving-wheel angle in radians, so chuffs land on each quarter turn.
    wheel: f32,
    beats: u32,
    was_pulling: bool,
}

const PUFF_SLOTS: usize = 80;

struct Smoke {
    puffs: Vec<Puff>,
    emitters: Vec<Emitter>,
}

impl Smoke {
    fn new(trains: usize) -> Self {
        let mut puffs = Vec::with_capacity(trains * PUFF_SLOTS);
        for _ in 0..trains * PUFF_SLOTS {
            puffs.push(Puff {
                position: Vec3::ZERO,
                velocity: Vec3::ZERO,
                age: 0.0,
                life: 1.0,
                vigor: 0.0,
                track_z: 0.0,
                alive: false,
            });
        }
        Self {
            puffs,
            emitters: (0..trains)
                .map(|_| Emitter {
                    acc: 0.0,
                    cursor: 0,
                    wheel: 0.0,
                    beats: 0,
                    was_pulling: false,
                })
                .collect(),
        }
    }

    fn step(&mut self, dt: f32, sources: &[SmokeSource], time: f32) {
        for puff in &mut self.puffs {
            if !puff.alive {
                continue;
            }
            puff.age += dt;
            puff.position += puff.velocity * dt;
            // Rise eases off and the plume widens, then stays over the rails.
            puff.velocity.y = (puff.velocity.y - 0.10 * dt).max(0.28);
            let off = puff.position.z - puff.track_z;
            if off.abs() > 0.42 {
                puff.velocity.z -= off * 1.4;
            }
            skirt_bridge(&mut puff.position, &mut puff.velocity);
            skirt_canopy(&mut puff.position, &mut puff.velocity);
            if puff.age >= puff.life {
                puff.alive = false;
            }
        }
        for (index, source) in sources.iter().enumerate() {
            let pulling = source.effort == Effort::Accelerating;
            let beating = pulling || source.effort == Effort::Cruising;
            if pulling && !self.emitters[index].was_pulling {
                self.spawn_burst(index, source, puffs_per_chuff(Effort::Accelerating), time);
                let wheel = self.emitters[index].wheel;
                self.emitters[index].beats = (wheel * 2.0 / std::f32::consts::PI).floor().max(0.0) as u32;
            }
            self.emitters[index].was_pulling = pulling;
            self.emitters[index].wheel += source.speed.max(0.0) / LOCO_WHEEL_R * dt;
            if beating {
                let whole = (self.emitters[index].wheel * 2.0 / std::f32::consts::PI)
                    .floor()
                    .max(0.0) as u32;
                let missed = whole.saturating_sub(self.emitters[index].beats).min(3);
                let count = puffs_per_chuff(source.effort);
                for _ in 0..missed {
                    self.spawn_burst(index, source, count, time);
                }
                if missed > 0 {
                    self.emitters[index].beats = whole;
                }
            } else {
                self.emitters[index].beats = (self.emitters[index].wheel * 2.0 / std::f32::consts::PI)
                    .floor()
                    .max(0.0) as u32;
                self.emitters[index].acc += emission_rate(source.speed, source.effort) * dt;
                while self.emitters[index].acc >= 1.0 {
                    self.emitters[index].acc -= 1.0;
                    self.spawn_burst(index, source, 1, time);
                }
            }
        }
    }

    fn spawn_burst(&mut self, train: usize, source: &SmokeSource, count: u32, time: f32) {
        for k in 0..count {
            self.spawn(train, source, k, time);
        }
    }

    /// Places one puff in a free slot. A full train drops the new puff rather
    /// than erasing smoke that is still in the air.
    fn spawn(&mut self, train: usize, source: &SmokeSource, k: u32, time: f32) {
        let base = train * PUFF_SLOTS;
        let cursor = self.emitters[train].cursor;
        let mut found = None;
        for i in 0..PUFF_SLOTS {
            let slot = base + (cursor + i) % PUFF_SLOTS;
            if !self.puffs[slot].alive {
                found = Some(slot);
                self.emitters[train].cursor = (cursor + i + 1) % PUFF_SLOTS;
                break;
            }
        }
        let Some(slot) = found else {
            return;
        };
        // Identity repeats every cycle, so the plume at the end of one cycle
        // is the plume at the start of the next.
        let id = puff_identity(time, train, k);
        let h1 = puff_hash(id);
        let h2 = puff_hash(id.wrapping_add(19));
        let vigor = puff_vigor(source.effort);
        let rise = 0.82 + vigor * 0.50 + (h1 - 0.5) * 0.14;
        let back = -source.direction;
        let kick = k as f32;
        self.puffs[slot] = Puff {
            position: source.chimney
                + Vec3::new(
                    back * 0.06 * kick,
                    0.05 * kick,
                    (kick - 1.0) * 0.07,
                ),
            // Almost still in the world, so the train pulls away from it.
            // A light wind and a small backward kick lay the puffs into a trail.
            velocity: Vec3::new(
                0.30 + (h2 - 0.5) * 0.16 + back * (0.18 + vigor * 0.12),
                rise,
                (h1 - 0.5) * 0.36,
            ),
            age: 0.0,
            life: puff_life(source.effort),
            vigor,
            track_z: source.track_z,
            alive: true,
        };
    }
}

/// How much of a puff may be drawn. Zero when the sphere sits in the
/// footbridge deck or a canopy sheet, so smoke dissolves instead of being
/// cut into a hard shape by those roofs.
pub fn smoke_clearance(pos: Vec3, radius: f32) -> f32 {
    let deck_y = DECK_Y;
    let mut clear = box_clear(
        pos,
        radius,
        Vec3::new(BRIDGE_X, deck_y, 0.0),
        Vec3::new(2.1, 0.28, 9.0),
    );
    clear *= box_clear(
        pos,
        radius,
        Vec3::new(BRIDGE_X, deck_y + 1.42, 0.0),
        Vec3::new(2.2, 0.2, 9.0),
    );
    let canopy_y = PLATFORM_TOP + 2.55;
    for track_z in TRACK_Z {
        let edge = platform_inner_edge(track_z);
        let sign = track_z.signum();
        let center_z = edge + sign * 0.85;
        clear *= box_clear(
            pos,
            radius,
            Vec3::new((CANOPY_X0 + CANOPY_X1) * 0.5, canopy_y, center_z),
            Vec3::new(CANOPY_X1 - CANOPY_X0, 0.22, 1.9),
        );
    }
    clear
}

fn box_clear(pos: Vec3, radius: f32, center: Vec3, size: Vec3) -> f32 {
    let half = size * 0.5 + Vec3::splat(radius * 0.45);
    let d = (pos - center).abs() - half;
    let inside = d.x.max(d.y).max(d.z);
    if inside < -0.2 {
        0.0
    } else if inside > 0.45 {
        1.0
    } else {
        ((inside + 0.2) / 0.65).clamp(0.0, 1.0)
    }
}

fn skirt_bridge(position: &mut Vec3, velocity: &mut Vec3) {
    let soffit = DECK_Y - 0.08;
    let half = 1.2;
    let dx = position.x - BRIDGE_X;
    if dx.abs() < half && position.z.abs() < 3.6 && position.y > soffit - 1.7 && position.y < soffit + 0.35
    {
        let side = if dx >= 0.0 { 1.0 } else { -1.0 };
        let room = (half - dx.abs()).max(0.05);
        let climb = (soffit - position.y).max(0.2);
        velocity.x = side * (room / climb) * velocity.y.max(0.45);
        if position.y > soffit - 0.22 {
            position.y = soffit - 0.22;
            velocity.y = 0.0;
        }
    }
}

fn skirt_canopy(position: &mut Vec3, velocity: &mut Vec3) {
    let canopy_y = PLATFORM_TOP + 2.55;
    if position.x < CANOPY_X0 - 0.5 || position.x > CANOPY_X1 + 0.5 {
        return;
    }
    for track_z in TRACK_Z {
        let edge = platform_inner_edge(track_z);
        let sign = track_z.signum();
        let into = (position.z - edge) * sign;
        if into > -0.4 && (position.y - canopy_y).abs() < 0.6 {
            velocity.z = -sign * 0.65;
            if into > 0.0 {
                position.z = edge - sign * 0.02;
            }
            if position.y > canopy_y - 0.2 && into > -0.2 {
                position.y = canopy_y - 0.28;
                velocity.y = velocity.y.min(0.08);
            }
        }
    }
}

fn puff_hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(747796405).wrapping_add(2_891_336_453);
    x = (x >> 16) ^ x;
    x = x.wrapping_mul(1_274_126_177);
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

struct SmokeSource {
    chimney: Vec3,
    speed: f32,
    direction: f32,
    track_z: f32,
    effort: Effort,
}

/// Passengers follow their timetable. Freights integrate, because a red
/// signal has to be able to hold them. Smoke remembers where each puff was
/// born, in world space.
pub struct Traffic {
    freight: [FreightState; 2],
    /// Timetable clock for each passenger. It pauses while that train is
    /// held at a red, so the same run still stops centred once it is released.
    passenger_time: [f32; 2],
    smoke: Smoke,
    time: f32,
}

impl Traffic {
    /// Cold start. One full cycle of this state is the settled origin below.
    fn cold() -> Self {
        Self {
            freight: [initial_freight(0), initial_freight(1)],
            passenger_time: [0.0, 0.0],
            smoke: Smoke::new(4),
            time: 0.0,
        }
    }

    /// Trains and smoke as they stand at the end of a cycle, which is also
    /// how the next cycle begins. Loading at any offset then matches a session
    /// that ran across the boundary.
    pub fn new() -> Self {
        let mut settled = Self::cold();
        settled.advance_to(SIM_CYCLE);
        // The pose matches the cold start. Rewind the passenger clocks so the
        // next cycle repeats it; the smoke of this cycle stays, already warm.
        settled.time = 0.0;
        settled.passenger_time[0] -= SIM_CYCLE;
        settled.passenger_time[1] -= SIM_CYCLE;
        settled
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn advance_to(&mut self, target: f32) {
        if target + 1e-4 < self.time {
            *self = Traffic::new();
        }
        while self.time + 1e-4 < target {
            let dt = (target - self.time).min(0.05);
            self.step(dt);
        }
    }

    fn step(&mut self, dt: f32) {
        let runs = train_runs();
        let specs = freight_specs();
        for road in 0..2 {
            let next = self.passenger_time[road] + dt;
            let motion = passenger_motion(&runs[road], next);
            if !passenger_held(&runs[road], &motion, self.freight[road], &specs[road]) {
                self.passenger_time[road] = next;
            }
        }
        for road in 0..2 {
            step_freight(
                &mut self.freight[road],
                &specs[road],
                &runs[road],
                self.passenger_time[road],
                dt,
            );
        }
        let sources = self.sources_at();
        self.smoke.step(dt, &sources, self.time);
        self.time += dt;
    }

    fn sources_at(&self) -> [SmokeSource; 4] {
        let runs = train_runs();
        let specs = freight_specs();
        let mut sources = [
            SmokeSource {
                chimney: Vec3::ZERO,
                speed: 0.0,
                direction: 1.0,
                track_z: 0.0,
                effort: Effort::Idle,
            },
            SmokeSource {
                chimney: Vec3::ZERO,
                speed: 0.0,
                direction: 1.0,
                track_z: 0.0,
                effort: Effort::Idle,
            },
            SmokeSource {
                chimney: Vec3::ZERO,
                speed: 0.0,
                direction: 1.0,
                track_z: 0.0,
                effort: Effort::Idle,
            },
            SmokeSource {
                chimney: Vec3::ZERO,
                speed: 0.0,
                direction: 1.0,
                track_z: 0.0,
                effort: Effort::Idle,
            },
        ];
        for road in 0..2 {
            let motion = passenger_motion(&runs[road], self.passenger_time[road]);
            sources[road] = SmokeSource {
                chimney: chimney_world(motion.x, runs[road].track_z, runs[road].direction),
                speed: motion.speed,
                direction: runs[road].direction,
                track_z: runs[road].track_z,
                effort: motion.effort,
            };
            let freight = self.freight[road];
            sources[2 + road] = SmokeSource {
                chimney: chimney_world(freight.x, specs[road].track_z, specs[road].direction),
                speed: freight.speed,
                direction: specs[road].direction,
                track_z: specs[road].track_z,
                effort: freight.effort,
            };
        }
        sources
    }

    pub fn origin(&self, road: usize, service: Service) -> f32 {
        match service {
            Service::Passenger => train_origin_x(&train_runs()[road], self.passenger_time[road]),
            Service::Freight => self.freight[road].x,
        }
    }

    pub fn passenger_clock(&self, road: usize) -> f32 {
        self.passenger_time[road]
    }

    pub fn freight_travelled(&self, road: usize) -> f32 {
        self.freight[road].travelled
    }

    pub fn freight_lap(&self, road: usize) -> u32 {
        self.freight[road].lap
    }

    /// Lap within one cycle. The absolute count grows without bound, but the
    /// order repeats so the cycle reset does not reshuffle a train in view.
    pub fn shown_lap(&self, road: usize) -> u32 {
        let wraps = cycle_wraps()[road];
        if wraps == 0 {
            self.freight_lap(road)
        } else {
            self.freight_lap(road) % wraps
        }
    }

    pub fn smoke_puffs(&self) -> Vec<SmokePuff> {
        self.smoke
            .puffs
            .iter()
            .filter(|puff| puff.alive)
            .map(|puff| SmokePuff {
                position: puff.position,
                age: puff.age,
                life: puff.life,
                vigor: puff.vigor,
            })
            .collect()
    }
}

pub struct SmokePuff {
    pub position: Vec3,
    pub age: f32,
    pub life: f32,
    pub vigor: f32,
}

fn move_freight(state: &mut FreightState, direction: f32, distance: f32) {
    let previous = state.x;
    state.x = wrap_centered(previous + direction * distance);
    // A step that lands on the other side of the loop is the hidden wrap.
    if (state.x - previous).abs() > LOOP_SPAN * 0.5 {
        state.lap = state.lap.wrapping_add(1);
    }
}

fn wrap_centered(x: f32) -> f32 {
    let half = LOOP_SPAN * 0.5;
    (x + half).rem_euclid(LOOP_SPAN) - half
}

/// Danger from the moment the front passes the signal until the rear has
/// left this signal's own section (`clear_x` is the next post, or the
/// starter's block limit).
pub fn block_occupied(front: f32, rear: f32, signal_x: f32, clear_x: f32, direction: f32) -> bool {
    if direction > 0.0 {
        front >= signal_x && rear < clear_x
    } else {
        front <= signal_x && rear > clear_x
    }
}

/// Flagstones from the back plinth to the high street. The court is centred
/// on the door, wide enough for the whole face, and the steps stand on it.
fn add_station_approach(mesh: &mut MeshBuilder, road: [f32; 3], kerb: [f32; 3]) {
    let m = station_metrics();
    // Symmetric about the door, and past both corners of the back wall.
    let wall0 = m.bx - m.bw * 0.5 - 0.08;
    let wall1 = m.bx + m.bw * 0.5 + 0.08;
    let half = (m.door_x - wall0).max(wall1 - m.door_x);
    let x0 = m.door_x - half;
    let x1 = m.door_x + half;
    // Rear edge of the platform slab. Paving begins at the plinth and
    // continues past this edge, under every tread.
    let plat_rear = platform_inner_edge(TRACK_Z[1]) - PLATFORM_DEPTH;
    let z_plinth = m.back_z - 0.06;
    let z_far = -12.85;
    let joint = [0.40, 0.38, 0.35];

    // On the platform, between the plinth and the slab edge.
    lay_flagstones(
        mesh,
        x0,
        x1,
        plat_rear + 0.04,
        z_plinth,
        PLATFORM_TOP + 0.034,
        0.028,
    );
    // Ground court, tucked under the platform face so no grass shows, and
    // out past the bottom nosing.
    mesh.add_box(
        Vec3::new((x0 + x1) * 0.5, 0.020, (plat_rear + z_far) * 0.5),
        Vec3::new(x1 - x0, 0.024, plat_rear - z_far + 0.08),
        joint,
    );
    lay_flagstones(mesh, x0, x1, z_far, plat_rear + 0.02, 0.048, 0.028);

    let kerb_h = 0.055;
    let kerb_y = 0.058;
    let kerb_w = 0.16;
    let depth = (plat_rear + 0.02) - z_far;
    mesh.add_box(
        Vec3::new(x0 - kerb_w * 0.35, kerb_y, z_far + depth * 0.5),
        Vec3::new(kerb_w, kerb_h, depth + kerb_w),
        kerb,
    );
    mesh.add_box(
        Vec3::new(x1 + kerb_w * 0.35, kerb_y, z_far + depth * 0.5),
        Vec3::new(kerb_w, kerb_h, depth + kerb_w),
        kerb,
    );
    let path_half = 1.55;
    let opening0 = m.door_x - path_half - 0.08;
    let opening1 = m.door_x + path_half + 0.08;
    let end_z = z_far - kerb_w * 0.45;
    mesh.add_box(
        Vec3::new((x0 + opening0) * 0.5, kerb_y, end_z),
        Vec3::new(opening0 - x0, kerb_h, kerb_w),
        kerb,
    );
    mesh.add_box(
        Vec3::new((opening1 + x1) * 0.5, kerb_y, end_z),
        Vec3::new(x1 - opening1, kerb_h, kerb_w),
        kerb,
    );

    let path_x0 = m.door_x - path_half;
    let path_x1 = m.door_x + path_half;
    let path_z0 = -14.52;
    let path_z1 = z_far + 0.18;
    mesh.add_box(
        Vec3::new(m.door_x, 0.030, (path_z0 + path_z1) * 0.5),
        Vec3::new(path_x1 - path_x0, 0.040, path_z1 - path_z0),
        road,
    );
    for side in [-1.0_f32, 1.0] {
        let edge = if side < 0.0 { path_x0 } else { path_x1 };
        mesh.add_box(
            Vec3::new(edge + side * kerb_w * 0.35, 0.050, (path_z0 + path_z1) * 0.5),
            Vec3::new(kerb_w, 0.045, path_z1 - path_z0),
            kerb,
        );
    }
}

fn lay_flagstones(
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    y: f32,
    h: f32,
) {
    let cols = 8;
    let span_z = (z1 - z0).abs();
    let rows = ((span_z / 0.62).round() as i32).clamp(2, 12);
    let pitch_x = (x1 - x0) / cols as f32;
    let pitch_z = span_z / rows as f32;
    let gap = 0.035;
    let z_lo = z0.min(z1);
    for row in 0..rows {
        for col in 0..cols {
            let cx = x0 + (col as f32 + 0.5) * pitch_x;
            let cz = z_lo + (row as f32 + 0.5) * pitch_z;
            let n = hash2(cx * 1.7, cz * 1.7);
            let color = lerp([0.54, 0.51, 0.46], [0.69, 0.65, 0.58], n);
            mesh.add_box(
                Vec3::new(cx, y, cz),
                Vec3::new((pitch_x - gap).max(0.08), h, (pitch_z - gap).max(0.08)),
                color,
            );
        }
    }
}

/// Centre of the lane beyond the village side road. The railway end of that
/// road is left alone; this only continues past z = -44.
pub fn lane_center(z: f32) -> f32 {
    let t = (-44.0 - z).max(0.0);
    26.0 + (t * 0.035).sin() * 5.5 + (t * 0.013).sin() * 2.4
}

fn on_country_lane(x: f32, z: f32) -> bool {
    z < -43.0 && z > -156.0 && (x - lane_center(z)).abs() < 5.2
}

fn add_river(mesh: &mut MeshBuilder) {
    let water_y = -0.78;
    let saved = mesh.material;
    mesh.material = 6.0;
    let mut z: f32 = -156.0;
    let step = 4.0_f32;
    while z < 156.0 {
        let z2 = (z + step).min(156.0_f32);
        let x0 = river_x(z);
        let x1 = river_x(z2);
        let half = 2.7;
        let y = water_y;
        let a = Vec3::new(x0 - half, y, z);
        let b = Vec3::new(x0 + half, y, z);
        let c = Vec3::new(x1 + half, y, z2);
        let d = Vec3::new(x1 - half, y, z2);
        mesh.add_quad(a, b, c, d, [0.05, 0.16, 0.18], a - Vec3::Y);
        z = z2;
    }
    mesh.material = saved;
    add_river_bridge(mesh);
    add_river_bank(mesh);
}

fn add_river_bridge(mesh: &mut MeshBuilder) {
    let brick = [0.55, 0.22, 0.16];
    let stone = [0.72, 0.70, 0.64];
    let blue = [0.28, 0.32, 0.38];
    let cx = river_x(0.0);
    let span = 4.35;
    let pier = 0.82;
    let arches = 3;
    let total = arches as f32 * span + (arches as f32 + 1.0) * pier;
    let origin = cx - total * 0.5;
    let z0 = -3.15;
    let z1 = 3.15;
    let spring = -0.50;
    let crown = -0.05;
    let deck_top = 0.0;
    mesh.material = 3.0;
    let mut x = origin;
    for i in 0..=arches {
        mesh.add_box(
            Vec3::new(x + pier * 0.5, (deck_top + -1.2) * 0.5, 0.0),
            Vec3::new(pier, deck_top - -1.2, z1 - z0),
            brick,
        );
        mesh.material = 0.0;
        mesh.add_box(
            Vec3::new(x + pier * 0.5, -0.15, 0.0),
            Vec3::new(pier + 0.06, 0.12, z1 - z0 + 0.08),
            stone,
        );
        for sign in [-1.0_f32, 1.0] {
            let face = if sign < 0.0 { z0 } else { z1 };
            mesh.add_smooth_cone(
                Vec3::new(x + pier * 0.5, -0.55, face),
                Vec3::new(x + pier * 0.5, -0.55, face + sign * 0.85),
                0.38,
                7,
                brick,
            );
        }
        mesh.material = 3.0;
        x += pier;
        if i == arches {
            break;
        }
        let bay0 = x;
        let bay1 = x + span;
        add_arch_ring(mesh, bay0, bay1, z0, z1, spring, crown, 0.42, blue);
        mesh.material = 3.0;
        mesh.add_box(
            Vec3::new((bay0 + bay1) * 0.5, (crown + deck_top) * 0.5, 0.0),
            Vec3::new(span, deck_top - crown, z1 - z0),
            brick,
        );
        x = bay1;
    }
    mesh.material = 0.0;
    mesh.add_box(
        Vec3::new(cx, deck_top + 0.08, 0.0),
        Vec3::new(total + 0.3, 0.16, z1 - z0 + 0.15),
        stone,
    );
    for sign in [-1.0_f32, 1.0] {
        mesh.material = 3.0;
        mesh.add_box(
            Vec3::new(cx, 0.28, sign * (z1 + 0.12)),
            Vec3::new(total + 0.2, 0.42, 0.22),
            brick,
        );
        mesh.material = 0.0;
        mesh.add_box(
            Vec3::new(cx, 0.52, sign * (z1 + 0.12)),
            Vec3::new(total + 0.28, 0.10, 0.30),
            stone,
        );
    }
    mesh.material = 0.0;
}

fn add_arch_ring(
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
    spring: f32,
    crown: f32,
    thick: f32,
    color: [f32; 3],
) {
    let span = x1 - x0;
    let rise = (crown - spring).max(0.05);
    let half = span * 0.5;
    let radius = (rise * rise + half * half) / (2.0 * rise);
    let mid = (x0 + x1) * 0.5;
    let cy = crown - radius;
    let theta = (half / (radius - rise)).atan();
    let segs = 8;
    mesh.material = 0.0;
    for i in 0..segs {
        let t0 = -theta + (2.0 * theta) * (i as f32 / segs as f32);
        let t1 = -theta + (2.0 * theta) * ((i + 1) as f32 / segs as f32);
        let tm = (t0 + t1) * 0.5;
        let r_mid = radius - thick * 0.45;
        let px = mid + tm.sin() * r_mid;
        let py = cy + tm.cos() * r_mid;
        let tangent = Vec3::new(tm.cos(), -tm.sin(), 0.0);
        let radial = Vec3::new(tm.sin(), tm.cos(), 0.0);
        let chord = (t1 - t0).abs() * r_mid * 1.08;
        mesh.add_oriented_box(
            Vec3::new(px, py, 0.0),
            tangent,
            radial,
            Vec3::Z,
            Vec3::new(chord, thick, z1 - z0),
            color,
        );
    }
}

fn add_river_bank(mesh: &mut MeshBuilder) {
    let mut rng = Rng(0xB19E_5EED);
    let reed = [0.25, 0.38, 0.18];
    for &z in &[-28.0_f32, -12.0, 8.0, 22.0, 46.0, -48.0] {
        for sign in [-1.0_f32, 1.0] {
            let x = river_x(z) + sign * 4.6;
            let y = terrain_height(x, z);
            for _k in 0..5 {
                let ox = x + rng.range(-0.4, 0.4);
                let oz = z + rng.range(-0.5, 0.5);
                let h = rng.range(0.35, 0.7);
                mesh.add_cylinder(
                    Vec3::new(ox, y, oz),
                    Vec3::new(ox, y + h, oz),
                    0.015,
                    4,
                    reed,
                );
            }
            if z.abs() < 30.0 && sign < 0.0 {
                add_broadleaf(mesh, &mut rng, x - sign * 1.2, z, false);
            }
        }
    }
}

fn add_country_lane(mesh: &mut MeshBuilder) {
    let road = [0.38, 0.36, 0.33];
    let verge = [0.42, 0.50, 0.28];
    let hedge = [0.16, 0.30, 0.15];
    let half = 1.45;
    let verge_w = 0.85;
    let z_start = -43.2;
    let z_end = -152.0;
    let step = 2.6;
    let mut samples: Vec<(f32, f32, f32, f32, f32)> = Vec::new();
    let mut z = z_start;
    while z >= z_end {
        let x = lane_center(z);
        let ahead = lane_center(z - 0.5);
        let dx = ahead - x;
        let dz = -0.5;
        let len = (dx * dx + dz * dz).sqrt().max(1e-4);
        let y = terrain_height(x, z) + 0.05;
        samples.push((x, y, z, -dz / len, dx / len));
        z -= step;
    }
    let below = |p: (f32, f32, f32, f32, f32)| Vec3::new(p.0, p.1 - 2.0, p.2);
    let at = |p: (f32, f32, f32, f32, f32), side: f32, y_off: f32| {
        Vec3::new(p.0 + p.3 * side, p.1 + y_off, p.2 + p.4 * side)
    };
    for w in samples.windows(2) {
        let (a, b) = (w[0], w[1]);
        mesh.add_quad(
            at(a, -half, 0.0),
            at(a, half, 0.0),
            at(b, half, 0.0),
            at(b, -half, 0.0),
            road,
            below(a),
        );
        for sign in [-1.0_f32, 1.0] {
            let inner = sign * half;
            let outer = sign * (half + verge_w);
            mesh.add_quad(
                at(a, inner, -0.02),
                at(a, outer, -0.02),
                at(b, outer, -0.02),
                at(b, inner, -0.02),
                verge,
                below(a),
            );
        }
    }
    let mut rng = Rng(0x1A4E_5EED);
    let mut z = z_start - 1.0;
    let mut n = 0;
    while z > z_end + 2.0 {
        let x = lane_center(z);
        let ahead = lane_center(z - 0.5);
        let dx = ahead - x;
        let len = (dx * dx + 0.25).sqrt().max(1e-4);
        let nx = 0.5 / len;
        let nz = dx / len;
        for sign in [-1.0_f32, 1.0] {
            let hx = x + nx * sign * 2.55;
            let hz = z + nz * sign * 2.55;
            let y = terrain_height(hx, hz);
            mesh.add_foliage_ellipsoid(
                Vec3::new(hx, y + 0.32, hz),
                Vec3::new(0.55, rng.range(0.32, 0.48), 0.42),
                scale_color(hedge, rng.range(0.88, 1.08)),
            );
            if n % 7 == 0 && sign > 0.0 {
                add_broadleaf(mesh, &mut rng, hx + nx * sign * 0.8, hz, true);
            }
        }
        n += 1;
        z -= rng.range(1.3, 2.1);
    }
}

fn add_town(mesh: &mut MeshBuilder) {
    let mut rng = Rng(0x00BA_4E51);
    let road = [0.33, 0.32, 0.31];
    let kerb = [0.74, 0.72, 0.67];
    let pave = [0.70, 0.67, 0.62];

    add_station_approach(mesh, road, kerb);
    // High street, parallel to the railway and in front of the terraces.
    mesh.add_box(
        Vec3::new(0.0, 0.03, -16.8),
        Vec3::new(100.0, 0.06, 5.0),
        road,
    );
    mesh.add_box(
        Vec3::new(0.0, 0.055, -14.4),
        Vec3::new(100.0, 0.04, 0.18),
        kerb,
    );
    mesh.add_box(
        Vec3::new(0.0, 0.055, -19.2),
        Vec3::new(100.0, 0.04, 0.18),
        kerb,
    );
    // A side road off the high street, further into the town.
    mesh.add_box(
        Vec3::new(26.0, 0.03, -31.0),
        Vec3::new(4.4, 0.06, 26.0),
        road,
    );
    // Back lane between the two rows.
    mesh.add_box(
        Vec3::new(-6.0, 0.025, -32.2),
        Vec3::new(78.0, 0.05, 3.2),
        pave,
    );

    add_terrace(&mut rng, mesh, -46.0, -8.0, -21.0, 7.3, 1.0);
    add_terrace(&mut rng, mesh, 4.0, 22.0, -21.0, 7.5, 1.0);
    add_terrace(&mut rng, mesh, 30.5, 48.0, -21.0, 7.1, 1.0);
    add_terrace(&mut rng, mesh, -42.0, -12.0, -35.4, 7.0, 1.0);
    add_terrace(&mut rng, mesh, -6.0, 20.0, -35.4, 7.4, 1.0);

    add_semis(&mut rng, mesh, -44.0, -46.0);
    add_villa(&mut rng, mesh, 40.0, -46.5);
    add_church(mesh, 8.0, -50.0);
    add_country_lane(mesh);

    for &x in &[-38.0_f32, -28.0, -16.0, 8.0, 14.0, 34.0, 42.0] {
        add_street_tree(&mut rng, mesh, x, -19.3);
    }
    add_street_tree(&mut rng, mesh, 23.4, -26.0);
    add_street_tree(&mut rng, mesh, 28.8, -38.0);
    add_street_tree(&mut rng, mesh, -20.0, -31.4);
}

fn add_terrace(
    rng: &mut Rng,
    mesh: &mut MeshBuilder,
    x0: f32,
    x1: f32,
    front_z: f32,
    depth: f32,
    face: f32,
) {
    let span = x1 - x0;
    let houses = (span / rng.range(4.7, 5.5)).round().clamp(2.0, 9.0) as i32;
    let width = span / houses as f32;
    let red = rng.f32() < 0.62;
    let brick = scale_color(
        if red {
            [0.62, 0.28, 0.20]
        } else {
            [0.79, 0.66, 0.40]
        },
        rng.range(0.92, 1.06),
    );
    let eaves = rng.range(5.45, 6.35);
    let roof_rise = rng.range(1.45, 2.25);
    let slate = scale_color([0.32, 0.35, 0.40], rng.range(0.88, 1.1));
    let back_z = front_z - face * depth;
    let zc = (front_z + back_z) * 0.5;
    let xc = (x0 + x1) * 0.5;
    mesh.material = 3.0;
    mesh.add_box(
        Vec3::new(xc, eaves * 0.5, zc),
        Vec3::new(span, eaves, depth),
        brick,
    );
    if red {
        let band = scale_color([0.78, 0.64, 0.40], rng.range(0.94, 1.04));
        mesh.add_box(
            Vec3::new(xc, eaves * 0.55, front_z + face * 0.02),
            Vec3::new(span + 0.04, 0.16, 0.06),
            band,
        );
    }
    let z_lo = back_z.min(front_z) - 0.2;
    let z_hi = back_z.max(front_z) + 0.28;
    mesh.material = 2.0;
    add_gable_roof(
        mesh,
        x0 - 0.12,
        x1 + 0.12,
        z_lo,
        z_hi,
        eaves - 0.04,
        eaves + roof_rise,
        slate,
        Some(brick),
    );
    mesh.material = 3.0;
    let ridge_z = (z_lo + z_hi) * 0.5;
    let y_ridge = eaves + roof_rise;
    // Garden wall, with a gate in front of each door.
    let wall_z = front_z + face * 1.05;
    let wall_h = 0.72;
    for i in 0..houses {
        let hx = x0 + (i as f32 + 0.5) * width;
        let door_x = hx + width * 0.22;
        let bay_x = hx - width * 0.16;
        let gap = 1.15;
        let left = hx - width * 0.5;
        let right = hx + width * 0.5;
        let gate0 = door_x - gap * 0.5;
        let gate1 = door_x + gap * 0.5;
        add_wall_run(mesh, left, gate0, wall_z, wall_h, brick);
        add_wall_run(mesh, gate1, right, wall_z, wall_h, brick);
        mesh.add_box(
            Vec3::new(gate0, wall_h * 0.55, wall_z),
            Vec3::new(0.16, wall_h + 0.18, 0.16),
            scale_color(brick, 0.85),
        );
        mesh.add_box(
            Vec3::new(gate1, wall_h * 0.55, wall_z),
            Vec3::new(0.16, wall_h + 0.18, 0.16),
            scale_color(brick, 0.85),
        );

        let bay_z = front_z + face * 0.38;
        mesh.add_box(
            Vec3::new(bay_x, 1.35, bay_z),
            Vec3::new(1.55, 2.35, 0.62),
            brick,
        );
        let saved_wall = mesh.material;
        mesh.material = 2.0;
        mesh.add_box(
            Vec3::new(bay_x, 2.58, bay_z),
            Vec3::new(1.7, 0.1, 0.78),
            slate,
        );
        mesh.material = saved_wall;
        add_sash(
            mesh,
            Vec3::new(bay_x, 1.45, bay_z + face * 0.32),
            face,
            0.7,
            1.15,
        );
        let door_paint = door_color(rng);
        add_house_door(mesh, door_x, front_z, face, door_paint);
        for (dx, uy) in [(-0.55_f32, eaves * 0.74), (0.55, eaves * 0.74)] {
            add_sash(
                mesh,
                Vec3::new(hx + dx, uy, front_z + face * 0.04),
                face,
                0.62,
                0.95,
            );
        }
        // Rear elevation, facing the town. Same sash proportions as the
        // street front, set just proud of the brick so the panes do not
        // fight the wall.
        let rear = -face;
        let rear_wall = back_z;
        add_sash(
            mesh,
            Vec3::new(bay_x, 1.45, rear_wall + rear * 0.04),
            rear,
            0.7,
            1.15,
        );
        add_house_door(mesh, door_x, rear_wall, rear, door_paint);
        for (dx, uy) in [(-0.55_f32, eaves * 0.74), (0.55, eaves * 0.74)] {
            add_sash(
                mesh,
                Vec3::new(hx + dx, uy, rear_wall + rear * 0.04),
                rear,
                0.62,
                0.95,
            );
        }
        if i % 2 == 0 {
            let stack_x = hx + width * 0.5 - 0.15;
            mesh.add_box(
                Vec3::new(stack_x, y_ridge + 0.35, ridge_z),
                Vec3::new(0.55, 1.15, 0.55),
                brick,
            );
            mesh.add_cylinder(
                Vec3::new(stack_x, y_ridge + 0.9, ridge_z),
                Vec3::new(stack_x, y_ridge + 1.35, ridge_z),
                0.1,
                12,
                [0.45, 0.28, 0.22],
            );
        }
    }
    // A small sash in each exposed gable end, high on the end wall.
    let gable_y = eaves - 0.9;
    add_sash_x(mesh, Vec3::new(x0 - 0.04, gable_y, zc), -1.0, 0.52, 0.78);
    add_sash_x(mesh, Vec3::new(x1 + 0.04, gable_y, zc), 1.0, 0.52, 0.78);
    mesh.material = 0.0;
}

fn add_wall_run(mesh: &mut MeshBuilder, x0: f32, x1: f32, z: f32, h: f32, brick: [f32; 3]) {
    if x1 - x0 < 0.2 {
        return;
    }
    mesh.add_box(
        Vec3::new((x0 + x1) * 0.5, h * 0.5, z),
        Vec3::new(x1 - x0, h, 0.16),
        scale_color(brick, 0.9),
    );
    let saved = mesh.material;
    mesh.material = 0.0;
    mesh.add_box(
        Vec3::new((x0 + x1) * 0.5, h + 0.04, z),
        Vec3::new(x1 - x0, 0.08, 0.2),
        [0.78, 0.76, 0.70],
    );
    mesh.material = saved;
}

fn add_lintel(mesh: &mut MeshBuilder, at: Vec3, face: f32, along_x: bool, width: f32) {
    let saved = mesh.material;
    mesh.material = 3.4;
    let size = if along_x {
        Vec3::new(width + 0.16, 0.14, 0.07)
    } else {
        Vec3::new(0.07, 0.14, width + 0.16)
    };
    let nudge = if along_x {
        Vec3::new(0.0, 0.0, face * 0.02)
    } else {
        Vec3::new(face * 0.02, 0.0, 0.0)
    };
    mesh.add_box(at + nudge, size, [0.50, 0.16, 0.12]);
    mesh.material = saved;
}

fn add_sash(mesh: &mut MeshBuilder, center: Vec3, face: f32, w: f32, h: f32) {
    let saved = mesh.material;
    mesh.material = 0.0;
    let frame = [0.94, 0.94, 0.91];
    let glass = [0.55, 0.70, 0.76];
    mesh.add_box(center, Vec3::new(w, h, 0.05), frame);
    mesh.add_box(
        center + Vec3::new(0.0, 0.0, face * 0.02),
        Vec3::new(w * 0.72, h * 0.78, 0.03),
        glass,
    );
    mesh.material = saved;
    add_lintel(
        mesh,
        center + Vec3::new(0.0, h * 0.5 + 0.02, 0.0),
        face,
        true,
        w,
    );
}

/// A sash on a wall that faces ±X. `w` runs along the wall.
fn add_sash_x(mesh: &mut MeshBuilder, center: Vec3, face_x: f32, w: f32, h: f32) {
    let saved = mesh.material;
    mesh.material = 0.0;
    let frame = [0.94, 0.94, 0.91];
    let glass = [0.55, 0.70, 0.76];
    mesh.add_box(center, Vec3::new(0.05, h, w), frame);
    mesh.add_box(
        center + Vec3::new(face_x * 0.02, 0.0, 0.0),
        Vec3::new(0.03, h * 0.78, w * 0.72),
        glass,
    );
    mesh.material = saved;
    add_lintel(
        mesh,
        center + Vec3::new(0.0, h * 0.5 + 0.02, 0.0),
        face_x,
        false,
        w,
    );
}

fn add_house_door(mesh: &mut MeshBuilder, x: f32, wall_z: f32, face: f32, color: [f32; 3]) {
    let saved = mesh.material;
    mesh.material = 0.0;
    mesh.add_box(
        Vec3::new(x, 1.15, wall_z + face * 0.04),
        Vec3::new(0.92, 2.15, 0.06),
        [0.93, 0.92, 0.88],
    );
    mesh.add_box(
        Vec3::new(x, 1.08, wall_z + face * 0.07),
        Vec3::new(0.72, 1.9, 0.05),
        color,
    );
    mesh.material = saved;
    add_lintel(mesh, Vec3::new(x, 2.28, wall_z), face, true, 0.92);
}

fn door_color(rng: &mut Rng) -> [f32; 3] {
    let palette = [
        [0.16, 0.17, 0.18],
        [0.18, 0.32, 0.24],
        [0.42, 0.16, 0.14],
        [0.22, 0.24, 0.32],
    ];
    palette[(rng.f32() * palette.len() as f32) as usize % palette.len()]
}

fn add_semis(rng: &mut Rng, mesh: &mut MeshBuilder, x: f32, z: f32) {
    let brick = scale_color([0.58, 0.26, 0.18], rng.range(0.94, 1.05));
    let slate = [0.30, 0.33, 0.38];
    let w = 11.5;
    let d = 8.2;
    let eaves = 6.6;
    mesh.material = 3.0;
    mesh.add_box(Vec3::new(x, eaves * 0.5, z), Vec3::new(w, eaves, d), brick);
    mesh.material = 2.0;
    add_gable_roof(
        mesh,
        x - w * 0.5 - 0.2,
        x + w * 0.5 + 0.2,
        z - d * 0.5 - 0.25,
        z + d * 0.5 + 0.3,
        eaves,
        eaves + 2.4,
        slate,
        Some(brick),
    );
    mesh.material = 3.0;
    for side in [-1.0_f32, 1.0] {
        let bx = x + side * 2.2;
        mesh.add_box(
            Vec3::new(bx, 1.5, z + d * 0.5 + 0.35),
            Vec3::new(1.8, 4.6, 0.7),
            brick,
        );
        add_sash(mesh, Vec3::new(bx, 1.4, z + d * 0.5 + 0.72), 1.0, 0.85, 1.3);
        add_sash(mesh, Vec3::new(bx, 4.3, z + d * 0.5 + 0.72), 1.0, 0.7, 1.05);
        let dx = x + side * 4.3;
        let paint = door_color(rng);
        mesh.add_box(
            Vec3::new(dx, 1.15, z + d * 0.5 + 0.05),
            Vec3::new(0.85, 2.2, 0.08),
            paint,
        );
        let rear = z - d * 0.5;
        add_sash(mesh, Vec3::new(bx, 1.4, rear - 0.04), -1.0, 0.85, 1.3);
        add_sash(mesh, Vec3::new(bx, 4.3, rear - 0.04), -1.0, 0.7, 1.05);
        add_house_door(mesh, dx, rear, -1.0, paint);
    }
    add_sash_x(
        mesh,
        Vec3::new(x - w * 0.5 - 0.04, eaves - 1.05, z),
        -1.0,
        0.55,
        0.8,
    );
    add_sash_x(
        mesh,
        Vec3::new(x + w * 0.5 + 0.04, eaves - 1.05, z),
        1.0,
        0.55,
        0.8,
    );
    mesh.add_box(
        Vec3::new(x, eaves + 2.7, z),
        Vec3::new(0.7, 1.3, 0.7),
        brick,
    );
    mesh.add_cylinder(
        Vec3::new(x, eaves + 3.3, z),
        Vec3::new(x, eaves + 3.8, z),
        0.12,
        12,
        [0.42, 0.26, 0.2],
    );
    mesh.add_box(
        Vec3::new(x, 0.4, z + d * 0.5 + 1.3),
        Vec3::new(w + 1.2, 0.75, 0.16),
        scale_color(brick, 0.9),
    );
    mesh.material = 0.0;
}

fn add_villa(rng: &mut Rng, mesh: &mut MeshBuilder, x: f32, z: f32) {
    let brick = scale_color([0.76, 0.62, 0.38], rng.range(0.95, 1.06));
    let slate = [0.28, 0.32, 0.38];
    let w = 8.4;
    let d = 7.6;
    let eaves = 6.9;
    mesh.material = 3.0;
    mesh.add_box(Vec3::new(x, eaves * 0.5, z), Vec3::new(w, eaves, d), brick);
    mesh.material = 2.0;
    add_gable_roof(
        mesh,
        x - w * 0.5 - 0.3,
        x + w * 0.5 + 0.3,
        z - d * 0.5 - 0.3,
        z + d * 0.5 + 0.35,
        eaves,
        eaves + 2.6,
        slate,
        Some(brick),
    );
    mesh.material = 3.0;
    mesh.add_box(
        Vec3::new(x - 1.4, 1.55, z + d * 0.5 + 0.45),
        Vec3::new(2.4, 2.7, 0.85),
        brick,
    );
    add_sash(
        mesh,
        Vec3::new(x - 1.4, 1.5, z + d * 0.5 + 0.9),
        1.0,
        1.3,
        1.5,
    );
    add_sash(
        mesh,
        Vec3::new(x - 1.4, 4.6, z + d * 0.5 + 0.9),
        1.0,
        1.1,
        1.15,
    );
    mesh.add_box(
        Vec3::new(x + 2.3, 1.2, z + d * 0.5 + 0.35),
        Vec3::new(1.5, 2.5, 1.1),
        brick,
    );
    mesh.add_box(
        Vec3::new(x + 2.3, 1.15, z + d * 0.5 + 0.92),
        Vec3::new(0.9, 2.15, 0.06),
        [0.15, 0.28, 0.22],
    );
    let rear = z - d * 0.5;
    add_sash(mesh, Vec3::new(x - 1.4, 1.5, rear - 0.04), -1.0, 1.1, 1.35);
    add_sash(mesh, Vec3::new(x - 1.4, 4.6, rear - 0.04), -1.0, 0.95, 1.05);
    add_sash(mesh, Vec3::new(x + 1.6, 4.5, rear - 0.04), -1.0, 0.7, 0.95);
    add_house_door(mesh, x + 2.2, rear, -1.0, [0.15, 0.28, 0.22]);
    add_sash_x(
        mesh,
        Vec3::new(x - w * 0.5 - 0.04, eaves - 1.1, z),
        -1.0,
        0.55,
        0.85,
    );
    add_sash_x(
        mesh,
        Vec3::new(x + w * 0.5 + 0.04, eaves - 1.1, z),
        1.0,
        0.55,
        0.85,
    );
    for sx in [-2.2_f32, 2.2] {
        mesh.add_box(
            Vec3::new(x + sx, eaves + 2.9, z - 1.2),
            Vec3::new(0.55, 1.2, 0.55),
            brick,
        );
        mesh.add_cylinder(
            Vec3::new(x + sx, eaves + 3.45, z - 1.2),
            Vec3::new(x + sx, eaves + 3.95, z - 1.2),
            0.1,
            12,
            [0.5, 0.32, 0.24],
        );
    }
    mesh.add_box(
        Vec3::new(x, 0.42, z + d * 0.5 + 2.0),
        Vec3::new(w + 3.0, 0.8, 0.16),
        [0.55, 0.28, 0.22],
    );
    mesh.material = 0.0;
}

fn add_farm_sash(
    mesh: &mut MeshBuilder,
    glass: &mut MeshBuilder,
    x: f32,
    y: f32,
    z: f32,
    face: f32,
    w: f32,
    h: f32,
) {
    let frame = [0.93, 0.90, 0.82];
    let bar = [0.16, 0.16, 0.17];
    let saved = mesh.specular;
    mesh.specular = 0.0;
    mesh.material = 0.0;
    mesh.add_box(
        Vec3::new(x, y, z + face * 0.02),
        if face.abs() > 0.5 {
            Vec3::new(w + 0.06, h + 0.06, 0.04)
        } else {
            Vec3::new(0.04, h + 0.06, w + 0.06)
        },
        frame,
    );
    mesh.specular = 0.12;
    if face.abs() > 0.5 {
        mesh.add_box(Vec3::new(x, y, z + face * 0.035), Vec3::new(0.03, h, 0.025), bar);
        mesh.add_box(Vec3::new(x, y, z + face * 0.035), Vec3::new(w, 0.03, 0.025), bar);
    }
    mesh.specular = saved;
    glass.material = 1.35;
    glass.specular = 0.55;
    let c = Vec3::new(x, y, z + face * 0.028);
    let hw = w * 0.5 - 0.02;
    let hh = h * 0.5 - 0.02;
    glass.add_quad(
        c + Vec3::new(-hw, -hh, 0.0),
        c + Vec3::new(hw, -hh, 0.0),
        c + Vec3::new(hw, hh, 0.0),
        c + Vec3::new(-hw, hh, 0.0),
        [0.62, 0.74, 0.80],
        c - Vec3::new(0.0, 0.0, face),
    );
    glass.material = 0.0;
    glass.specular = 0.0;
}

fn add_farm_track(mesh: &mut MeshBuilder, x: f32, z0: f32, z1: f32) {
    let dirt = [0.45, 0.36, 0.24];
    let verge = [0.40, 0.55, 0.26];
    let steps = 14;
    let half = 0.7;
    for i in 0..steps {
        let ta = i as f32 / steps as f32;
        let tb = (i + 1) as f32 / steps as f32;
        let za = z0 + (z1 - z0) * ta;
        let zb = z0 + (z1 - z0) * tb;
        let ya = terrain_height(x, za) + 0.05;
        let yb = terrain_height(x, zb) + 0.05;
        let y = (ya + yb) * 0.5;
        mesh.add_box(
            Vec3::new(x, y, (za + zb) * 0.5),
            Vec3::new(half * 2.0, 0.04, (zb - za).abs() * 0.96),
            dirt,
        );
        for side in [-1.0_f32, 1.0] {
            mesh.add_box(
                Vec3::new(x + side * (half + 0.45), y - 0.005, (za + zb) * 0.5),
                Vec3::new(0.7, 0.03, (zb - za).abs() * 0.96),
                verge,
            );
        }
    }
}

fn add_cow(mesh: &mut MeshBuilder, x: f32, z: f32, yaw: f32, head_down: bool) {
    let y = terrain_height(x, z);
    let hide = [0.92, 0.90, 0.84];
    let patch = [0.12, 0.10, 0.09];
    let saved = mesh.material;
    mesh.material = 0.0;
    let body = Vec3::new(x, y + 0.42, z);
    mesh.add_smooth_ellipsoid(body, Vec3::new(0.46, 0.22, 0.18), hide);
    mesh.add_smooth_ellipsoid(
        body + Vec3::new(0.05, 0.06, 0.0),
        Vec3::new(0.22, 0.12, 0.16),
        patch,
    );
    let neck = if head_down { 0.22 } else { 0.34 };
    let head = body + Vec3::new(yaw.cos() * 0.42, neck - 0.42, yaw.sin() * 0.42);
    mesh.add_smooth_ellipsoid(head, Vec3::new(0.16, 0.12, 0.10), hide);
    for (sx, sz) in [(-0.16, -0.08), (0.16, -0.08), (-0.16, 0.08), (0.16, 0.08)] {
        mesh.add_cylinder(
            Vec3::new(x + sx, y + 0.02, z + sz),
            Vec3::new(x + sx, y + 0.28, z + sz),
            0.035,
            6,
            patch,
        );
    }
    mesh.material = saved;
}

/// A small farm beyond the church, sized to the 0.779 figures.
fn add_farmstead(mesh: &mut MeshBuilder, glass: &mut MeshBuilder) {
    let x = 4.0;
    let z = -74.0;
    let y0 = terrain_height(x, z);
    let brick = [0.62, 0.28, 0.20];
    let tile = [0.62, 0.24, 0.16];
    let wood = [0.40, 0.26, 0.16];
    let black = [0.10, 0.10, 0.11];
    add_farm_track(mesh, 4.5, -57.5, -71.6);

    // House, front toward the church (+Z).
    let hx = x - 1.6;
    let hz = z + 0.4;
    let hw = 3.8;
    let hd = 2.7;
    let eaves = 2.05;
    mesh.material = 3.0;
    mesh.add_box(
        Vec3::new(hx, y0 + eaves * 0.5, hz),
        Vec3::new(hw, eaves, hd),
        brick,
    );
    mesh.material = 0.0;
    let y_eave = y0 + eaves - 0.04;
    let y_ridge = y_eave + 0.85;
    add_gable_roof(
        mesh,
        hx - hw * 0.5 - 0.12,
        hx + hw * 0.5 + 0.12,
        hz - hd * 0.5 - 0.15,
        hz + hd * 0.5 + 0.18,
        y_eave,
        y_ridge,
        tile,
        Some(brick),
    );
    mesh.material = 3.0;
    for end in [-1.0_f32, 1.0] {
        let cx = hx + end * (hw * 0.5 - 0.28);
        mesh.add_box(
            Vec3::new(cx, y_ridge + 0.38, hz),
            Vec3::new(0.38, 0.85, 0.38),
            brick,
        );
        mesh.add_cylinder(
            Vec3::new(cx, y_ridge + 0.78, hz),
            Vec3::new(cx, y_ridge + 1.05, hz),
            0.08,
            8,
            [0.45, 0.22, 0.16],
        );
    }
    // Porch on the church side.
    let porch_z = hz + hd * 0.5;
    mesh.material = 0.0;
    for sx in [-0.55_f32, 0.55] {
        mesh.add_cylinder(
            Vec3::new(hx + sx, y0, porch_z + 0.35),
            Vec3::new(hx + sx, y0 + 1.05, porch_z + 0.35),
            0.045,
            8,
            wood,
        );
    }
    mesh.add_box(
        Vec3::new(hx, y0 + 1.12, porch_z + 0.28),
        Vec3::new(1.5, 0.08, 0.7),
        tile,
    );
    mesh.add_box(
        Vec3::new(hx, y0 + 0.7, porch_z + 0.02),
        Vec3::new(0.55, 1.15, 0.06),
        [0.28, 0.16, 0.12],
    );
    let front_z = hz + hd * 0.5;
    for (dx, uy) in [(-0.85_f32, 0.55), (0.85, 0.55), (-0.85, 1.45), (0.0, 1.45), (0.85, 1.45)] {
        add_farm_sash(mesh, glass, hx + dx, y0 + uy, front_z, 1.0, 0.42, 0.58);
    }
    // Weatherboarded barn, doors toward the yard.
    let bx = x + 3.4;
    let bz = z - 0.6;
    mesh.material = 0.0;
    mesh.add_box(Vec3::new(bx, y0 + 0.85, bz), Vec3::new(2.6, 1.7, 4.4), black);
    for i in 0..6 {
        let yy = y0 + 0.25 + i as f32 * 0.26;
        mesh.add_box(
            Vec3::new(bx - 1.32, yy, bz),
            Vec3::new(0.04, 0.06, 4.2),
            [0.16, 0.16, 0.17],
        );
    }
    mesh.add_box(
        Vec3::new(bx, y0 + 1.85, bz),
        Vec3::new(2.9, 0.12, 4.7),
        [0.22, 0.18, 0.16],
    );
    mesh.add_box(
        Vec3::new(bx - 1.28, y0 + 0.75, bz),
        Vec3::new(0.06, 1.4, 1.5),
        [0.24, 0.16, 0.11],
    );

    // Low brick yard wall with a gate toward the track.
    mesh.material = 3.0;
    let wall_h = 0.48;
    let gate_z = z + 2.3;
    let segments = [
        (x - 4.2, z + 2.2, 7.6, 0.16),
        (x - 4.2, z - 3.2, 0.16, 5.2),
        (x + 5.4, z - 0.4, 0.16, 5.6),
        (x + 0.6, z - 3.2, 9.6, 0.16),
    ];
    for (cx, cz, w, d) in segments {
        mesh.add_box(
            Vec3::new(cx, y0 + wall_h * 0.5, cz),
            Vec3::new(w, wall_h, d),
            brick,
        );
    }
    mesh.material = 0.0;
    for px in [x - 0.7, x + 1.6] {
        mesh.add_box(
            Vec3::new(px, y0 + 0.7, gate_z),
            Vec3::new(0.1, 1.15, 0.1),
            wood,
        );
    }

    // Haystack and cart in the yard.
    mesh.add_smooth_ellipsoid(
        Vec3::new(x + 1.2, y0 + 0.55, z - 1.4),
        Vec3::new(0.7, 0.55, 0.7),
        [0.76, 0.62, 0.28],
    );
    mesh.add_smooth_ellipsoid(
        Vec3::new(x + 1.2, y0 + 1.05, z - 1.4),
        Vec3::new(0.38, 0.28, 0.38),
        [0.70, 0.56, 0.24],
    );
    mesh.add_box(
        Vec3::new(x - 0.4, y0 + 0.42, z + 0.6),
        Vec3::new(1.15, 0.28, 0.55),
        wood,
    );
    for wx in [-0.38_f32, 0.38] {
        mesh.add_cylinder(
            Vec3::new(x - 0.4 + wx, y0 + 0.22, z + 0.35),
            Vec3::new(x - 0.4 + wx, y0 + 0.22, z + 0.85),
            0.16,
            10,
            [0.18, 0.18, 0.19],
        );
    }

    // Hedged paddock with grazing cows, beyond the yard.
    let field_z = z - 6.5;
    mesh.material = 0.0;
    for i in 0..8 {
        let fx = x - 3.5 + i as f32 * 0.9;
        mesh.add_foliage_ellipsoid(
            Vec3::new(fx, y0 + 0.28, field_z + 1.6),
            Vec3::new(0.42, 0.28, 0.28),
            [0.30, 0.46, 0.22],
        );
    }
    add_cow(mesh, x - 2.2, field_z, 0.4, true);
    add_cow(mesh, x - 0.4, field_z - 0.8, 1.2, false);
    add_cow(mesh, x + 1.6, field_z + 0.3, -0.6, true);
}

fn add_church(mesh: &mut MeshBuilder, x: f32, z: f32) {
    let stone = [0.64, 0.60, 0.54];
    let slate = [0.30, 0.33, 0.37];
    let nave_h = 7.2;
    mesh.add_box(
        Vec3::new(x, nave_h * 0.5, z),
        Vec3::new(16.0, nave_h, 8.2),
        stone,
    );
    add_gable_roof(
        mesh,
        x - 8.3,
        x + 6.2,
        z - 4.5,
        z + 4.5,
        nave_h - 0.1,
        nave_h + 2.8,
        slate,
        None,
    );
    let tower_x = x + 6.4;
    let tower_h = 13.5;
    mesh.add_box(
        Vec3::new(tower_x, tower_h * 0.5, z),
        Vec3::new(4.6, tower_h, 4.6),
        scale_color(stone, 0.96),
    );
    mesh.add_box(
        Vec3::new(tower_x, tower_h - 0.15, z),
        Vec3::new(5.0, 0.35, 5.0),
        [0.5, 0.48, 0.44],
    );
    add_sash(mesh, Vec3::new(tower_x, 8.5, z + 2.35), 1.0, 0.7, 2.4);
    add_sash(mesh, Vec3::new(x - 2.0, 3.2, z + 4.15), 1.0, 0.7, 2.6);
    add_sash(mesh, Vec3::new(x + 1.5, 3.2, z + 4.15), 1.0, 0.7, 2.6);
    mesh.add_box(
        Vec3::new(x - 5.5, 1.6, z + 4.2),
        Vec3::new(1.4, 3.0, 0.2),
        [0.28, 0.2, 0.14],
    );
    // Spire. Smooth cone so the silhouette is round, like the other curves.
    mesh.add_smooth_cone(
        Vec3::new(tower_x, tower_h + 0.1, z),
        Vec3::new(tower_x, tower_h + 9.5, z),
        2.15,
        16,
        slate,
    );
}

fn add_street_tree(rng: &mut Rng, mesh: &mut MeshBuilder, x: f32, z: f32) {
    let foliage = scale_color([0.34, 0.55, 0.28], rng.range(0.88, 1.12));
    let h = rng.range(2.4, 3.4);
    mesh.add_cylinder(
        Vec3::new(x, 0.0, z),
        Vec3::new(x, h, z),
        0.11,
        8,
        [0.42, 0.30, 0.18],
    );
    mesh.add_foliage_ellipsoid(
        Vec3::new(x, h + 0.85, z),
        Vec3::new(
            rng.range(0.9, 1.25),
            rng.range(0.7, 1.0),
            rng.range(0.9, 1.2),
        ),
        foliage,
    );
}

fn add_signals(mesh: &mut MeshBuilder) {
    mesh.specular = 0.04;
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

/// Carriage side with the two windows set back into the panel, not stuck on it.
fn add_coach_body(mesh: &mut MeshBuilder, cx: f32, color: [f32; 3]) {
    let y0 = COACH_BODY_BOTTOM;
    let y1 = COACH_BODY_TOP;
    let half_len = 2.05;
    let x0 = cx - half_len;
    let x1 = cx + half_len;
    let outer = COACH_HALF;
    let recess = 0.025_f32;
    let win_y = 1.16;
    let win_hy = 0.14;
    // Four compartment doors, and a fixed quarter-light between each pair.
    let doors = [cx - 1.44, cx - 0.48, cx + 0.48, cx + 1.44];
    let lights = [cx - 0.96, cx, cx + 0.96];
    let win_bot = win_y - win_hy;
    let win_top = win_y + win_hy;
    let end_t = 0.07;

    // Inner volume, clear of the glass, so a steep glance still meets a wall.
    mesh.add_box(
        Vec3::new(cx, (y0 + y1) * 0.5, 0.0),
        Vec3::new((x1 - x0) - end_t * 2.0, (y1 - y0) - 0.02, COACH_WIDTH - 0.28),
        scale_color(color, 0.55),
    );
    mesh.add_box(
        Vec3::new(x0 + end_t * 0.5, (y0 + y1) * 0.5, 0.0),
        Vec3::new(end_t, y1 - y0, outer * 2.0),
        color,
    );
    mesh.add_box(
        Vec3::new(x1 - end_t * 0.5, (y0 + y1) * 0.5, 0.0),
        Vec3::new(end_t, y1 - y0, outer * 2.0),
        color,
    );

    let saved = mesh.specular;
    for &side in &[-1.0_f32, 1.0] {
        let zc = side * (outer - recess * 0.5);
        let mut panel = |xa: f32, xb: f32, ya: f32, yb: f32| {
            if xb - xa < 0.015 || yb - ya < 0.015 {
                return;
            }
            mesh.add_box(
                Vec3::new((xa + xb) * 0.5, (ya + yb) * 0.5, zc),
                Vec3::new(xb - xa, yb - ya, recess),
                color,
            );
        };
        let span0 = x0 + end_t;
        let span1 = x1 - end_t;
        panel(span0, span1, y0, win_bot);
        panel(span0, span1, win_top, y1);
        let mut cuts: Vec<(f32, f32)> = Vec::new();
        for dx in doors {
            cuts.push((dx - 0.085, dx + 0.085));
        }
        for lx in lights {
            cuts.push((lx - 0.09, lx + 0.09));
        }
        cuts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut cursor = span0;
        for (a, b) in cuts {
            panel(cursor, a, win_bot, win_top);
            cursor = b;
        }
        panel(cursor, span1, win_bot, win_top);

        // Door outline, set in from the outer skin so the edge is a real reveal.
        // Outline sits proud of the waist, above the coping, so it does not
        // widen the coach at platform height.
        let door_z = side * (outer + 0.008);
        let line = scale_color(color, 0.78);
        for dx in doors {
            mesh.add_box(
                Vec3::new(dx, 1.46, door_z),
                Vec3::new(0.36, 0.028, 0.012),
                line,
            );
            mesh.add_box(
                Vec3::new(dx - 0.165, 1.14, door_z),
                Vec3::new(0.028, 0.64, 0.012),
                line,
            );
            mesh.add_box(
                Vec3::new(dx + 0.165, 1.14, door_z),
                Vec3::new(0.028, 0.64, 0.012),
                line,
            );
        }

        mesh.specular = 0.0;
        mesh.material = 1.0;
        let glass = [0.09, 0.11, 0.10];
        let gz = side * (outer - recess - 0.003);
        let pane = |mesh: &mut MeshBuilder, x: f32, hx: f32| {
            let c = Vec3::new(x, win_y, gz);
            let interior = Vec3::new(x, win_y, 0.0);
            mesh.add_quad(
                c + Vec3::new(-hx, -win_hy, 0.0),
                c + Vec3::new(hx, -win_hy, 0.0),
                c + Vec3::new(hx, win_hy, 0.0),
                c + Vec3::new(-hx, win_hy, 0.0),
                glass,
                interior,
            );
        };
        for dx in doors {
            pane(mesh, dx, 0.075);
        }
        for lx in lights {
            pane(mesh, lx, 0.08);
        }
        mesh.material = 0.0;

        let brass = [0.72, 0.58, 0.28];
        let iron = [0.16, 0.16, 0.17];
        mesh.specular = 0.2;
        for dx in doors {
            mesh.add_box(
                Vec3::new(dx + 0.10, win_y - 0.02, side * (outer + 0.012)),
                Vec3::new(0.018, 0.22, 0.012),
                [0.35, 0.22, 0.12],
            );
            mesh.add_box(
                Vec3::new(dx + 0.11, 1.02, side * (outer + 0.018)),
                Vec3::new(0.045, 0.035, 0.02),
                brass,
            );
            for edge in [-0.20_f32, 0.20] {
                mesh.add_cylinder(
                    Vec3::new(dx + edge, 0.78, side * (outer + 0.02)),
                    Vec3::new(dx + edge, 1.42, side * (outer + 0.02)),
                    0.011,
                    6,
                    iron,
                );
            }
            mesh.add_box(
                Vec3::new(dx, 0.50, side * (outer + 0.06)),
                Vec3::new(0.42, 0.035, 0.10),
                iron,
            );
        }
        mesh.specular = saved;
    }
}

fn build_passenger(palette: TrainPalette, road: usize, track_z: f32, direction: f32) -> TrainAsset {
    let mut mesh = MeshBuilder::new();
    let mut wheels = Vec::new();
    add_locomotive(&mut mesh, &mut wheels, &palette);
    let dark = [0.18, 0.17, 0.18];
    let car_radius = 0.21;
    // Three carriages trailing behind the locomotive (local -X).
    mesh.specular = 0.04;
    for i in 0..3 {
        let cx = -3.55 - i as f32 * 4.60;
        mesh.add_box(
            Vec3::new(cx, 0.58, 0.0),
            Vec3::new(4.15, 0.16, COACH_WIDTH - 0.08),
            dark,
        );
        add_buffer_beam(&mut mesh, cx + 2.02, 1.0, 0.50, COACH_WIDTH - 0.06, dark);
        add_buffer_beam(&mut mesh, cx - 2.02, -1.0, 0.50, COACH_WIDTH - 0.06, dark);
        add_coach_body(&mut mesh, cx, palette.car);
        mesh.add_box(
            Vec3::new(cx, 1.56, 0.0),
            Vec3::new(4.28, 0.12, COACH_WIDTH + 0.06),
            palette.car_roof,
        );
        mesh.add_box(
            Vec3::new(cx, 0.78, 0.0),
            Vec3::new(4.08, 0.10, COACH_WIDTH - 0.12),
            palette.accent,
        );
        add_axles(&mut wheels, cx, 1.35, car_radius);
    }
    mesh.specular = 0.0;
    finish_train(
        mesh,
        wheels,
        road,
        track_z,
        direction,
        Service::Passenger,
        TRAIN_TAIL,
        Vec::new(),
    )
}

fn build_freight(palette: TrainPalette, road: usize, track_z: f32, direction: f32) -> TrainAsset {
    let mut mesh = MeshBuilder::new();
    let mut wheels = Vec::new();
    add_locomotive(&mut mesh, &mut wheels, &palette);
    // Catalogue order. The brake van stays last when the others are shuffled.
    let kinds = [
        Wagon::Coal,
        Wagon::Box([0.55, 0.27, 0.18]),
        Wagon::Coal,
        Wagon::Tank,
        Wagon::Box([0.36, 0.42, 0.34]),
        Wagon::Brake,
    ];
    let mut wagons = Vec::with_capacity(kinds.len());
    for kind in kinds {
        let mut body = MeshBuilder::new();
        let mut axles = Vec::new();
        add_wagon(&mut body, &mut axles, 0.0, kind);
        wagons.push(WagonAsset {
            mesh: body.finish(),
            wheels: axles,
            brake: matches!(kind, Wagon::Brake),
        });
    }
    finish_train(
        mesh,
        wheels,
        road,
        track_z,
        direction,
        Service::Freight,
        FREIGHT_TAIL,
        wagons,
    )
}

/// Along-track offset of wagon `slot`, behind the locomotive. Slot 0 is the
/// first wagon, and the brake van always occupies the last slot.
pub fn wagon_offset(slot: usize) -> f32 {
    -4.15 - slot as f32 * 3.68
}

/// Lap count for a freight, incrementing each time it wraps back into the scene.
fn cycle_wraps() -> [u32; 2] {
    use std::sync::OnceLock;
    static WRAPS: OnceLock<[u32; 2]> = OnceLock::new();
    *WRAPS.get_or_init(|| {
        let mut cold = Traffic::cold();
        cold.advance_to(SIM_CYCLE);
        [cold.freight_lap(0), cold.freight_lap(1)]
    })
}

fn puff_identity(time: f32, train: usize, k: u32) -> u32 {
    let phase = (time.rem_euclid(SIM_CYCLE) * 1000.0).round() as u32;
    phase
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((train as u32).wrapping_mul(0x85EB_CA6B))
        .wrapping_add(k.wrapping_mul(0xC2B2_AE35))
}

/// Shuffle the five goods wagons. Index 5 is the brake van and stays last.
/// The two roads and successive laps do not share an order.
pub fn wagon_order(road: usize, lap: u32) -> [usize; 6] {
    let mut idx = [0usize, 1, 2, 3, 4, 5];
    let mut state = 0x00C0_FFEE_u32
        .wrapping_add((road as u32).wrapping_mul(0x045D_9F3B))
        .wrapping_add(lap.wrapping_mul(0x027B_B2EE));
    for i in (1..5).rev() {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let j = ((state >> 17) as usize) % (i + 1);
        idx.swap(i, j);
    }
    idx
}

fn finish_train(
    mesh: MeshBuilder,
    wheels: Vec<WheelSpec>,
    road: usize,
    track_z: f32,
    direction: f32,
    service: Service,
    tail: f32,
    wagons: Vec<WagonAsset>,
) -> TrainAsset {
    TrainAsset {
        mesh: mesh.finish(),
        wheels,
        chimney: LOCO_CHIMNEY,
        track_z,
        direction,
        road,
        service,
        nose: TRAIN_NOSE,
        tail,
        wagons,
    }
}

fn add_buffer_beam(
    mesh: &mut MeshBuilder,
    face_x: f32,
    outward: f32,
    y: f32,
    width: f32,
    color: [f32; 3],
) {
    mesh.add_box(
        Vec3::new(face_x - outward * 0.05, y, 0.0),
        Vec3::new(0.10, 0.22, width),
        color,
    );
    let metal = [0.22, 0.22, 0.24];
    let head = [0.30, 0.30, 0.32];
    for side in [-1.0_f32, 1.0] {
        let z = side * BUFFER_HALF;
        let tip = face_x + outward * 0.12;
        mesh.add_cylinder(Vec3::new(face_x, y, z), Vec3::new(tip, y, z), 0.045, 10, metal);
        mesh.add_cylinder(
            Vec3::new(tip - outward * 0.02, y, z),
            Vec3::new(tip + outward * 0.035, y, z),
            0.07,
            10,
            head,
        );
    }
}

fn add_cab(mesh: &mut MeshBuilder, color: [f32; 3], z_half: f32) {
    let x0 = -1.575;
    let x1 = -0.325;
    let y0 = 0.55;
    let y1 = 1.70;
    let thick = 0.06;
    let recess = 0.028;
    let side_x = -0.95;
    let side_hx = 0.28;
    let side_y = 1.22;
    let side_hy = 0.20;
    let spec_y = 1.22;
    let spec_hy = 0.18;
    let spec_hz = 0.12;
    let spec_z = 0.22;
    let rear_y = 1.18;
    let rear_hy = 0.18;
    let rear_hz = 0.24;

    let mut side_panel = |side: f32, xa: f32, xb: f32, ya: f32, yb: f32| {
        if xb - xa < 0.02 || yb - ya < 0.02 {
            return;
        }
        let z_outer = side * z_half;
        mesh.add_box(
            Vec3::new((xa + xb) * 0.5, (ya + yb) * 0.5, z_outer - side * thick * 0.5),
            Vec3::new(xb - xa, yb - ya, thick),
            color,
        );
    };
    for side in [-1.0_f32, 1.0] {
        let win_x0 = side_x - side_hx;
        let win_x1 = side_x + side_hx;
        let win_y0 = side_y - side_hy;
        let win_y1 = side_y + side_hy;
        side_panel(side, x0, x1, y0, win_y0);
        side_panel(side, x0, x1, win_y1, y1);
        side_panel(side, x0, win_x0, win_y0, win_y1);
        side_panel(side, win_x1, x1, win_y0, win_y1);
    }

    let mut x_panel = |x_outer: f32, inward: f32, ya: f32, yb: f32, za: f32, zb: f32| {
        if yb - ya < 0.02 || zb - za < 0.02 {
            return;
        }
        mesh.add_box(
            Vec3::new(
                x_outer + inward * thick * 0.5,
                (ya + yb) * 0.5,
                (za + zb) * 0.5,
            ),
            Vec3::new(thick, yb - ya, zb - za),
            color,
        );
    };
    let z_lo = -z_half + thick;
    let z_hi = z_half - thick;
    let spec_bot = spec_y - spec_hy;
    let spec_top = spec_y + spec_hy;
    x_panel(x1, -1.0, y0, spec_bot, z_lo, z_hi);
    x_panel(x1, -1.0, spec_top, y1, z_lo, z_hi);
    x_panel(x1, -1.0, spec_bot, spec_top, z_lo, -spec_z - spec_hz);
    x_panel(x1, -1.0, spec_bot, spec_top, -spec_z + spec_hz, spec_z - spec_hz);
    x_panel(x1, -1.0, spec_bot, spec_top, spec_z + spec_hz, z_hi);

    let rear_bot = rear_y - rear_hy;
    let rear_top = rear_y + rear_hy;
    x_panel(x0, 1.0, y0, rear_bot, z_lo, z_hi);
    x_panel(x0, 1.0, rear_top, y1, z_lo, z_hi);
    x_panel(x0, 1.0, rear_bot, rear_top, z_lo, -rear_hz);
    x_panel(x0, 1.0, rear_bot, rear_top, rear_hz, z_hi);

    // Dark interior, clear of every pane, so a steep glance still meets a wall.
    mesh.add_box(
        Vec3::new(-0.95, 1.15, 0.0),
        Vec3::new(0.7, 0.7, z_half * 1.2),
        scale_color(color, 0.38),
    );

    let saved_spec = mesh.specular;
    mesh.specular = 0.0;
    mesh.material = 1.0;
    let glass = [0.09, 0.11, 0.10];
    for side in [-1.0_f32, 1.0] {
        let gz = side * (z_half - recess);
        let c = Vec3::new(side_x, side_y, gz);
        mesh.add_quad(
            c + Vec3::new(-side_hx + 0.01, -side_hy + 0.01, 0.0),
            c + Vec3::new(side_hx - 0.01, -side_hy + 0.01, 0.0),
            c + Vec3::new(side_hx - 0.01, side_hy - 0.01, 0.0),
            c + Vec3::new(-side_hx + 0.01, side_hy - 0.01, 0.0),
            glass,
            Vec3::new(side_x, side_y, 0.0),
        );
    }
    let fx = x1 - recess;
    for side in [-1.0_f32, 1.0] {
        let c = Vec3::new(fx, spec_y, side * spec_z);
        mesh.add_quad(
            c + Vec3::new(0.0, -spec_hy + 0.01, -spec_hz + 0.01),
            c + Vec3::new(0.0, -spec_hy + 0.01, spec_hz - 0.01),
            c + Vec3::new(0.0, spec_hy - 0.01, spec_hz - 0.01),
            c + Vec3::new(0.0, spec_hy - 0.01, -spec_hz + 0.01),
            glass,
            Vec3::new(-0.95, spec_y, 0.0),
        );
    }
    let rx = x0 + recess;
    let c = Vec3::new(rx, rear_y, 0.0);
    mesh.add_quad(
        c + Vec3::new(0.0, -rear_hy + 0.01, -rear_hz + 0.01),
        c + Vec3::new(0.0, -rear_hy + 0.01, rear_hz - 0.01),
        c + Vec3::new(0.0, rear_hy - 0.01, rear_hz - 0.01),
        c + Vec3::new(0.0, rear_hy - 0.01, -rear_hz + 0.01),
        glass,
        Vec3::new(-0.95, rear_y, 0.0),
    );
    mesh.material = 0.0;
    mesh.specular = saved_spec;
}

fn add_locomotive(mesh: &mut MeshBuilder, wheels: &mut Vec<WheelSpec>, palette: &TrainPalette) {
    mesh.specular = 0.04;
    let dark = [0.18, 0.17, 0.18];
    let loco_radius = LOCO_WHEEL_R;

    // Footplate and boiler at the old height. The cab is a little wider.
    mesh.add_box(
        Vec3::new(0.15, 0.62, 0.0),
        Vec3::new(3.5, 0.22, COACH_WIDTH - 0.08),
        dark,
    );
    add_buffer_beam(mesh, 2.05, 1.0, 0.46, COACH_WIDTH - 0.08, dark);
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
        Vec3::new(1.15, 0.50, 0.0),
        Vec3::new(0.7, 0.16, 0.7),
        dark,
    );

    let chimney = LOCO_CHIMNEY;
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

    add_cab(mesh, palette.cabin, COACH_HALF);
    mesh.add_box(
        Vec3::new(-0.95, 1.78, 0.0),
        Vec3::new(1.45, 0.12, COACH_WIDTH + 0.08),
        palette.roof,
    );
    mesh.add_box(
        Vec3::new(-0.15, 0.78, 0.0),
        Vec3::new(0.10, 0.12, COACH_WIDTH - 0.16),
        palette.accent,
    );

    for &x in &[1.25_f32, 0.25, -1.05] {
        for &side in &[-1.0_f32, 1.0] {
            wheels.push(WheelSpec {
                local: Vec3::new(x, RAIL_TOP + loco_radius, side * HALF_GAUGE),
                radius: loco_radius,
            });
        }
    }
}

#[derive(Clone, Copy)]
enum Wagon {
    Coal,
    Box([f32; 3]),
    Tank,
    Brake,
}

fn add_wagon(mesh: &mut MeshBuilder, wheels: &mut Vec<WheelSpec>, cx: f32, kind: Wagon) {
    let dark = [0.18, 0.17, 0.18];
    let wood = [0.45, 0.30, 0.16];
    let wheel_r = 0.21;
    mesh.add_box(
        Vec3::new(cx, 0.56, 0.0),
        Vec3::new(3.15, 0.14, WAGON_WIDTH),
        dark,
    );
    add_buffer_beam(mesh, cx + 1.55, 1.0, 0.48, WAGON_WIDTH, dark);
    add_buffer_beam(mesh, cx - 1.55, -1.0, 0.48, WAGON_WIDTH, dark);
    match kind {
        Wagon::Coal => {
            let coal = [0.14, 0.13, 0.12];
            mesh.add_box(
                Vec3::new(cx, 0.72, 0.0),
                Vec3::new(2.85, 0.08, WAGON_WIDTH - 0.06),
                [0.28, 0.20, 0.13],
            );
            for &side in &[-1.0_f32, 1.0] {
                mesh.add_box(
                    Vec3::new(cx, 0.98, side * (WAGON_HALF - 0.04)),
                    Vec3::new(2.95, 0.46, 0.08),
                    wood,
                );
            }
            for &end in &[-1.0_f32, 1.0] {
                mesh.add_box(
                    Vec3::new(cx + end * 1.46, 0.98, 0.0),
                    Vec3::new(0.08, 0.46, WAGON_WIDTH - 0.16),
                    scale_color(wood, 0.85),
                );
            }
            mesh.add_smooth_ellipsoid(
                Vec3::new(cx + 0.15, 1.02, 0.0),
                Vec3::new(1.05, 0.26, WAGON_HALF * 0.55),
                coal,
            );
            mesh.add_smooth_ellipsoid(
                Vec3::new(cx - 0.85, 0.98, 0.04),
                Vec3::new(0.48, 0.2, WAGON_HALF * 0.45),
                [0.10, 0.10, 0.11],
            );
        }
        Wagon::Box(color) => {
            mesh.add_box(
                Vec3::new(cx, 1.18, 0.0),
                Vec3::new(2.9, 1.12, WAGON_WIDTH),
                color,
            );
            mesh.add_box(
                Vec3::new(cx, 1.78, 0.0),
                Vec3::new(3.05, 0.1, WAGON_WIDTH + 0.08),
                scale_color(color, 0.72),
            );
            for side in [-1.0_f32, 1.0] {
                mesh.add_box(
                    Vec3::new(cx + 0.15, 1.15, side * (WAGON_HALF - 0.01)),
                    Vec3::new(1.15, 0.9, 0.04),
                    scale_color(color, 0.8),
                );
            }
        }
        Wagon::Tank => {
            let silver = [0.70, 0.73, 0.75];
            let band = [0.45, 0.18, 0.16];
            mesh.specular = 0.04;
            mesh.add_cylinder(
                Vec3::new(cx - 1.2, 1.18, 0.0),
                Vec3::new(cx + 1.2, 1.18, 0.0),
                0.52,
                28,
                silver,
            );
            for &dx in &[-0.55_f32, 0.55] {
                mesh.add_cylinder(
                    Vec3::new(cx + dx - 0.06, 1.18, 0.0),
                    Vec3::new(cx + dx + 0.06, 1.18, 0.0),
                    0.55,
                    28,
                    band,
                );
            }
            mesh.add_cylinder(
                Vec3::new(cx, 1.58, 0.0),
                Vec3::new(cx, 1.92, 0.0),
                0.16,
                20,
                scale_color(silver, 0.85),
            );
            mesh.add_box(
                Vec3::new(cx, 1.66, 0.0),
                Vec3::new(2.2, 0.04, 0.28),
                [0.22, 0.22, 0.24],
            );
            mesh.specular = 0.0;
        }
        Wagon::Brake => {
            let brown = [0.40, 0.24, 0.15];
            let cream = [0.86, 0.78, 0.58];
            mesh.add_box(
                Vec3::new(cx + 0.15, 1.12, 0.0),
                Vec3::new(2.35, 1.0, WAGON_WIDTH),
                brown,
            );
            mesh.add_box(
                Vec3::new(cx + 0.15, 1.66, 0.0),
                Vec3::new(2.5, 0.1, WAGON_WIDTH + 0.08),
                scale_color(brown, 0.7),
            );
            mesh.add_box(
                Vec3::new(cx + 0.15, 1.95, 0.0),
                Vec3::new(0.72, 0.5, 0.72),
                cream,
            );
            mesh.add_box(
                Vec3::new(cx + 0.15, 2.24, 0.0),
                Vec3::new(0.86, 0.08, 0.86),
                scale_color(brown, 0.65),
            );
            for &side in &[-1.0_f32, 1.0] {
                mesh.add_box(
                    Vec3::new(cx + 0.15, 1.98, side * 0.38),
                    Vec3::new(0.36, 0.22, 0.04),
                    [0.72, 0.86, 0.90],
                );
            }
            let rear = cx - 1.45;
            mesh.add_box(
                Vec3::new(rear, 0.78, 0.0),
                Vec3::new(0.7, 0.1, WAGON_WIDTH - 0.1),
                [0.34, 0.22, 0.14],
            );
            for &side in &[-1.0_f32, 1.0] {
                mesh.add_box(
                    Vec3::new(rear, 1.15, side * (WAGON_HALF - 0.04)),
                    Vec3::new(0.7, 0.08, 0.06),
                    [0.16, 0.16, 0.17],
                );
            }
            mesh.add_box(
                Vec3::new(rear - 0.32, 1.15, 0.0),
                Vec3::new(0.06, 0.08, WAGON_WIDTH - 0.3),
                [0.16, 0.16, 0.17],
            );
            mesh.add_box(
                Vec3::new(rear - 0.36, 1.05, 0.0),
                Vec3::new(0.1, 0.16, 0.16),
                [0.75, 0.12, 0.1],
            );
        }
    }
    add_axles(wheels, cx, 0.95, wheel_r);
}

fn add_axles(wheels: &mut Vec<WheelSpec>, cx: f32, spread: f32, radius: f32) {
    for &dx in &[-spread, spread] {
        for &side in &[-1.0_f32, 1.0] {
            wheels.push(WheelSpec {
                local: Vec3::new(cx + dx, RAIL_TOP + radius, side * HALF_GAUGE),
                radius,
            });
        }
    }
}

fn build_wheel() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    mesh.specular = 0.05;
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
    fn the_town_is_level_ground_behind_the_station() {
        assert!(
            terrain_height(8.0, -28.0).abs() < 0.03,
            "streets behind the station should be level"
        );
        assert!(
            terrain_height(70.0, -28.0).abs() > 0.02,
            "the field outside the town should still roll"
        );
        assert!(!in_town(0.0, TRACK_Z[1]), "the roads must not cover the tracks");
        assert!(in_town(0.0, -24.0));
    }

    #[test]
    fn the_station_plot_meets_the_building_at_ground_level() {
        assert!(
            terrain_height(-0.4, -8.7).abs() < 0.02,
            "the ground under the entrance steps should be level"
        );
        assert!(
            terrain_height(-0.4, -11.2).abs() < 0.02,
            "the forecourt should not sit in a rise"
        );
        assert!(
            terrain_height(2.5, -7.8).abs() < 0.02,
            "the ground beside the building should meet the plinth"
        );
        assert!(
            terrain_height(36.0, -10.0).abs() > 0.05,
            "fields away from the station should still roll"
        );
        assert!((PLATFORM_TOP - 0.62).abs() < 1e-6);
        let bays = station_bay_x(station_metrics().door_x);
        assert!((bays[1] - station_metrics().door_x).abs() < 1e-4);
        assert!(((bays[1] - bays[0]) - (bays[2] - bays[1])).abs() < 1e-4);
        assert!(
            on_station_approach(-0.4, -10.5),
            "the court in front of the door is kept clear"
        );
        assert!(!on_station_approach(12.0, -10.5));
        // The lane leaves the village road's far end and stays east of the church.
        assert!((lane_center(-44.0) - 26.0).abs() < 0.2);
        assert!(lane_center(-50.0) > 20.0, "the lane must pass east of the church");
        assert!(lane_center(-140.0).is_finite());
        assert!(on_country_lane(lane_center(-80.0), -80.0));
        assert!(!on_country_lane(8.0, -50.0), "the church is not on the lane");
        assert!((river_x(0.0) + 70.0).abs() < 1.0);
        assert!(
            terrain_height(river_x(0.0), 0.0) < -0.6,
            "the river bed is cut under the tracks"
        );
        assert!(
            terrain_height(0.0, 0.0).abs() < 0.05,
            "the tracks away from the river stay level"
        );
    }

    #[test]
    fn a_tap_on_open_ground_is_not_a_visit() {
        let spots = visits();
        let up = spots.iter().position(|spot| spot.name == "up platform").unwrap();
        let origin = Vec3::new(-1.0, 6.0, spots[up].hint.z);
        assert_eq!(visit_hit(origin, Vec3::new(0.0, -1.0, 0.0)), Some(up));
        assert!(visit_hit(Vec3::new(40.0, 30.0, 70.0), Vec3::Y).is_none());
    }

    #[test]
    fn station_clock_hangs_clear_of_heads() {
        let clock = station_clock();
        let bottom = clock.center.y - clock.radius;
        assert!(
            bottom > PLATFORM_TOP + 0.779,
            "clock bottom {bottom} should clear a person's head"
        );
        assert!(clock.center.y + clock.radius < PLATFORM_TOP + 2.45);
        assert!((clock.radius - 0.20).abs() < 0.001);
        let clocks = station_clocks();
        let far = platform_inner_edge(TRACK_Z[1]);
        let near = platform_inner_edge(TRACK_Z[0]);
        assert!((clocks[0].center.z - (far - 0.88)).abs() < 1e-3);
        assert!((clocks[1].center.z - (near + 0.88)).abs() < 1e-3);
        let bottom = clocks[1].center.y - clocks[1].radius;
        assert!(bottom > PLATFORM_TOP + 0.779);
        // Neither platform lamp shares the clock's x, so it cannot stand in front of a dial.
        assert!((2.1_f32 - clocks[0].center.x).abs() > 1.0);
        assert!((4.5_f32 - clocks[1].center.x).abs() > 1.0);
    }

    #[test]
    fn nameboard_faces_read_left_to_right_from_each_side() {
        let faces = nameboard_faces();
        assert_eq!(faces.len(), 2);
        assert!(faces[0].face > 0.0 && faces[1].face < 0.0);
        for board in &faces {
            let right = Vec3::new(board.face, 0.0, 0.0);
            let normal = Vec3::new(0.0, 0.0, board.face);
            // Viewer's right crossed with up points out of the lettered face,
            // so a quad built along `right` is not mirrored on either platform.
            assert!(
                right.cross(Vec3::Y).dot(normal) > 0.9,
                "face {} should present an unmirrored front",
                board.face
            );
            let half_w = NAMEBOARD_W * 0.5;
            let center = board.center + normal * 0.04;
            let left = center - right * half_w;
            let right_pt = center + right * half_w;
            assert!((right_pt - left).dot(right) > 1.0);
            assert!(right_pt.y == left.y);
        }
        // One board on each side of the railway, clear of the rails.
        assert!(faces[0].center.z < TRACK_Z[1] - 1.0);
        assert!(faces[1].center.z > TRACK_Z[0] + 1.0);
    }

    #[test]
    fn station_signs_face_the_reader_and_clear_the_walls() {
        let entrance = entrance_board();
        assert!(entrance.normal.z < -0.5, "the name board faces the forecourt");
        assert!(entrance.right.cross(Vec3::Y).dot(entrance.normal) > 0.5);
        assert!(entrance.width / entrance.height > 4.0);
        let hall = hall_signs();
        assert!(hall[0].normal.x < -0.5, "booking office faces into the hall");
        assert!(
            hall[0].right.cross(Vec3::Y).dot(hall[0].normal) > 0.0,
            "booking office reads left to right"
        );
        assert!(hall[1].normal.z < -0.5, "the trains sign faces into the hall");
        // The lettered quad sits 0.028 proud of the panel centre, clear of the moulding.
        for board in [entrance, hall[0], hall[1]] {
            let panel_face = board.center + board.normal * 0.02;
            let letters = board.center + board.normal * 0.028;
            let gap = (letters - panel_face).dot(board.normal);
            assert!(gap > 0.005 && gap < 0.02, "letter gap {gap}");
        }
    }

    #[test]
    fn ground_faces_upward() {
        let world = build_world();
        let mesh = &world.ground;
        let tri = &mesh.indices[..3];
        let p = |index: u32| {
            let o = index as usize * crate::geom::VERTEX_FLOATS;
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
            let wheels = train.wheels.len()
                + train
                    .wagons
                    .iter()
                    .map(|wagon| wagon.wheels.len())
                    .sum::<usize>();
            assert!(wheels >= 12, "a rake needs its axles");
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
    fn both_tracks_carry_a_signal_at_every_post() {
        let places = signal_places();
        assert!((WEST_END_X - (STATION_X0 - 1.5)).abs() < 1e-3);
        assert!((EAST_END_X - (STATION_X1 + 1.8)).abs() < 1e-3);
        assert!((WEST_OUTER_X - (-32.0 - OUTER_EXTRA)).abs() < 1e-3);
        assert!((EAST_OUTER_X - (34.0 + OUTER_EXTRA)).abs() < 1e-3);
        for end_x in [WEST_OUTER_X, WEST_END_X, EAST_END_X, EAST_OUTER_X] {
            let pair: Vec<_> = places
                .iter()
                .filter(|signal| (signal.x - end_x).abs() < 0.05)
                .collect();
            assert_eq!(pair.len(), 2, "one post per road at x={end_x}");
            assert!(
                (pair[0].track_z - pair[1].track_z).abs() > TRACK_SPACING - 0.05,
                "the paired posts should sit on the two roads"
            );
            assert!(pair[0].face_x * pair[1].face_x < 0.0);
            for signal in &pair {
                let left = -signal.face_x * signal.track_z.signum();
                assert!(
                    left > 0.0 && (signal.z - signal.track_z).abs() > 1.5,
                    "post at {end_x} should stand on the left of its own track"
                );
            }
        }
        for run in train_runs() {
            let on_road: Vec<_> = block_signals()
                .into_iter()
                .filter(|signal| signal.direction == run.direction)
                .collect();
            assert_eq!(on_road.len(), 4, "distant, home, starter, and outer block");
            let platform_end = if run.direction > 0.0 {
                STATION_X1
            } else {
                STATION_X0
            };
            let starter = on_road
                .iter()
                .filter(|signal| run.direction * (signal.signal_x - platform_end) > 0.5)
                .min_by(|a, b| {
                    let da = run.direction * (a.signal_x - platform_end);
                    let db = run.direction * (b.signal_x - platform_end);
                    da.partial_cmp(&db).unwrap()
                })
                .unwrap();
            let outer = on_road
                .iter()
                .filter(|signal| run.direction * (signal.signal_x - starter.signal_x) > 0.5)
                .min_by(|a, b| {
                    let da = run.direction * (a.signal_x - starter.signal_x);
                    let db = run.direction * (b.signal_x - starter.signal_x);
                    da.partial_cmp(&db).unwrap()
                })
                .unwrap();
            assert!(
                (starter.clear_x - outer.signal_x).abs() < 0.3,
                "the starter should clear at the outer block signal"
            );
            let home = on_road
                .iter()
                .find(|signal| (signal.clear_x - starter.signal_x).abs() < 0.3)
                .unwrap();
            assert!(run.direction * (starter.signal_x - home.signal_x) > 1.0);
            let between = on_road.iter().any(|signal| {
                let along = run.direction * (signal.signal_x - platform_end);
                along > 0.5 && along < run.direction * (starter.signal_x - platform_end) - 0.5
            });
            assert!(
                !between,
                "nothing sits between the platform end and the starter"
            );
        }
    }

    #[test]
    fn a_clear_section_is_not_held_at_danger() {
        for signal in block_signals() {
            let dir = signal.direction;
            let before = signal.signal_x - dir * 6.0;
            assert!(
                !block_occupied(
                    before,
                    before - dir * 18.0,
                    signal.signal_x,
                    signal.clear_x,
                    dir
                ),
                "a train that has not reached the post is not in section"
            );
            let beyond = signal.clear_x + dir * 2.0;
            assert!(
                !block_occupied(
                    beyond + dir * 16.0,
                    beyond,
                    signal.signal_x,
                    signal.clear_x,
                    dir
                ),
                "once the rear has cleared {}, the signal should be green",
                signal.clear_x
            );
            let inside = signal.signal_x + dir * 3.0;
            assert!(block_occupied(
                inside + dir * 4.0,
                inside - dir * 6.0,
                signal.signal_x,
                signal.clear_x,
                dir
            ));
        }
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
            .filter(|s| s.direction > 0.0 && s.signal_x > STATION_X1)
            .min_by(|a, b| a.signal_x.partial_cmp(&b.signal_x).unwrap())
            .unwrap();
        let home = block_signals()
            .into_iter()
            .find(|s| s.direction > 0.0 && (s.clear_x - starter.signal_x).abs() < 0.3)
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
        let soffit = DECK_Y - 0.06;
        assert!(
            soffit > LOCO_CHIMNEY.y + 0.55,
            "soffit {soffit} should clear the chimney {}",
            LOCO_CHIMNEY.y
        );
    }

    #[test]
    fn footbridge_piers_stay_clear_of_both_trains() {
        // Piers sit on the platforms, clear of both roads.
        let far_z = bridge_landing_z(TRACK_Z[1]);
        let near_z = bridge_landing_z(TRACK_Z[0]);
        let pier_z = [far_z - 0.58, far_z + 0.58, near_z - 0.58, near_z + 0.58];
        for z in pier_z {
            for track in TRACK_Z {
                assert!(
                    (z - track).abs() > COACH_HALF + 0.4,
                    "pier at z={z} is too close to the road at {track}"
                );
            }
        }
    }

    #[test]
    fn passenger_windows_sit_inside_the_body() {
        let world = build_world();
        let train = world
            .trains
            .iter()
            .find(|train| train.service == Service::Passenger)
            .unwrap();
        let stride = crate::geom::VERTEX_FLOATS;
        let mut glass = 0;
        let mut skin = 0;
        for chunk in train.mesh.vertices.chunks(stride) {
            if chunk[11] > 0.5 && chunk[0] < -2.0 {
                glass += 1;
                let z = chunk[2].abs();
                assert!(
                    z < COACH_HALF - 0.015,
                    "glass should be recessed, at |z|={z}"
                );
                assert!(
                    z > COACH_HALF - 0.06,
                    "glass should stay in the opening, at |z|={z}"
                );
                assert!(chunk[9].abs() < 1e-4, "glass should not take a sun glint");
            } else if chunk[2].abs() > COACH_HALF - 0.02 && (chunk[1] - 1.12).abs() < 0.4 {
                skin += 1;
            }
        }
        assert_eq!(glass, 252, "four doors and three quarter-lights, both sides, three coaches");
        assert!(skin > 0, "the side frame should still reach the outer skin");
    }

    #[test]
    fn stock_stands_close_to_the_coping() {
        assert!((COACH_WIDTH - 1.25).abs() < 0.01);
        assert!((WAGON_WIDTH - 1.15).abs() < 0.01);
        let ratio = COACH_WIDTH / GAUGE;
        assert!(ratio > 1.8 && ratio < 1.95, "coach/gauge {ratio}");
        // The platforms did not follow the rails.
        assert!((PLATFORM_NEAR_EDGE - 2.35).abs() < 1e-4);
        assert!((PLATFORM_FAR_EDGE + 2.35).abs() < 1e-4);
        assert!((platform_inner_edge(TRACK_Z[0]) - PLATFORM_NEAR_EDGE).abs() < 1e-4);
        let coping = PLATFORM_NEAR_EDGE - COPING_OVERHANG;
        let gap = (coping - TRACK_Z[0]).abs() - COACH_HALF;
        assert!(
            (gap - PLATFORM_CLEARANCE).abs() < 1e-4,
            "coping-to-body gap {gap}"
        );
        assert!(gap > 0.04 && gap < 0.06, "gap {gap} should be 0.04–0.06");
        // Footplate, wagon body and wheels are inside the coach's half-width
        // at this height, so the coach sets the offset.
        let footplate_half = (COACH_WIDTH - 0.08) * 0.5;
        assert!(footplate_half < COACH_HALF - 0.02);
        assert!(WAGON_HALF < COACH_HALF - 0.02);
        let wheel_outer = HALF_GAUGE + 0.16 * LOCO_WHEEL_R;
        assert!(wheel_outer < COACH_HALF - 0.15, "wheels {wheel_outer}");
        let spacing = TRACK_Z[0] - TRACK_Z[1];
        assert!((spacing - TRACK_SPACING).abs() < 1e-4);
        assert!(spacing > 3.2 && spacing < 3.4, "track centres {spacing}");
        let six_foot = spacing - GAUGE;
        assert!(six_foot > 2.4, "six-foot {six_foot}");
        // Landings stay on the platforms, where they were at ±4.45.
        assert!((bridge_landing_z(TRACK_Z[0]) - 4.45).abs() < 1e-3);
        assert!((bridge_landing_z(TRACK_Z[1]) + 4.45).abs() < 1e-3);
        // Solebar top is just above the platform, so the coping is below the floor.
        assert!(PLATFORM_TOP < 0.66 && PLATFORM_TOP > COACH_BODY_BOTTOM);
        // Nothing in the baked stock, at coping height, is wider than the coach.
        let world = build_world();
        let y0 = 0.55;
        let y1 = PLATFORM_TOP + 0.14;
        for train in &world.trains {
            let widest = widest_between(&train.mesh, y0, y1);
            assert!(
                widest <= COACH_HALF + 0.002,
                "stock reaches {widest} at platform height"
            );
            for wagon in &train.wagons {
                let widest = widest_between(&wagon.mesh, y0, y1);
                assert!(
                    widest < COACH_HALF - 0.02,
                    "wagon reaches {widest} at platform height"
                );
            }
        }
    }

    fn widest_between(mesh: &crate::geom::MeshData, y0: f32, y1: f32) -> f32 {
        let stride = crate::geom::VERTEX_FLOATS;
        mesh.vertices
            .chunks(stride)
            .filter(|v| v[1] >= y0 && v[1] <= y1)
            .map(|v| v[2].abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn pitched_roofs_are_slate_and_the_canopy_is_iron() {
        let world = build_world();
        let stride = crate::geom::VERTEX_FLOATS;
        let mut slate = 0;
        let mut ridge = 0;
        let mut iron = 0;
        for chunk in world.props.vertices.chunks(stride) {
            let mat = chunk[11];
            if (mat - 2.0).abs() < 0.05 {
                slate += 1;
            } else if (mat - 2.5).abs() < 0.05 {
                ridge += 1;
            } else if (mat - 4.0).abs() < 0.05 {
                iron += 1;
            }
        }
        assert!(slate > 80, "house and station slopes should be slate, got {slate}");
        assert!(ridge > 16, "each slate roof should carry a ridge cap, got {ridge}");
        assert!(iron > 8, "both canopies should be corrugated iron, got {iron}");
    }

    #[test]
    fn passengers_stop_centred_on_every_call() {
        let platform = (STATION_X0 + STATION_X1) * 0.5;
        for run in train_runs() {
            let profile = run_profile(&run);
            let platform_end = if run.direction > 0.0 {
                STATION_X1
            } else {
                STATION_X0
            };
            let starter = block_signals()
                .into_iter()
                .filter(|signal| {
                    signal.direction == run.direction
                        && run.direction * (signal.signal_x - platform_end) > 0.5
                })
                .min_by(|a, b| {
                    let da = run.direction * (a.signal_x - platform_end);
                    let db = run.direction * (b.signal_x - platform_end);
                    da.partial_cmp(&db).unwrap()
                })
                .unwrap();
            for lap in 0..4 {
                let t = lap as f32 * profile.period + run.dwell * 0.5 - run.phase;
                let motion = passenger_motion(&run, t);
                assert!(
                    motion.speed < 0.05,
                    "should be dwelling, speed {}",
                    motion.speed
                );
                let front = motion.x + run.direction * TRAIN_NOSE;
                let rear = motion.x - run.direction * TRAIN_TAIL;
                let centre = (front + rear) * 0.5;
                assert!(
                    (centre - platform).abs() < 0.05,
                    "train centre {centre} should meet the platform at {platform}"
                );
                let ahead = run.direction * (starter.signal_x - front);
                assert!(
                    ahead > 2.0,
                    "starter at {} should still be ahead of the loco front {front}",
                    starter.signal_x
                );
            }
        }
    }

    #[test]
    fn home_clears_the_moment_the_rear_passes_the_starter() {
        for run in &train_runs() {
            let signals = block_signals();
            let platform_end = if run.direction > 0.0 {
                STATION_X1
            } else {
                STATION_X0
            };
            let starter = signals
                .iter()
                .filter(|signal| {
                    signal.direction == run.direction
                        && run.direction * (signal.signal_x - platform_end) > 0.5
                })
                .min_by(|a, b| {
                    let da = run.direction * (a.signal_x - platform_end);
                    let db = run.direction * (b.signal_x - platform_end);
                    da.partial_cmp(&db).unwrap()
                })
                .unwrap();
            let home = signals
                .iter()
                .find(|signal| {
                    signal.direction == run.direction
                        && (signal.clear_x - starter.signal_x).abs() < 0.3
                })
                .unwrap();
            let t0 = run.dwell * 0.4 - run.phase;
            let mut saw_red = false;
            let mut cleared_past = None;
            for step in 0..6000 {
                let motion = passenger_motion(run, t0 + step as f32 * 0.01);
                let front = motion.x + run.direction * TRAIN_NOSE;
                let rear = motion.x - run.direction * TRAIN_TAIL;
                let red = block_occupied(front, rear, home.signal_x, home.clear_x, home.direction);
                let past = forward_delta(starter.signal_x, rear, run.direction);
                let rear_is_beyond = past < LOOP_SPAN * 0.25;
                if red {
                    saw_red = true;
                    assert!(
                        !rear_is_beyond,
                        "home stayed red after the rear passed the starter by {past}m"
                    );
                }
                if saw_red && !red && cleared_past.is_none() {
                    cleared_past = Some(past);
                    assert!(
                        block_occupied(
                            front,
                            rear,
                            starter.signal_x,
                            starter.clear_x,
                            starter.direction,
                        ),
                        "the starter should still be holding the section the train has entered"
                    );
                }
            }
            let past = cleared_past.expect("home should clear during the departure");
            assert!(
                past < 0.25,
                "home cleared {past}m after the rear passed the starter"
            );
        }
    }

    #[test]
    fn freight_wagons_reshuffle_and_keep_the_brake_van_last() {
        for road in 0..2 {
            for lap in 0..4 {
                let order = wagon_order(road, lap);
                assert_eq!(order[5], 5, "brake van stays at the rear");
                let mut body = order[..5].to_vec();
                body.sort_unstable();
                assert_eq!(body, vec![0, 1, 2, 3, 4]);
            }
        }
        assert_ne!(wagon_order(0, 0), wagon_order(1, 0));
        assert_ne!(wagon_order(0, 0), wagon_order(0, 1));
        assert_ne!(wagon_order(0, 0), [0, 1, 2, 3, 4, 5]);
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

    #[test]
    fn pulling_away_smokes_harder_than_idling() {
        assert!(puffs_per_chuff(Effort::Accelerating) >= 3);
        assert_eq!(puffs_per_chuff(Effort::Cruising), 1);
        let idle = emission_rate(0.0, Effort::Idle);
        assert!(
            idle > 1.4 && idle < 2.4,
            "a stopped engine should wisp, not pour, rate {idle}"
        );
        let (start, dense) = puff_appearance(0.0, 5.2, 1.0);
        let (grown, thin) = puff_appearance(4.9, 5.2, 1.0);
        let growth = grown / start;
        assert!(
            growth > 3.2 && growth < 4.05,
            "a puff should grow to about 3–4× its start, got {growth}"
        );
        assert!(thin < dense * 0.4, "alpha should fall as the puff grows");
        let run = &train_runs()[0];
        let mut traffic = Traffic::new();
        traffic.advance_to(run.dwell + 2.4);
        let chuffs = traffic
            .smoke_puffs()
            .iter()
            .filter(|puff| (puff.position.z - run.track_z).abs() < 1.4)
            .count();
        assert!(chuffs >= 6, "the pull-away should show several chuffs, got {chuffs}");
    }

    #[test]
    fn smoke_stays_clear_of_the_bridge_and_canopy() {
        assert!(smoke_clearance(Vec3::new(0.0, 3.2, TRACK_Z[0]), 0.3) > 0.85);
        let deck_y = DECK_Y;
        assert!(smoke_clearance(Vec3::new(BRIDGE_X, deck_y, 0.0), 0.4) < 0.05);
        let edge = platform_inner_edge(TRACK_Z[0]);
        assert!(
            smoke_clearance(Vec3::new(0.0, PLATFORM_TOP + 2.55, edge + 0.5), 0.45) < 0.15
        );
        let mut pos = Vec3::new(BRIDGE_X, deck_y - 0.7, 0.0);
        let mut vel = Vec3::new(0.05, 0.9, 0.0);
        for _ in 0..60 {
            pos += vel * 0.05;
            skirt_bridge(&mut pos, &mut vel);
        }
        assert!(
            pos.y < deck_y - 0.15,
            "smoke rose through the footbridge, y {}",
            pos.y
        );
        let alive = {
            let mut traffic = Traffic::new();
            traffic.advance_to(30.0);
            traffic.smoke_puffs().len()
        };
        assert!(alive <= 4 * 80, "smoke exceeded the live-puff cap: {alive}");
    }

    #[test]
    fn loco_cab_windows_are_recessed_glass() {
        let world = build_world();
        let z_half = COACH_HALF;
        for service in [Service::Passenger, Service::Freight] {
            let train = world
                .trains
                .iter()
                .find(|train| train.service == service)
                .unwrap();
            let mut side = 0;
            let mut front = 0;
            let mut rear = 0;
            for chunk in train.mesh.vertices.chunks(crate::geom::VERTEX_FLOATS) {
                if (chunk[11] - 1.0).abs() > 0.1 || chunk[0] < -1.8 || chunk[0] > -0.2 {
                    continue;
                }
                let x = chunk[0];
                let z = chunk[2].abs();
                assert!(chunk[9].abs() < 1e-4, "cab glass should not take a sun glint");
                if z > 0.45 {
                    side += 1;
                    assert!(
                        z < z_half - 0.015 && z > z_half - 0.06,
                        "side pane should be recessed, |z|={z}"
                    );
                } else if x > -0.8 {
                    front += 1;
                    assert!(x < -0.325 - 0.01, "spectacle should sit inside the front sheet");
                    assert!(x > -0.325 - 0.06, "spectacle should stay in the opening");
                } else if x < -1.35 {
                    rear += 1;
                    assert!(x > -1.575 + 0.01, "rear pane should sit inside the back sheet");
                    assert!(x < -1.575 + 0.06, "rear pane should stay in the opening");
                }
            }
            assert_eq!(side, 12, "{service:?} side panes");
            assert_eq!(front, 12, "{service:?} spectacle plates");
            assert_eq!(rear, 6, "{service:?} rear pane");
        }
    }

    #[test]
    fn acceleration_leaves_the_platform_and_reaches_cruise() {
        let run = &train_runs()[0];
        let profile = run_profile(run);
        let resting = passenger_motion(run, 0.4);
        assert_eq!(resting.effort, Effort::Idle);
        assert!(resting.speed < 0.05);
        let mid = passenger_motion(run, run.dwell + profile.accel_time * 0.5);
        assert_eq!(mid.effort, Effort::Accelerating);
        assert!(mid.speed > 1.0 && mid.speed < run.cruise);
        let cruising = passenger_motion(run, run.dwell + profile.accel_time + 1.0);
        assert_eq!(cruising.effort, Effort::Cruising);
        assert!((cruising.speed - run.cruise).abs() < 0.05);
    }

    #[test]
    fn freight_rake_is_longer_than_the_passenger_train() {
        assert!(FREIGHT_TAIL > TRAIN_TAIL + 8.0);
        let world = build_world();
        let passenger = world
            .trains
            .iter()
            .find(|train| train.service == Service::Passenger)
            .unwrap();
        let freight = world
            .trains
            .iter()
            .find(|train| train.service == Service::Freight)
            .unwrap();
        assert_eq!(freight.wagons.len(), 6);
        assert!(freight.wagons.last().unwrap().brake);
        let freight_wheels = freight.wheels.len()
            + freight
                .wagons
                .iter()
                .map(|wagon| wagon.wheels.len())
                .sum::<usize>();
        assert!(freight_wheels > passenger.wheels.len());
        assert!((freight.chimney - LOCO_CHIMNEY).length() < 1e-4);
        assert_eq!(freight.nose, TRAIN_NOSE);
    }

    #[test]
    fn smoke_stays_where_it_was_emitted() {
        let mut traffic = Traffic::new();
        traffic.advance_to(12.0);
        let run = &train_runs()[0];
        let before_x = traffic.origin(0, Service::Passenger);
        let chimney = chimney_world(before_x, run.track_z, run.direction);
        let born: Vec<(usize, Vec3, f32)> = traffic
            .smoke
            .puffs
            .iter()
            .enumerate()
            .filter(|(_, puff)| puff.alive && (puff.position.z - run.track_z).abs() < 1.5)
            .map(|(index, puff)| (index, puff.position, puff.age))
            .collect();
        assert!(
            born.len() >= 4,
            "expected a trail already, found {}",
            born.len()
        );
        traffic.advance_to(12.7);
        let after_x = traffic.origin(0, Service::Passenger);
        let train_dx = after_x - before_x;
        assert!(train_dx > 3.0, "passenger should have moved, dx {train_dx}");
        let mut stayed = 0;
        for (index, position, age) in born {
            let puff = &traffic.smoke.puffs[index];
            if puff.alive && puff.age > age {
                let dx = puff.position.x - position.x;
                assert!(
                    dx.abs() < 1.2,
                    "puff followed the train (puff dx {dx}, train dx {train_dx})"
                );
                assert!(puff.position.y > position.y + 0.15, "puff should rise");
                stayed += 1;
            }
        }
        assert!(stayed >= 3, "puffs were recycled instead of drifting");
        let chimney_now = chimney_world(after_x, run.track_z, run.direction);
        let trail = traffic.smoke.puffs.iter().filter(|puff| {
            puff.alive
                && (puff.position.z - run.track_z).abs() < 1.5
                && chimney_now.x - puff.position.x > 4.0
        });
        assert!(
            trail.count() >= 3,
            "a moving train should leave smoke behind it"
        );
        let _ = chimney;
    }

    #[test]
    fn freight_shares_each_road_without_overlap_and_waits_at_red() {
        for (run, spec) in train_runs().iter().zip(freight_specs().iter()) {
            let average = LOOP_SPAN / run_profile(run).period;
            assert!(
                spec.cruise > average + 0.25,
                "freight should gain overall on road {}",
                spec.track_z
            );
            assert!(spec.cruise < run.cruise - 0.25);
        }

        let mut traffic = Traffic::new();
        let runs = train_runs();
        let specs = freight_specs();
        let mut held = [false; 2];
        let mut held_at = [None; 2];
        let mut dwell_held = [None; 2];
        let mut passed: [Option<(f32, f32, f32)>; 2] = [None, None];
        let mut min_speed = [f32::MAX; 2];
        let steps = 9_600;
        let dt = 0.05;
        for step in 0..steps {
            let time = step as f32 * dt;
            traffic.advance_to(time);
            for road in 0..2 {
                let passenger = passenger_motion(&runs[road], traffic.passenger_clock(road));
                let freight = traffic.freight[road];
                let spec = &specs[road];
                let p_span = consist_span(passenger.x, spec.direction, TRAIN_NOSE, TRAIN_TAIL);
                let f_span = consist_span(freight.x, spec.direction, spec.nose, spec.tail);
                assert!(
                    !spans_overlap(p_span, f_span, 0.4),
                    "overlap on road {road} at t={time:.2}: passenger {:.1} freight {:.1}",
                    passenger.x,
                    freight.x
                );
                min_speed[road] = min_speed[road].min(freight.speed);
                let front = freight.x + spec.direction * spec.nose;
                let dwelling = passenger.effort == Effort::Idle
                    && (passenger.x - runs[road].stop_x).abs() < 0.4;
                for signal in block_signals() {
                    if (signal.track_z - spec.track_z).abs() > 0.2 {
                        continue;
                    }
                    let occupied = block_occupied(
                        passenger.x + spec.direction * TRAIN_NOSE,
                        passenger.x - spec.direction * TRAIN_TAIL,
                        signal.signal_x,
                        signal.clear_x,
                        signal.direction,
                    );
                    let freight_rear = freight.x - spec.direction * spec.tail;
                    let freight_in = block_occupied(
                        front,
                        freight_rear,
                        signal.signal_x,
                        signal.clear_x,
                        signal.direction,
                    );
                    let p_front = passenger.x + spec.direction * TRAIN_NOSE;
                    let p_rear = passenger.x - spec.direction * TRAIN_TAIL;
                    // Entering a section that still holds the other train.
                    // The other train's rear being a short way ahead means it
                    // is in front, not a train this one has already passed.
                    let ran_into = |this_front: f32, other_rear: f32| {
                        let beyond = forward_delta(signal.signal_x, this_front, spec.direction);
                        beyond > 0.2
                            && beyond < 90.0
                            && forward_delta(this_front, other_rear, spec.direction) < 100.0
                    };
                    if occupied && ran_into(front, p_rear) {
                        panic!(
                            "freight passed a red at {:.1} on road {road} at t={time:.2}: freight {:.1} front {:.1} passenger {:.1} rear {:.1}",
                            signal.signal_x, freight.x, front, passenger.x, p_rear
                        );
                    }
                    if freight_in && ran_into(p_front, freight_rear) {
                        panic!(
                            "passenger passed a red at {:.1} on road {road} at t={time:.2}: passenger {:.1} freight {:.1} rear {:.1}",
                            signal.signal_x, passenger.x, freight.x, freight_rear
                        );
                    }
                    if !occupied || freight.speed > 1.2 {
                        continue;
                    }
                    let dist = forward_delta(front, signal.signal_x, spec.direction);
                    if dist > 1.0 && dist < 12.0 {
                        held[road] = true;
                        if held_at[road].is_none() {
                            held_at[road] = Some((time, passenger.x, passenger.effort, freight.x));
                        }
                        if dwelling && dwell_held[road].is_none() {
                            dwell_held[road] = Some(time);
                        }
                    }
                }
                let loco_in_halt = freight.x > STATION_X0 + 1.0 && freight.x < STATION_X1 - 1.0;
                let passenger_clear = (passenger.x - freight.x).abs() > 36.0
                    && !(passenger.x > STATION_X0 && passenger.x < STATION_X1);
                if passed[road].is_none() && loco_in_halt && freight.speed > 4.0 && passenger_clear
                {
                    passed[road] = Some((time, freight.x, passenger.x));
                }
            }
        }
        assert!(
            held[0] && held[1],
            "both freights should be held at a red signal: {held:?} min speed {min_speed:?} passed {passed:?}"
        );
        let _ = dwell_held;
        assert!(
            passed[0].is_some() && passed[1].is_some(),
            "both freights should run through the halt: {passed:?}"
        );
    }

    #[test]
    fn wall_clock_cycle_fast_forward_matches_bit_for_bit() {
        assert!((cycle_offset(0.0) - 0.0).abs() < 1e-6);
        assert!((cycle_offset(SIM_CYCLE as f64) - 0.0).abs() < 1e-4);
        assert!((cycle_offset(-0.5) - (SIM_CYCLE - 0.5)).abs() < 1e-3);
        let folded = cycle_offset(1_000.5);
        assert!(
            (folded - 280.5).abs() < 1e-3,
            "1000.5 mod 360, got {folded}"
        );
        let huge = cycle_offset(1_766_000_000.25);
        assert!(huge >= 0.0 && huge < SIM_CYCLE);

        let sample = 137.2;
        let mut once = Traffic::new();
        let mut twice = Traffic::new();
        once.advance_to(sample);
        twice.advance_to(sample);
        assert!((once.time() - sample).abs() < 1e-4);
        assert_same_traffic(&once, &twice);

        // Stepping the clock the way a live page does, including a cycle
        // wrap, lands on the same state as integrating straight to that offset.
        let mut live = Traffic::new();
        live.advance_to(SIM_CYCLE - 1.25);
        live.advance_to(sample);
        let mut fresh = Traffic::new();
        fresh.advance_to(sample);
        assert_same_traffic(&live, &fresh);

        let mut warmed = Traffic::new();
        warmed.advance_to(20.0);
        assert!(
            warmed.smoke_puffs().len() >= 4,
            "fast-forward should leave a smoke trail, not an empty sky"
        );
    }

    #[test]
    fn wagon_order_holds_while_the_rake_is_in_view() {
        // Inside this half-width the rake is still readable. The loop wrap,
        // and the reshuffle that rides on it, sit further out.
        const CLEAR: f32 = 80.0;
        let specs = freight_specs();
        let mut traffic = Traffic::new();
        let mut shown = [None; 2];
        for step in 0..7200 {
            traffic.advance_to(step as f32 * 0.05);
            for road in 0..2 {
                let origin = traffic.origin(road, Service::Freight);
                let spec = &specs[road];
                let mut in_view = origin.abs() < CLEAR;
                for slot in 0..6 {
                    let wx = origin + spec.direction * wagon_offset(slot);
                    if wx.abs() < CLEAR {
                        in_view = true;
                    }
                }
                let order = wagon_order(road, traffic.shown_lap(road));
                if in_view {
                    if let Some(previous) = shown[road] {
                        assert_eq!(
                            previous, order,
                            "road {road} reshuffled while a wagon was in view"
                        );
                    }
                    shown[road] = Some(order);
                } else {
                    shown[road] = None;
                }
            }
        }
    }

    #[test]
    fn cycle_boundary_is_continuous() {
        {
            let p0 = run_profile(&train_runs()[0]);
            let p1 = run_profile(&train_runs()[1]);
            assert!(
                (p0.period * 8.0 - SIM_CYCLE).abs() < 1e-4
                    && (p1.period * 10.0 - SIM_CYCLE).abs() < 1e-4,
                "periods {} and {} do not divide the cycle",
                p0.period,
                p1.period
            );
        }
        for road in 0..2 {
            let run = &train_runs()[road];
            let a = passenger_motion(run, 12.5);
            let b = passenger_motion(run, 12.5 + SIM_CYCLE);
            assert!(
                (a.x - b.x).abs() < 1e-3 && (a.speed - b.speed).abs() < 1e-3,
                "passenger {road} slips across the cycle: {} @{} vs {} @{}",
                a.x,
                a.speed,
                b.x,
                b.speed
            );
        }
        let mut ran = Traffic::new();
        ran.advance_to(SIM_CYCLE);
        let origin = Traffic::new();
        for road in 0..2 {
            for service in [Service::Passenger, Service::Freight] {
                let dx = (ran.origin(road, service) - origin.origin(road, service)).abs();
                assert!(
                    dx < 0.05,
                    "road {road} {service:?} jumps {dx} ({} -> {}) clock {}",
                    ran.origin(road, service),
                    origin.origin(road, service),
                    origin.passenger_clock(road)
                );
            }
            let ds = (ran.freight[road].speed - origin.freight[road].speed).abs();
            assert!(ds < 0.05, "road {road} freight speed jumps {ds}");
            assert_eq!(
                wagon_order(road, ran.shown_lap(road)),
                wagon_order(road, origin.shown_lap(road)),
                "wagon order jumps at the cycle boundary"
            );
        }
        let mut a = ran.smoke_puffs();
        let mut b = origin.smoke_puffs();
        // A puff on the last instant of its life can fall either side of the fold.
        a.retain(|puff| puff.life - puff.age > 0.1);
        b.retain(|puff| puff.life - puff.age > 0.1);
        let key = |puff: &SmokePuff| {
            (
                (puff.position.x * 20.0).round() as i32,
                (puff.position.y * 20.0).round() as i32,
                (puff.position.z * 20.0).round() as i32,
            )
        };
        a.sort_by_key(key);
        b.sort_by_key(key);
        assert!(
            (a.len() as i32 - b.len() as i32).abs() <= 8,
            "smoke count jumps at the cycle boundary ({} vs {})",
            a.len(),
            b.len()
        );
        let mut worst = 0.0_f32;
        for puff in &a {
            let nearest = b
                .iter()
                .map(|other| (puff.position - other.position).length())
                .fold(f32::MAX, f32::min);
            worst = worst.max(nearest);
        }
        assert!(
            worst < 2.5,
            "a puff jumps {worst} at the cycle boundary ({} vs {})",
            a.len(),
            b.len()
        );
    }

    #[test]
    fn walls_are_flemish_brick() {
        let world = build_world();
        let mut brick = 0;
        let mut arch = 0;
        let mut plinth = 0;
        for chunk in world.props.vertices.chunks(crate::geom::VERTEX_FLOATS) {
            let mat = chunk[11];
            if (mat - 3.0).abs() < 0.04 {
                brick += 1;
            } else if (mat - 3.15).abs() < 0.04 {
                plinth += 1;
            } else if (mat - 3.4).abs() < 0.04 {
                arch += 1;
            }
        }
        assert!(brick > 400, "brick walls {brick}");
        assert!(arch > 30, "gauged arches {arch}");
        assert!(plinth > 8, "station plinth {plinth}");
    }

    fn assert_same_traffic(a: &Traffic, b: &Traffic) {
        for road in 0..2 {
            for service in [Service::Passenger, Service::Freight] {
                let dx = a.origin(road, service) - b.origin(road, service);
                assert!(
                    dx.abs() < 1e-3,
                    "origin mismatch road {road} {service:?}: {dx}"
                );
            }
            let travelled = a.freight_travelled(road) - b.freight_travelled(road);
            assert!(
                travelled.abs() < 1e-3,
                "freight distance mismatch {travelled}"
            );
            assert_eq!(a.freight_lap(road), b.freight_lap(road));
            assert_eq!(
                wagon_order(road, a.freight_lap(road)),
                wagon_order(road, b.freight_lap(road))
            );
        }
        let pa = a.smoke_puffs();
        let pb = b.smoke_puffs();
        assert_eq!(pa.len(), pb.len(), "smoke puff count");
        for (puff_a, puff_b) in pa.iter().zip(pb.iter()) {
            assert!((puff_a.position - puff_b.position).length() < 1e-3);
            assert!((puff_a.age - puff_b.age).abs() < 1e-3);
        }
    }
}

fn consist_span(x: f32, direction: f32, nose: f32, tail: f32) -> (f32, f32) {
    let front = x + direction * nose;
    let rear = x - direction * tail;
    (rear.min(front), rear.max(front))
}

fn spans_overlap(a: (f32, f32), b: (f32, f32), margin: f32) -> bool {
    let a = (a.0 - margin, a.1 + margin);
    let shifted = [0.0, LOOP_SPAN, -LOOP_SPAN];
    shifted.iter().any(|shift| {
        let b = (b.0 + shift, b.1 + shift);
        a.0 < b.1 && b.0 < a.1
    })
}
