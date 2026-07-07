use bevy::{
    input::mouse::{MouseButton, MouseMotion, MouseWheel},
    math::DVec2,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
    window::{PrimaryWindow, WindowResized},
    text::FontSmoothing,
};

use bevy_dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin, FrameTimeGraphConfig};
const OVERLAY_COLOR : Color = Color::srgb(1.0, 0.1, 0.2);

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins, 
            Material2dPlugin::<MandelbrotMaterial>::default(),
            FpsOverlayPlugin {
                           config: FpsOverlayConfig {
                               text_config: TextFont {
                                   font_size: FontSize::Px(42.0),
                                   font: default(),
                                   font_smoothing: FontSmoothing::default(),
                                   ..default()
                               },
                               text_color: OVERLAY_COLOR,
                               refresh_interval: core::time::Duration::from_millis(100),
                               enabled: true,
                               frame_time_graph_config: FrameTimeGraphConfig {
                                   enabled: true,
                                   min_fps: 30.0,
                                   target_fps: 120.0,
                               },
                           },
                       },
        ))
        .add_systems(Startup, setup)
        .add_systems(Update, (handle_input, handle_resize))
        .run();
}

fn split_f64(v: f64) -> (f32, f32) {
    let hi = v as f32;
    let lo = (v - (hi as f64)) as f32;
    (hi, lo)
}

#[derive(ShaderType, Debug, Clone)]
pub struct MandelbrotParams {
    pub center_hi: Vec2,
    pub center_lo: Vec2,
    pub zoom_hi: f32,
    pub zoom_lo: f32,
    pub aspect_ratio: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct MandelbrotMaterial {
    #[uniform(0)]
    pub params: MandelbrotParams,
}

impl Material2d for MandelbrotMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/mandelbrot.wgsl".into()
    }
}

#[derive(Component)]
struct FractalState {
    center: DVec2,
    zoom: f64,
}

#[derive(Component)]
struct MandelbrotQuad;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MandelbrotMaterial>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut overlay: ResMut<FpsOverlayConfig>,
) {
    commands.spawn(Camera2d);

    let window = windows.single().expect("Primary window should exist");
    let aspect_ratio = window.width() / window.height();

    let initial_center = DVec2::new(-0.5, 0.0);
    let initial_zoom = 2.0;

    let (cx_hi, cx_lo) = split_f64(initial_center.x);
    let (cy_hi, cy_lo) = split_f64(initial_center.y);
    let (z_hi, z_lo) = split_f64(initial_zoom);

    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let material = materials.add(MandelbrotMaterial {
        params: MandelbrotParams {
            center_hi: Vec2::new(cx_hi, cy_hi),
            center_lo: Vec2::new(cx_lo, cy_lo),
            zoom_hi: z_hi,
            zoom_lo: z_lo,
            aspect_ratio: aspect_ratio as f32,
        },
    });

    commands.spawn((
        Mesh2d(mesh),
        MeshMaterial2d(material),
        Transform::from_scale(Vec3::new(window.width(), window.height(), 1.0)),
        MandelbrotQuad,
        FractalState {
            center: initial_center,
            zoom: initial_zoom,
        },
    ));
    
    overlay.enabled = false;
    overlay.frame_time_graph_config.enabled = false;
}

// Helper function to map screen pixels to the complex plane.
// This mirrors the exact math happening in your WGSL shader.
fn screen_to_complex(
    cursor_pos: Vec2, 
    window_width: f64, 
    window_height: f64, 
    center: DVec2, 
    zoom: f64
) -> DVec2 {
    let aspect_ratio = window_width / window_height;
    
    // Normalize coordinates from 0.0 -> 1.0
    let uv_x = (cursor_pos.x as f64) / window_width;
    let uv_y = (cursor_pos.y as f64) / window_height;
    
    // Map to -1.0 -> 1.0, invert Y, and apply aspect ratio
    let coord_x = (uv_x - 0.5) * 2.0 * aspect_ratio;
    let coord_y = (0.5 - uv_y) * 2.0;
    
    // Apply zoom and center offset
    DVec2::new(
        coord_x * zoom + center.x,
        coord_y * zoom + center.y
    )
}

