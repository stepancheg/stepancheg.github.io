//! Countryside, drawn each frame from Rust compiled to WebAssembly.
//!
//! The module owns the meshes, the train simulation, and the orbit camera.
//! `index.html` only provides the canvas and loads this module.

mod geom;
mod gpu;
mod people;
mod scene;

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Vec3, Vec4};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    AddEventListenerOptions, CanvasRenderingContext2d, Element, Event, EventTarget,
    HtmlCanvasElement, HtmlElement, KeyboardEvent, Node, PointerEvent, WebGl2RenderingContext,
    WebGlTexture, WheelEvent,
};

use crate::geom::MeshBuilder;
use crate::gpu::{FrameUniforms, GpuMesh, Renderer};
use crate::scene::{
    block_occupied, block_signals, cycle_offset, hint_ring, nameboard_faces, station_clocks,
    visit_hit, visits, overview_view,
    puff_appearance, smoke_clearance, wagon_offset, wagon_order, Service, SmokePuff, Traffic,
    TrainAsset, WheelSpec, FOG_COLOR,
    NAMEBOARD_H, NAMEBOARD_W, SIM_CYCLE,
};

const MODE_LIT: f32 = 0.0;
const MODE_UNLIT: f32 = 1.0;
const MODE_SKY: f32 = 2.0;
const ZOOM_MIN: f32 = 9.0;
const ZOOM_MAX: f32 = 72.0;

struct Input {
    dragging: bool,
    last_x: f32,
    last_y: f32,
    /// Active pointers: id, client x, client y. Two of them pinch to zoom.
    pointers: Vec<(i32, f32, f32)>,
    pinch_span: f32,
    yaw: f32,
    pitch: f32,
    distance: f32,
    auto_yaw: f32,
    reduced_motion: bool,
    down_ms: f64,
    down_x: f32,
    down_y: f32,
    moved: bool,
    tap: Option<(f32, f32)>,
    hover: Option<(f32, f32)>,
    /// Set once the viewer drags or taps, so the slow spin stays stopped.
    aimed: bool,
    cancel_glide: bool,
    /// Look-at point. The default frames the halt; a query string can aim
    /// the camera at one tree for a close look.
    target: Vec3,
}

struct WagonDraw {
    mesh: GpuMesh,
    wheels: Vec<WheelSpec>,
}

struct Train {
    mesh: GpuMesh,
    wheels: Vec<WheelSpec>,
    wagons: Vec<WagonDraw>,
    track_z: f32,
    direction: f32,
    road: usize,
    service: Service,
    nose: f32,
    tail: f32,
}

struct App {
    canvas: HtmlCanvasElement,
    renderer: Renderer,
    sky: GpuMesh,
    ground: GpuMesh,
    props: GpuMesh,
    station_glass: GpuMesh,
    clouds: Vec<GpuMesh>,
    wheel: GpuMesh,
    puff: GpuMesh,
    lamp: GpuMesh,
    crowd: GpuMesh,
    fig_head: GpuMesh,
    fig_neck: GpuMesh,
    fig_torso: GpuMesh,
    fig_bodice: GpuMesh,
    fig_arm: GpuMesh,
    fig_hand: GpuMesh,
    fig_leg: GpuMesh,
    fig_skirt: GpuMesh,
    fig_bustle: GpuMesh,
    fig_shoe: GpuMesh,
    fig_bag: GpuMesh,
    fig_hats: [GpuMesh; 4],
    nameboard: GpuMesh,
    name_tex: WebGlTexture,
    entrance: GpuMesh,
    entrance_tex: WebGlTexture,
    hall_signs: [(GpuMesh, WebGlTexture); 2],
    clock_dial: GpuMesh,
    clock_tex: WebGlTexture,
    clock_hour: GpuMesh,
    clock_minute: GpuMesh,
    clock_second: GpuMesh,
    trains: Vec<Train>,
    traffic: Traffic,
    input: Rc<RefCell<Input>>,
    elapsed: f32,
    /// Seconds since the epoch. Clouds follow this, not the folded cycle.
    unix_seconds: f64,
    freeze: bool,
    light_dir: Vec3,
    ready: bool,
    /// When set, `elapsed` is the wall clock folded into `SIM_CYCLE`.
    /// A `t=` query locks the scene to that offset instead.
    follow_clock: bool,
    glide: Option<Glide>,
    idle: f32,
    fine_pointer: bool,
    ring: GpuMesh,
}

struct Glide {
    from_target: Vec3,
    from_yaw: f32,
    from_pitch: f32,
    from_dist: f32,
    to_target: Vec3,
    to_yaw: f32,
    to_pitch: f32,
    to_dist: f32,
    t: f32,
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    if let Err(err) = boot() {
        report_error(&err);
    }
}

