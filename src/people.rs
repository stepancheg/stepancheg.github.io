//! Passengers on the platforms and a handful of people walking the roads.
//!
//! Standing figures are baked into one mesh and given a cheap sway in the
//! vertex shader. Walkers share one mesh per body part, so a limb swing is
//! just a transform. Both follow the folded simulation clock, on periods
//! that divide the cycle, so nothing jumps when the clock wraps.

use std::sync::OnceLock;

use glam::{Mat3, Mat4, Vec3};

use crate::geom::{MeshBuilder, MeshData, VERTEX_FLOATS};
use crate::scene::{
    bridge_landing_z, BRIDGE_X, COACH_BODY_TOP, DECK_Y, FLIGHT_RUN, FLIGHT_STEPS,
    LANDING_HALF_X, PLATFORM_TOP, SIM_CYCLE, TRACK_Z,
};

/// The compartment door fills the side from the platform (level with the
/// solebar) up to the eaves. Adults are 87.5% of that opening.
pub const COACH_DOOR_OPENING: f32 = COACH_BODY_TOP - PLATFORM_TOP;
pub const FIGURE_HEIGHT: f32 = COACH_DOOR_OPENING * 0.875;
/// Station doorway, the brown door leaf on the platform front. People stay
/// well under it. The canopy soffit is another 2.55 above the platform.
pub const STATION_DOOR_HEIGHT: f32 = 1.60;

/// 1.4 m/s, with a metre taken from the figure itself (a person is 1.7 m).
const PERSON_METRES: f32 = 1.70;
pub const WALK_SPEED: f32 = 1.4 * FIGURE_HEIGHT / PERSON_METRES;

pub const WALKER_COUNT: usize = 6;

const TURN: f32 = 0.04;
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const SHOE: [f32; 3] = [0.10, 0.09, 0.08];

#[derive(Clone, Copy)]
pub struct Spot {
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub porter: bool,
}

#[derive(Clone, Copy)]
struct Style {
    skirt: bool,
    coat: [f32; 3],
    skirt_color: [f32; 3],
    trouser: [f32; 3],
    skin: [f32; 3],
    hat: u8,
    hat_color: [f32; 3],
    scale: f32,
    bag: bool,
    parasol: bool,
}

pub struct Joints {
    pub head: Vec3,
    pub hat: Vec3,
    pub hip: Vec3,
    pub shoulder_l: Vec3,
    pub shoulder_r: Vec3,
    pub hip_l: Vec3,
    pub hip_r: Vec3,
    pub leg_len: f32,
    pub arm_len: f32,
}

pub struct FigureParts {
    pub head: MeshData,
    pub neck: MeshData,
    pub torso: MeshData,
    pub bodice: MeshData,
    pub arm: MeshData,
    pub hand: MeshData,
    pub leg: MeshData,
    pub skirt: MeshData,
    pub bustle: MeshData,
    pub shoe: MeshData,
    pub bag: MeshData,
    pub parasol: MeshData,
    pub hats: [MeshData; 4],
}

pub struct WalkerPose {
    pub feet: Vec3,
    pub yaw: f32,
    pub bob: f32,
    pub scale: f32,
    pub head_yaw: f32,
    pub skirt: bool,
    pub hat: u8,
    pub skin: [f32; 3],
    pub coat: [f32; 3],
    pub trouser: [f32; 3],
    pub hat_color: [f32; 3],
    pub shoe: [f32; 3],
    pub skirt_color: [f32; 3],
    pub bag: bool,
    pub parasol: bool,
    pub arm_l: f32,
    pub arm_r: f32,
    pub leg_l: f32,
    pub leg_r: f32,
}

struct Route {
    points: Vec<Vec3>,
    length: f32,
    period: f32,
    strides: f32,
}

pub fn joints() -> Joints {
    let h = FIGURE_HEIGHT;
    let head_r = 0.086 * h;
    let head = Vec3::new(0.0, h - head_r * 0.92, 0.0);
    let hip_y = 0.50 * h;
    let shoulder_y = 0.78 * h;
    let shoulder_x = 0.118 * h;
    let hip_x = 0.055 * h;
    let leg_r = 0.040 * h;
    Joints {
        head,
        hat: head + Vec3::Y * (head_r * 0.86),
        hip: Vec3::new(0.0, hip_y, 0.0),
        shoulder_l: Vec3::new(-shoulder_x, shoulder_y, 0.0),
        shoulder_r: Vec3::new(shoulder_x, shoulder_y, 0.0),
        hip_l: Vec3::new(-hip_x, hip_y, 0.0),
        hip_r: Vec3::new(hip_x, hip_y, 0.0),
        leg_len: hip_y - leg_r,
        arm_len: 0.30 * h,
    }
}

