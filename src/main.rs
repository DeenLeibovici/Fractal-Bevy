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

const OVERLAY_COLOR: Color = Color::srgb(1.0, 0.1, 0.2);

// ─── Which fractal is active ──────────────────────────────────────────────────

#[derive(Resource, Default, PartialEq, Eq, Clone, Copy, Debug)]
enum ActiveFractal {
    #[default]
    Mandelbrot,
    Newton,
}

// ─── Mandelbrot material ──────────────────────────────────────────────────────

#[derive(ShaderType, Debug, Clone)]
pub struct MandelbrotParams {
    pub center_hi:    Vec2,
    pub center_lo:    Vec2,
    pub zoom_hi:      f32,
    pub zoom_lo:      f32,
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

// ─── Newton material ──────────────────────────────────────────────────────────

#[derive(ShaderType, Debug, Clone)]
pub struct NewtonParams {
    pub center_hi:    Vec2,
    pub center_lo:    Vec2,
    pub zoom_hi:      f32,
    pub zoom_lo:      f32,
    pub aspect_ratio: f32,
    pub max_iter:     i32,
    pub root_degree:  i32,
    pub shade_mode:   i32,
    pub color_offset: f32,
    pub _pad:         f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct NewtonMaterial {
    #[uniform(0)]
    pub params: NewtonParams,
}

impl Material2d for NewtonMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/newton.wgsl".into()
    }
}

// ─── Components ───────────────────────────────────────────────────────────────

/// Shared navigation state — each quad carries its own center/zoom.
#[derive(Component)]
struct FractalState {
    center: DVec2,
    zoom:   f64,
}

#[derive(Component)]
struct MandelbrotQuad;

#[derive(Component)]
struct NewtonQuad;

// ─── Resources ────────────────────────────────────────────────────────────────

/// Tuneable Newton parameters.
#[derive(Resource, Debug, Clone)]
struct NewtonUserParams {
    max_iter:     i32,
    root_degree:  i32,
    shade_mode:   i32,
    color_offset: f32,
}

impl Default for NewtonUserParams {
    fn default() -> Self {
        Self {
            max_iter:     64,
            root_degree:  3,
            shade_mode:   0,
            color_offset: 0.0,
        }
    }
}

#[derive(Component)]
struct HudText;

#[derive(Resource, Default)]
struct ShowHelp(bool);

const SHADE_NAMES: &[&str] = &["Classic", "Smooth", "Domain-tint"];

// ─── Main ─────────────────────────────────────────────────────────────────────

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            Material2dPlugin::<MandelbrotMaterial>::default(),
            Material2dPlugin::<NewtonMaterial>::default(),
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
                    enabled: false,
                    frame_time_graph_config: FrameTimeGraphConfig {
                        enabled: false,
                        min_fps: 30.0,
                        target_fps: 120.0,
                    },
                },
            },
        ))
        .init_resource::<ActiveFractal>()
        .init_resource::<NewtonUserParams>()
        .init_resource::<ShowHelp>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                handle_switch,
                handle_input,
                handle_resize,
                update_hud,
            )
                .chain(),
        )
        .run();
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

fn split_f64(v: f64) -> (f32, f32) {
    let hi = v as f32;
    let lo = (v - (hi as f64)) as f32;
    (hi, lo)
}

fn screen_to_complex(
    cursor_pos: Vec2,
    window_width: f64,
    window_height: f64,
    center: DVec2,
    zoom: f64,
) -> DVec2 {
    let aspect = window_width / window_height;
    let uv_x   = cursor_pos.x as f64 / window_width;
    let uv_y   = cursor_pos.y as f64 / window_height;
    let coord_x = (uv_x - 0.5) * 2.0 * aspect;
    let coord_y = (0.5 - uv_y) * 2.0;
    DVec2::new(coord_x * zoom + center.x, coord_y * zoom + center.y)
}

/// Push center/zoom from a FractalState into a MandelbrotParams.
fn apply_nav_mandelbrot(state: &FractalState, p: &mut MandelbrotParams) {
    let (cx_hi, cx_lo) = split_f64(state.center.x);
    let (cy_hi, cy_lo) = split_f64(state.center.y);
    let (z_hi,  z_lo)  = split_f64(state.zoom);
    p.center_hi = Vec2::new(cx_hi, cy_hi);
    p.center_lo = Vec2::new(cx_lo, cy_lo);
    p.zoom_hi   = z_hi;
    p.zoom_lo   = z_lo;
}

