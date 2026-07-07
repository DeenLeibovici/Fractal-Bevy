// Newton's Fractal shader — emulated double precision (Dekker split)
// f(z) = z^3 - 1,  root coloring + smooth iteration shading
// ds_* helpers represent a real number as (hi, lo) float pair.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput

// ── Uniform ──────────────────────────────────────────────────────────────────

struct NewtonParams {
    center_hi:    vec2<f32>,
    center_lo:    vec2<f32>,
    zoom_hi:      f32,
    zoom_lo:      f32,
    aspect_ratio: f32,
    max_iter:     i32,
    root_degree:  i32,   // 3, 4, or 5  (which z^n - 1)
    shade_mode:   i32,   // 0 = classic,  1 = smooth,  2 = domain-tint
    color_offset: f32,
    _pad:         f32,
};

@group(2) @binding(0)
var<uniform> params: NewtonParams;

// ── Emulated-double helpers (Dekker/EFT) ─────────────────────────────────────

fn ds_set(a: f32) -> vec2<f32> { return vec2<f32>(a, 0.0); }

fn ds_add(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let t1 = a.x + b.x;
    let e  = t1 - a.x;
    let t2 = ((b.x - e) + (a.x - (t1 - e))) + a.y + b.y;
    let hi = t1 + t2;
    let lo = t2 - (hi - t1);
    return vec2<f32>(hi, lo);
}

fn ds_sub(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return ds_add(a, vec2<f32>(-b.x, -b.y));
}

fn ds_mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let hi = a.x * b.x;
    let lo = fma(a.x, b.x, -hi) + a.x * b.y + a.y * b.x;
    let t1 = hi + lo;
    let t2 = lo - (t1 - hi);
    return vec2<f32>(t1, t2);
}

// Reciprocal: 1/a (Newton refinement, one step)
fn ds_rcp(a: vec2<f32>) -> vec2<f32> {
    let r0 = 1.0 / a.x;
    // r = r0 * (2 - a*r0)
    let ar = ds_mul(a, vec2<f32>(r0, 0.0));
    let two_minus = ds_sub(vec2<f32>(2.0, 0.0), ar);
    return ds_mul(vec2<f32>(r0, 0.0), two_minus);
}

fn ds_div(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return ds_mul(a, ds_rcp(b));
}

// ── Complex emulated-double operations ───────────────────────────────────────
// A complex number is represented as (re: vec2<f32>, im: vec2<f32>)

fn cmul(ar: vec2<f32>, ai: vec2<f32>, br: vec2<f32>, bi: vec2<f32>) -> array<vec2<f32>, 2> {
    // (ar+i*ai)*(br+i*bi) = (ar*br - ai*bi) + i*(ar*bi + ai*br)
    var out: array<vec2<f32>, 2>;
    out[0] = ds_sub(ds_mul(ar, br), ds_mul(ai, bi));
    out[1] = ds_add(ds_mul(ar, bi), ds_mul(ai, br));
    return out;
}

fn cdiv(ar: vec2<f32>, ai: vec2<f32>, br: vec2<f32>, bi: vec2<f32>) -> array<vec2<f32>, 2> {
    // (a/b) = a * conj(b) / |b|^2
    let denom = ds_add(ds_mul(br, br), ds_mul(bi, bi));
    let rcp_d = ds_rcp(denom);
    var out: array<vec2<f32>, 2>;
    out[0] = ds_mul(ds_add(ds_mul(ar, br), ds_mul(ai, bi)), rcp_d);
    out[1] = ds_mul(ds_sub(ds_mul(ai, br), ds_mul(ar, bi)), rcp_d);
    return out;
}

// z^2
fn csq(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    return cmul(zr, zi, zr, zi);
}

// z^3 = z^2 * z
fn ccube(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    let z2 = csq(zr, zi);
    return cmul(z2[0], z2[1], zr, zi);
}

// z^4
fn cquart(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    let z2 = csq(zr, zi);
    return cmul(z2[0], z2[1], z2[0], z2[1]);
}

// z^5 = z^4 * z
fn cquint(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    let z4 = cquart(zr, zi);
    return cmul(z4[0], z4[1], zr, zi);
}

// ── Newton iteration helpers ──────────────────────────────────────────────────
// For f(z) = z^n - 1,   f'(z) = n*z^(n-1)
// Newton step: z_new = z - f(z)/f'(z) = z - (z^n-1)/(n*z^(n-1))
//            = ((n-1)*z^n + 1) / (n*z^(n-1))
//
// Convergence check: |z_new - z|^2 < tol

fn newton_step3(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    // f/f' = (z^3-1)/(3z^2)
    let z3  = ccube(zr, zi);
    let f_r = ds_sub(z3[0], ds_set(1.0));   // z^3 - 1  (real)
    let f_i = z3[1];                          // z^3 - 1  (imag)
    let z2  = csq(zr, zi);
    let fp_r = ds_mul(ds_set(3.0), z2[0]);   // 3z^2 (real)
    let fp_i = ds_mul(ds_set(3.0), z2[1]);
    let step = cdiv(f_r, f_i, fp_r, fp_i);
    var out: array<vec2<f32>, 2>;
    out[0] = ds_sub(zr, step[0]);
    out[1] = ds_sub(zi, step[1]);
    return out;
}

