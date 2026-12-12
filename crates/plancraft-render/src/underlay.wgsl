// Calques de fond (S12.1) : quadrilatères texturés sous les objets du plan, avec opacité.

struct Camera {
    // Centre de la vue moins l'origine de la scène, en mm.
    offset: vec2<f32>,
    // mm → coordonnées normalisées (2·k/largeur, 2·k/hauteur).
    scale: vec2<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs(@location(0) p: vec2<f32>, @location(1) uva: vec4<f32>) -> Out {
    var o: Out;
    o.position = vec4<f32>((p - camera.offset) * camera.scale, 0.0, 1.0);
    o.uv = uva.xy;
    o.alpha = uva.z;
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let c = textureSample(image, smp, i.uv);
    return vec4<f32>(c.rgb, c.a * i.alpha);
}
