//! Three diagnostic box instances drawn by the engine's WebGL2 renderer.

use std::cell::{Cell, RefCell};

use ember_engine::{
    Camera, Environment, Fog, Frame, Instance,
    glam::{Quat, Vec3},
    renderer::Renderer,
};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct RenderRefusal {
    code: &'static str,
    message: &'static str,
    capability: &'static str,
    detail: String,
}

#[derive(Serialize)]
struct RenderFacts {
    adapter_identity: String,
    surface_format: String,
    width: u32,
    height: u32,
    backend: &'static str,
}

struct BarRenderer {
    renderer: Renderer,
    frames_presented: u32,
}

thread_local! {
    static BAR: RefCell<Option<BarRenderer>> = const { RefCell::new(None) };
    static GENERATION: Cell<u64> = const { Cell::new(0) };
}

pub(crate) async fn initialize(
    canvas: web_sys::HtmlCanvasElement,
) -> Result<String, RenderRefusal> {
    let generation = GENERATION.with(|current| current.get());
    let renderer = Renderer::from_canvas(canvas, Vec::new())
        .await
        .map_err(|error| {
            let message = match error.code() {
                "graphics-floor" => {
                    "This device cannot provide the graphics capability this test needs."
                }
                "graphics-device" | "graphics-resource" => {
                    "The browser could not allocate the graphics resources this test needs."
                }
                "graphics-shader" => "The graphics test could not be prepared on this device.",
                _ => error.player_message(),
            };
            RenderRefusal {
                code: error.code(),
                message,
                capability: error.capability,
                detail: error.detail,
            }
        })?;
    let canvas_facts = renderer.canvas_facts();
    let facts = RenderFacts {
        adapter_identity: canvas_facts.adapter_identity,
        surface_format: canvas_facts.surface_format,
        width: canvas_facts.width,
        height: canvas_facts.height,
        backend: "GL",
    };
    let json = serde_json::to_string(&facts).unwrap_or_default();
    BAR.with(|slot| {
        if GENERATION.with(|current| current.get()) == generation {
            *slot.borrow_mut() = Some(BarRenderer {
                renderer,
                frames_presented: 0,
            });
        }
    });
    Ok(json)
}

pub(crate) fn frame(progress: f64) -> Result<u32, &'static str> {
    BAR.with(|slot| {
        let mut slot = slot.borrow_mut();
        let bar = slot
            .as_mut()
            .ok_or("The graphics test could not be prepared on this device.")?;
        let amount = progress.clamp(0.0, 1.0) as f32;
        let rotation = Quat::from_rotation_x(0.16) * Quat::from_rotation_y(-0.48);
        let length = 5.10;
        let filled = length * amount;
        let remaining = length - filled;
        let mut frame = Frame {
            camera: Camera {
                eye: Vec3::new(0.0, 0.0, 10.0),
                target: Vec3::ZERO,
                fov_y_deg: 10.0,
            },
            environment: Environment {
                enabled: true,
                sun_direction: Vec3::new(-0.35, 0.80, 0.48).normalize(),
                sun_intensity: 0.75,
                sky_zenith: Vec3::new(0.008, 0.020, 0.012),
                sky_horizon: Vec3::new(0.018, 0.050, 0.032),
                cloud_coverage: 0.0,
                ..Environment::default()
            },
            fog: Fog {
                color: [0.018, 0.050, 0.032],
                density: 0.005,
            },
            ..Frame::default()
        };
        let mut instances = Vec::with_capacity(3);
        if filled > 0.0 {
            instances.push(
                Instance::new(
                    rotation * Vec3::new(-length / 2.0 + filled / 2.0, 0.0, 0.0),
                    Vec3::new(filled, 0.68, 0.68),
                    Vec3::new(0.18, 0.88, 0.48),
                )
                .with_rot(rotation)
                .without_shadow(),
            );
        }
        if remaining > 0.0 {
            instances.push(
                Instance::new(
                    rotation * Vec3::new(length / 2.0 - remaining / 2.0, 0.0, 0.0),
                    Vec3::new(remaining, 0.68, 0.68),
                    Vec3::new(0.08, 0.20, 0.14),
                )
                .with_rot(rotation)
                .without_shadow(),
            );
        }
        instances.push(
            Instance::new(
                rotation * Vec3::new(-length / 2.0 + filled, 0.0, 0.0),
                Vec3::new(0.07, 0.84, 0.84),
                Vec3::new(1.0, 0.67, 0.24),
            )
            .with_rot(rotation)
            .without_shadow(),
        );
        frame.instances = instances;
        if bar.renderer.render_canvas_frame(&frame) {
            bar.frames_presented = bar.frames_presented.saturating_add(1);
        }
        Ok(bar.frames_presented)
    })
}

pub(crate) fn reset() {
    GENERATION.with(|current| current.set(current.get().wrapping_add(1)));
    BAR.with(|slot| *slot.borrow_mut() = None);
}