/// Push center/zoom from a FractalState into a NewtonParams.
fn apply_nav_newton(state: &FractalState, p: &mut NewtonParams) {
    let (cx_hi, cx_lo) = split_f64(state.center.x);
    let (cy_hi, cy_lo) = split_f64(state.center.y);
    let (z_hi,  z_lo)  = split_f64(state.zoom);
    p.center_hi = Vec2::new(cx_hi, cy_hi);
    p.center_lo = Vec2::new(cx_lo, cy_lo);
    p.zoom_hi   = z_hi;
    p.zoom_lo   = z_lo;
}

// ─── Setup ────────────────────────────────────────────────────────────────────

fn setup(
    mut commands: Commands,
    mut meshes:             ResMut<Assets<Mesh>>,
    mut mb_materials:       ResMut<Assets<MandelbrotMaterial>>,
    mut newton_materials:   ResMut<Assets<NewtonMaterial>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    newton_user: Res<NewtonUserParams>,
) {
    commands.spawn(Camera2d);

    let window       = windows.single().expect("Primary window");
    let aspect_ratio = window.width() / window.height();
    let w            = window.width();
    let h            = window.height();

    // ── Mandelbrot quad (starts visible) ──
    let mb_center = DVec2::new(-0.5, 0.0);
    let mb_zoom   = 2.0_f64;
    let (cx_hi, cx_lo) = split_f64(mb_center.x);
    let (cy_hi, cy_lo) = split_f64(mb_center.y);
    let (z_hi,  z_lo)  = split_f64(mb_zoom);

    let mb_mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let mb_mat  = mb_materials.add(MandelbrotMaterial {
        params: MandelbrotParams {
            center_hi:    Vec2::new(cx_hi, cy_hi),
            center_lo:    Vec2::new(cx_lo, cy_lo),
            zoom_hi:      z_hi,
            zoom_lo:      z_lo,
            aspect_ratio: aspect_ratio,
        },
    });

    commands.spawn((
        Mesh2d(mb_mesh),
        MeshMaterial2d(mb_mat),
        Transform::from_scale(Vec3::new(w, h, 1.0)),
        Visibility::Visible,
        MandelbrotQuad,
        FractalState { center: mb_center, zoom: mb_zoom },
    ));

    // ── Newton quad (starts hidden) ──
    let nt_center = DVec2::new(0.0, 0.0);
    let nt_zoom   = 2.0_f64;
    let (cx_hi, cx_lo) = split_f64(nt_center.x);
    let (cy_hi, cy_lo) = split_f64(nt_center.y);
    let (z_hi,  z_lo)  = split_f64(nt_zoom);

    let nt_mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let nt_mat  = newton_materials.add(NewtonMaterial {
        params: NewtonParams {
            center_hi:    Vec2::new(cx_hi, cy_hi),
            center_lo:    Vec2::new(cx_lo, cy_lo),
            zoom_hi:      z_hi,
            zoom_lo:      z_lo,
            aspect_ratio: aspect_ratio,
            max_iter:     newton_user.max_iter,
            root_degree:  newton_user.root_degree,
            shade_mode:   newton_user.shade_mode,
            color_offset: newton_user.color_offset,
            _pad:         0.0,
        },
    });

    commands.spawn((
        Mesh2d(nt_mesh),
        MeshMaterial2d(nt_mat),
        Transform::from_scale(Vec3::new(w, h, 1.0)),
        Visibility::Hidden,
        NewtonQuad,
        FractalState { center: nt_center, zoom: nt_zoom },
    ));

    // ── HUD ──
    commands
        .spawn(Node {
            position_type:  PositionType::Absolute,
            bottom:         Val::Px(16.0),
            left:           Val::Px(16.0),
            padding:        UiRect::all(Val::Px(12.0)),
            flex_direction: FlexDirection::Column,
            row_gap:        Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(Color::srgba(0.92, 0.92, 0.92, 0.88)),
                HudText,
            ));
        });
}

// ─── Tab: switch active fractal ───────────────────────────────────────────────

fn handle_switch(
    keys:             Res<ButtonInput<KeyCode>>,
    mut active:       ResMut<ActiveFractal>,
    mut mb_query:     Query<&mut Visibility, (With<MandelbrotQuad>, Without<NewtonQuad>)>,
    mut nt_query:     Query<&mut Visibility, (With<NewtonQuad>, Without<MandelbrotQuad>)>,
) {
    if !keys.just_pressed(KeyCode::Tab) {
        return;
    }

    *active = match *active {
        ActiveFractal::Mandelbrot => ActiveFractal::Newton,
        ActiveFractal::Newton     => ActiveFractal::Mandelbrot,
    };

    let show_mb = *active == ActiveFractal::Mandelbrot;
    for mut vis in mb_query.iter_mut() {
        *vis = if show_mb { Visibility::Visible } else { Visibility::Hidden };
    }
    for mut vis in nt_query.iter_mut() {
        *vis = if show_mb { Visibility::Hidden } else { Visibility::Visible };
    }
}

