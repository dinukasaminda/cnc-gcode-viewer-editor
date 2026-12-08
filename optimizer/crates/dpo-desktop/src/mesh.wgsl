struct Uniforms {
    horizontal: vec4<f32>,
    vertical: vec4<f32>,
    depth: vec4<f32>,
    options: vec4<f32>,
    clip_plane: vec4<f32>,
    // Display-only model rotation rows; identity outside the showroom.
    model_x: vec4<f32>,
    model_y: vec4<f32>,
    model_z: vec4<f32>,
    // x: showroom on, y: table top, z: table radius, w: table spin (rad).
    stage: vec4<f32>,
    // rgb: linear table colour, w: spotlight intensity.
    table: vec4<f32>,
    // x: overlay face count (0 = off), y: deviation tolerance mm, z: shadow radius, w: floating.
    // options.w selects the overlay: 0 symmetry deviation, 1 overhang map.
    heat: vec4<f32>,
    // x: showroom lighting (0 spotlight, 1 soft spread light, 2 no extra light).
    lighting: vec4<f32>,
    // rgb: linear model colour override, w: enabled.
    model_color: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: Uniforms;
@group(0) @binding(1) var<storage, read> selected_faces: array<u32>;
@group(0) @binding(2) var<storage, read> face_deviation: array<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) barycentric: vec3<f32>,
    @location(2) @interpolate(flat) face: f32,
    @location(3) model_position: vec3<f32>,
    @location(4) world_position: vec3<f32>,
    @location(5) world_normal: vec3<f32>,
    @location(6) uv: vec2<f32>,
}

fn project(world: vec3<f32>) -> vec4<f32> {
    let p = vec4<f32>(world, 1.0);
    return vec4<f32>(dot(camera.horizontal, p), dot(camera.vertical, p), dot(camera.depth, p), 1.0);
}

fn rotate(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(camera.model_x.xyz, v), dot(camera.model_y.xyz, v), dot(camera.model_z.xyz, v));
}

@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
                  @location(2) barycentric: vec3<f32>, @location(3) face: f32) -> VertexOutput {
    var out: VertexOutput;
    let world = rotate(position);
    out.position = project(world);
    out.normal = normal;
    out.barycentric = barycentric;
    out.face = face;
    out.model_position = position;
    out.world_position = world;
    out.world_normal = rotate(normal);
    return out;
}

// Unit cylinder (radius 1, top at z = 0, bottom at z = -1) placed under the model.
@vertex fn vs_table(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
                   @location(2) barycentric: vec3<f32>, @location(3) face: f32) -> VertexOutput {
    var out: VertexOutput;
    let radius = camera.stage.z;
    let c = cos(camera.stage.w);
    let s = sin(camera.stage.w);
    let xy = vec2<f32>(c * position.x - s * position.y, s * position.x + c * position.y);
    let world = vec3<f32>(xy * radius, camera.stage.y + position.z * radius * 0.06);
    out.position = project(world);
    out.normal = normal;
    out.barycentric = barycentric;
    out.face = face;
    out.model_position = position;
    out.world_position = world;
    out.world_normal = vec3<f32>(c * normal.x - s * normal.y, s * normal.x + c * normal.y, normal.z);
    return out;
}

const SPOT_POSITION = vec3<f32>(-1.4, -2.0, 4.4);

fn view_direction() -> vec3<f32> {
    return normalize(-camera.depth.xyz);
}

// Spotlight aimed at the table centre, plus camera fill and a soft rim.
fn showroom_light(base: vec3<f32>, world: vec3<f32>, raw_normal: vec3<f32>, gloss: f32) -> vec3<f32> {
    let view = view_direction();
    var n = normalize(raw_normal);
    if dot(n, view) < 0.0 { n = -n; }
    if camera.lighting.x > 1.5 {
        // No extra light: camera-facing shading only.
        return base * (0.3 + 0.7 * max(dot(n, view), 0.0));
    }
    if camera.lighting.x > 0.5 {
        // Soft spread light: broad key, fill and sky terms with no cone or falloff.
        let key = normalize(vec3<f32>(-0.45, -0.65, 0.9));
        let fill = normalize(vec3<f32>(0.75, 0.35, 0.45));
        let sky = 0.5 + 0.5 * n.z;
        let level = camera.table.w;
        let diffuse = (0.7 * max(dot(n, key), 0.0) + 0.3 * max(dot(n, fill), 0.0)) * level;
        let shine = pow(max(dot(n, normalize(key + view)), 0.0), mix(16.0, 48.0, gloss)) * level * mix(0.08, 0.35, gloss);
        let edge = pow(1.0 - max(dot(n, view), 0.0), 3.0) * 0.12;
        return base * (0.22 + 0.18 * sky + diffuse * 0.75) + vec3<f32>(shine + edge);
    }
    let to_light = normalize(SPOT_POSITION - world);
    let aim = vec3<f32>(0.0, 0.0, camera.stage.y);
    let axis = normalize(aim - SPOT_POSITION);
    let cone = smoothstep(cos(0.62), cos(0.28), dot(-to_light, axis));
    let intensity = camera.table.w;
    let diffuse = max(dot(n, to_light), 0.0) * cone * intensity;
    let half_vector = normalize(to_light + view);
    let specular = pow(max(dot(n, half_vector), 0.0), mix(24.0, 96.0, gloss)) * cone * intensity * mix(0.25, 0.9, gloss);
    let fill = 0.16 + 0.14 * max(dot(n, view), 0.0);
    let rim = pow(1.0 - max(dot(n, view), 0.0), 3.0) * 0.22;
    return base * (fill + diffuse * 0.95) + vec3<f32>(specular + rim * 0.6);
}