pub fn figure_parts() -> FigureParts {
    let h = FIGURE_HEIGHT;
    let j = joints();
    let head_r = 0.086 * h;
    let leg_r = 0.040 * h;
    let arm_r = 0.022 * h;
    let arm_len = 0.30 * h;
    let skirt_drop = j.hip.y - 0.012 * h;
    FigureParts {
        head: part(0.06, |mesh| {
            mesh.add_smooth_ellipsoid(Vec3::ZERO, Vec3::splat(head_r), WHITE);
        }),
        neck: part(0.05, |mesh| {
            mesh.add_smooth_capsule(
                Vec3::new(0.0, -0.02 * h, 0.0),
                Vec3::new(0.0, 0.045 * h, 0.0),
                0.032 * h,
                WHITE,
            );
        }),
        torso: part(0.22, |mesh| {
            let top = j.shoulder_l.y - j.hip.y + 0.04 * h;
            mesh.add_smooth_frustum(Vec3::ZERO, Vec3::Y * top, 0.125 * h, 0.096 * h, 12, WHITE);
        }),
        bodice: part(0.18, |mesh| {
            let height = j.shoulder_l.y - j.hip.y + 0.03 * h;
            mesh.add_lathe_y(
                Vec3::ZERO,
                height,
                8,
                14,
                |t| bodice_radius(h, t),
                |_| WHITE,
            );
        }),
        arm: part(0.16, |mesh| {
            mesh.add_smooth_capsule(Vec3::ZERO, Vec3::new(0.0, -arm_len, 0.0), arm_r, WHITE);
        }),
        hand: part(0.08, |mesh| {
            mesh.add_smooth_ellipsoid(
                Vec3::ZERO,
                Vec3::new(0.020 * h, 0.026 * h, 0.016 * h),
                WHITE,
            );
        }),
        leg: part(0.14, |mesh| {
            mesh.add_smooth_capsule(Vec3::ZERO, Vec3::new(0.0, -j.leg_len, 0.0), leg_r, WHITE);
        }),
        skirt: part(0.12, |mesh| {
            let hem = [0.62, 0.60, 0.58];
            mesh.add_lathe_y(
                Vec3::new(0.0, -skirt_drop, 0.0),
                skirt_drop,
                10,
                16,
                |t| bell_radius(h, t),
                |t| {
                    if t < 0.14 {
                        hem
                    } else {
                        WHITE
                    }
                },
            );
        }),
        bustle: part(0.12, |mesh| {
            mesh.add_smooth_ellipsoid(
                Vec3::new(0.0, 0.02 * h, -0.045 * h),
                Vec3::new(0.055 * h, 0.040 * h, 0.048 * h),
                WHITE,
            );
        }),
        shoe: part(0.08, |mesh| {
            mesh.add_smooth_ellipsoid(
                Vec3::ZERO,
                Vec3::new(leg_r * 1.15, leg_r * 0.85, leg_r * 1.7),
                WHITE,
            );
        }),
        bag: part(0.1, |mesh| {
            mesh.add_smooth_ellipsoid(
                Vec3::ZERO,
                Vec3::new(0.028 * h, 0.034 * h, 0.016 * h),
                WHITE,
            );
        }),
        parasol: part(0.1, |mesh| {
            mesh.add_smooth_capsule(
                Vec3::ZERO,
                Vec3::Y * (0.42 * h),
                0.008 * h,
                WHITE,
            );
            mesh.add_lathe_y(
                Vec3::Y * (0.34 * h),
                0.06 * h,
                3,
                12,
                |t| 0.012 * h + (0.11 * h) * (1.0 - t),
                |_| WHITE,
            );
        }),
        hats: [top_hat(h), bowler(h), flat_cap(h), bonnet(h)],
    }
}

fn bodice_radius(h: f32, t: f32) -> f32 {
    let waist = 0.052 * h;
    let bust = 0.074 * h;
    let shoulder = 0.086 * h;
    if t < 0.40 {
        let u = smoothstep(0.0, 1.0, t / 0.40);
        waist + (bust - waist) * u
    } else {
        let u = (t - 0.40) / 0.60;
        bust + (shoulder - bust) * u
    }
}

/// `t = 0` at the hem, `t = 1` at the waist. Full through the lower half,
/// then gathered into the waist.
fn bell_radius(h: f32, t: f32) -> f32 {
    let waist = 0.055 * h;
    let hem = 0.205 * h;
    let u = 1.0 - t;
    let flare = u.powf(0.62);
    let round = (u * std::f32::consts::PI).sin();
    waist + (hem - waist) * flare * (0.78 + 0.22 * round)
}

