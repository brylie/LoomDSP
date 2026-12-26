// A face's image (ADR-0107): one rectangle of points, each with a brightness
// that the instance's colours turn into a colour. The UI layer's paint
// shaders come before it in the same module and hold the globals.

@group(1) @binding(0) var brightness: texture_2d<f32>;
@group(1) @binding(1) var smooth_points: sampler;

struct ImageIn {
    // Left, top, width, height, in world units.
    @location(0) place: vec4<f32>,
    @location(1) inside: vec4<f32>,
    @location(2) far: vec4<f32>,
    @location(3) near: vec4<f32>,
    // The corners' radius in world units, and three unused.
    @location(4) params: vec4<f32>,
};

struct ImageOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // From the middle, in pixels.
    @location(1) local: vec2<f32>,
    // Half the size, then the corners' radius, in pixels.
    @location(2) @interpolate(flat) box_px: vec3<f32>,
    @location(3) @interpolate(flat) inside: vec4<f32>,
    @location(4) @interpolate(flat) far: vec4<f32>,
    @location(5) @interpolate(flat) near: vec4<f32>,
};

@vertex
fn vs_image(@builtin(vertex_index) vi: u32, image: ImageIn) -> ImageOut {
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u));
    let px = px_per_world();
    var result: ImageOut;
    result.position = to_clip(image.place.xy + corner * image.place.zw);
    result.uv = corner;
    result.local = (corner - 0.5) * image.place.zw * px;
    result.box_px = vec3<f32>(image.place.zw * 0.5, image.params.x) * px;
    result.inside = image.inside;
    result.far = image.far;
    result.near = image.near;
    return result;
}

@fragment
fn fs_image(v: ImageOut) -> @location(0) vec4<f32> {
    let bright = textureSample(brightness, smooth_points, v.uv).r;
    let outside = mix(v.far, v.near, bright);
    // Brightness 1 of 255 is the darkest place outside, and 0 is inside.
    let colour = mix(v.inside, outside, clamp(bright * 255.0, 0.0, 1.0));
    let radius = v.box_px.z;
    let q = abs(v.local) - v.box_px.xy + radius;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    return premultiply(colour, clamp(0.5 - d, 0.0, 1.0));
}
