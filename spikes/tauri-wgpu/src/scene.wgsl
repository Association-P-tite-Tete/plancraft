struct Uniformes { mvp: mat4x4<f32> };
@group(0) @binding(0) var<uniform> u: Uniformes;

struct Sortie {
  @builtin(position) pos: vec4<f32>,
  @location(0) couleur: vec3<f32>,
};

@vertex
fn vs(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>) -> Sortie {
  var o: Sortie;
  o.pos = u.mvp * vec4<f32>(p, 1.0);
  let lum = 0.35 + 0.65 * max(dot(normalize(n), normalize(vec3<f32>(0.4, 0.8, 0.5))), 0.0);
  let base = mix(vec3<f32>(0.04, 0.42, 0.80), vec3<f32>(0.84, 0.12, 0.41), clamp(p.y * 2.0 + 0.5, 0.0, 1.0));
  o.couleur = base * lum;
  return o;
}

@fragment
fn fs(i: Sortie) -> @location(0) vec4<f32> {
  return vec4<f32>(i.couleur, 1.0);
}