fn boot() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas = document
        .get_element_by_id("scene")
        .ok_or_else(|| JsValue::from_str("missing #scene canvas"))?
        .dyn_into::<HtmlCanvasElement>()?;

    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"antialias".into(), &JsValue::TRUE)?;
    js_sys::Reflect::set(&options, &"alpha".into(), &JsValue::FALSE)?;
    js_sys::Reflect::set(&options, &"depth".into(), &JsValue::TRUE)?;
    js_sys::Reflect::set(&options, &"stencil".into(), &JsValue::FALSE)?;
    let context = canvas
        .get_context_with_context_options("webgl2", &options)?
        .ok_or_else(|| JsValue::from_str("WebGL2 is not available in this browser"))?;
    let gl = context.dyn_into::<WebGl2RenderingContext>()?;
    let renderer = Renderer::new(gl)?;

    let world = scene::build_world();
    let sky = renderer.upload(&geom::build_sky(190.0))?;
    let ground = renderer.upload(&world.ground)?;
    let props = renderer.upload(&world.props)?;
    let station_glass = renderer.upload(&world.station_glass)?;
    let mut clouds = Vec::with_capacity(7);
    for i in 0..7 {
        clouds.push(renderer.upload(&crate::scene::cumulus_mesh(i))?);
    }
    let wheel = renderer.upload(&world.wheel)?;
    let puff = renderer.upload(&world.puff)?;
    let mut lamp_builder = MeshBuilder::new();
    lamp_builder.add_smooth_ellipsoid(Vec3::ZERO, Vec3::ONE, [1.0, 1.0, 1.0]);
    let lamp = renderer.upload(&lamp_builder.finish())?;
    let crowd = renderer.upload(&people::standing_mesh())?;
    let parts = people::figure_parts();
    let fig_head = renderer.upload(&parts.head)?;
    let fig_neck = renderer.upload(&parts.neck)?;
    let fig_torso = renderer.upload(&parts.torso)?;
    let fig_bodice = renderer.upload(&parts.bodice)?;
    let fig_arm = renderer.upload(&parts.arm)?;
    let fig_hand = renderer.upload(&parts.hand)?;
    let fig_leg = renderer.upload(&parts.leg)?;
    let fig_skirt = renderer.upload(&parts.skirt)?;
    let fig_bustle = renderer.upload(&parts.bustle)?;
    let fig_shoe = renderer.upload(&parts.shoe)?;
    let fig_bag = renderer.upload(&parts.bag)?;
    let fig_hats = [
        renderer.upload(&parts.hats[0])?,
        renderer.upload(&parts.hats[1])?,
        renderer.upload(&parts.hats[2])?,
        renderer.upload(&parts.hats[3])?,
    ];
    let mut trains = Vec::with_capacity(world.trains.len());
    for asset in &world.trains {
        trains.push(upload_train(&renderer, asset)?);
    }

    let query = page_query();
    // `t=` pins a screenshot or a test. Otherwise the scene follows the clock.
    let follow_clock = query.time.is_none() && !query.freeze;
    let initial = query.time.unwrap_or_else(wall_clock_time);
    let fine_pointer = window
        .match_media("(pointer: fine)")
        .ok()
        .flatten()
        .map(|list| list.matches())
        .unwrap_or(false);
    let reduced_motion = window
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .map(|list| list.matches())
        .unwrap_or(false);
    let input = Rc::new(RefCell::new(Input {
        dragging: false,
        last_x: 0.0,
        last_y: 0.0,
        pointers: Vec::new(),
        pinch_span: 0.0,
        yaw: query.yaw.unwrap_or(0.18),
        pitch: query.pitch.unwrap_or(0.30),
        distance: query.distance.unwrap_or(34.0),
        auto_yaw: if reduced_motion { 0.0 } else { initial * 0.045 },
        reduced_motion,
        down_ms: 0.0,
        down_x: 0.0,
        down_y: 0.0,
        moved: false,
        tap: None,
        hover: None,
        aimed: false,
        cancel_glide: false,
        target: query.target.unwrap_or(Vec3::new(-2.4, 2.2, -2.6)),
    }));
    bind_pointer(&canvas, &input)?;
    bind_ios_gestures()?;
    let html: &HtmlElement = canvas.unchecked_ref();
    html.style().set_property("cursor", "grab")?;
    let nameboard = nameboard_mesh(&renderer)?;
    let name_tex = renderer.upload_canvas_texture(&bake_nameboard()?)?;
    let entrance = sign_mesh(&renderer, &[scene::entrance_board()])?;
    let entrance_tex = renderer.upload_canvas_texture(&bake_entrance()?)?;
    let hall = scene::hall_signs();
    let hall_signs = [
        (
            sign_mesh(&renderer, &[hall[0].clone()])?,
            renderer.upload_canvas_texture(&bake_hall_sign("BOOKING OFFICE", 1024, 186)?)?,
        ),
        (
            sign_mesh(&renderer, &[hall[1].clone()])?,
            renderer.upload_canvas_texture(&bake_hall_sign("TO THE TRAINS", 1024, 124)?)?,
        ),
    ];
    let clock_dial = clock_dial_mesh(&renderer)?;
    let clock_tex = renderer.upload_canvas_texture(&bake_clock_dial()?)?;
    let clock_hour = renderer.upload(&clock_hand(0.11, 0.022, 0.006, [0.05, 0.05, 0.06]))?;
    let clock_minute = renderer.upload(&clock_hand(0.16, 0.014, 0.005, [0.05, 0.05, 0.06]))?;
    let clock_second = renderer.upload(&clock_hand(0.175, 0.006, 0.004, [0.72, 0.10, 0.08]))?;
    let ring = renderer.upload(&hint_ring())?;

    // Integrate from the start of this cycle so smoke, freight, and signals
    // already match the clock on the first frame.
    let mut traffic = Traffic::new();
    traffic.advance_to(initial);

    let app = App {
        canvas,
        renderer,
        sky,
        ground,
        props,
        station_glass,
        clouds,
        wheel,
        puff,
        lamp,
        crowd,
        fig_head,
        fig_neck,
        fig_torso,
        fig_bodice,
        fig_arm,
        fig_hand,
        fig_leg,
        fig_skirt,
        fig_bustle,
        fig_shoe,
        fig_bag,
        fig_hats,
        nameboard,
        name_tex,
        entrance,
        entrance_tex,
        hall_signs,
        clock_dial,
        clock_tex,
        clock_hour,
        clock_minute,
        clock_second,
        trains,
        traffic,
        input,
        elapsed: initial,
        unix_seconds: if follow_clock {
            wall_clock_unix()
        } else {
            initial as f64
        },
        freeze: query.freeze,
        light_dir: Vec3::new(-0.48, 0.74, 0.42).normalize(),
        ready: false,
        follow_clock,
        glide: None,
        idle: 0.0,
        fine_pointer,
        ring,
    };
    start_loop(app);
    Ok(())
}

fn upload_train(renderer: &Renderer, asset: &TrainAsset) -> Result<Train, JsValue> {
    assert!(
        (asset.chimney.x - 1.15).abs() < 1e-3 && (asset.chimney.y - 1.72).abs() < 1e-3,
        "locomotive chimney should stay on the smokebox"
    );
    if let Some(last) = asset.wagons.last() {
        assert!(
            last.brake,
            "the brake van is the last wagon in the catalogue"
        );
    }
    let mut wagons = Vec::with_capacity(asset.wagons.len());
    for wagon in &asset.wagons {
        wagons.push(WagonDraw {
            mesh: renderer.upload(&wagon.mesh)?,
            wheels: wagon.wheels.clone(),
        });
    }
    Ok(Train {
        mesh: renderer.upload(&asset.mesh)?,
        wheels: asset.wheels.clone(),
        wagons,
        track_z: asset.track_z,
        direction: asset.direction,
        road: asset.road,
        service: asset.service,
        nose: asset.nose,
        tail: asset.tail,
    })
}

fn start_loop(mut app: App) {
    let f = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let g = f.clone();
    let mut last = -1.0;
    *g.borrow_mut() = Some(Closure::wrap(Box::new(move |time: f64| {
        let dt = if last < 0.0 {
            0.0
        } else {
            ((time - last) / 1000.0).clamp(0.0, 0.05) as f32
        };
        last = time;
        app.frame(dt);
        let _ = web_sys::window()
            .unwrap()
            .request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref());
    }) as Box<dyn FnMut(f64)>));
    let _ = web_sys::window()
        .unwrap()
        .request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref());
}