pub fn standing_spots() -> &'static [Spot] {
    const PI: f32 = std::f32::consts::PI;
    // Eight on each platform, in ones and twos, plus a porter by the door.
    // Far platform faces +Z (the rails); the near platform faces −Z.
    &[
        Spot { x: 7.00, z: -3.16, yaw: 0.05, porter: false },
        Spot { x: 7.35, z: -3.52, yaw: -PI * 0.5, porter: false },
        Spot { x: 6.62, z: -3.52, yaw: PI * 0.5, porter: false },
        Spot { x: 4.50, z: -3.18, yaw: 0.0, porter: false },
        Spot { x: 1.40, z: -3.30, yaw: 0.12, porter: false },
        Spot { x: -0.30, z: -3.52, yaw: -1.05, porter: false },
        Spot { x: -0.88, z: -3.16, yaw: 2.05, porter: false },
        Spot { x: -6.45, z: -3.40, yaw: -0.15, porter: false },
        Spot { x: 0.90, z: -3.80, yaw: 0.2, porter: true },
        Spot { x: 6.95, z: 3.20, yaw: PI, porter: false },
        Spot { x: 7.38, z: 3.58, yaw: -PI * 0.5, porter: false },
        Spot { x: 6.62, z: 3.58, yaw: PI * 0.5, porter: false },
        Spot { x: 4.45, z: 3.22, yaw: PI, porter: false },
        Spot { x: 1.15, z: 3.36, yaw: PI + 0.1, porter: false },
        Spot { x: -0.20, z: 3.62, yaw: PI + 0.5, porter: false },
        Spot { x: -0.82, z: 3.22, yaw: PI - 0.45, porter: false },
        Spot { x: -6.40, z: 3.55, yaw: PI, porter: false },
    ]
}

pub fn standing_mesh() -> MeshData {
    let parts = figure_parts();
    let mut rng = Rng(0xC0A1_5EED);
    let mut out = MeshData { vertices: Vec::new(), indices: Vec::new() };
    for spot in standing_spots() {
        let style = style_for(&mut rng, spot.porter);
        let local = assemble(&parts, style, 0.0, 0.0, 0.0, 0.0);
        let placed = Mat4::from_translation(Vec3::new(spot.x, PLATFORM_TOP, spot.z))
            * Mat4::from_rotation_y(spot.yaw)
            * Mat4::from_scale(Vec3::splat(style.scale));
        append(&mut out, transform_mesh(local, placed));
    }
    out
}

pub fn walker_pose(index: usize, time: f32) -> WalkerPose {
    let route = &routes()[index];
    let (feet, yaw, travel) = sample_route(route, time);
    let style = walker_style(index);
    let wave = if travel > 0.0 {
        (travel * route.strides * std::f32::consts::TAU).sin()
    } else {
        0.0
    };
    let leg = wave * 0.58;
    let arm = wave * 0.40;
    let head = 0.20
        * (time * std::f32::consts::TAU * 36.0 / SIM_CYCLE + index as f32 * 1.3).sin();
    WalkerPose {
        feet,
        yaw,
        bob: wave.abs() * 0.015 * FIGURE_HEIGHT * style.scale,
        scale: style.scale,
        head_yaw: head,
        skirt: style.skirt,
        hat: style.hat,
        skin: style.skin,
        coat: style.coat,
        trouser: style.trouser,
        hat_color: style.hat_color,
        shoe: SHOE,
        skirt_color: style.skirt_color,
        bag: style.bag,
        parasol: style.parasol,
        arm_l: -arm,
        arm_r: arm,
        leg_l: if style.skirt { 0.0 } else { leg },
        leg_r: if style.skirt { 0.0 } else { -leg },
    }
}

fn walker_style(index: usize) -> Style {
    match index {
        0 => man([0.11, 0.14, 0.26], [0.08, 0.08, 0.10], 2, [0.10, 0.10, 0.11], 1.0),
        1 => woman(
            [0.18, 0.22, 0.38],
            [0.55, 0.28, 0.34],
            [0.36, 0.22, 0.24],
            0.97,
            true,
        ),
        2 => woman(
            [0.42, 0.24, 0.30],
            [0.30, 0.36, 0.48],
            [0.22, 0.16, 0.14],
            1.02,
            true,
        ),
        3 => man([0.30, 0.18, 0.12], [0.16, 0.14, 0.13], 3, [0.24, 0.16, 0.10], 0.98),
        4 => man([0.12, 0.12, 0.13], [0.18, 0.18, 0.20], 1, [0.08, 0.08, 0.09], 1.04),
        _ => man([0.36, 0.36, 0.38], [0.14, 0.15, 0.18], 3, [0.28, 0.22, 0.16], 0.96),
    }
}

fn man(coat: [f32; 3], trouser: [f32; 3], hat: u8, hat_color: [f32; 3], scale: f32) -> Style {
    Style {
        skirt: false,
        coat,
        skirt_color: coat,
        trouser,
        skin: [0.76, 0.58, 0.44],
        hat,
        hat_color,
        scale,
        bag: false,
        parasol: false,
    }
}