fn heat_color(deviation: f32, tolerance: f32) -> vec3<f32> {
    let t = deviation / max(tolerance, 0.000001);
    let good = vec3<f32>(0.16, 0.70, 0.42);
    let edge = vec3<f32>(0.96, 0.84, 0.22);
    let bad = vec3<f32>(0.92, 0.20, 0.17);
    if t <= 1.0 { return mix(good, edge, t * t); }
    return mix(edge, bad, clamp((t - 1.0) / 2.0, 0.0, 1.0));
}

@fragment fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let derivatives = max(fwidth(in.barycentric),vec3<f32>(0.00001));
    let edge_distance = in.barycentric / derivatives;
    let edge = 1.0 - smoothstep(0.6,1.4,min(edge_distance.x,min(edge_distance.y,edge_distance.z)));
    let clip_distance = dot(camera.clip_plane, vec4<f32>(in.model_position, 1.0));
    let cut_width = max(fwidth(clip_distance) * 1.5, 0.0001);
    let cutting = dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.0;
    if cutting && clip_distance > 0.0 { discard; }
    let showroom = camera.stage.x > 0.5;
    let light = 0.35 + 0.65 * abs(dot(in.normal,normalize(vec3<f32>(0.3,-0.6,0.8))));
    var albedo = vec3<f32>(0.17,0.69,0.64);
    if camera.model_color.w > 0.5 { albedo = camera.model_color.rgb; }
    var color = albedo * light;
    var selected = in.face == camera.options.y;
    if in.face >= 0.0 && in.face < camera.options.z {
        selected = selected || selected_faces[u32(in.face)] != 0u;
    }
    if camera.options.x == 3.0 {
        albedo = in.normal * 0.5 + vec3<f32>(0.5);
        color = albedo;
    }
    if in.face >= 0.0 && in.face < camera.heat.x {
        let value = face_deviation[u32(in.face)];
        if camera.options.w == 1.0 {
            // Overhang map: pink support landings, purple bridge candidates, blue bed
            // contact, orange to red by severity.
            if value < -2.5 {
                albedo = vec3<f32>(0.96, 0.42, 0.72);
            } else if value < -1.5 {
                albedo = vec3<f32>(0.62, 0.36, 0.92);
            } else if value < 0.0 {
                albedo = mix(albedo, vec3<f32>(0.25, 0.45, 0.95), 0.8);
            }
            if value > 0.0 { albedo = mix(vec3<f32>(1.0, 0.62, 0.15), vec3<f32>(0.88, 0.12, 0.12), value); }
        } else if camera.options.w == 2.0 {
            // Load cases: blue fixed supports, orange loaded faces.
            if value < 0.0 {
                albedo = mix(albedo, vec3<f32>(0.2, 0.5, 0.98), 0.85);
            } else if value > 0.0 {
                albedo = mix(albedo, vec3<f32>(1.0, 0.55, 0.1), 0.85);
            }
        } else {
            albedo = heat_color(value, camera.heat.y);
        }
        color = albedo * light;
    }
    if selected {
        albedo = vec3<f32>(1.0,0.58,0.18);
        color = albedo * (0.65+0.35*light);
    }
    if showroom { color = showroom_light(albedo, in.world_position, in.world_normal, 0.35); }
    if camera.options.x == 1.0 { color = mix(color,vec3<f32>(0.045,0.10,0.13),edge*0.85); }
    if camera.options.x == 2.0 {
        if edge < 0.1 { discard; }
        color = vec3<f32>(0.38,0.87,0.80);
        if selected { color = vec3<f32>(1.0,0.58,0.18); }
    }
    if cutting && abs(clip_distance) < cut_width {
        color = vec3<f32>(1.0, 0.66, 0.25);
    }
    return vec4<f32>(color,1.0);
}