impl App {
    fn frame(&mut self, dt: f32) {
        if !self.freeze {
            if self.follow_clock {
                // Background tabs skip frames. Taking the clock, rather than
                // the clamped frame delta, puts the scene back where a page
                // that stayed open would be, including across the cycle wrap.
                self.unix_seconds = wall_clock_unix();
                self.elapsed = cycle_offset(self.unix_seconds);
            } else {
                self.elapsed += dt;
                self.unix_seconds += dt as f64;
            }
            let paused = {
                let input = self.input.borrow();
                input.dragging || input.pinch_span > 0.0 || input.reduced_motion
            };
            let aimed = self.input.borrow().aimed;
            if !paused && !aimed {
                self.input.borrow_mut().auto_yaw += dt * 0.045;
            }
        }
        self.idle += dt;
        let (cancel, tap) = {
            let mut input = self.input.borrow_mut();
            let cancel = input.cancel_glide;
            input.cancel_glide = false;
            let tap = input.tap.take();
            (cancel, tap)
        };
        if cancel {
            self.glide = None;
        }
        if let Some((x, y)) = tap {
            self.begin_visit(x, y);
            self.idle = 0.0;
        }
        if let Some(mut glide) = self.glide.take() {
            let step = if self.input.borrow().reduced_motion {
                1.0
            } else {
                dt / 1.2
            };
            glide.t = (glide.t + step).min(1.0);
            let s = glide.t * glide.t * (3.0 - 2.0 * glide.t);
            let mut dyaw = glide.to_yaw - glide.from_yaw;
            let tau = std::f32::consts::TAU;
            while dyaw > tau * 0.5 {
                dyaw -= tau;
            }
            while dyaw < -tau * 0.5 {
                dyaw += tau;
            }
            {
                let mut input = self.input.borrow_mut();
                input.target = glide.from_target.lerp(glide.to_target, s);
                input.yaw = glide.from_yaw + dyaw * s;
                input.pitch = glide.from_pitch + (glide.to_pitch - glide.from_pitch) * s;
                input.distance = glide.from_dist + (glide.to_dist - glide.from_dist) * s;
            }
            if glide.t < 1.0 {
                self.glide = Some(glide);
            }
        }
        self.traffic.advance_to(self.elapsed);

        let (width, height) = framebuffer_size(&self.canvas);
        if self.canvas.width() != width as u32 || self.canvas.height() != height as u32 {
            self.canvas.set_width(width as u32);
            self.canvas.set_height(height as u32);
        }

        let (eye, view_proj) = {
            let input = self.input.borrow();
            let _ = self
                .canvas
                .set_attribute("data-distance", &format!("{:.3}", input.distance));
            let _ = self
                .canvas
                .set_attribute("data-time", &format!("{:.4}", self.traffic.time()));
            let _ = self.canvas.set_attribute(
                "data-trains",
                &format!(
                    "{:.3},{:.3},{:.3},{:.3}",
                    self.traffic.origin(0, Service::Passenger),
                    self.traffic.origin(1, Service::Passenger),
                    self.traffic.origin(0, Service::Freight),
                    self.traffic.origin(1, Service::Freight),
                ),
            );
            let _ = self
                .canvas
                .set_attribute("data-cycle", &format!("{:.0}", SIM_CYCLE));
            camera(
                input.yaw + input.auto_yaw,
                input.pitch,
                input.distance,
                input.target,
                width,
                height,
            )
        };
        let light_vp = light_matrix(self.light_dir);
        let uniforms = FrameUniforms {
            view_proj,
            light_vp,
            light_dir: self.light_dir,
            camera: eye,
            fog: FOG_COLOR,
            cirrus_time: cirrus_time(self.unix_seconds),
            wind: if self.input.borrow().reduced_motion {
                0.0
            } else {
                1.0
            },
        };

        if self.fine_pointer {
            let hover = {
                let mut input = self.input.borrow_mut();
                input.hover.take()
            };
            let dragging = self.input.borrow().dragging;
            let cursor = if let Some((x, y)) = hover {
                let (eye, dir) = pointer_ray(
                    &self.input.borrow(),
                    self.canvas.client_width().max(1),
                    self.canvas.client_height().max(1),
                    x,
                    y,
                );
                if visit_hit(eye, dir).is_some() {
                    "pointer"
                } else {
                    "grab"
                }
            } else if dragging {
                "grabbing"
            } else {
                "grab"
            };
            let html: &HtmlElement = self.canvas.unchecked_ref();
            let _ = html.style().set_property("cursor", cursor);
        }

        self.renderer.begin_shadow();
        self.draw_items(true, &uniforms);
        self.renderer.begin_color(width, height, &uniforms);
        self.draw_items(false, &uniforms);

        if !self.ready {
            self.ready = true;
            let element: &Element = self.canvas.unchecked_ref();
            let _ = element.set_attribute("data-ready", "1");
            if let Some(loading) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("loading"))
            {
                let _ = loading.set_attribute("hidden", "");
            }
        }
    }

    fn draw_items(&self, shadow: bool, uniforms: &FrameUniforms) {
        let draw = |mesh: &GpuMesh, model: Mat4, mode: f32, cast: bool| {
            if shadow {
                if cast {
                    let mvp = uniforms.light_vp * model;
                    self.renderer.draw_depth(mesh, &mvp);
                }
            } else {
                self.renderer
                    .draw_color(mesh, &model, &uniforms.view_proj, mode);
            }
        };

        draw(&self.sky, Mat4::IDENTITY, MODE_SKY, false);
        draw(&self.ground, Mat4::IDENTITY, MODE_LIT, false);
        draw(&self.props, Mat4::IDENTITY, MODE_LIT, true);
        if !shadow {
            self.renderer
                .draw_textured(&self.nameboard, &self.name_tex, &uniforms.view_proj);
            self.renderer
                .draw_textured(&self.entrance, &self.entrance_tex, &uniforms.view_proj);
            for (mesh, tex) in &self.hall_signs {
                self.renderer.draw_textured(mesh, tex, &uniforms.view_proj);
            }
            self.renderer
                .draw_textured(&self.clock_dial, &self.clock_tex, &uniforms.view_proj);
            self.draw_clock_hands(false, uniforms);
        } else {
            self.draw_clock_hands(true, uniforms);
        }

        for train in &self.trains {
            let x = self.traffic.origin(train.road, train.service);
            let model = Mat4::from_translation(Vec3::new(x, 0.0, train.track_z))
                * Mat4::from_rotation_y(if train.direction > 0.0 {
                    0.0
                } else {
                    std::f32::consts::PI
                });
            draw(&train.mesh, model, MODE_LIT, true);
            let spin_wheel =
                |draw: &dyn Fn(&GpuMesh, Mat4, f32, bool), parent: Mat4, wheel: &WheelSpec| {
                    // Pose, not the cumulative odometer, so a cycle reset that
                    // puts the train back where it started does not flick the wheels.
                    let spin = -(train.direction * x) / wheel.radius;
                    let wheel_model = parent
                        * Mat4::from_translation(wheel.local)
                        * Mat4::from_rotation_z(spin)
                        * Mat4::from_scale(Vec3::splat(wheel.radius));
                    draw(&self.wheel, wheel_model, MODE_LIT, true);
                };
            for wheel in &train.wheels {
                spin_wheel(&draw, model, wheel);
            }
            if !train.wagons.is_empty() {
                let order = wagon_order(train.road, self.traffic.shown_lap(train.road));
                for (slot, &which) in order.iter().enumerate() {
                    let wagon = &train.wagons[which];
                    let placed =
                        model * Mat4::from_translation(Vec3::new(wagon_offset(slot), 0.0, 0.0));
                    draw(&wagon.mesh, placed, MODE_LIT, true);
                    for wheel in &wagon.wheels {
                        spin_wheel(&draw, placed, wheel);
                    }
                }
            }
        }

        self.draw_people(shadow, uniforms);
        if !shadow {
            self.renderer
                .draw_glazing(&self.station_glass, &uniforms.view_proj);
            self.draw_visit_hints(uniforms);
            self.draw_cumulus(uniforms);
            self.draw_smoke(uniforms);
            self.draw_signals(uniforms);
        }
    }

    fn begin_visit(&mut self, x: f32, y: f32) {
        let (width, height) = (
            self.canvas.client_width().max(1),
            self.canvas.client_height().max(1),
        );
        let (from_target, from_yaw, from_pitch, from_dist, eye, dir) = {
            let mut input = self.input.borrow_mut();
            input.yaw += input.auto_yaw;
            input.auto_yaw = 0.0;
            input.aimed = true;
            let (eye, dir) = pointer_ray(&input, width, height, x, y);
            (
                input.target,
                input.yaw,
                input.pitch,
                input.distance,
                eye,
                dir,
            )
        };
        let (target, yaw, pitch, distance) = if let Some(index) = visit_hit(eye, dir) {
            let spot = &visits()[index];
            (spot.target, spot.yaw, spot.pitch, spot.distance)
        } else {
            overview_view()
        };
        let jump = self.input.borrow().reduced_motion;
        self.glide = Some(Glide {
            from_target,
            from_yaw,
            from_pitch,
            from_dist,
            to_target: target,
            to_yaw: yaw,
            to_pitch: pitch,
            to_dist: distance,
            t: if jump { 1.0 } else { 0.0 },
        });
    }

    fn draw_visit_hints(&self, uniforms: &FrameUniforms) {
        let elapsed = self.elapsed;
        let idle = self.idle;
        let reduced = self.input.borrow().reduced_motion;
        let show = elapsed < 4.0 || (idle > 20.0 && idle < 22.4);
        if !show {
            return;
        }
        let alpha = if reduced {
            0.07
        } else {
            let phase = if elapsed < 4.0 { elapsed } else { idle - 20.0 };
            0.08 + 0.10 * (phase * 3.2).sin().max(0.0)
        };
        let here = self.input.borrow().target;
        for spot in &visits() {
            if (here - spot.target).length() < 2.8 {
                continue;
            }
            let model = Mat4::from_translation(spot.hint) * Mat4::from_scale(Vec3::new(2.4, 1.0, 2.4));
            self.renderer.draw_emissive(
                &self.ring,
                &model,
                &uniforms.view_proj,
                [1.0, 0.94, 0.80],
                alpha,
            );
        }
    }

    fn draw_clock_hands(&self, shadow: bool, uniforms: &FrameUniforms) {
        let now = js_sys::Date::new_0();
        let secs = now.get_seconds() as f32 + now.get_milliseconds() as f32 / 1000.0;
        let mins = now.get_minutes() as f32 + secs / 60.0;
        let hours = (now.get_hours() as f32) % 12.0 + mins / 60.0;
        let tau = std::f32::consts::TAU;
        let angles = [hours / 12.0 * tau, mins / 60.0 * tau, secs / 60.0 * tau];
        let meshes = [&self.clock_hour, &self.clock_minute, &self.clock_second];
        let gaps = [0.010_f32, 0.018, 0.026];
        let clocks = station_clocks();
        if !shadow {
            let _ = self.canvas.set_attribute(
                "data-clock",
                &format!(
                    "{:02}:{:02}:{:06.3}",
                    now.get_hours() as i32,
                    now.get_minutes() as i32,
                    secs
                ),
            );
        }
        for clock in &clocks {
            for sign in [-1.0_f32, 1.0] {
                // +X face is seen looking toward −X, so clockwise is −rotation about X.
                let sense = if sign > 0.0 { -1.0 } else { 1.0 };
                for i in 0..3 {
                    let pivot = clock.center + Vec3::X * sign * (clock.face + gaps[i]);
                    let model =
                        Mat4::from_translation(pivot) * Mat4::from_rotation_x(sense * angles[i]);
                    if shadow {
                        let mvp = uniforms.light_vp * model;
                        self.renderer.draw_depth(meshes[i], &mvp);
                    } else {
                        self.renderer
                            .draw_color(meshes[i], &model, &uniforms.view_proj, 0.0);
                    }
                }
            }
        }
    }

    fn draw_people(&self, shadow: bool, uniforms: &FrameUniforms) {
        if shadow {
            self.renderer.draw_depth(&self.crowd, &uniforms.light_vp);
        } else {
            self.renderer
                .draw_crowd(&self.crowd, &uniforms.view_proj, self.elapsed);
        }
        let joints = people::joints();
        for index in 0..people::WALKER_COUNT {
            let pose = people::walker_pose(index, self.elapsed);
            let body = Mat4::from_translation(pose.feet + Vec3::Y * pose.bob)
                * Mat4::from_rotation_y(pose.yaw)
                * Mat4::from_scale(Vec3::splat(pose.scale));
            let draw = |mesh: &GpuMesh, model: Mat4, tint: [f32; 3]| {
                if shadow {
                    let mvp = uniforms.light_vp * model;
                    self.renderer.draw_depth(mesh, &mvp);
                } else {
                    self.renderer
                        .draw_tinted(mesh, &model, &uniforms.view_proj, tint);
                }
            };
            draw(
                &self.fig_head,
                body * Mat4::from_translation(joints.head) * Mat4::from_rotation_y(pose.head_yaw),
                pose.skin,
            );
            if pose.skirt {
                draw(
                    &self.fig_neck,
                    body * Mat4::from_translation(Vec3::new(0.0, joints.shoulder_l.y, 0.0)),
                    pose.skin,
                );
                draw(
                    &self.fig_bodice,
                    body * Mat4::from_translation(joints.hip),
                    pose.coat,
                );
                draw(
                    &self.fig_skirt,
                    body * Mat4::from_translation(joints.hip),
                    pose.skirt_color,
                );
                draw(
                    &self.fig_bustle,
                    body * Mat4::from_translation(joints.hip),
                    pose.skirt_color,
                );
            } else {
                draw(
                    &self.fig_torso,
                    body * Mat4::from_translation(joints.hip),
                    pose.coat,
                );
            }
            for (shoulder, angle, bag) in [
                (joints.shoulder_l, pose.arm_l, pose.bag),
                (joints.shoulder_r, pose.arm_r, false),
            ] {
                let arm = body * Mat4::from_translation(shoulder) * Mat4::from_rotation_x(angle);
                draw(&self.fig_arm, arm, pose.coat);
                let hand = arm * Mat4::from_translation(Vec3::new(0.0, -joints.arm_len, 0.0));
                draw(&self.fig_hand, hand, pose.skin);
                if bag {
                    draw(
                        &self.fig_bag,
                        hand * Mat4::from_translation(Vec3::new(0.0, -0.03, 0.02)),
                        [0.28, 0.16, 0.12],
                    );
                }
            }
            if !pose.skirt {
                for (hip, angle) in [(joints.hip_l, pose.leg_l), (joints.hip_r, pose.leg_r)] {
                    let leg = body * Mat4::from_translation(hip) * Mat4::from_rotation_x(angle);
                    draw(&self.fig_leg, leg, pose.trouser);
                    draw(
                        &self.fig_shoe,
                        leg * Mat4::from_translation(Vec3::new(0.0, -joints.leg_len, 0.0)),
                        pose.shoe,
                    );
                }
            }
            if pose.hat > 0 {
                draw(
                    &self.fig_hats[(pose.hat - 1) as usize],
                    body * Mat4::from_translation(joints.hat)
                        * Mat4::from_rotation_y(pose.head_yaw),
                    pose.hat_color,
                );
            }
        }
    }

    fn draw_cumulus(&self, uniforms: &FrameUniforms) {
        let camera = uniforms.camera;
        let mut order: Vec<(f32, i32)> = (0..self.clouds.len() as i32)
            .map(|i| {
                let pos = cloud_model(i, self.unix_seconds).transform_point3(Vec3::ZERO);
                (pos.distance_squared(camera), i)
            })
            .collect();
        order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, i) in order {
            let model = cloud_model(i, self.unix_seconds);
            let pos = model.transform_point3(Vec3::ZERO);
            if pos.distance(camera) < 8.0 {
                continue;
            }
            self.renderer
                .draw_cumulus(&self.clouds[i as usize], &model, &uniforms.view_proj);
        }
    }

    fn draw_smoke(&self, uniforms: &FrameUniforms) {
        let mut puffs: Vec<SmokePuff> = self.traffic.smoke_puffs();
        let camera = uniforms.camera;
        // Farther puffs first, so the plume composites back to front.
        puffs.sort_by(|a, b| {
            let da = (a.position - camera).length_squared();
            let db = (b.position - camera).length_squared();
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        });
        for puff in puffs {
            let (scale, mut alpha) = puff_appearance(puff.age, puff.life, puff.vigor);
            alpha *= smoke_clearance(puff.position, scale);
            if alpha < 0.03 {
                continue;
            }
            let wobble = (puff.position.x * 1.7 + puff.position.z * 0.9).sin();
            let spin = puff.position.x * 0.7 + puff.position.y * 1.3 + puff.position.z * 0.4;
            let model = Mat4::from_translation(puff.position)
                * Mat4::from_rotation_y(spin)
                * Mat4::from_scale(Vec3::new(
                    scale * (1.08 + wobble * 0.06),
                    scale * (0.92 + wobble.abs() * 0.05),
                    scale * (1.0 - wobble * 0.05),
                ));
            self.renderer
                .draw_transparent(&self.puff, &model, &uniforms.view_proj, alpha);
        }
    }

    fn draw_signals(&self, uniforms: &FrameUniforms) {
        for signal in block_signals() {
            let danger = self.trains.iter().any(|train| {
                if (train.track_z - signal.track_z).abs() > 0.2 {
                    return false;
                }
                let x = self.traffic.origin(train.road, train.service);
                let front = x + train.direction * train.nose;
                let rear = x - train.direction * train.tail;
                block_occupied(
                    front,
                    rear,
                    signal.signal_x,
                    signal.clear_x,
                    signal.direction,
                )
            });
            let color = if danger {
                [1.0, 0.07, 0.04]
            } else {
                [0.12, 1.0, 0.28]
            };
            let core = Mat4::from_translation(signal.lamp) * Mat4::from_scale(Vec3::splat(0.16));
            self.renderer
                .draw_emissive(&self.lamp, &core, &uniforms.view_proj, color, 1.0);
            let glow = Mat4::from_translation(signal.lamp) * Mat4::from_scale(Vec3::splat(0.30));
            self.renderer
                .draw_emissive(&self.lamp, &glow, &uniforms.view_proj, color, 0.28);
        }
        let hall = scene::booking_lamp();
        let warm = [1.0, 0.78, 0.42];
        let bulb = Mat4::from_translation(hall) * Mat4::from_scale(Vec3::splat(0.10));
        self.renderer
            .draw_emissive(&self.lamp, &bulb, &uniforms.view_proj, warm, 1.0);
        let glow = Mat4::from_translation(hall) * Mat4::from_scale(Vec3::splat(0.28));
        self.renderer
            .draw_emissive(&self.lamp, &glow, &uniforms.view_proj, warm, 0.35);
    }
}