// ─── Navigation + parameter input ────────────────────────────────────────────

fn handle_input(
    keys:              Res<ButtonInput<KeyCode>>,
    mouse_buttons:     Res<ButtonInput<MouseButton>>,
    mut scroll_evr:    MessageReader<MouseWheel>,
    mut motion_evr:    MessageReader<MouseMotion>,
    active:            Res<ActiveFractal>,

    // Mandelbrot queries
    mut mb_query:      Query<(&mut FractalState, &MeshMaterial2d<MandelbrotMaterial>), (With<MandelbrotQuad>, Without<NewtonQuad>)>,
    mut mb_materials:  ResMut<Assets<MandelbrotMaterial>>,

    // Newton queries + params
    mut nt_query:      Query<(&mut FractalState, &MeshMaterial2d<NewtonMaterial>), (With<NewtonQuad>, Without<MandelbrotQuad>)>,
    mut nt_materials:  ResMut<Assets<NewtonMaterial>>,
    mut nt_user:       ResMut<NewtonUserParams>,

    mut overlay:       ResMut<FpsOverlayConfig>,
    mut show_help:     ResMut<ShowHelp>,
    windows:           Query<&Window, With<PrimaryWindow>>,
) {
    let window = windows.single().expect("Primary window");

    // ── Collect scroll/motion once ───────────────────────────────────────────
    let mut zoom_delta: f64 = 0.0;
    for ev in scroll_evr.read() {
        zoom_delta += ev.y as f64;
    }

    let mut pan_delta = Vec2::ZERO;
    let is_panning = mouse_buttons.pressed(MouseButton::Left);
    if is_panning {
        for ev in motion_evr.read() {
            pan_delta += ev.delta;
        }
    } else {
        motion_evr.read().for_each(drop);
    }

    // ── Shared navigation helper (works on any FractalState) ─────────────────
    let do_nav = |state: &mut FractalState| {
        if keys.just_pressed(KeyCode::Space) {
            // Reset view to defaults for that fractal
        }

        if zoom_delta != 0.0 {
            let mult = 1.0 - zoom_delta * 0.02;
            if let Some(cur) = window.cursor_position() {
                let w = window.width() as f64;
                let h = window.height() as f64;
                let before = screen_to_complex(cur, w, h, state.center, state.zoom);
                state.zoom *= mult;
                let after  = screen_to_complex(cur, w, h, state.center, state.zoom);
                state.center += before - after;
            } else {
                state.zoom *= mult;
            }
        }

        if is_panning && pan_delta != Vec2::ZERO {
            let dir  = DVec2::new(-pan_delta.x as f64, pan_delta.y as f64);
            let zoom = state.zoom;
            state.center += dir * zoom * 0.002;
        }
    };

    match *active {
        ActiveFractal::Mandelbrot => {
            for (mut state, mat_handle) in mb_query.iter_mut() {
                if keys.just_pressed(KeyCode::Space) {
                    state.center = DVec2::new(-0.5, 0.0);
                    state.zoom   = 2.0;
                }
                do_nav(&mut state);
                if let Some(mut mat) = mb_materials.get_mut(mat_handle) {
                    apply_nav_mandelbrot(&state, &mut mat.params);
                }
            }
        }
        ActiveFractal::Newton => {
            // ── Newton-specific parameter keys ───────────────────────────────
            // Iterations  [ / ]
            if keys.just_pressed(KeyCode::BracketLeft) {
                nt_user.max_iter = (nt_user.max_iter - 16).max(16);
            }
            if keys.just_pressed(KeyCode::BracketRight) {
                nt_user.max_iter = (nt_user.max_iter + 16).min(512);
            }

            // Root degree  3 / 4 / 5
            if keys.just_pressed(KeyCode::Digit3) { nt_user.root_degree = 3; }
            if keys.just_pressed(KeyCode::Digit4) { nt_user.root_degree = 4; }
            if keys.just_pressed(KeyCode::Digit5) { nt_user.root_degree = 5; }

            // Shade mode  S
            if keys.just_pressed(KeyCode::KeyS) {
                nt_user.shade_mode = (nt_user.shade_mode + 1) % 3;
            }

            // Color offset  Q / E
            if keys.just_pressed(KeyCode::KeyQ) {
                nt_user.color_offset = (nt_user.color_offset - 0.05).rem_euclid(1.0);
            }
            if keys.just_pressed(KeyCode::KeyE) {
                nt_user.color_offset = (nt_user.color_offset + 0.05).rem_euclid(1.0);
            }

            for (mut state, mat_handle) in nt_query.iter_mut() {
                if keys.just_pressed(KeyCode::Space) {
                    state.center = DVec2::new(0.0, 0.0);
                    state.zoom   = 2.0;
                }
                do_nav(&mut state);
                if let Some(mut mat) = nt_materials.get_mut(mat_handle) {
                    apply_nav_newton(&state, &mut mat.params);
                    mat.params.max_iter     = nt_user.max_iter;
                    mat.params.root_degree  = nt_user.root_degree;
                    mat.params.shade_mode   = nt_user.shade_mode;
                    mat.params.color_offset = nt_user.color_offset;
                }
            }
        }
    }

    // ── Global keys ──────────────────────────────────────────────────────────
    if keys.just_pressed(KeyCode::KeyF) {
        overlay.enabled = !overlay.enabled;
        overlay.frame_time_graph_config.enabled = overlay.enabled;
    }
    if keys.just_pressed(KeyCode::KeyH) {
        show_help.0 = !show_help.0;
    }
}