fn newton_step4(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    let z4   = cquart(zr, zi);
    let f_r  = ds_sub(z4[0], ds_set(1.0));
    let f_i  = z4[1];
    let z3   = ccube(zr, zi);
    let fp_r = ds_mul(ds_set(4.0), z3[0]);
    let fp_i = ds_mul(ds_set(4.0), z3[1]);
    let step = cdiv(f_r, f_i, fp_r, fp_i);
    var out: array<vec2<f32>, 2>;
    out[0] = ds_sub(zr, step[0]);
    out[1] = ds_sub(zi, step[1]);
    return out;
}

fn newton_step5(zr: vec2<f32>, zi: vec2<f32>) -> array<vec2<f32>, 2> {
    let z5   = cquint(zr, zi);
    let f_r  = ds_sub(z5[0], ds_set(1.0));
    let f_i  = z5[1];
    let z4   = cquart(zr, zi);
    let fp_r = ds_mul(ds_set(5.0), z4[0]);
    let fp_i = ds_mul(ds_set(5.0), z4[1]);
    let step = cdiv(f_r, f_i, fp_r, fp_i);
    var out: array<vec2<f32>, 2>;
    out[0] = ds_sub(zr, step[0]);
    out[1] = ds_sub(zi, step[1]);
    return out;
}

// ── Root identification ───────────────────────────────────────────────────────
// Returns index 0..n-1 of nearest root of z^n=1 to (zr,zi).
// Roots are at exp(2*pi*i*k/n).

fn nearest_root(zr: f32, zi: f32, n: i32) -> i32 {
    var best_dist = 1e30;
    var best_k    = 0;
    for (var k = 0; k < n; k++) {
        let angle = 6.28318530718 * f32(k) / f32(n);
        let rx = cos(angle);
        let ry = sin(angle);
        let dx = zr - rx;
        let dy = zi - ry;
        let d  = dx*dx + dy*dy;
        if d < best_dist {
            best_dist = d;
            best_k    = k;
        }
    }
    return best_k;
}

// ── Color palettes per root ───────────────────────────────────────────────────

// Hue-based: root k gets a hue at k/n around the wheel.
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> vec3<f32> {
    let i = floor(h * 6.0);
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let m = i32(i) % 6;
    if m == 0 { return vec3<f32>(v, t, p); }
    if m == 1 { return vec3<f32>(q, v, p); }
    if m == 2 { return vec3<f32>(p, v, t); }
    if m == 3 { return vec3<f32>(p, q, v); }
    if m == 4 { return vec3<f32>(t, p, v); }
    return vec3<f32>(v, p, q);
}

fn root_base_color(k: i32, n: i32, offset: f32) -> vec3<f32> {
    let hue = fract(f32(k) / f32(n) + offset);
    return hsv_to_rgb(hue, 0.85, 1.0);
}

// ── Main fragment shader ──────────────────────────────────────────────────────

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let uv = mesh.uv;

    // Map UV to complex plane using emulated-double center/zoom
    var coord_x = vec2<f32>((uv.x - 0.5) * 2.0 * params.aspect_ratio, 0.0);
    var coord_y = vec2<f32>((0.5 - uv.y) * 2.0, 0.0);

    let zoom = vec2<f32>(params.zoom_hi, params.zoom_lo);

    var zr = ds_add(ds_mul(coord_x, zoom), vec2<f32>(params.center_hi.x, params.center_lo.x));
    var zi = ds_add(ds_mul(coord_y, zoom), vec2<f32>(params.center_hi.y, params.center_lo.y));

    let max_iter  = params.max_iter;
    let tol_sq    = 1e-12; // convergence threshold |Δz|^2
    let n         = params.root_degree;

    var iter: i32  = 0;
    var last_delta_sq: f32 = 1.0;

    for (var i: i32 = 0; i < max_iter; i++) {
        var nz: array<vec2<f32>, 2>;
        if n == 4 {
            nz = newton_step4(zr, zi);
        } else if n == 5 {
            nz = newton_step5(zr, zi);
        } else {
            // default: degree 3
            nz = newton_step3(zr, zi);
        }

        let dr = ds_sub(nz[0], zr);
        let di = ds_sub(nz[1], zi);
        last_delta_sq = dr.x * dr.x + di.x * di.x;

        zr = nz[0];
        zi = nz[1];
        iter++;

        if last_delta_sq < tol_sq {
            break;
        }
    }

    // Which root did we converge to?
    let root_k   = nearest_root(zr.x, zi.x, n);
    let base_col = root_base_color(root_k, n, params.color_offset);

    // Shade by iteration count for depth/boundary detail
    let t = f32(iter) / f32(max_iter);

    var col: vec3<f32>;
    if params.shade_mode == 1 {
        // Smooth: darken toward boundaries
        let smooth_t = 1.0 - sqrt(t);
        col = base_col * smooth_t;
    } else if params.shade_mode == 2 {
        // Domain-tint: tint towards boundary color
        let boundary = vec3<f32>(0.05, 0.05, 0.1);
        col = mix(base_col, boundary, t * t);
    } else {
        // Classic: direct brightness
        let brightness = pow(1.0 - t, 0.5);
        col = base_col * brightness;
    }

    return vec4<f32>(col, 1.0);
}
