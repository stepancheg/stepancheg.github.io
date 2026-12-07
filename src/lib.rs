//! Countryside, drawn each frame from Rust compiled to WebAssembly.
//!
//! The module owns the meshes, the train simulation, and the orbit camera.
//! `index.html` only provides the canvas and loads this module.

mod geom;
mod gpu;
mod scene;

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Vec3};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    AddEventListenerOptions, Element, EventTarget, HtmlCanvasElement, HtmlElement, KeyboardEvent,
    Node, PointerEvent, WebGl2RenderingContext, WheelEvent,
};

use crate::geom::MeshBuilder;
use crate::gpu::{FrameUniforms, GpuMesh, Renderer};
use crate::scene::{
    block_occupied, block_signals, distance_travelled, freight_lap, wagon_offset, wagon_order,
    Service, SmokePuff, Traffic, TrainAsset, WheelSpec, FOG_COLOR,
};

const MODE_LIT: f32 = 0.0;
const MODE_UNLIT: f32 = 1.0;
const MODE_SKY: f32 = 2.0;

struct Input {
    dragging: bool,
    last_x: f32,
    last_y: f32,
    yaw: f32,
    pitch: f32,
    distance: f32,
    auto_yaw: f32,
    reduced_motion: bool,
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
    cloud: GpuMesh,
    wheel: GpuMesh,
    puff: GpuMesh,
    lamp: GpuMesh,
    trains: Vec<Train>,
    traffic: Traffic,
    input: Rc<RefCell<Input>>,
    elapsed: f32,
    freeze: bool,
    light_dir: Vec3,
    ready: bool,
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
    let cloud = renderer.upload(&world.cloud)?;
    let wheel = renderer.upload(&world.wheel)?;
    let puff = renderer.upload(&world.puff)?;
    let mut lamp_builder = MeshBuilder::new();
    lamp_builder.add_smooth_ellipsoid(Vec3::ZERO, Vec3::ONE, [1.0, 1.0, 1.0]);
    let lamp = renderer.upload(&lamp_builder.finish())?;
    let mut trains = Vec::with_capacity(world.trains.len());
    for asset in &world.trains {
        trains.push(upload_train(&renderer, asset)?);
    }