// ─── Resize ───────────────────────────────────────────────────────────────────

fn handle_resize(
    mut resize_events:  MessageReader<WindowResized>,
    mut mb_materials:   ResMut<Assets<MandelbrotMaterial>>,
    mut nt_materials:   ResMut<Assets<NewtonMaterial>>,
    mut mb_query:       Query<&mut Transform, (With<MandelbrotQuad>, Without<NewtonQuad>)>,
    mut nt_query:       Query<&mut Transform, (With<NewtonQuad>, Without<MandelbrotQuad>)>,
) {
    for event in resize_events.read() {
        let ar = event.width / event.height;
        for (_, mat) in mb_materials.iter_mut() { mat.params.aspect_ratio = ar; }
        for (_, mat) in nt_materials.iter_mut() { mat.params.aspect_ratio = ar; }
        for mut t in &mut mb_query { t.scale = Vec3::new(event.width, event.height, 1.0); }
        for mut t in &mut nt_query { t.scale = Vec3::new(event.width, event.height, 1.0); }
    }
}

// ─── HUD ──────────────────────────────────────────────────────────────────────

fn update_hud(
    active:     Res<ActiveFractal>,
    nt_user:    Res<NewtonUserParams>,
    show_help:  Res<ShowHelp>,
    mb_q:       Query<&FractalState, (With<MandelbrotQuad>, Without<NewtonQuad>)>,
    nt_q:       Query<&FractalState, (With<NewtonQuad>, Without<MandelbrotQuad>)>,
    mut text_q: Query<&mut Text, With<HudText>>,
) {
    let Ok(mut text) = text_q.single_mut() else { return; };

    let (name, center, zoom, extra) = match *active {
        ActiveFractal::Mandelbrot => {
            let Ok(s) = mb_q.single() else { return; };
            ("Mandelbrot", s.center, s.zoom, String::new())
        }
        ActiveFractal::Newton => {
            let Ok(s) = nt_q.single() else { return; };
            let shade = SHADE_NAMES
                .get(nt_user.shade_mode as usize)
                .copied()
                .unwrap_or("?");
            let ex = format!(
                "   Degree: z^{}   Iter: {}   Shade: {}   Offset: {:.2}",
                nt_user.root_degree, nt_user.max_iter, shade, nt_user.color_offset
            );
            ("Newton", s.center, s.zoom, ex)
        }
    };

    let mut s = format!(
        "[ {name} ]{extra}\n\
         Center: ({:.6e}, {:.6e})   Zoom: {:.3e}",
        center.x, center.y, zoom,
    );

    if show_help.0 {
        let fractal_help = match *active {
            ActiveFractal::Mandelbrot => {
                "\n── Mandelbrot ──────────────────────\n\
                 (no extra params in this mode)\n"
            }
            ActiveFractal::Newton => {
                "\n── Newton params ───────────────────\n\
                 [ / ]           Iterations  -/+\n\
                 3 / 4 / 5       Root degree (z^n - 1)\n\
                 S               Shade mode\n\
                 Q / E           Color offset  -/+\n"
            }
        };
        s.push_str(&format!(
            "\n\n\
             ── Navigation ──────────────────────\n\
             Scroll          Zoom (to cursor)\n\
             Left drag       Pan\n\
             Space           Reset view\n\
             Tab             Switch fractal\n\
             {fractal_help}\
             ── Misc ────────────────────────────\n\
             F               Toggle FPS\n\
             H               Toggle help"
        ));
    } else {
        s.push_str("   [Tab] Switch   [H] Help");
    }

    text.0 = s;
}