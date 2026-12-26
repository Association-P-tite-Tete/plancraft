// Vue 3D (S06.2) : sommets en mm relatifs à l'origine de la scène, normale de face, couleur du
// matériau. Lumière ambiante plus lumière directionnelle, ombres portées par carte d'ombre
// (filtrage 3 × 3 sur la comparaison de profondeur).

struct Uniforms {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    // Position de la caméra (xyz).
    camera_pos: vec4<f32>,
    // Direction vers la lumière (xyz), part ambiante (w).
    light_dir: vec4<f32>,
    // x : ombres actives, y : taille d'un texel de la carte d'ombre, z : part diffuse,
    // w : décalage de profondeur.
    params: vec4<f32>,
    // Coupe horizontale : altitude (x), active (y). Éclairage d'intérieur (z), 0 dehors.
    cut: vec4<f32>,
};

// Au-dessus de la coupe : non dessiné.
fn is_cut(z: f32) -> bool {
    return u.cut.y > 0.5 && z > u.cut.x;
}

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
// Textures des finitions (S06.9) : une couche par texture, mipmaps, répétition.
@group(0) @binding(3) var textures: texture_2d_array<f32>;
@group(0) @binding(4) var texture_sampler: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) one_sided: f32,
    @location(4) uv: vec2<f32>,
    @location(5) layer: f32,
};

@vertex
fn vs(
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) one_sided: f32,
    @location(4) uv: vec2<f32>,
    @location(5) layer: f32,
) -> Out {
    var o: Out;
    o.position = u.view_proj * vec4<f32>(p, 1.0);
    o.world = p;
    o.normal = n;
    o.color = color;
    o.one_sided = one_sided;
    o.uv = uv;
    o.layer = layer;
    return o;
}

// Teinte des murs et planchers coupés, proche de celle du plan.
const CUT_FILL: vec3<f32> = vec3<f32>(0.24, 0.27, 0.32);

// Part éclairée par la lumière directionnelle (1 : pleine lumière, 0 : ombre).
fn lit(world: vec3<f32>) -> f32 {
    let lp = u.light_view_proj * vec4<f32>(world, 1.0);
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, 0.5 - lp.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || lp.z > 1.0) {
        return 1.0;
    }
    let depth = lp.z - u.params.w;
    let t = u.params.y;
    var sum = 0.0;
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let off = vec2<f32>(f32(i), f32(j)) * t;
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + off, depth);
        }
    }
    return sum / 9.0;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    // Échantillonnée hors de toute branche (dérivées uniformes) ; couche négative : couleur
    // seule (REQ-11). Image en v vers le bas : v inversé pour garder le motif à l'endroit.
    let t = textureSample(
        textures,
        texture_sampler,
        vec2<f32>(i.uv.x, -i.uv.y),
        max(i32(round(i.layer)), 0),
    );
    if (is_cut(i.world.z)) {
        discard;
    }
    var n = normalize(i.normal);
    let to_cam = u.camera_pos.xyz - i.world;
    let facing = dot(n, to_cam);
    // Face à un seul côté (plafond) : invisible de l'autre côté.
    if (abs(i.one_sided - 1.0) < 0.5 && facing < 0.0) {
        discard;
    }
    // Intérieur d'un mur ou d'un plancher ouvert par la coupe : rempli d'une teinte unie.
    if (u.cut.y > 0.5 && i.one_sided > 1.5 && facing < 0.0) {
        return vec4<f32>(CUT_FILL, 1.0);
    }
    // Éclairage des deux côtés : la normale se tourne vers la caméra.
    if (facing < 0.0) {
        n = -n;
    }
    let l = normalize(u.light_dir.xyz);
    let lambert = max(dot(n, l), 0.0);
    var shadow = 1.0;
    if (u.params.x > 0.5 && lambert > 0.0) {
        shadow = lit(i.world);
    }
    // Lumière d'appoint venue du ciel : les faces tournées vers le haut un peu plus claires.
    let sky = 0.08 * (n.z * 0.5 + 0.5);
    let direct = u.light_dir.w + sky + u.params.z * lambert * shadow;
    // Dans une pièce : éclairage d'appoint, plus fort sur les faces vues de face, pour que murs,
    // plafond et sol se distinguent sans source de lumière. Il comble une part de ce qui manque à
    // la pleine lumière : une face au soleil n'en reçoit presque pas et ne brûle pas.
    let fill = u.cut.z * (0.5 + 0.5 * dot(n, normalize(to_cam)));
    let k = direct + fill * max(0.96 - direct, 0.0);
    let base = select(i.color.rgb, t.rgb, i.layer > -0.5);
    return vec4<f32>(min(base * k, vec3<f32>(1.0)), 1.0);
}

struct ShadowOut {
    @builtin(position) position: vec4<f32>,
    @location(0) z: f32,
};

@vertex
fn vs_shadow(@location(0) p: vec3<f32>) -> ShadowOut {
    var o: ShadowOut;
    o.position = u.light_view_proj * vec4<f32>(p, 1.0);
    o.z = p.z;
    return o;
}

@fragment
fn fs_shadow(i: ShadowOut) {
    if (is_cut(i.z)) {
        discard;
    }
}