    let query = page_query();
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
        yaw: query.yaw.unwrap_or(0.18),
        pitch: query.pitch.unwrap_or(0.30),
        distance: query.distance.unwrap_or(34.0),
        auto_yaw: if reduced_motion {
            0.0
        } else {
            query.time * 0.045
        },
        reduced_motion,
        target: query.target.unwrap_or(Vec3::new(-2.4, 2.2, -2.6)),
    }));
    bind_pointer(&canvas, &input)?;
    let html: &HtmlElement = canvas.unchecked_ref();
    html.style().set_property("cursor", "grab")?;

    let app = App {
        canvas,
        renderer,
        sky,
        ground,
        props,
        cloud,
        wheel,
        puff,
        lamp,
        trains,
        traffic: Traffic::new(),
        input,
        elapsed: query.time,
        freeze: query.freeze,
        light_dir: Vec3::new(-0.48, 0.74, 0.42).normalize(),
        ready: false,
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
            self.elapsed += dt;
            let paused = {
                let input = self.input.borrow();
                input.dragging || input.reduced_motion
            };
            if !paused {
                self.input.borrow_mut().auto_yaw += dt * 0.045;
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
        };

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
        for i in 0..7 {
            let model = cloud_model(i, self.elapsed);
            let pos = model.transform_point3(Vec3::ZERO);
            if pos.distance(uniforms.camera) < 10.0 {
                continue;
            }
            draw(&self.cloud, model, MODE_UNLIT, false);
        }
        draw(&self.ground, Mat4::IDENTITY, MODE_LIT, false);
        draw(&self.props, Mat4::IDENTITY, MODE_LIT, true);

        let sim_time = self.traffic.time();
        for train in &self.trains {
            let x = self.traffic.origin(train.road, train.service);
            let travelled = match train.service {
                Service::Passenger => {
                    distance_travelled(&crate::scene::train_runs()[train.road], sim_time)
                }
                Service::Freight => self.traffic.freight_travelled(train.road),
            };
            let model = Mat4::from_translation(Vec3::new(x, 0.0, train.track_z))
                * Mat4::from_rotation_y(if train.direction > 0.0 {
                    0.0
                } else {
                    std::f32::consts::PI
                });
            draw(&train.mesh, model, MODE_LIT, true);
            let spin_wheel =
                |draw: &dyn Fn(&GpuMesh, Mat4, f32, bool), parent: Mat4, wheel: &WheelSpec| {
                    let spin = -travelled / wheel.radius;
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
                let order = wagon_order(train.road, freight_lap(travelled));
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

        if !shadow {
            self.draw_smoke(uniforms);
            self.draw_signals(uniforms);
        }
    }

    fn draw_smoke(&self, uniforms: &FrameUniforms) {
        let mut puffs: Vec<SmokePuff> = self.traffic.smoke_puffs();
        puffs.sort_by(|a, b| {
            b.age
                .partial_cmp(&a.age)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for puff in puffs {
            let life = puff.life.max(0.001);
            let u = (puff.age / life).clamp(0.0, 1.0);
            let scale = 0.16 + puff.vigor * 0.06 + u * (0.22 + puff.vigor * 0.14);
            let alpha = (1.0 - u).powf(1.2) * (0.62 + puff.vigor * 0.28);
            if alpha < 0.035 {
                continue;
            }
            let model = Mat4::from_translation(puff.position)
                * Mat4::from_scale(Vec3::new(scale * 1.2, scale * 0.82, scale * 1.2));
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
    }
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
    let projection = Mat4::perspective_rh(48_f32.to_radians(), aspect, 0.25, 480.0);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    (eye, projection * view)
}

fn light_matrix(light_dir: Vec3) -> Mat4 {
    let eye = light_dir * 100.0;
    let view = Mat4::look_at_rh(eye, Vec3::new(0.0, 2.0, 0.0), Vec3::Y);
    let projection = Mat4::orthographic_rh(-72.0, 72.0, -72.0, 72.0, 10.0, 190.0);
    projection * view
}

fn cloud_model(index: i32, elapsed: f32) -> Mat4 {
    let span = 220.0;
    let speed = 1.5 + (index % 3) as f32 * 0.45;
    let x = (index as f32 * 47.0 + elapsed * speed).rem_euclid(span) - span * 0.5;
    let y = 28.0 + (index % 4) as f32 * 3.2;
    let z = -55.0 + index as f32 * 16.0;
    let scale = 3.2 + (index % 3) as f32 * 1.1;
    Mat4::from_translation(Vec3::new(x, y, z)) * Mat4::from_scale(Vec3::splat(scale))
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
        input.dragging = true;
        input.last_x = event.client_x() as f32;
        input.last_y = event.client_y() as f32;
        let element: &Element = canvas_down.unchecked_ref();
        let _ = element.set_pointer_capture(event.pointer_id());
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
            if !input.dragging {
                return;
            }
            let x = event.client_x() as f32;
            let y = event.client_y() as f32;
            let dx = x - input.last_x;
            let dy = y - input.last_y;
            input.last_x = x;
            input.last_y = y;
            input.yaw -= dx * 0.005;
            input.pitch = (input.pitch + dy * 0.0035).clamp(0.18, 0.95);
            event.prevent_default();
        }));
    target.add_event_listener_with_callback("pointermove", move_event.as_ref().unchecked_ref())?;
    move_event.forget();

    let input_up = input.clone();
    let canvas_up = canvas.clone();
    let up = Closure::<dyn FnMut(PointerEvent)>::wrap(Box::new(move |_event: PointerEvent| {
        input_up.borrow_mut().dragging = false;
        let html: &HtmlElement = canvas_up.unchecked_ref();
        let _ = html.style().set_property("cursor", "grab");
    }));
    target.add_event_listener_with_callback("pointerup", up.as_ref().unchecked_ref())?;
    target.add_event_listener_with_callback("pointercancel", up.as_ref().unchecked_ref())?;
    up.forget();

    let input_wheel = input.clone();
    let wheel = Closure::<dyn FnMut(WheelEvent)>::wrap(Box::new(move |event: WheelEvent| {
        let mut input = input_wheel.borrow_mut();
        let factor = 1.0 + (event.delta_y() as f32) * 0.001;
        input.distance = (input.distance * factor.clamp(0.85, 1.15)).clamp(16.0, 62.0);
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
            "-" | "_" => input.distance = (input.distance + 1.5).min(62.0),
            "+" | "=" => input.distance = (input.distance - 1.5).max(16.0),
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

struct PageQuery {
    time: f32,
    freeze: bool,
    target: Option<Vec3>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    distance: Option<f32>,
}

fn page_query() -> PageQuery {
    let search = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let mut query = PageQuery {
        time: 0.0,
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
                query.time = parsed.max(0.0);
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