fn pointer_ray(input: &Input, width: i32, height: i32, x: f32, y: f32) -> (Vec3, Vec3) {
    let (eye, view_proj) = camera(
        input.yaw + input.auto_yaw,
        input.pitch,
        input.distance,
        input.target,
        width,
        height,
    );
    let inv = view_proj.inverse();
    let nx = (x / width as f32) * 2.0 - 1.0;
    let ny = 1.0 - (y / height as f32) * 2.0;
    let clip = inv * Vec4::new(nx, ny, 1.0, 1.0);
    let far = clip.truncate() / clip.w.max(1e-6);
    (eye, (far - eye).normalize_or_zero())
}

fn camera(
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    width: i32,
    height: i32,
) -> (Vec3, Mat4) {
    let horizontal = distance * pitch.cos();
    let eye = Vec3::new(
        target.x + horizontal * yaw.sin(),
        target.y + distance * pitch.sin(),
        target.z + horizontal * yaw.cos(),
    );
    let aspect = width as f32 / height.max(1) as f32;
    // Near 0.5 and far 340 keep the depth range tight enough for a phone's
    // depth buffer. The sky dome is 190 across, and the orbit stays outside 0.5.
    let projection = Mat4::perspective_rh(48_f32.to_radians(), aspect, 0.5, 340.0);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    (eye, projection * view)
}