fn woman(
    jacket: [f32; 3],
    skirt: [f32; 3],
    hat_color: [f32; 3],
    scale: f32,
    bag: bool,
) -> Style {
    Style {
        skirt: true,
        coat: jacket,
        skirt_color: skirt,
        trouser: skirt,
        skin: [0.80, 0.62, 0.50],
        hat: 4,
        hat_color,
        scale,
        bag,
        parasol: false,
    }
}

fn style_for(rng: &mut Rng, porter: bool) -> Style {
    if porter {
        return Style {
            skirt: false,
            coat: [0.10, 0.13, 0.22],
            skirt_color: [0.10, 0.13, 0.22],
            trouser: [0.08, 0.08, 0.09],
            skin: [0.66, 0.46, 0.34],
            hat: 3,
            hat_color: [0.09, 0.10, 0.12],
            scale: 1.04,
            bag: false,
            parasol: false,
        };
    }
    let skin = [
        [0.80, 0.62, 0.48],
        [0.66, 0.46, 0.34],
        [0.86, 0.70, 0.56],
        [0.52, 0.36, 0.28],
    ][(rng.f32() * 4.0) as usize % 4];
    let scale = rng.range(0.94, 1.06);
    if rng.f32() < 0.36 {
        let coat = [
            [0.56, 0.34, 0.38],
            [0.36, 0.42, 0.54],
            [0.64, 0.54, 0.40],
            [0.44, 0.24, 0.30],
        ][(rng.f32() * 4.0) as usize % 4];
        let dress = [
            [0.62, 0.32, 0.36],
            [0.32, 0.40, 0.55],
            [0.72, 0.62, 0.46],
            [0.48, 0.22, 0.32],
        ][(rng.f32() * 4.0) as usize % 4];
        let parasol = rng.f32() < 0.45;
        Style {
            skirt: true,
            coat,
            skirt_color: dress,
            trouser: dress,
            skin,
            hat: 4,
            hat_color: [0.32, 0.22, 0.18],
            scale,
            bag: !parasol,
            parasol,
        }
    } else {
        let coat = [
            [0.11, 0.15, 0.28],
            [0.30, 0.18, 0.12],
            [0.12, 0.12, 0.13],
            [0.34, 0.34, 0.37],
        ][(rng.f32() * 4.0) as usize % 4];
        let hat_roll = rng.f32();
        let hat = if hat_roll < 0.34 {
            2
        } else if hat_roll < 0.62 {
            3
        } else if hat_roll < 0.84 {
            1
        } else {
            0
        };
        Style {
            skirt: false,
            coat,
            skirt_color: coat,
            trouser: [
                coat[0] * 0.75 + 0.04,
                coat[1] * 0.75 + 0.04,
                coat[2] * 0.75 + 0.04,
            ],
            skin,
            hat,
            hat_color: [0.14, 0.12, 0.11],
            scale,
            bag: false,
            parasol: false,
        }
    }
}

fn assemble(parts: &FigureParts, style: Style, arm_l: f32, arm_r: f32, leg_l: f32, leg_r: f32) -> MeshData {
    let j = joints();
    let mut out = MeshData { vertices: Vec::new(), indices: Vec::new() };
    let put = |out: &mut MeshData, mesh: &MeshData, color: [f32; 3], xform: Mat4| {
        append(out, transform_mesh(paint(mesh.clone(), color), xform));
    };
    put(
        &mut out,
        &parts.head,
        style.skin,
        Mat4::from_translation(j.head),
    );
    if style.skirt {
        put(
            &mut out,
            &parts.neck,
            style.skin,
            Mat4::from_translation(j.shoulder_l * 0.0 + Vec3::new(0.0, j.shoulder_l.y, 0.0)),
        );
        put(&mut out, &parts.bodice, style.coat, Mat4::from_translation(j.hip));
        put(
            &mut out,
            &parts.skirt,
            style.skirt_color,
            Mat4::from_translation(j.hip),
        );
        put(
            &mut out,
            &parts.bustle,
            style.skirt_color,
            Mat4::from_translation(j.hip),
        );
    } else {
        put(&mut out, &parts.torso, style.coat, Mat4::from_translation(j.hip));
    }
    let arm_l_m = Mat4::from_translation(j.shoulder_l) * Mat4::from_rotation_x(arm_l);
    let arm_r_m = Mat4::from_translation(j.shoulder_r) * Mat4::from_rotation_x(arm_r);
    put(&mut out, &parts.arm, style.coat, arm_l_m);
    put(&mut out, &parts.arm, style.coat, arm_r_m);
    put(
        &mut out,
        &parts.hand,
        style.skin,
        arm_l_m * Mat4::from_translation(Vec3::new(0.0, -j.arm_len, 0.0)),
    );
    put(
        &mut out,
        &parts.hand,
        style.skin,
        arm_r_m * Mat4::from_translation(Vec3::new(0.0, -j.arm_len, 0.0)),
    );
    if style.bag {
        put(
            &mut out,
            &parts.bag,
            [0.28, 0.16, 0.12],
            arm_l_m * Mat4::from_translation(Vec3::new(0.0, -j.arm_len - 0.02 * FIGURE_HEIGHT, 0.03 * FIGURE_HEIGHT)),
        );
    }
    if style.parasol {
        put(
            &mut out,
            &parts.parasol,
            [0.20, 0.16, 0.28],
            arm_r_m * Mat4::from_translation(Vec3::new(0.0, -j.arm_len * 0.35, 0.0)),
        );
    }
    if !style.skirt {
        for (hip, angle) in [(j.hip_l, leg_l), (j.hip_r, leg_r)] {
            let leg = Mat4::from_translation(hip) * Mat4::from_rotation_x(angle);
            put(&mut out, &parts.leg, style.trouser, leg);
            put(
                &mut out,
                &parts.shoe,
                SHOE,
                leg * Mat4::from_translation(Vec3::new(0.0, -j.leg_len, 0.0)),
            );
        }
    }
    if style.hat > 0 {
        put(
            &mut out,
            &parts.hats[(style.hat - 1) as usize],
            style.hat_color,
            Mat4::from_translation(j.hat),
        );
    }
    out
}