fn handle_input(
    keys: Res<ButtonInput<KeyCode>>, 
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut scroll_evr: MessageReader<MouseWheel>, 
    mut motion_evr: MessageReader<MouseMotion>,
    mut query: Query<(&mut FractalState, &MeshMaterial2d<MandelbrotMaterial>)>,
    mut materials: ResMut<Assets<MandelbrotMaterial>>,
    mut overlay: ResMut<FpsOverlayConfig>,
    // Added window query to get mouse position and window size
    windows: Query<&Window, With<PrimaryWindow>>, 
) {
    let window = windows.single().expect("Primary window should exist");

    for (mut state, mat_handle) in query.iter_mut() {
        
        // --- RESET LOGIC ---
        if keys.just_pressed(KeyCode::Space) {
            state.center = DVec2::new(-0.5, 0.0);
            state.zoom = 2.0;
        }

        // --- ZOOM TO MOUSE LOGIC ---
        let mut zoom_delta = 0.0;
        for ev in scroll_evr.read() {
            zoom_delta += ev.y as f64;
        }

        if zoom_delta != 0.0 {
            let zoom_sensitivity = 0.02; 
            let zoom_multiplier = 1.0 - (zoom_delta * zoom_sensitivity);
            
            // Only perform Zoom-to-Mouse if the cursor is actually inside the window
            if let Some(cursor_pos) = window.cursor_position() {
                let w = window.width() as f64;
                let h = window.height() as f64;
                
                // 1. Where is the mouse currently pointing on the fractal?
                let complex_before = screen_to_complex(cursor_pos, w, h, state.center, state.zoom);
                
                // 2. Apply the zoom
                state.zoom *= zoom_multiplier;
                
                // 3. Where would the mouse be pointing after the zoom, if we didn't move the center?
                let complex_after = screen_to_complex(cursor_pos, w, h, state.center, state.zoom);
                
                // 4. Shift the center to counteract the drift
                state.center += complex_before - complex_after;
            } else {
                // Fallback: zoom to center if mouse is off-screen
                state.zoom *= zoom_multiplier;
            }
        }

        // --- PAN LOGIC ---
        if mouse_buttons.pressed(MouseButton::Left) {
            let mut pan_delta = Vec2::ZERO;
            for ev in motion_evr.read() {
                pan_delta += ev.delta;
            }

            if pan_delta != Vec2::ZERO {
                let pan_direction = DVec2::new(-pan_delta.x as f64, pan_delta.y as f64);
                let sensitivity = 0.002; 
                
                let current_zoom = state.zoom;
                state.center += pan_direction * current_zoom * sensitivity;
            }
        } else {
            motion_evr.read().for_each(drop);
        }

        // --- MATERIAL UPDATE ---
        if let Some(mut material) = materials.get_mut(mat_handle) {
            let (cx_hi, cx_lo) = split_f64(state.center.x);
            let (cy_hi, cy_lo) = split_f64(state.center.y);
            let (z_hi, z_lo) = split_f64(state.zoom);

            material.params.center_hi = Vec2::new(cx_hi, cy_hi);
            material.params.center_lo = Vec2::new(cx_lo, cy_lo);
            material.params.zoom_hi = z_hi;
            material.params.zoom_lo = z_lo;
        }

        if keys.just_pressed(KeyCode::KeyF) {
            overlay.enabled = !overlay.enabled;
            overlay.frame_time_graph_config.enabled = !overlay.frame_time_graph_config.enabled;
        }
    }
}

fn handle_resize(
    mut resize_events: MessageReader<WindowResized>, 
    mut materials: ResMut<Assets<MandelbrotMaterial>>,
    mut query: Query<&mut Transform, With<MandelbrotQuad>>,
) {
    for event in resize_events.read() {
        for (_, material) in materials.iter_mut() {
            material.params.aspect_ratio = event.width / event.height;
        }
        
        for mut transform in &mut query {
            transform.scale = Vec3::new(event.width, event.height, 1.0);
        }
    }
}