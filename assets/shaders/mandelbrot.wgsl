#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct MandelbrotParams {
    center_hi: vec2<f32>,
    center_lo: vec2<f32>,
    zoom_hi: f32,
    zoom_lo: f32,
    aspect_ratio: f32,
};

@group(2) @binding(0)
var<uniform> params: MandelbrotParams;

// --- Emulated Double Precision Math ---

fn ds_add(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let t1 = a.x + b.x;
    let e = t1 - a.x;
    let t2 = ((b.x - e) + (a.x - (t1 - e))) + a.y + b.y;
    let hi = t1 + t2;
    let lo = t2 - (hi - t1);
    return vec2<f32>(hi, lo);
}

fn ds_mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let hi = a.x * b.x;
    let lo = fma(a.x, b.x, -hi) + a.x * b.y + a.y * b.x;
    let t1 = hi + lo;
    let t2 = lo - (t1 - hi);
    return vec2<f32>(t1, t2);
}

// ----------------------------------------

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    var uv = mesh.uv;
    
    var coord_x = vec2<f32>((uv.x - 0.5) * 2.0 * params.aspect_ratio, 0.0);
    var coord_y = vec2<f32>((0.5 - uv.y) * 2.0, 0.0);
    
    let zoom = vec2<f32>(params.zoom_hi, params.zoom_lo);
    
    let c_x = ds_add(ds_mul(coord_x, zoom), vec2<f32>(params.center_hi.x, params.center_lo.x));
    let c_y = ds_add(ds_mul(coord_y, zoom), vec2<f32>(params.center_hi.y, params.center_lo.y));
    
    // OPTIMIZATION 1: Early Bailout (Cardioid and Period-2 Bulb Check)
    let cx = c_x.x; 
    let cy = c_y.x;
    
    let p = sqrt((cx - 0.25) * (cx - 0.25) + cy * cy);
    if (cx < p - 2.0 * p * p + 0.25) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0); 
    }
    
    if ((cx + 1.0) * (cx + 1.0) + cy * cy < 0.0625) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    
    // OPTIMIZATION 2: Dynamic Iterations
    var max_iter = 150 - i32(log(params.zoom_hi) * 40.0);
    max_iter = clamp(max_iter, 150, 1500);

    var z_x = vec2<f32>(0.0, 0.0);
    var z_y = vec2<f32>(0.0, 0.0);
    var iter: i32 = 0;
    
    var final_mag_sq: f32 = 0.0;
    
    for (var i: i32 = 0; i < max_iter; i++) {
        let z_x2 = ds_mul(z_x, z_x);
        let z_y2 = ds_mul(z_y, z_y);
        
        final_mag_sq = z_x2.x + z_y2.x;
        
        // Increased escape radius for smooth shading
        if (final_mag_sq > 256.0) {
            break;
        }
        
        let neg_z_y2 = vec2<f32>(-z_y2.x, -z_y2.y);
        let next_x = ds_add(ds_add(z_x2, neg_z_y2), c_x);
        
        let two = vec2<f32>(2.0, 0.0);
        let next_y = ds_add(ds_mul(two, ds_mul(z_x, z_y)), c_y);
        
        z_x = next_x;
        z_y = next_y;
        iter++;
    }
    
    if (iter == max_iter) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    
    // --- SMOOTH COLORING MATH ---
    let fractional_iter = f32(iter) + 1.0 - log2(log(final_mag_sq) / 2.0);
    let t = fractional_iter / f32(max_iter);
    
    let r = 9.0 * (1.0 - t) * t * t * t;
    let g = 15.0 * (1.0 - t) * (1.0 - t) * t * t;
    let b = 8.5 * (1.0 - t) * (1.0 - t) * (1.0 - t) * t;
    
    return vec4<f32>(r, g, b, 1.0);
}