fn routes() -> &'static [Route] {
    static ROUTES: OnceLock<Vec<Route>> = OnceLock::new();
    ROUTES.get_or_init(build_routes)
}

fn build_routes() -> Vec<Route> {
    let street = cruise_length(120.0);
    let lane = cruise_length(90.0);
    let west = cruise_length(72.0);
    vec![
        straight(Vec3::new(-0.6 - street * 0.5, 0.06, -16.8), Vec3::X, street, 120.0),
        straight(Vec3::new(12.0, 0.06, -17.5), Vec3::X, lane, 90.0),
        straight(Vec3::new(-14.0, 0.05, -32.2), Vec3::X, lane, 90.0),
        straight(Vec3::new(26.2, 0.06, -20.8), -Vec3::Z, lane, 90.0),
        footbridge(),
        straight(Vec3::new(-36.0, 0.06, -16.8), Vec3::X, west, 72.0),
    ]
}

fn cruise_span() -> f32 {
    0.5 - 2.0 * TURN
}

fn cruise_length(period: f32) -> f32 {
    WALK_SPEED * cruise_span() * period
}

#[cfg(test)]
fn route_speed(route: &Route) -> f32 {
    route.length / (cruise_span() * route.period)
}

fn straight(origin: Vec3, dir: Vec3, length: f32, period: f32) -> Route {
    let dir = dir.normalize();
    route(vec![origin, origin + dir * length], period)
}

fn footbridge() -> Route {
    let near_z = bridge_landing_z(TRACK_Z[0]);
    let far_z = bridge_landing_z(TRACK_Z[1]);
    let mut points = stair_flight(near_z, true);
    points.extend(stair_flight(far_z, false));
    // 72 s divides the cycle and keeps this longer climb near walking speed.
    route(points, 72.0)
}

/// Tread centres, flat on each step, so a walker neither floats above the
/// going nor sinks into the riser.
fn stair_flight(z: f32, going_up: bool) -> Vec<Vec3> {
    let n = FLIGHT_STEPS - 1;
    let walk = DECK_Y + 0.06;
    let rise = (walk - PLATFORM_TOP) / n as f32;
    let run = FLIGHT_RUN;
    let top_x = BRIDGE_X + LANDING_HALF_X + run * 0.5;
    let start_x = top_x + n as f32 * run;
    let mut points = vec![Vec3::new(start_x, PLATFORM_TOP, z)];
    for i in 1..n {
        let y = PLATFORM_TOP + i as f32 * rise;
        let center = start_x - i as f32 * run;
        points.push(Vec3::new(center + run * 0.40, y, z));
        points.push(Vec3::new(center - run * 0.40, y, z));
    }
    points.push(Vec3::new(BRIDGE_X, walk, z));
    if !going_up {
        points.reverse();
    }
    points
}

fn route(points: Vec<Vec3>, period: f32) -> Route {
    let mut length = 0.0;
    for w in points.windows(2) {
        length += (w[1] - w[0]).length();
    }
    let strides = (length / (FIGURE_HEIGHT * 0.46)).round().max(1.0);
    Route { points, length, period, strides }
}