fn light_matrix(light_dir: Vec3) -> Mat4 {
    let eye = light_dir * 100.0;
    let view = Mat4::look_at_rh(eye, Vec3::new(0.0, 2.0, 0.0), Vec3::Y);
    let projection = Mat4::orthographic_rh(-72.0, 72.0, -72.0, 72.0, 10.0, 190.0);
    projection * view
}

fn cloud_model(index: i32, unix_seconds: f64) -> Mat4 {
    let span = 220.0_f64;
    let speed = 1.5 + (index % 3) as f64 * 0.45;
    // Reduce in f64 by this cloud's own lap before narrowing to f32.
    let period = span / speed;
    let phase = unix_seconds.rem_euclid(period);
    let along = phase * speed;
    let stagger = (index as f64 * 47.0).rem_euclid(span);
    let x = ((stagger + along).rem_euclid(span) - span * 0.5) as f32;
    let y = 28.0 + (index % 4) as f32 * 3.2;
    let z = -55.0 + index as f32 * 16.0;
    let scale = Vec3::new(
        3.8 + (index % 3) as f32 * 0.85,
        3.05 + (index % 4) as f32 * 0.32,
        3.15 + ((index * 2) % 5) as f32 * 0.4,
    );
    Mat4::from_translation(Vec3::new(x, y, z))
        * Mat4::from_rotation_y(index as f32 * 0.85)
        * Mat4::from_scale(scale)
}

