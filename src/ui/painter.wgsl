struct P { rect: vec4f, size: vec2f, planar: f32, srgb: f32 };
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var ty: texture_2d<f32>;
@group(0) @binding(2) var tu: texture_2d<f32>;
@group(0) @binding(3) var tv: texture_2d<f32>;
@group(0) @binding(4) var s: sampler;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let c = vec2f(f32(i & 1u), f32(i >> 1u));
    var o: V;
    o.pos = vec4f(mix(p.rect.xy, p.rect.zw, c), 0.0, 1.0);
    o.uv = c;
    return o;
}
fn luma(uv: vec2f) -> f32 {
    let d = vec2f(dpdx(uv.x), dpdy(uv.y)) * p.size;
    if (max(abs(d.x), abs(d.y)) <= 1.02) {
        let t = uv * p.size;
        let i = floor(t - 0.5) + 0.5;
        let w = max(abs(d), vec2f(0.0001));
        let f = clamp((t - i - 0.5) / w + 0.5, vec2f(0.0), vec2f(1.0));
        return textureSampleLevel(ty, s, (i + f) / p.size, 0.0).r;
    }
    let o = vec2f(dpdx(uv.x), dpdy(uv.y)) * 0.25;
    return (textureSampleLevel(ty, s, uv + o, 0.0).r + textureSampleLevel(ty, s, uv - o, 0.0).r
        + textureSampleLevel(ty, s, uv + vec2f(o.x, -o.y), 0.0).r + textureSampleLevel(ty, s, uv + vec2f(-o.x, o.y), 0.0).r) * 0.25;
}
@fragment fn fs(v: V) -> @location(0) vec4f {
    let y = (luma(v.uv) - 16.0 / 255.0) * (255.0 / 219.0);
    let a = textureSample(tu, s, v.uv);
    let b = textureSample(tv, s, v.uv);
    let c = (select(a.rg, vec2f(a.r, b.r), p.planar > 0.5) - 128.0 / 255.0) * (255.0 / 224.0);
    let rgb = clamp(vec3f(y + 1.5748 * c.y, y - 0.1873 * c.x - 0.4681 * c.y, y + 1.8556 * c.x), vec3f(0.0), vec3f(1.0));
    if (p.srgb > 0.5) {
        return vec4f(select(pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb / 12.92, rgb <= vec3f(0.04045)), 1.0);
    }
    return vec4f(rgb, 1.0);
}