/// Position, facing, and how far along the current crossing (0 at a turn).
fn sample_route(route: &Route, time: f32) -> (Vec3, f32, f32) {
    let u = (time / route.period).rem_euclid(1.0);
    let cruise = cruise_span();
    let (s, blend) = if u < TURN || u > 1.0 - TURN {
        let local = if u > 1.0 - TURN { u - (1.0 - TURN) } else { TURN + u };
        (0.0, 1.0 - smoothstep(0.0, 2.0 * TURN, local))
    } else if u < 0.5 - TURN {
        ((u - TURN) / cruise, 0.0)
    } else if u < 0.5 + TURN {
        let local = u - (0.5 - TURN);
        (1.0, smoothstep(0.0, 2.0 * TURN, local))
    } else {
        (1.0 - (u - (0.5 + TURN)) / cruise, 1.0)
    };
    let dist = s * route.length;
    let feet = point_at(route, dist);
    let yaw = path_yaw(route, dist) + blend * std::f32::consts::PI;
    let travel = if blend > 0.001 && blend < 0.999 { 0.0 } else { s };
    (feet, yaw, travel)
}

fn point_at(route: &Route, dist: f32) -> Vec3 {
    let dist = dist.clamp(0.0, route.length);
    let mut left = dist;
    for w in route.points.windows(2) {
        let seg = w[1] - w[0];
        let len = seg.length();
        if len < 1e-6 {
            continue;
        }
        if left <= len {
            return w[0] + seg * (left / len);
        }
        left -= len;
    }
    *route.points.last().unwrap_or(&Vec3::ZERO)
}

fn path_yaw(route: &Route, dist: f32) -> f32 {
    let eps = 0.45;
    let delta = point_at(route, dist + eps) - point_at(route, dist - eps);
    if delta.length_squared() < 1e-8 {
        0.0
    } else {
        delta.x.atan2(delta.z)
    }
}

fn part(wrap: f32, build: impl FnOnce(&mut MeshBuilder)) -> MeshData {
    let mut mesh = MeshBuilder::new();
    mesh.wrap = wrap;
    mesh.specular = 0.0;
    build(&mut mesh);
    mesh.finish()
}

fn top_hat(h: f32) -> MeshData {
    part(0.12, |mesh| {
        mesh.add_smooth_frustum(Vec3::ZERO, Vec3::Y * (0.012 * h), 0.098 * h, 0.098 * h, 12, WHITE);
        mesh.add_smooth_frustum(
            Vec3::Y * (0.012 * h),
            Vec3::Y * (0.105 * h),
            0.050 * h,
            0.050 * h,
            10,
            WHITE,
        );
    })
}

fn bowler(h: f32) -> MeshData {
    part(0.10, |mesh| {
        mesh.add_smooth_frustum(Vec3::ZERO, Vec3::Y * (0.01 * h), 0.100 * h, 0.100 * h, 12, WHITE);
        mesh.add_smooth_ellipsoid(
            Vec3::Y * (0.045 * h),
            Vec3::new(0.086 * h, 0.055 * h, 0.086 * h),
            WHITE,
        );
    })
}

fn flat_cap(h: f32) -> MeshData {
    part(0.10, |mesh| {
        mesh.add_smooth_ellipsoid(
            Vec3::new(0.0, 0.022 * h, 0.02 * h),
            Vec3::new(0.100 * h, 0.026 * h, 0.115 * h),
            WHITE,
        );
    })
}

fn bonnet(h: f32) -> MeshData {
    part(0.10, |mesh| {
        mesh.add_smooth_ellipsoid(
            Vec3::new(0.0, 0.055 * h, -0.01 * h),
            Vec3::new(0.100 * h, 0.070 * h, 0.105 * h),
            WHITE,
        );
        // A brim that stands well clear of the head.
        mesh.add_lathe_y(
            Vec3::new(0.0, 0.012 * h, 0.02 * h),
            0.012 * h,
            1,
            16,
            |_| 0.175 * h,
            |_| WHITE,
        );
        mesh.add_smooth_ellipsoid(
            Vec3::new(0.0, 0.03 * h, 0.09 * h),
            Vec3::new(0.150 * h, 0.010 * h, 0.055 * h),
            [0.78, 0.76, 0.72],
        );
    })
}

fn paint(mut mesh: MeshData, color: [f32; 3]) -> MeshData {
    for vertex in mesh.vertices.chunks_mut(VERTEX_FLOATS) {
        vertex[6] *= color[0];
        vertex[7] *= color[1];
        vertex[8] *= color[2];
    }
    mesh
}

fn transform_mesh(mut mesh: MeshData, xform: Mat4) -> MeshData {
    let rot = Mat3::from_mat4(xform);
    for vertex in mesh.vertices.chunks_mut(VERTEX_FLOATS) {
        let p = xform.transform_point3(Vec3::new(vertex[0], vertex[1], vertex[2]));
        let n = (rot * Vec3::new(vertex[3], vertex[4], vertex[5])).normalize();
        vertex[0] = p.x;
        vertex[1] = p.y;
        vertex[2] = p.z;
        vertex[3] = n.x;
        vertex[4] = n.y;
        vertex[5] = n.z;
    }
    mesh
}