fn cirrus_time(unix_seconds: f64) -> f32 {
    // A million seconds still has fine precision in f32, and it is not the
    // 360 s train cycle, so the high cloud does not jump or crawl.
    unix_seconds.rem_euclid(1_000_000.0) as f32
}

#[cfg(test)]
mod tests {
    use super::cloud_model;
    use glam::Vec3;

    #[test]
    fn clouds_keep_moving_through_the_cycle_boundary() {
        let early = cloud_model(1, 1_700_000_000.0);
        let later = cloud_model(1, 1_700_000_000.0 + 360.0);
        let dx = (early.transform_point3(Vec3::ZERO) - later.transform_point3(Vec3::ZERO))
            .x
            .abs();
        assert!(
            dx > 1.0,
            "a cloud should not repeat just because the train cycle folded, dx {dx}"
        );
    }
}

fn framebuffer_size(canvas: &HtmlCanvasElement) -> (i32, i32) {
    let window = web_sys::window().unwrap();
    let dpr = window.device_pixel_ratio().clamp(1.0, 1.75);
    let element: &Element = canvas.unchecked_ref();
    let mut width = element.client_width();
    let mut height = element.client_height();
    if width < 2 || height < 2 {
        width = window
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(1280.0) as i32;
        height = window
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(720.0) as i32;
    }
    (
        ((width as f64) * dpr).round().max(1.0) as i32,
        ((height as f64) * dpr).round().max(1.0) as i32,
    )
}

fn bind_pointer(canvas: &HtmlCanvasElement, input: &Rc<RefCell<Input>>) -> Result<(), JsValue> {
    let target: &EventTarget = canvas.unchecked_ref();

    let input_down = input.clone();
    let canvas_down = canvas.clone();
    let down = Closure::<dyn FnMut(PointerEvent)>::wrap(Box::new(move |event: PointerEvent| {
        if event.button() != 0 {
            return;
        }
        let mut input = input_down.borrow_mut();
        let id = event.pointer_id();
        let x = event.client_x() as f32;
        let y = event.client_y() as f32;
        if !input.pointers.iter().any(|pointer| pointer.0 == id) {
            input.pointers.push((id, x, y));
        }
        input.down_ms = event.time_stamp();
        input.down_x = x;
        input.down_y = y;
        input.moved = false;
        input.cancel_glide = true;
        if input.pointers.len() >= 2 {
            input.dragging = false;
            input.pinch_span = pointer_span(&input.pointers);
            input.moved = true;
        } else {
            input.dragging = true;
            input.last_x = x;
            input.last_y = y;
            input.pinch_span = 0.0;
        }
        let element: &Element = canvas_down.unchecked_ref();
        let _ = element.set_pointer_capture(id);
        event.prevent_default();
        let html: &HtmlElement = canvas_down.unchecked_ref();
        let _ = html.style().set_property("cursor", "grabbing");
    }));
    target.add_event_listener_with_callback("pointerdown", down.as_ref().unchecked_ref())?;
    down.forget();

    let input_move = input.clone();
    let move_event =
        Closure::<dyn FnMut(PointerEvent)>::wrap(Box::new(move |event: PointerEvent| {
            let mut input = input_move.borrow_mut();
            let id = event.pointer_id();
            let x = event.client_x() as f32;
            let y = event.client_y() as f32;
            if let Some(pointer) = input.pointers.iter_mut().find(|pointer| pointer.0 == id) {
                pointer.1 = x;
                pointer.2 = y;
            } else if !input.dragging {
                input.hover = Some((x, y));
                return;
            }
            if input.pointers.len() >= 2 {
                let span = pointer_span(&input.pointers);
                if input.pinch_span > 8.0 && span > 8.0 {
                    input.distance =
                        (input.distance * (input.pinch_span / span)).clamp(ZOOM_MIN, ZOOM_MAX);
                }
                input.pinch_span = span;
                input.dragging = false;
                event.prevent_default();
                return;
            }
            if !input.dragging {
                input.hover = Some((x, y));
                return;
            }
            let travel = (x - input.down_x).hypot(y - input.down_y);
            if travel > 8.0 {
                input.moved = true;
                input.aimed = true;
            }
            if input.moved {
                let dx = x - input.last_x;
                let dy = y - input.last_y;
                input.yaw -= dx * 0.005;
                input.pitch = (input.pitch + dy * 0.0035).clamp(0.18, 0.95);
            }
            input.last_x = x;
            input.last_y = y;
            event.prevent_default();
        }));
    target.add_event_listener_with_callback("pointermove", move_event.as_ref().unchecked_ref())?;
    move_event.forget();

    let input_up = input.clone();
    let canvas_up = canvas.clone();
    let up = Closure::<dyn FnMut(PointerEvent)>::wrap(Box::new(move |event: PointerEvent| {
        let mut input = input_up.borrow_mut();
        let id = event.pointer_id();
        input.pointers.retain(|pointer| pointer.0 != id);
        if input.pointers.len() >= 2 {
            input.pinch_span = pointer_span(&input.pointers);
            input.dragging = false;
        } else if let Some(&(_, x, y)) = input.pointers.first() {
            input.dragging = true;
            input.last_x = x;
            input.last_y = y;
            input.pinch_span = 0.0;
        } else {
            input.dragging = false;
            input.pinch_span = 0.0;
            let x = event.client_x() as f32;
            let y = event.client_y() as f32;
            let travel = (x - input.down_x).hypot(y - input.down_y);
            let dt = event.time_stamp() - input.down_ms;
            if !input.moved && travel < 8.0 && dt < 250.0 && dt >= 0.0 {
                input.tap = Some((x, y));
            }
            let html: &HtmlElement = canvas_up.unchecked_ref();
            let _ = html.style().set_property("cursor", "grab");
        }
    }));
    target.add_event_listener_with_callback("pointerup", up.as_ref().unchecked_ref())?;
    target.add_event_listener_with_callback("pointercancel", up.as_ref().unchecked_ref())?;
    up.forget();

    let input_wheel = input.clone();
    let wheel = Closure::<dyn FnMut(WheelEvent)>::wrap(Box::new(move |event: WheelEvent| {
        let mut input = input_wheel.borrow_mut();
        let mut dy = event.delta_y() as f32;
        // Trackpad pinch arrives as a wheel event with ctrlKey and a small delta.
        if event.ctrl_key() {
            dy *= 16.0;
        }
        let factor = (1.0 + dy * 0.0015).clamp(0.82, 1.22);
        input.distance = (input.distance * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        event.prevent_default();
    }));
    let passive = AddEventListenerOptions::new();
    passive.set_passive(false);
    target.add_event_listener_with_callback_and_add_event_listener_options(
        "wheel",
        wheel.as_ref().unchecked_ref(),
        &passive,
    )?;
    wheel.forget();

    let input_keys = input.clone();
    let keys = Closure::<dyn FnMut(KeyboardEvent)>::wrap(Box::new(move |event: KeyboardEvent| {
        let mut input = input_keys.borrow_mut();
        match event.key().as_str() {
            "ArrowLeft" => input.yaw -= 0.08,
            "ArrowRight" => input.yaw += 0.08,
            "ArrowUp" => input.pitch = (input.pitch - 0.04).clamp(0.18, 0.95),
            "ArrowDown" => input.pitch = (input.pitch + 0.04).clamp(0.18, 0.95),
            "-" | "_" => input.distance = (input.distance + 1.5).min(ZOOM_MAX),
            "+" | "=" => input.distance = (input.distance - 1.5).max(ZOOM_MIN),
            _ => return,
        }
        event.prevent_default();
    }));
    let window = web_sys::window().unwrap();
    let window_target: &EventTarget = window.unchecked_ref();
    window_target.add_event_listener_with_callback("keydown", keys.as_ref().unchecked_ref())?;
    keys.forget();
    Ok(())
}

fn pointer_span(pointers: &[(i32, f32, f32)]) -> f32 {
    if pointers.len() < 2 {
        return 0.0;
    }
    let dx = pointers[1].1 - pointers[0].1;
    let dy = pointers[1].2 - pointers[0].2;
    dx.hypot(dy)
}

fn bind_ios_gestures() -> Result<(), JsValue> {
    let window = web_sys::window().unwrap();
    let target: &EventTarget = window.unchecked_ref();
    let prevent = Closure::<dyn FnMut(Event)>::wrap(Box::new(|event: Event| {
        event.prevent_default();
    }));
    let opts = AddEventListenerOptions::new();
    opts.set_passive(false);
    opts.set_capture(true);
    target.add_event_listener_with_callback_and_add_event_listener_options(
        "gesturestart",
        prevent.as_ref().unchecked_ref(),
        &opts,
    )?;
    target.add_event_listener_with_callback_and_add_event_listener_options(
        "gesturechange",
        prevent.as_ref().unchecked_ref(),
        &opts,
    )?;
    prevent.forget();
    Ok(())
}

const SIGN_GREEN: &str = "#1F5E3A";
const SIGN_CREAM: &str = "#F7F6F2";
const SIGN_FONT: &str = "\"Gill Sans\", \"Gill Sans MT\", Calibri, \"Helvetica Neue\", Arial, sans-serif";

fn new_canvas(width: u32, height: u32) -> Result<(HtmlCanvasElement, CanvasRenderingContext2d), JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    canvas.set_width(width);
    canvas.set_height(height);
    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("no 2d context"))?
        .dyn_into()?;
    Ok((canvas, ctx))
}

