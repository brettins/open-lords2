// [D] ours, #237. SCALE and FINE are prepended by card.rs from l2_view's own.

struct U {
    ox: i32,
    oy: i32,
    shown_from: u32,
    shown_to: u32,
    k: u32,
    srgb: u32,
    ratio: u32,
    phase: u32,
    small_ratio: u32,
    small_phase: u32,
    spare_0: u32,
    spare_1: u32,
}

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var frame: texture_2d<u32>;
@group(0) @binding(2) var mask: texture_2d<u32>;
@group(0) @binding(3) var sharp: texture_2d<u32>;
@group(0) @binding(4) var fine: texture_2d<u32>;
@group(0) @binding(5) var pal: texture_2d<u32>;
@group(0) @binding(6) var field: texture_2d<u32>;
@group(0) @binding(7) var small: texture_2d<u32>;
@group(0) @binding(8) var small_shown: texture_2d<u32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u)) * 4.0 - 1.0;
    let y = f32(i32(i >> 1u)) * 4.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn colour(i: u32) -> vec3<u32> {
    return textureLoad(pal, vec2<i32>(i32(i), 0), 0).rgb;
}

fn texel(plane: u32, x: u32, y: u32) -> u32 {
    if plane == 0u {
        return textureLoad(sharp, vec2<i32>(i32(x), i32(y)), 0).r;
    }
    return textureLoad(fine, vec2<i32>(i32(x), i32(y)), 0).r;
}

// l2_view::sharp `taps` and `area`: the `s` x `s` patch of logical pixel `l`, at offset `o` of `k`.
fn blended(plane: u32, s: u32, l: vec2<u32>, o: vec2<u32>) -> vec3<u32> {
    let k = u.k;
    let ax = s * o.x;
    let bx = ax + s;
    let ay = s * o.y;
    let by = ay + s;
    let x1 = min((bx + k - 1u) / k, s);
    let y1 = min((by + k - 1u) / k, s);
    var acc = vec3<u32>(0u, 0u, 0u);
    for (var jy = ay / k; jy < y1; jy++) {
        let wy = min(by, k * jy + k) - max(ay, k * jy);
        for (var jx = ax / k; jx < x1; jx++) {
            let wx = min(bx, k * jx + k) - max(ax, k * jx);
            acc += colour(texel(plane, l.x * s + jx, l.y * s + jy)) * (wx * wy);
        }
    }
    return acc / (s * s);
}

fn plane_at(p: vec2<i32>, ratio: u32, phase: u32) -> vec2<i32> {
    let at = vec2<u32>(p) * (ratio >> 16u) / u.k + vec2<u32>(phase >> 16u, phase & 0xffffu);
    return vec2<i32>(at / (ratio & 0xffffu));
}

// The target encodes linear to sRGB; this is that encoding's inverse, so the bytes arrive as sent.
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy) - vec2<i32>(u.ox, u.oy);
    let dims = vec2<i32>(textureDimensions(frame));
    let k = i32(u.k);
    var c = vec3<u32>(0u, 0u, 0u);
    if p.x >= 0 && p.y >= 0 && p.x < dims.x * k && p.y < dims.y * k {
        let l = vec2<u32>(p / k);
        let o = vec2<u32>(p % k);
        if l.x >= u.shown_from && l.x < u.shown_to {
            let m = textureLoad(mask, vec2<i32>(l), 0).r;
            if (m & 1u) != 0u {
                c = blended(0u, SCALE, l, o);
            } else if (m & 4u) != 0u {
                // #639: l2_view::fine `Fine::at`.
                c = colour(textureLoad(field, plane_at(p, u.ratio, u.phase), 0).r);
            } else if (m & 2u) != 0u {
                c = blended(1u, FINE, l, o);
            } else {
                c = colour(textureLoad(frame, vec2<i32>(l), 0).r);
            }
            // C469: over every other plane.
            if (m & 8u) != 0u {
                let at = plane_at(p, u.small_ratio, u.small_phase);
                if textureLoad(small_shown, at, 0).r != 0u {
                    c = colour(textureLoad(small, at, 0).r);
                }
            }
        }
    }
    var f = vec3<f32>(c) / 255.0;
    if u.srgb != 0u {
        f = to_linear(f);
    }
    return vec4<f32>(f, 1.0);
}