@fragment fn fs_table(in: VertexOutput) -> @location(0) vec4<f32> {
    let base = camera.table.rgb;
    let luminance = dot(base, vec3<f32>(0.2126, 0.7152, 0.0722));
    let gloss = 1.0 - smoothstep(0.05, 0.6, luminance);
    var albedo = base;
    let r = length(in.model_position.xy);
    if in.normal.z > 0.5 {
        // Rim groove and radial ticks make the turntable rotation visible.
        let groove = 1.0 - smoothstep(0.004, 0.012, abs(r - 0.9));
        let angle = atan2(in.model_position.y, in.model_position.x);
        let sector = fract(angle * 12.0 / 6.2831853);
        let tick = (1.0 - smoothstep(0.02, 0.05, abs(sector - 0.5))) * smoothstep(0.93, 0.96, r);
        let mark = mix(vec3<f32>(0.5), vec3<f32>(0.06), step(0.5, luminance));
        albedo = mix(albedo, mark, max(groove, tick) * 0.5);
    } else {
        albedo = albedo * 0.7;
    }
    var color = showroom_light(albedo, in.world_position, in.world_normal, gloss);
    if in.normal.z > 0.5 {
        // Soft contact shadow; floating parts cast a wider, lighter one.
        let floating = camera.heat.w;
        let spread = max(camera.heat.z, 0.001) * mix(0.9, 1.6, floating);
        let shadow = exp(-dot(in.world_position.xy, in.world_position.xy) / (spread * spread));
        color = color * (1.0 - shadow * mix(0.6, 0.35, floating));
    }
    return vec4<f32>(color, 1.0);
}

struct PropUniform {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    // rgb: linear colour, w: selected.
    color: vec4<f32>,
}
@group(1) @binding(0) var<uniform> prop: PropUniform;
@group(2) @binding(0) var prop_texture: texture_2d<f32>;
@group(2) @binding(1) var prop_sampler: sampler;

// Reference models map local millimetres into the model's normalized display frame.
@vertex fn vs_prop(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
                  @location(2) barycentric: vec3<f32>, @location(3) uv: vec2<f32>) -> VertexOutput {
    var out: VertexOutput;
    let p = vec4<f32>(position, 1.0);
    let display = vec3<f32>(dot(prop.x, p), dot(prop.y, p), dot(prop.z, p));
    let n = normalize(vec3<f32>(dot(prop.x.xyz, normal), dot(prop.y.xyz, normal), dot(prop.z.xyz, normal)));
    let world = rotate(display);
    out.position = project(world);
    out.normal = n;
    out.barycentric = barycentric;
    out.face = -3.0;
    out.uv = uv;
    out.model_position = display;
    out.world_position = world;
    out.world_normal = rotate(n);
    return out;
}

@fragment fn fs_prop(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample before any discard so derivatives stay in uniform control flow.
    let texel = textureSample(prop_texture, prop_sampler, in.uv);
    let clip_distance = dot(camera.clip_plane, vec4<f32>(in.model_position, 1.0));
    if dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.0 && clip_distance > 0.0 { discard; }
    let derivatives = max(fwidth(in.barycentric), vec3<f32>(0.00001));
    let edge_distance = in.barycentric / derivatives;
    let edge = 1.0 - smoothstep(0.6, 1.4, min(edge_distance.x, min(edge_distance.y, edge_distance.z)));
    let base = prop.color.rgb * texel.rgb;
    var color = base * (0.35 + 0.65 * abs(dot(in.normal, normalize(vec3<f32>(0.3, -0.6, 0.8)))));
    if camera.stage.x > 0.5 { color = showroom_light(base, in.world_position, in.world_normal, 0.2); }
    if camera.options.x == 1.0 { color = mix(color, base * 0.35, edge * 0.6); }
    if camera.options.x == 2.0 && edge < 0.1 { discard; }
    if prop.color.w > 0.5 { color = mix(color, vec3<f32>(1.0, 0.58, 0.18), edge * 0.9); }
    return vec4<f32>(color, 1.0);
}

@fragment fn fs_bounds() -> @location(0) vec4<f32> { return vec4<f32>(0.40,0.49,0.59,1.0); }

// Display cap vertices already lie on the active plane; do not clip them again.
// fwidth keeps hatch lines antialiased at different camera zoom levels.
@fragment fn fs_cap(in: VertexOutput) -> @location(0) vec4<f32> {
    let stripe = dot(in.model_position, vec3<f32>(1.0, 1.0, 1.0)) * 18.0;
    let distance = abs(fract(stripe) - 0.5);
    let width = max(fwidth(stripe), 0.001);
    let hatch = 1.0 - smoothstep(0.06, 0.06 + width, distance);
    let color = mix(vec3<f32>(0.88, 0.52, 0.20), vec3<f32>(0.45, 0.25, 0.10), hatch * 0.6);
    return vec4<f32>(color, 1.0);
}
