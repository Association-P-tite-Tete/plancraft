// Vue plan 2D : sommets en mm relatifs à l'origine de la scène, couleur par sommet.

struct Camera {
    // Centre de la vue moins l'origine de la scène, en mm.
    offset: vec2<f32>,
    // mm → coordonnées normalisées (2·k/largeur, 2·k/hauteur).
    scale: vec2<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs(@location(0) p: vec2<f32>, @location(1) color: vec4<f32>) -> Out {
    var o: Out;
    o.position = vec4<f32>((p - camera.offset) * camera.scale, 0.0, 1.0);
    o.color = color;
    return o;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    return i.color;
}