fn append(dst: &mut MeshData, src: MeshData) {
    let base = (dst.vertices.len() / VERTEX_FLOATS) as u32;
    dst.vertices.extend(src.vertices);
    dst.indices.extend(src.indices.into_iter().map(|index| index + base));
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{
        block_signals, bridge_landing_z, nameboard_faces, platform_inner_edge, CANOPY_COLUMNS_X,
        NAMEBOARD_W,
        PLATFORM_DEPTH, STATION_X0, STATION_X1,
    };

    #[test]
    fn height_follows_the_coach_and_the_walk_is_a_stroll() {
        let fraction = FIGURE_HEIGHT / COACH_DOOR_OPENING;
        assert!(
            (fraction - 0.875).abs() < 1e-3,
            "adults should be 87.5% of the coach door, got {fraction}"
        );
        assert!(FIGURE_HEIGHT < STATION_DOOR_HEIGHT - 0.45, "under the station door");
        assert!(FIGURE_HEIGHT < 2.55 - 0.8, "under the canopy");
        let rise = (DECK_Y + 0.06 - PLATFORM_TOP) / (FLIGHT_STEPS as f32 - 1.0);
        let fraction = rise / FIGURE_HEIGHT;
        assert!(
            (0.10..0.12).contains(&rise),
            "riser {rise} should sit around a sixth of a person"
        );
        assert!(
            (0.15..0.20).contains(&FLIGHT_RUN),
            "tread {}",
            FLIGHT_RUN
        );
        let pitch = rise.atan2(FLIGHT_RUN).to_degrees();
        assert!(
            (30.0..38.0).contains(&pitch),
            "stair pitch {pitch}°"
        );
        assert!(
            (1.0 / 8.0..1.0 / 6.0).contains(&fraction) || (fraction - 1.0 / 7.0).abs() < 0.03,
            "riser is {fraction} of a person"
        );
        let metres = FIGURE_HEIGHT / WALK_SPEED * 1.4;
        assert!((metres - 1.70).abs() < 1e-3);
    }

    #[test]
    fn platforms_hold_a_small_crowd_clear_of_the_furniture() {
        let spots = standing_spots();
        let far: Vec<_> = spots.iter().filter(|s| s.z < 0.0).collect();
        let near: Vec<_> = spots.iter().filter(|s| s.z > 0.0).collect();
        assert!((6..=12).contains(&far.len()));
        assert!((6..=12).contains(&near.len()));
        assert_eq!(far.iter().filter(|s| s.porter).count(), 1);
        assert_eq!(near.iter().filter(|s| s.porter).count(), 0);

        let far_inner = platform_inner_edge(TRACK_Z[1]);
        let near_inner = platform_inner_edge(TRACK_Z[0]);
        let building = station_building();
        for spot in spots {
            assert!(spot.x > STATION_X0 + 0.5 && spot.x < STATION_X1 - 0.4);
            if spot.z < 0.0 {
                assert!(spot.z < far_inner - 0.40, "behind the coping");
                assert!(spot.z > far_inner - PLATFORM_DEPTH + 0.5);
            } else {
                assert!(spot.z > near_inner + 0.40, "behind the coping");
                assert!(spot.z < near_inner + PLATFORM_DEPTH - 0.5);
            }
            assert!(
                !building.contains(spot.x, spot.z),
                "inside the station building"
            );
            for col_x in CANOPY_COLUMNS_X {
                let col_z = if spot.z < 0.0 {
                    far_inner - 0.55
                } else {
                    near_inner + 0.55
                };
                let d = (spot.x - col_x).hypot(spot.z - col_z);
                assert!(d > 0.42, "column at {col_x}");
            }
            assert!(!on_stairs(spot.x, spot.z), "on the footbridge stairs");
            for face in nameboard_faces() {
                for sx in [-NAMEBOARD_W * 0.36, NAMEBOARD_W * 0.36] {
                    let d = (spot.x - (face.center.x + sx)).hypot(spot.z - face.center.z);
                    assert!(d > 0.36, "nameboard post");
                }
            }
            for signal in block_signals() {
                let d = (spot.x - signal.signal_x).hypot(spot.z - signal.lamp.z);
                assert!(d > 0.8, "signal post");
            }
        }
        for (i, a) in spots.iter().enumerate() {
            for b in &spots[i + 1..] {
                let d = (a.x - b.x).hypot(a.z - b.z);
                assert!(d > 0.45, "two people in the same spot");
            }
        }
        let mesh = standing_mesh();
        assert!(mesh.indices.len() > 500);
    }

    #[test]
    fn walkers_loop_without_a_jump_and_stay_off_the_rails() {
        assert_eq!(routes().len(), WALKER_COUNT);
        for route in routes() {
            assert!(SIM_CYCLE % route.period == 0.0 || (SIM_CYCLE / route.period).fract() < 1e-4);
            let speed = route_speed(route);
            assert!(
                (speed - WALK_SPEED).abs() / WALK_SPEED < 0.08,
                "speed {speed} vs {WALK_SPEED}"
            );
        }
        let mut climbed = false;
        for i in 0..WALKER_COUNT {
            let at_zero = walker_pose(i, 0.0);
            let at_cycle = walker_pose(i, SIM_CYCLE);
            assert!(at_zero.feet.distance(at_cycle.feet) < 1e-3);
            assert!(angle_delta(at_zero.yaw, at_cycle.yaw) < 1e-3);
            let mut moved = 0.0_f32;
            for step in 0..3600 {
                let t0 = step as f32 * 0.1;
                let t1 = t0 + 0.1;
                let a = walker_pose(i, t0);
                let b = walker_pose(i, t1);
                let step_len = a.feet.distance(b.feet);
                assert!(
                    step_len < WALK_SPEED * 0.1 * 1.25 + 0.01,
                    "teleport {step_len}"
                );
                assert!(angle_delta(a.yaw, b.yaw) < 0.45, "snap turn");
                moved = moved.max(step_len);
                if a.feet.y < 2.0 {
                    for tz in TRACK_Z {
                        assert!((a.feet.z - tz).abs() > 1.3, "on the track");
                    }
                    assert!(!house(a.feet.x, a.feet.z), "inside a building");
                } else {
                    climbed = true;
                }
            }
            assert!(moved > WALK_SPEED * 0.05, "this walker never gets going");
            let mut opened = 0.0_f32;
            for step in 0..240 {
                let t = routes()[i].period * (step as f32 / 240.0);
                let pose = walker_pose(i, t);
                opened = opened.max(if pose.skirt {
                    pose.arm_l.abs()
                } else {
                    pose.leg_l.abs()
                });
            }
            assert!(opened > 0.35, "no walk cycle");
        }
        assert!(climbed, "nobody takes the footbridge");
    }

    fn angle_delta(a: f32, b: f32) -> f32 {
        let d = (a - b).abs() % std::f32::consts::TAU;
        d.min(std::f32::consts::TAU - d)
    }

    struct Aabb {
        x0: f32,
        x1: f32,
        z0: f32,
        z1: f32,
    }

    impl Aabb {
        fn contains(&self, x: f32, z: f32) -> bool {
            x > self.x0 && x < self.x1 && z > self.z0 && z < self.z1
        }
    }

    fn station_building() -> Aabb {
        let inner = platform_inner_edge(TRACK_Z[1]);
        let bz = inner - 1.85 - 1.15;
        Aabb {
            x0: -0.6 - 3.5 - 0.2,
            x1: -0.6 + 3.5 + 0.2,
            z0: bz - 1.15 - 0.2,
            z1: bz + 1.15 + 0.25,
        }
    }

    fn on_stairs(x: f32, z: f32) -> bool {
        let top = BRIDGE_X + LANDING_HALF_X + FLIGHT_RUN * 0.5;
        let start = top + (FLIGHT_STEPS - 1) as f32 * FLIGHT_RUN;
        let x0 = BRIDGE_X - LANDING_HALF_X - 0.4;
        let x1 = start + 0.45;
        if x < x0 || x > x1 {
            return false;
        }
        let near = bridge_landing_z(TRACK_Z[0]);
        let far = bridge_landing_z(TRACK_Z[1]);
        (z - near).abs() < 1.15 || (z - far).abs() < 1.15
    }

    fn house(x: f32, z: f32) -> bool {
        let boxes = [
            station_building(),
            Aabb { x0: -46.2, x1: -7.8, z0: -28.7, z1: -20.5 },
            Aabb { x0: 3.8, x1: 22.2, z0: -28.8, z1: -20.5 },
            Aabb { x0: 30.3, x1: 48.2, z0: -28.4, z1: -20.5 },
            Aabb { x0: -42.2, x1: -11.8, z0: -42.8, z1: -35.0 },
            Aabb { x0: -6.2, x1: 20.2, z0: -43.1, z1: -35.0 },
            Aabb { x0: -44.0 - 6.0, x1: -44.0 + 6.0, z0: -46.0 - 4.4, z1: -46.0 + 4.6 },
            Aabb { x0: 40.0 - 4.6, x1: 40.0 + 4.6, z0: -46.5 - 4.2, z1: -46.5 + 4.4 },
            Aabb { x0: 0.0, x1: 16.5, z0: -54.5, z1: -45.5 },
        ];
        boxes.iter().any(|b| b.contains(x, z))
    }
}