/// Grotesque capitals, cream on Southern green. A stroke under the fill keeps
/// the strokes fat enough that the mip chain does not break them into moiré.
fn paint_capitals(ctx: &CanvasRenderingContext2d, text: &str, x: f64, y: f64, font_px: i32) -> Result<(), JsValue> {
    ctx.set_font(&format!("bold {font_px}px {SIGN_FONT}"));
    ctx.set_fill_style_str(SIGN_CREAM);
    ctx.set_stroke_style_str(SIGN_CREAM);
    ctx.set_line_width(font_px as f64 * 0.045);
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    ctx.stroke_text(text, x, y)?;
    ctx.fill_text(text, x, y)?;
    Ok(())
}

fn bake_entrance() -> Result<HtmlCanvasElement, JsValue> {
    let board = scene::entrance_board();
    let width = 2048u32;
    let height = ((width as f32) * board.height / board.width).round() as u32;
    let (canvas, ctx) = new_canvas(width, height)?;
    let w = width as f64;
    let h = height as f64;
    ctx.set_fill_style_str(SIGN_GREEN);
    ctx.fill_rect(0.0, 0.0, w, h);
    let _ = js_sys::Reflect::set(
        ctx.as_ref(),
        &JsValue::from_str("letterSpacing"),
        &JsValue::from_str("0.08em"),
    );
    paint_capitals(&ctx, "BARNES STATION", w * 0.5, h * 0.38, (h * 0.34) as i32)?;
    let _ = js_sys::Reflect::set(
        ctx.as_ref(),
        &JsValue::from_str("letterSpacing"),
        &JsValue::from_str("0.16em"),
    );
    paint_capitals(
        &ctx,
        "SOUTHERN RAILWAY",
        w * 0.5,
        h * 0.74,
        (h * 0.16) as i32,
    )?;
    Ok(canvas)
}

fn bake_hall_sign(text: &str, width: u32, height: u32) -> Result<HtmlCanvasElement, JsValue> {
    let (canvas, ctx) = new_canvas(width, height)?;
    let w = width as f64;
    let h = height as f64;
    ctx.set_fill_style_str(SIGN_GREEN);
    ctx.fill_rect(0.0, 0.0, w, h);
    let _ = js_sys::Reflect::set(
        ctx.as_ref(),
        &JsValue::from_str("letterSpacing"),
        &JsValue::from_str("0.10em"),
    );
    paint_capitals(&ctx, text, w * 0.5, h * 0.52, (h * 0.46) as i32)?;
    Ok(canvas)
}

fn bake_clock_dial() -> Result<HtmlCanvasElement, JsValue> {
    let (canvas, ctx) = new_canvas(1024, 1024)?;
    let c = 512.0;
    ctx.set_fill_style_str("#f3efe4");
    ctx.begin_path();
    ctx.arc(c, c, 500.0, 0.0, std::f64::consts::TAU)?;
    ctx.fill();
    ctx.set_stroke_style_str("#141414");
    ctx.set_line_width(18.0);
    ctx.stroke();
    let numerals = [
        "XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI",
    ];
    ctx.set_fill_style_str("#141414");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    ctx.set_font("bold 72px \"Times New Roman\", Georgia, serif");
    for i in 0..60 {
        let theta = i as f64 / 60.0 * std::f64::consts::TAU;
        let outer = 468.0;
        let inner = if i % 5 == 0 { 400.0 } else { 438.0 };
        ctx.set_line_width(if i % 5 == 0 { 10.0 } else { 4.0 });
        ctx.begin_path();
        ctx.move_to(c + theta.sin() * inner, c - theta.cos() * inner);
        ctx.line_to(c + theta.sin() * outer, c - theta.cos() * outer);
        ctx.stroke();
    }
    for (i, numeral) in numerals.iter().enumerate() {
        let theta = i as f64 / 12.0 * std::f64::consts::TAU;
        ctx.fill_text(numeral, c + theta.sin() * 330.0, c - theta.cos() * 330.0)?;
    }
    ctx.begin_path();
    ctx.arc(c, c, 16.0, 0.0, std::f64::consts::TAU)?;
    ctx.fill();
    Ok(canvas)
}

fn clock_dial_mesh(renderer: &Renderer) -> Result<GpuMesh, JsValue> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let sides = 48u32;
    for clock in station_clocks() {
    for sign in [-1.0_f32, 1.0] {
        let right = Vec3::new(0.0, 0.0, -sign);
        let normal = Vec3::X * sign;
        let center = clock.center + normal * clock.face;
        let base = (vertices.len() / 8) as u32;
        vertices.extend_from_slice(&[
            center.x, center.y, center.z, normal.x, normal.y, normal.z, 0.5, 0.5,
        ]);
        for i in 0..sides {
            let theta = i as f32 / sides as f32 * std::f32::consts::TAU;
            let dir = Vec3::Y * theta.cos() + right * theta.sin();
            let p = center + dir * clock.radius;
            let u = 0.5 + theta.sin() * 0.46;
            let v = 0.5 + theta.cos() * 0.46;
            vertices.extend_from_slice(&[p.x, p.y, p.z, normal.x, normal.y, normal.z, u, v]);
        }
        for i in 0..sides {
            let a = base + 1 + i;
            let b = base + 1 + (i + 1) % sides;
            indices.extend_from_slice(&[base, b, a]);
        }
    }
    }
    renderer.upload_uv(&vertices, &indices)
}

fn clock_hand(length: f32, width: f32, thick: f32, color: [f32; 3]) -> crate::geom::MeshData {
    let mut mesh = MeshBuilder::new();
    mesh.add_box(
        Vec3::new(0.0, length * 0.46, 0.0),
        Vec3::new(thick, length, width),
        color,
    );
    mesh.finish()
}

fn sign_mesh(renderer: &Renderer, boards: &[scene::SignBoard]) -> Result<GpuMesh, JsValue> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for board in boards {
        let normal = board.normal.normalize();
        let right = board.right.normalize();
        // Just clear of the green panel, which is 0.02 thick on this side.
        let center = board.center + normal * 0.028;
        let hw = board.width * 0.5;
        let hh = board.height * 0.5;
        let corners = [
            (center - right * hw - Vec3::Y * hh, 0.0_f32, 0.0_f32),
            (center + right * hw - Vec3::Y * hh, 1.0, 0.0),
            (center + right * hw + Vec3::Y * hh, 1.0, 1.0),
            (center - right * hw + Vec3::Y * hh, 0.0, 1.0),
        ];
        let base = (vertices.len() / 8) as u32;
        for (point, u, v) in corners {
            vertices.extend_from_slice(&[
                point.x, point.y, point.z, normal.x, normal.y, normal.z, u, v,
            ]);
        }
        // Corner 0 is the viewer's lower left. `right × up` faces 0-1-2.
        if right.cross(Vec3::Y).dot(normal) > 0.0 {
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    renderer.upload_uv(&vertices, &indices)
}

fn bake_nameboard() -> Result<HtmlCanvasElement, JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| JsValue::from_str("no document"))?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    let width = 2048u32;
    let height = ((width as f32) * NAMEBOARD_H / NAMEBOARD_W).round() as u32;
    canvas.set_width(width);
    canvas.set_height(height);
    let ctx: CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("no 2d context"))?
        .dyn_into()?;
    let w = width as f64;
    let h = height as f64;
    let border = h * 0.09;
    ctx.set_fill_style_str("#F4F1E6");
    ctx.fill_rect(0.0, 0.0, w, h);
    ctx.set_fill_style_str("#1F5E3A");
    ctx.fill_rect(border, border, w - border * 2.0, h - border * 2.0);
    let font_px = (h * 0.50).round() as i32;
    ctx.set_font(&format!(
        "bold {font_px}px \"Gill Sans\", \"Gill Sans MT\", Calibri, \"Helvetica Neue\", Arial, sans-serif"
    ));
    ctx.set_fill_style_str("#F7F6F2");
    ctx.set_text_align("center");
    ctx.set_text_baseline("middle");
    let _ = js_sys::Reflect::set(
        ctx.as_ref(),
        &JsValue::from_str("letterSpacing"),
        &JsValue::from_str("0.14em"),
    );
    ctx.fill_text("BARNES", w * 0.5, h * 0.52)?;
    Ok(canvas)
}

fn nameboard_mesh(renderer: &Renderer) -> Result<GpuMesh, JsValue> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for board in nameboard_faces() {
        let normal = Vec3::new(0.0, 0.0, board.face);
        let right = Vec3::new(board.face, 0.0, 0.0);
        let center = board.center + normal * (0.055 * 0.5 + 0.008);
        let hw = NAMEBOARD_W * 0.5;
        let hh = NAMEBOARD_H * 0.5;
        let corners = [
            (center - right * hw - Vec3::Y * hh, 0.0_f32, 0.0_f32),
            (center + right * hw - Vec3::Y * hh, 1.0, 0.0),
            (center + right * hw + Vec3::Y * hh, 1.0, 1.0),
            (center - right * hw + Vec3::Y * hh, 0.0, 1.0),
        ];
        let base = (vertices.len() / 8) as u32;
        for (point, u, v) in corners {
            vertices.extend_from_slice(&[
                point.x, point.y, point.z, normal.x, normal.y, normal.z, u, v,
            ]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    renderer.upload_uv(&vertices, &indices)
}

struct PageQuery {
    /// Set by `t=`. Absent means the wall clock drives the simulation.
    time: Option<f32>,
    freeze: bool,
    target: Option<Vec3>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    distance: Option<f32>,
}

fn wall_clock_unix() -> f64 {
    js_sys::Date::now() / 1000.0
}

fn wall_clock_time() -> f32 {
    cycle_offset(wall_clock_unix())
}

fn page_query() -> PageQuery {
    let search = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let mut query = PageQuery {
        time: None,
        freeze: false,
        target: None,
        yaw: None,
        pitch: None,
        distance: None,
    };
    let mut tx = None;
    let mut ty = None;
    let mut tz = None;
    for pair in search.trim_start_matches('?').split('&') {
        if let Some(value) = pair.strip_prefix("t=") {
            if let Ok(parsed) = value.parse::<f32>() {
                query.time = Some(parsed.max(0.0));
            }
        } else if pair == "freeze" || pair == "freeze=1" {
            query.freeze = true;
        } else if let Some(value) = pair.strip_prefix("yaw=") {
            query.yaw = value.parse().ok();
        } else if let Some(value) = pair.strip_prefix("pitch=") {
            query.pitch = value.parse::<f32>().ok().map(|p| p.clamp(0.05, 1.2));
        } else if let Some(value) = pair.strip_prefix("dist=") {
            query.distance = value.parse::<f32>().ok().map(|d| d.clamp(2.5, 80.0));
        } else if let Some(value) = pair.strip_prefix("tx=") {
            tx = value.parse().ok();
        } else if let Some(value) = pair.strip_prefix("ty=") {
            ty = value.parse().ok();
        } else if let Some(value) = pair.strip_prefix("tz=") {
            tz = value.parse().ok();
        }
    }
    if let (Some(x), Some(y), Some(z)) = (tx, ty, tz) {
        query.target = Some(Vec3::new(x, y, z));
    }
    query
}

fn report_error(err: &JsValue) {
    web_sys::console::error_1(err);
    let message = err
        .as_string()
        .unwrap_or_else(|| "The countryside demo could not start.".to_string());
    if let Some(element) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("loading"))
    {
        let node: &Node = element.unchecked_ref();
        node.set_text_content(Some(&message));
        let _ = element.remove_attribute("hidden");
    }
}
