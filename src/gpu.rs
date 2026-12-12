//! Thin WebGL2 renderer: one lit shader, one depth shader, one shadow map.

use glam::{Mat3, Mat4, Vec3};
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::geom::MeshData;

pub const SHADOW_SIZE: i32 = 2048;

const COLOR_VS: &str = r#"#version 300 es
precision highp float;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec3 a_color;
layout(location = 3) in vec2 a_uv;
layout(location = 4) in vec3 a_material;

uniform mat4 u_mvp;
uniform mat4 u_model;
uniform mat4 u_light_vp;
uniform mat3 u_normal_mat;
uniform float u_pose;
uniform float u_sway;
uniform float u_wind;
uniform float u_time;

out vec3 v_normal;
out vec3 v_color;
out vec3 v_world;
out vec4 v_shadow_clip;
out vec2 v_uv;
out vec3 v_material;

void main() {
    vec3 pos = a_pos;
    // Broadleaf foliage. Material 5, height weight in x, phase in y.
    if (a_material.z > 4.5 && a_material.z < 6.0 && u_wind > 0.5) {
        float h = clamp(a_material.x, 0.0, 1.0);
        float phase = a_material.y * 6.2831853;
        float bend = h * h;
        pos.x += sin(u_time * 0.75 + phase) * 0.055 * bend;
        pos.z += cos(u_time * 0.52 + phase * 1.4) * 0.038 * bend;
    }
    // Standing crowd only. A slow sway and a smaller head turn, both
    // periodic on the 360 s clock so the fold does not pop.
    if (u_sway > 0.5) {
        float phase = u_pose * 2.5132742 + a_pos.x * 2.2 + a_pos.z * 1.4;
        float above = clamp((a_pos.y - 0.62) / 0.78, 0.0, 1.0);
        float crown = smoothstep(0.58, 1.0, above);
        float turn = sin(u_pose * 1.0471976 + a_pos.x * 1.7);
        pos.x += sin(phase) * 0.014 * above + turn * 0.018 * crown;
        pos.z += turn * 0.01 * crown;
    }
    vec4 world = u_model * vec4(pos, 1.0);
    v_world = world.xyz;
    v_normal = u_normal_mat * a_normal;
    v_color = a_color;
    v_uv = a_uv;
    v_material = a_material;
    v_shadow_clip = u_light_vp * world;
    gl_Position = u_mvp * vec4(pos, 1.0);
}
"#;

const COLOR_FS: &str = r#"#version 300 es
precision highp float;
precision highp sampler2DShadow;

in vec3 v_normal;
in vec3 v_color;
in vec3 v_world;
in vec4 v_shadow_clip;
in vec2 v_uv;
in vec3 v_material;

uniform mat4 u_model;

uniform sampler2DShadow u_shadow;
uniform sampler2D u_albedo;
uniform vec3 u_light_dir;
uniform vec3 u_camera;
uniform vec3 u_fog_color;
uniform vec2 u_shadow_texel;
uniform float u_mode;
uniform vec3 u_tint;
uniform float u_alpha;
uniform float u_use_tex;
uniform float u_time;

out vec4 frag_color;

float shadow_visibility(vec4 clip) {
    vec3 p = clip.xyz / clip.w;
    p = p * 0.5 + 0.5;
    if (p.x < 0.0 || p.x > 1.0 || p.y < 0.0 || p.y > 1.0 || p.z > 1.0) {
        return 1.0;
    }
    // A little bias, plus a 3x3 PCF, keeps the stylised shadows soft.
    float bias = 0.0022;
    float sum = 0.0;
    for (int x = -1; x <= 1; x++) {
        for (int y = -1; y <= 1; y++) {
            vec2 uv = p.xy + vec2(float(x), float(y)) * u_shadow_texel * 1.4;
            sum += texture(u_shadow, vec3(uv, p.z - bias));
        }
    }
    return sum / 9.0;
}

vec3 sky_srgb(float up) {
    vec3 zenith = vec3(0.34, 0.60, 0.90);
    vec3 midc = vec3(0.50, 0.74, 0.94);
    vec3 horizon = vec3(0.97, 0.87, 0.74);
    float t = clamp(up * 2.4, 0.0, 1.0);
    t = t * t * (3.0 - 2.0 * t);
    if (t < 0.35) {
        return mix(horizon, midc, t / 0.35);
    }
    return mix(midc, zenith, (t - 0.35) / 0.65);
}

float hash21(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * vnoise(p);
        p = p * 2.03 + vec2(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

// Thin high cloud. `time` is epoch seconds reduced in f64, so it does not
// jump when the train cycle folds and does not crawl from a huge float.
vec3 cirrus(vec3 dir, vec3 sky, float time) {
    float up = max(dir.y, 0.0);
    vec2 uv = dir.xz / max(up, 0.18);
    vec2 drift = vec2(time * 0.0035, time * 0.0011);
    float broad = vnoise(uv * 0.42 + drift * 0.4);
    float fine = fbm(uv * 0.9 + drift);
    float n = fine * 0.62 + broad * 0.38;
    // Soft threshold: about a quarter of the sky, no hard speckle.
    float cover = smoothstep(0.52, 0.74, n);
    cover *= smoothstep(0.04, 0.32, up);
    vec3 wisp = pow(vec3(0.93, 0.95, 0.98), vec3(2.2));
    return mix(sky, wisp, cover * 0.36);
}

bool coach_window(vec2 p) {
    for (int i = 0; i < 3; i++) {
        float cx = -3.55 - float(i) * 4.60;
        if (abs(p.y - 1.16) < 0.15) {
            for (int d = 0; d < 4; d++) {
                if (abs(p.x - (cx - 1.44 + float(d) * 0.96)) < 0.10) {
                    return true;
                }
            }
            for (int q = 0; q < 3; q++) {
                if (abs(p.x - (cx - 0.96 + float(q) * 0.96)) < 0.11) {
                    return true;
                }
            }
        }
    }
    return false;
}

// Cab openings. Side panes sit at |z| = 0.597, spectacles at x = -0.353,
// the rear pane at x = -1.547.
bool cab_side_window(vec2 p) {
    return abs(p.x + 0.95) < 0.26 && abs(p.y - 1.22) < 0.18;
}

bool cab_front_window(vec2 yz) {
    return abs(yz.x - 1.22) < 0.16 && (abs(yz.y - 0.22) < 0.11 || abs(yz.y + 0.22) < 0.11);
}

bool cab_rear_window(vec2 yz) {
    return abs(yz.x - 1.18) < 0.16 && abs(yz.y) < 0.22;
}

vec3 glass_color(vec3 n, vec3 world) {
    vec3 to_cam = normalize(u_camera - world);
    if (dot(n, to_cam) < 0.0) {
        n = -n;
    }
    vec3 incident = -to_cam;
    vec3 refl = reflect(incident, n);
    vec3 sky = pow(sky_srgb(refl.y), vec3(2.2));
    // Darkened grass and ballast. From above, the pane mostly shows this.
    vec3 ground = pow(vec3(0.20, 0.24, 0.15), vec3(2.2));
    vec3 env = refl.y >= 0.0 ? sky : ground;
    float facing = clamp(dot(n, to_cam), 0.0, 1.0);
    float fresnel = 0.04 + 0.96 * pow(1.0 - facing, 5.0);
    vec3 interior = pow(vec3(0.09, 0.11, 0.10), vec3(2.2));
    vec3 through = interior;
    mat3 rot = transpose(mat3(u_model));
    vec3 local = rot * (world - u_model[3].xyz);
    vec3 local_dir = rot * normalize(world - u_camera);
    vec3 n_local = normalize(rot * n);
    bool through_hit = false;
    if (abs(n_local.z) >= abs(n_local.x) && abs(local_dir.z) > 1e-4) {
        float side = local.z >= 0.0 ? 1.0 : -1.0;
        bool cab = cab_side_window(local.xy);
        float z_far = -side * (cab ? 0.597 : 0.597);
        float travel = (z_far - local.z) / local_dir.z;
        if (travel > 0.0) {
            vec2 exit_p = local.xy + local_dir.xy * travel;
            through_hit = cab ? cab_side_window(exit_p) : coach_window(exit_p);
        }
    } else if (abs(local_dir.x) > 1e-4) {
        bool front = n_local.x > 0.0;
        float x_far = front ? -1.547 : -0.353;
        float travel = (x_far - local.x) / local_dir.x;
        if (travel > 0.0) {
            vec2 exit_yz = local.yz + local_dir.yz * travel;
            through_hit = front ? cab_rear_window(exit_yz) : cab_front_window(exit_yz);
        }
    }
    if (through_hit) {
        vec3 ahead = normalize(world - u_camera);
        vec3 far_col = ahead.y >= 0.0 ? pow(sky_srgb(ahead.y), vec3(2.2)) : ground;
        through = far_col * 0.78;
    }
    vec3 color = mix(through, env, fresnel);
    float vis = shadow_visibility(v_shadow_clip);
    color *= mix(0.62, 1.0, vis);
    return color;
}

float slate_hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Integral of a periodic pulse of `width` starting at each multiple of `period`.
// Box-filtering this gives a mortar line that turns into its mean coverage
// once the line is thinner than a pixel, including at a grazing angle.
float pulse_integral(float x, float period, float width) {
    float cells = floor(x / period);
    float within = x - cells * period;
    return cells * width + min(within, width);
}

float pulse_coverage(float coord, float period, float width, float fw) {
    fw = max(fw, 1e-5);
    float a = coord - 0.5 * fw;
    float b = coord + 0.5 * fw;
    return (pulse_integral(b, period, width) - pulse_integral(a, period, width)) / fw;
}

// Full contrast above `hi` pixels per feature, gone by `lo`.
float pixel_keep(float feature, float fw, float lo, float hi) {
    return smoothstep(lo, hi, feature / max(fw, 1e-5));
}

// Axes on the roof plane. Up-slope follows the steepest rise. A flat ridge
// cap has no slope, so its courses run across the ridge instead.
void roof_axes(vec3 n, out vec3 up_slope, out vec3 along) {
    vec3 slope = vec3(0.0, 1.0, 0.0) - n * n.y;
    if (dot(slope, slope) < 0.006) {
        up_slope = vec3(0.0, 0.0, 1.0);
        along = vec3(1.0, 0.0, 0.0);
    } else {
        up_slope = normalize(slope);
        along = normalize(cross(n, up_slope));
    }
}

// Welsh slate. Courses are about 0.25 m of exposure (0.195 scene units,
// since 1.12 units is the 1.435 m gauge). Joints and the per-slate tint
// each fade from their own screen-space size, so a distant roof goes flat
// before the courses can moiré.
void roof_surface(vec3 world, float material, inout vec3 n, inout vec3 albedo, inout float gloss) {
    vec3 up_s;
    vec3 along;
    roof_axes(n, up_s, along);
    bool iron = material > 3.5;
    bool ridge = !iron && material > 2.2;
    // Slate exposure is about a brick-course and a half, so a roof reads as
    // many small courses rather than a few panes. Ridge tiles run across the cap.
    float course = iron ? (0.075 * 1.12 / 1.435) : (ridge ? 0.055 : 0.068);
    float width = iron ? course : (ridge ? 0.12 : 0.11);
    float v = dot(world, up_s);
    float u = dot(world, along);
    float v_fw = max(fwidth(v), 1e-4);
    float u_fw = max(fwidth(u), 1e-4);
    float keep_v = pixel_keep(course, v_fw, 1.0, 3.0);
    float keep_u = pixel_keep(width, u_fw, 1.0, 3.0);
    // Tint drops out before the joints: it is noise by the time a slate is a few pixels.
    float hash_keep = min(
        pixel_keep(course, v_fw, 4.0, 10.0),
        pixel_keep(width, u_fw, 4.0, 10.0)
    );

    if (iron) {
        float phase = v / course * 6.2831853;
        float fw_phase = v_fw / course * 6.2831853;
        float sinc = fw_phase < 1e-2 ? 1.0 : sin(fw_phase * 0.5) / (fw_phase * 0.5);
        float wave = sin(phase) * sinc * keep_v;
        vec3 tone = vec3(0.62, 0.64, 0.62) * (0.78 + 0.22 * wave);
        albedo = pow(tone, vec3(2.2));
        n = normalize(n + up_s * cos(phase) * sinc * 0.5 * keep_v);
        gloss = mix(0.05, 0.02, 1.0 - keep_v);
        return;
    }

    float course_i = floor(v / course);
    float stagger = mod(course_i, 2.0) * 0.5 * width;
    float along_f = (u + stagger) / width;
    float slate_i = floor(along_f);
    float h = slate_hash(vec2(course_i, slate_i));
    float h2 = slate_hash(vec2(slate_i + 17.0, course_i * 0.37));
    vec3 blue = vec3(0.40, 0.46, 0.54);
    vec3 purple = vec3(0.46, 0.40, 0.50);
    vec3 average = ridge ? vec3(0.30, 0.32, 0.36) : vec3(0.42, 0.45, 0.50);
    vec3 tone = mix(blue, purple, smoothstep(0.25, 0.75, h));
    tone *= mix(0.90, 1.06, h2);
    tone = mix(average, tone, hash_keep);
    // Box-filtered lip under each course, and the staggered perpend.
    float lip_w = course * 0.07;
    float lip = pulse_coverage(v, course, lip_w, v_fw);
    lip = mix(0.0, lip, keep_v);
    float seam = pulse_coverage(u + stagger, width, width * 0.04, u_fw);
    seam = mix(0.0, seam, keep_u);
    tone *= mix(1.0, 0.58, lip);
    tone *= mix(1.0, 0.78, seam);
    if (ridge) {
        tone *= vec3(0.86, 0.87, 0.90);
    }
    albedo = pow(tone, vec3(2.2));
    float tilt = keep_v * (0.45 - fract(v / course)) * 0.55 * (1.0 - lip);
    n = normalize(n + up_s * tilt);
    gloss = mix(0.004, 0.018, h2) * hash_keep;
}

// Flemish bond. 75 mm courses, 215 mm stretchers, 102.5 mm headers, 10 mm
// joints, at 1.12 units per 1.435 m. Headers sit on the middle of the
// stretcher below. Courses follow world height so they run through corners.
void brick_surface(vec3 world, float material, inout vec3 n, inout vec3 albedo, inout float gloss) {
    vec3 nrm = normalize(n);
    vec3 side = abs(nrm.z) >= abs(nrm.x) ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 0.0, 1.0);
    float u = dot(world, side);
    float v = world.y;
    float metre = 1.12 / 1.435;
    float course = 0.075 * metre;
    float joint = 0.010 * metre;
    float stretcher = 0.225 * metre;
    float header = 0.1125 * metre;
    float repeat_w = stretcher + header;
    // Separate footprints. A grazing wall makes u_fw large while v_fw stays
    // small, so the perpends drop out before the bed joints do.
    float v_fw = max(fwidth(v), 1e-5);
    float u_fw = max(fwidth(u), 1e-5);
    float bed_keep = pixel_keep(course, v_fw, 1.0, 3.0);
    float vert_keep = pixel_keep(header, u_fw, 1.0, 3.0);
    // Per-brick colour is the first thing to alias, so it fades while joints are still crisp.
    float hash_keep = min(
        pixel_keep(course, v_fw, 4.0, 10.0),
        pixel_keep(header, u_fw, 4.0, 10.0)
    );

    bool gauged = material > 3.3;
    float course_i = floor(v / course);
    // Half a repeat puts the next course's header over the stretcher below.
    float shift = gauged ? 0.0 : mod(course_i, 2.0) * repeat_w * 0.5;
    float along = u + shift;
    float pos = mod(along, repeat_w);
    if (pos < 0.0) {
        pos += repeat_w;
    }

    float bed = pulse_coverage(v, course, joint, v_fw);
    bed = mix(joint / course, bed, bed_keep);
    float hair = pulse_coverage(v, course, joint * 0.35, v_fw) * bed_keep;
    float vert;
    float vert_mean;
    if (gauged) {
        vert = pulse_coverage(u, header, joint, u_fw);
        vert_mean = joint / header;
    } else {
        float left = pulse_coverage(along, repeat_w, joint, u_fw);
        float mid = pulse_coverage(along - stretcher, repeat_w, joint, u_fw);
        vert = clamp(left + mid, 0.0, 1.0);
        vert_mean = min(2.0 * joint / repeat_w, 1.0);
    }
    vert = mix(vert_mean, vert, vert_keep);
    float mortar = clamp(max(bed, vert), 0.0, 1.0);

    float header_amt = gauged ? 0.0 : smoothstep(stretcher - u_fw, stretcher + u_fw, pos);
    float brick_i = floor(along / repeat_w);
    float h = slate_hash(vec2(course_i, brick_i + header_amt * 19.0));
    bool stock = v_color.r > 0.55 && v_color.g > v_color.r * 0.72 && v_color.b < v_color.g * 0.85;
    vec3 lo = stock ? vec3(0.70, 0.56, 0.30) : vec3(0.42, 0.15, 0.11);
    vec3 hi = stock ? vec3(0.88, 0.74, 0.44) : vec3(0.64, 0.26, 0.17);
    if (gauged) {
        lo = vec3(0.40, 0.12, 0.09);
        hi = vec3(0.55, 0.18, 0.13);
        stock = false;
    }
    vec3 mean = 0.5 * (lo + hi) * 0.94;
    vec3 varied = mix(lo, hi, h);
    varied *= mix(1.0, 0.88, header_amt);
    vec3 brick = mix(mean, varied, hash_keep);
    bool plinth = (material > 3.05 && material < 3.28) || (v < 0.42 && !gauged);
    if (plinth) {
        brick *= 0.74;
    }
    vec3 mortar_col = stock ? vec3(0.80, 0.76, 0.66) : vec3(0.74, 0.70, 0.64);
    vec3 tone = mix(brick, mortar_col, mortar);
    tone *= mix(1.0, 0.80, hair);
    albedo = pow(tone, vec3(2.2));
    n = normalize(nrm + vec3(0.0, -0.5, 0.0) * hair - nrm * vert * vert_keep * 0.28);
    gloss = (gauged ? 0.02 : 0.008) * hash_keep;
}

void main() {
    if (u_mode > 2.5) {
        frag_color = vec4(u_tint * u_alpha, u_alpha);
        return;
    }
    vec3 albedo = pow(clamp(v_color, 0.0, 1.0), vec3(2.2));
    vec3 n_lit = normalize(v_normal);
    bool foliage = v_material.z > 4.5 && v_material.z < 6.0;
    float gloss = foliage ? 0.0 : max(v_material.x, 0.0);
    // Brick and roofs. Foliage is material 5 and keeps its own colour.
    if (u_mode < 0.5 && v_material.z > 1.5 && v_material.z < 4.5) {
        if (v_material.z > 2.85 && v_material.z < 3.7) {
            brick_surface(v_world, v_material.z, n_lit, albedo, gloss);
        } else {
            roof_surface(v_world, v_material.z, n_lit, albedo, gloss);
        }
    }
    vec3 color;
    float frag_alpha = u_alpha;
    if (u_mode > 1.5) {
        vec3 dir = normalize(v_world - u_camera);
        vec3 sun_dir = normalize(u_light_dir);
        float sun = pow(max(dot(dir, sun_dir), 0.0), 160.0);
        float glow = pow(max(dot(dir, sun_dir), 0.0), 7.0);
        color = albedo;
        color = cirrus(dir, color, u_time);
        color += vec3(1.0, 0.96, 0.84) * sun;
        color += vec3(1.0, 0.78, 0.52) * glow * 0.28;
    } else {
        if (u_mode < 0.5 && v_material.z > 1.2 && v_material.z < 1.5) {
            // Station glazing. Dark, a little reflective, and open enough
            // that the booking hall behind the pane still reads.
            vec3 n = n_lit;
            vec3 view = normalize(u_camera - v_world);
            float facing = clamp(abs(dot(n, view)), 0.0, 1.0);
            float fresnel = 0.10 + 0.70 * pow(1.0 - facing, 4.0);
            vec3 sky = pow(sky_srgb(clamp(view.y, 0.0, 1.0)), vec3(2.2));
            vec3 tint = pow(vec3(0.62, 0.74, 0.80), vec3(2.2));
            color = mix(tint, sky, fresnel * 0.55);
            frag_alpha = 0.12 + fresnel * 0.30;
        } else if (u_mode < 0.5 && v_material.z > 5.5 && v_material.z < 6.5) {
            vec3 n = n_lit;
            float rip = sin(v_world.x * 1.6 + u_time * 0.7) * sin(v_world.z * 1.25 - u_time * 0.55);
            n = normalize(n + vec3(rip, 0.0, cos(v_world.z * 1.05 + u_time * 0.45)) * 0.07);
            vec3 view = normalize(u_camera - v_world);
            float facing = clamp(dot(n, view), 0.0, 1.0);
            float fresnel = 0.05 + 0.62 * pow(1.0 - facing, 4.0);
            vec3 sky = pow(sky_srgb(clamp(reflect(-view, n).y, 0.0, 1.0)), vec3(2.2));
            vec3 deep = pow(vec3(0.04, 0.14, 0.16), vec3(2.2));
            color = mix(deep, sky, fresnel);
        } else if (u_mode < 0.5 && v_material.z > 0.5 && v_material.z < 1.5) {
            color = glass_color(normalize(v_normal), v_world);
        } else if (u_mode < 0.5) {
            vec3 n = n_lit;
            vec3 l = normalize(u_light_dir);
            float wrap = foliage ? 0.45 : clamp(v_material.y, 0.0, 0.85);
            float ndotl = clamp((dot(n, l) + wrap) / (1.0 + wrap), 0.0, 1.0);
            float hemi = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
            vec3 ambient = mix(vec3(0.30, 0.28, 0.20), vec3(0.40, 0.48, 0.52), hemi);
            float vis = shadow_visibility(v_shadow_clip);
            vec3 sun = vec3(1.05, 0.98, 0.86) * ndotl * vis;
            vec3 base = albedo;
            if (u_use_tex > 0.5) {
                base = pow(texture(u_albedo, v_uv).rgb, vec3(2.2));
            }
            base *= pow(clamp(u_tint, vec3(0.0), vec3(1.0)), vec3(2.2));
            color = base * (ambient + sun);
            vec3 view = normalize(u_camera - v_world);
            float spec = pow(max(dot(n, normalize(l + view)), 0.0), 22.0) * gloss * vis;
            color += spec * vec3(1.0, 0.98, 0.94);
        } else if (u_mode > 1.38 && u_mode < 1.48) {
            // Cumulus. Wrapped sun, cool belly, soft rim, no specular.
            vec3 n = normalize(v_normal);
            vec3 view = normalize(u_camera - v_world);
            vec3 l = normalize(u_light_dir);
            float wrap = 0.62;
            float ndotl = clamp((dot(n, l) + wrap) / (1.0 + wrap), 0.0, 1.0);
            vec3 belly = vec3(0.38, 0.46, 0.58);
            vec3 top = vec3(0.98, 0.96, 0.91);
            vec3 lit = mix(belly, top, ndotl);
            lit = mix(lit, belly, smoothstep(0.45, -0.35, n.y));
            color = lit;
            float edge = smoothstep(0.02, 0.62, abs(dot(n, view)));
            frag_alpha = edge;
        } else if (u_mode > 1.05 && u_mode < 1.35) {
            // Smoke. Feather the silhouette and wrap the light so a puff
            // reads as a soft cloud rather than a glassy ball.
            vec3 n = normalize(v_normal);
            vec3 v = normalize(u_camera - v_world);
            vec3 l = normalize(u_light_dir);
            float wrap = 0.65;
            float ndotl = clamp((dot(n, l) + wrap) / (1.0 + wrap), 0.0, 1.0);
            vec3 lit = mix(vec3(0.58, 0.59, 0.60), vec3(0.98, 0.98, 0.97), ndotl);
            float dense = clamp(u_alpha * 1.4, 0.0, 1.0);
            lit = mix(lit, vec3(0.72, 0.73, 0.74), dense * 0.35);
            color = lit;
            float edge = smoothstep(0.0, 0.72, abs(dot(n, v)));
            frag_alpha = u_alpha * edge;
        } else {
            color = albedo;
        }
        float dist = distance(v_world, u_camera);
        float fog = smoothstep(58.0, 145.0, dist);
        color = mix(color, pow(u_fog_color, vec3(2.2)), fog);
    }
    frag_color = vec4(pow(max(color, vec3(0.0)), vec3(1.0 / 2.2)), frag_alpha);
}
"#;

const DEPTH_VS: &str = r#"#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
uniform mat4 u_mvp;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

const DEPTH_FS: &str = r#"#version 300 es
precision highp float;
void main() {}
"#;

pub struct GpuMesh {
    vao: WebGlVertexArrayObject,
    index_count: i32,
}

struct ColorProgram {
    program: WebGlProgram,
    mvp: WebGlUniformLocation,
    model: WebGlUniformLocation,
    normal_mat: WebGlUniformLocation,
    light_vp: WebGlUniformLocation,
    light_dir: WebGlUniformLocation,
    camera: WebGlUniformLocation,
    fog: WebGlUniformLocation,
    mode: WebGlUniformLocation,
    shadow: WebGlUniformLocation,
    shadow_texel: WebGlUniformLocation,
    tint: WebGlUniformLocation,
    alpha: WebGlUniformLocation,
    albedo: WebGlUniformLocation,
    use_tex: WebGlUniformLocation,
    time: WebGlUniformLocation,
    wind: WebGlUniformLocation,
    pose: WebGlUniformLocation,
    sway: WebGlUniformLocation,
}

pub struct Renderer {
    gl: Gl,
    color: ColorProgram,
    depth_program: WebGlProgram,
    depth_mvp: WebGlUniformLocation,
    shadow_fb: WebGlFramebuffer,
    shadow_tex: WebGlTexture,
}

pub struct FrameUniforms {
    pub view_proj: Mat4,
    pub light_vp: Mat4,
    pub light_dir: Vec3,
    pub camera: Vec3,
    pub fog: [f32; 3],
    /// Epoch seconds reduced to a modest range, for the high-cloud drift.
    pub cirrus_time: f32,
    /// 0 under reduced motion, so broadleaf crowns stay still.
    pub wind: f32,
}

impl Renderer {
    pub fn new(gl: Gl) -> Result<Self, wasm_bindgen::JsValue> {
        let color_program = link(&gl, COLOR_VS, COLOR_FS)?;
        let depth_program = link(&gl, DEPTH_VS, DEPTH_FS)?;
        gl.use_program(Some(&color_program));
        let color = ColorProgram {
            mvp: loc(&gl, &color_program, "u_mvp")?,
            model: loc(&gl, &color_program, "u_model")?,
            normal_mat: loc(&gl, &color_program, "u_normal_mat")?,
            light_vp: loc(&gl, &color_program, "u_light_vp")?,
            light_dir: loc(&gl, &color_program, "u_light_dir")?,
            camera: loc(&gl, &color_program, "u_camera")?,
            fog: loc(&gl, &color_program, "u_fog_color")?,
            mode: loc(&gl, &color_program, "u_mode")?,
            shadow: loc(&gl, &color_program, "u_shadow")?,
            shadow_texel: loc(&gl, &color_program, "u_shadow_texel")?,
            tint: loc(&gl, &color_program, "u_tint")?,
            alpha: loc(&gl, &color_program, "u_alpha")?,
            albedo: loc(&gl, &color_program, "u_albedo")?,
            use_tex: loc(&gl, &color_program, "u_use_tex")?,
            time: loc(&gl, &color_program, "u_time")?,
            wind: loc(&gl, &color_program, "u_wind")?,
            pose: loc(&gl, &color_program, "u_pose")?,
            sway: loc(&gl, &color_program, "u_sway")?,
            program: color_program,
        };
        gl.uniform1i(Some(&color.albedo), 1);
        gl.uniform1f(Some(&color.use_tex), 0.0);
        gl.use_program(Some(&depth_program));
        let depth_mvp = loc(&gl, &depth_program, "u_mvp")?;

        let shadow_tex = gl
            .create_texture()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create shadow texture"))?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&shadow_tex));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::DEPTH_COMPONENT24 as i32,
            SHADOW_SIZE,
            SHADOW_SIZE,
            0,
            Gl::DEPTH_COMPONENT,
            Gl::UNSIGNED_INT,
            None,
        )?;
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(
            Gl::TEXTURE_2D,
            Gl::TEXTURE_COMPARE_MODE,
            Gl::COMPARE_REF_TO_TEXTURE as i32,
        );
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_COMPARE_FUNC, Gl::LEQUAL as i32);

        let shadow_fb = gl.create_framebuffer().ok_or_else(|| {
            wasm_bindgen::JsValue::from_str("could not create shadow framebuffer")
        })?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&shadow_fb));
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::DEPTH_ATTACHMENT,
            Gl::TEXTURE_2D,
            Some(&shadow_tex),
            0,
        );
        let draw_buffers = js_sys::Uint32Array::new_with_length(1);
        draw_buffers.set_index(0, Gl::NONE);
        gl.draw_buffers(draw_buffers.unchecked_ref());
        let status = gl.check_framebuffer_status(Gl::FRAMEBUFFER);
        if status != Gl::FRAMEBUFFER_COMPLETE {
            return Err(wasm_bindgen::JsValue::from_str(&format!(
                "shadow framebuffer incomplete ({status})"
            )));
        }
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.bind_texture(Gl::TEXTURE_2D, None);

        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.enable(Gl::CULL_FACE);
        gl.cull_face(Gl::BACK);
        gl.clear_color(0.62, 0.78, 0.90, 1.0);

        Ok(Self {
            gl,
            color,
            depth_program,
            depth_mvp,
            shadow_fb,
            shadow_tex,
        })
    }

    pub fn upload(&self, mesh: &MeshData) -> Result<GpuMesh, wasm_bindgen::JsValue> {
        let gl = &self.gl;
        let vao = gl
            .create_vertex_array()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create vertex array"))?;
        let vbo = gl
            .create_buffer()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create vertex buffer"))?;
        let ibo = gl
            .create_buffer()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create index buffer"))?;

        gl.bind_vertex_array(Some(&vao));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vbo));
        let vertices = js_sys::Float32Array::new_with_length(mesh.vertices.len() as u32);
        vertices.copy_from(&mesh.vertices);
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &vertices, Gl::STATIC_DRAW);

        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&ibo));
        let indices = js_sys::Uint32Array::new_with_length(mesh.indices.len() as u32);
        indices.copy_from(&mesh.indices);
        gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &indices, Gl::STATIC_DRAW);

        let stride = 12 * 4;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 3, Gl::FLOAT, false, stride, 12);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_with_i32(2, 3, Gl::FLOAT, false, stride, 24);
        gl.enable_vertex_attrib_array(4);
        gl.vertex_attrib_pointer_with_i32(4, 3, Gl::FLOAT, false, stride, 36);
        gl.bind_vertex_array(None);

        // Keep the buffers alive via the VAO; also stash them on the JS objects
        // so a strict GC cannot collect buffers still referenced by the VAO.
        let _keep_alive: (WebGlBuffer, WebGlBuffer) = (vbo, ibo);
        std::mem::forget(_keep_alive);

        Ok(GpuMesh {
            vao,
            index_count: mesh.indices.len() as i32,
        })
    }

    pub fn begin_shadow(&self) {
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.shadow_fb));
        gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        gl.enable(Gl::POLYGON_OFFSET_FILL);
        gl.polygon_offset(2.0, 3.0);
        gl.cull_face(Gl::BACK);
        gl.use_program(Some(&self.depth_program));
        // The shadow texture is the draw target; it must not stay bound.
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, None);
    }

    pub fn draw_depth(&self, mesh: &GpuMesh, mvp: &Mat4) {
        let gl = &self.gl;
        gl.uniform_matrix4fv_with_f32_array(Some(&self.depth_mvp), false, &mvp.to_cols_array());
        gl.bind_vertex_array(Some(&mesh.vao));
        gl.draw_elements_with_i32(Gl::TRIANGLES, mesh.index_count, Gl::UNSIGNED_INT, 0);
    }

    pub fn begin_color(&self, width: i32, height: i32, uniforms: &FrameUniforms) {
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, width, height);
        gl.disable(Gl::POLYGON_OFFSET_FILL);
        gl.cull_face(Gl::BACK);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        gl.use_program(Some(&self.color.program));
        gl.uniform_matrix4fv_with_f32_array(
            Some(&self.color.light_vp),
            false,
            &uniforms.light_vp.to_cols_array(),
        );
        gl.uniform3f(
            Some(&self.color.light_dir),
            uniforms.light_dir.x,
            uniforms.light_dir.y,
            uniforms.light_dir.z,
        );
        gl.uniform3f(
            Some(&self.color.camera),
            uniforms.camera.x,
            uniforms.camera.y,
            uniforms.camera.z,
        );
        gl.uniform3f(
            Some(&self.color.fog),
            uniforms.fog[0],
            uniforms.fog[1],
            uniforms.fog[2],
        );
        let texel = 1.0 / SHADOW_SIZE as f32;
        gl.uniform2f(Some(&self.color.shadow_texel), texel, texel);
        gl.uniform1i(Some(&self.color.shadow), 0);
        gl.uniform1i(Some(&self.color.albedo), 1);
        gl.uniform1f(Some(&self.color.use_tex), 0.0);
        gl.uniform3f(Some(&self.color.tint), 1.0, 1.0, 1.0);
        gl.uniform1f(Some(&self.color.alpha), 1.0);
        gl.uniform1f(Some(&self.color.time), uniforms.cirrus_time);
        gl.uniform1f(Some(&self.color.wind), uniforms.wind);
        gl.uniform1f(Some(&self.color.pose), 0.0);
        gl.uniform1f(Some(&self.color.sway), 0.0);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.shadow_tex));
    }

    /// A lamp that ignores lighting. `alpha` below 1 is drawn additively as a glow.
    pub fn draw_emissive(
        &self,
        mesh: &GpuMesh,
        model: &Mat4,
        view_proj: &Mat4,
        color: [f32; 3],
        alpha: f32,
    ) {
        let gl = &self.gl;
        let glow = alpha < 0.99;
        if glow {
            gl.enable(Gl::BLEND);
            gl.blend_func(Gl::ONE, Gl::ONE);
            gl.depth_mask(false);
        }
        gl.cull_face(Gl::BACK);
        let mvp = *view_proj * *model;
        let normal = Mat3::from_mat4(model.inverse().transpose());
        gl.uniform_matrix4fv_with_f32_array(Some(&self.color.mvp), false, &mvp.to_cols_array());
        gl.uniform_matrix4fv_with_f32_array(Some(&self.color.model), false, &model.to_cols_array());
        gl.uniform_matrix3fv_with_f32_array(
            Some(&self.color.normal_mat),
            false,
            &normal.to_cols_array(),
        );
        gl.uniform1f(Some(&self.color.mode), 3.0);
        gl.uniform3f(Some(&self.color.tint), color[0], color[1], color[2]);
        gl.uniform1f(Some(&self.color.alpha), alpha);
        gl.bind_vertex_array(Some(&mesh.vao));
        gl.draw_elements_with_i32(Gl::TRIANGLES, mesh.index_count, Gl::UNSIGNED_INT, 0);
        gl.uniform3f(Some(&self.color.tint), 1.0, 1.0, 1.0);
        gl.uniform1f(Some(&self.color.alpha), 1.0);
        gl.uniform1f(Some(&self.color.mode), 0.0);
        if glow {
            gl.depth_mask(true);
            gl.disable(Gl::BLEND);
        }
    }

    /// Soft cumulus. Depth-tested, not depth-written, with a feathered rim.
    pub fn draw_cumulus(&self, mesh: &GpuMesh, model: &Mat4, view_proj: &Mat4) {
        let gl = &self.gl;
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        self.draw_color(mesh, model, view_proj, 1.42);
        gl.depth_mask(true);
        gl.disable(Gl::BLEND);
    }

    /// One tinted rigid part. `tint` is sRGB; white leaves the vertex colour.
    pub fn draw_tinted(
        &self,
        mesh: &GpuMesh,
        model: &Mat4,
        view_proj: &Mat4,
        tint: [f32; 3],
    ) {
        let gl = &self.gl;
        gl.uniform3f(Some(&self.color.tint), tint[0], tint[1], tint[2]);
        self.draw_color(mesh, model, view_proj, 0.0);
        gl.uniform3f(Some(&self.color.tint), 1.0, 1.0, 1.0);
    }

    /// The baked standing crowd, with the idle sway enabled for this draw.
    pub fn draw_crowd(&self, mesh: &GpuMesh, view_proj: &Mat4, pose_time: f32) {
        let gl = &self.gl;
        gl.uniform1f(Some(&self.color.sway), 1.0);
        gl.uniform1f(Some(&self.color.pose), pose_time);
        self.draw_color(mesh, &Mat4::IDENTITY, view_proj, 0.0);
        gl.uniform1f(Some(&self.color.sway), 0.0);
    }

    pub fn draw_color(&self, mesh: &GpuMesh, model: &Mat4, view_proj: &Mat4, mode: f32) {
        let gl = &self.gl;
        // The sky dome is wound outward and viewed from inside.
        gl.cull_face(if mode > 1.5 { Gl::FRONT } else { Gl::BACK });
        let mvp = *view_proj * *model;
        let normal = Mat3::from_mat4(model.inverse().transpose());
        gl.uniform_matrix4fv_with_f32_array(Some(&self.color.mvp), false, &mvp.to_cols_array());
        gl.uniform_matrix4fv_with_f32_array(Some(&self.color.model), false, &model.to_cols_array());
        gl.uniform_matrix3fv_with_f32_array(
            Some(&self.color.normal_mat),
            false,
            &normal.to_cols_array(),
        );
        gl.uniform1f(Some(&self.color.mode), mode);
        gl.bind_vertex_array(Some(&mesh.vao));
        gl.draw_elements_with_i32(Gl::TRIANGLES, mesh.index_count, Gl::UNSIGNED_INT, 0);
    }

    /// Station window panes. Depth-tested against the hall behind them, not
    /// written, so the interior shows through the dark reflection.
    pub fn draw_glazing(&self, mesh: &GpuMesh, view_proj: &Mat4) {
        let gl = &self.gl;
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        // Both faces, so the tint reads from the platform and from inside the hall.
        gl.disable(Gl::CULL_FACE);
        self.draw_color(mesh, &Mat4::IDENTITY, view_proj, 0.0);
        gl.enable(Gl::CULL_FACE);
        gl.depth_mask(true);
        gl.disable(Gl::BLEND);
    }

    /// Soft world-space smoke. Depth-tested so it sits in the scene, but it
    /// does not write depth, and `alpha` fades the puff out.
    pub fn draw_transparent(&self, mesh: &GpuMesh, model: &Mat4, view_proj: &Mat4, alpha: f32) {
        let gl = &self.gl;
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.uniform1f(Some(&self.color.alpha), alpha.clamp(0.0, 1.0));
        self.draw_color(mesh, model, view_proj, 1.15);
        gl.uniform1f(Some(&self.color.alpha), 1.0);
        gl.depth_mask(true);
        gl.disable(Gl::BLEND);
    }

    /// Lettering for the nameboards. Lit and shadowed like the rest of the scene.
    pub fn draw_textured(&self, mesh: &GpuMesh, texture: &WebGlTexture, view_proj: &Mat4) {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
        gl.uniform1f(Some(&self.color.use_tex), 1.0);
        gl.cull_face(Gl::BACK);
        let model = Mat4::IDENTITY;
        let mvp = *view_proj * model;
        let normal = Mat3::IDENTITY;
        gl.uniform_matrix4fv_with_f32_array(Some(&self.color.mvp), false, &mvp.to_cols_array());
        gl.uniform_matrix4fv_with_f32_array(Some(&self.color.model), false, &model.to_cols_array());
        gl.uniform_matrix3fv_with_f32_array(
            Some(&self.color.normal_mat),
            false,
            &normal.to_cols_array(),
        );
        gl.uniform1f(Some(&self.color.mode), 0.0);
        gl.bind_vertex_array(Some(&mesh.vao));
        gl.draw_elements_with_i32(Gl::TRIANGLES, mesh.index_count, Gl::UNSIGNED_INT, 0);
        gl.uniform1f(Some(&self.color.use_tex), 0.0);
        gl.active_texture(Gl::TEXTURE0);
    }

    pub fn upload_canvas_texture(
        &self,
        canvas: &HtmlCanvasElement,
    ) -> Result<WebGlTexture, wasm_bindgen::JsValue> {
        let gl = &self.gl;
        let texture = gl
            .create_texture()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create nameboard texture"))?;
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        // Canvas origin is top-left; flip so v = 0 is the bottom of the board.
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 1);
        gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            canvas,
        )?;
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
        gl.tex_parameteri(
            Gl::TEXTURE_2D,
            Gl::TEXTURE_MIN_FILTER,
            Gl::LINEAR_MIPMAP_LINEAR as i32,
        );
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        gl.generate_mipmap(Gl::TEXTURE_2D);
        if gl
            .get_extension("EXT_texture_filter_anisotropic")
            .ok()
            .flatten()
            .is_some()
        {
            let max = gl
                .get_parameter(0x84FF)
                .ok()
                .and_then(|value| value.as_f64())
                .unwrap_or(1.0)
                .min(8.0) as f32;
            gl.tex_parameterf(Gl::TEXTURE_2D, 0x84FE, max);
        }
        gl.bind_texture(Gl::TEXTURE_2D, None);
        gl.active_texture(Gl::TEXTURE0);
        Ok(texture)
    }

    /// A mesh whose vertices are position, normal, uv (8 floats). Used for the
    /// lettered face only.
    pub fn upload_uv(
        &self,
        vertices: &[f32],
        indices: &[u32],
    ) -> Result<GpuMesh, wasm_bindgen::JsValue> {
        let gl = &self.gl;
        let vao = gl
            .create_vertex_array()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create vertex array"))?;
        let vbo = gl
            .create_buffer()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create vertex buffer"))?;
        let ibo = gl
            .create_buffer()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create index buffer"))?;
        gl.bind_vertex_array(Some(&vao));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vbo));
        let data = js_sys::Float32Array::new_with_length(vertices.len() as u32);
        data.copy_from(vertices);
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &data, Gl::STATIC_DRAW);
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&ibo));
        let index_data = js_sys::Uint32Array::new_with_length(indices.len() as u32);
        index_data.copy_from(indices);
        gl.buffer_data_with_array_buffer_view(
            Gl::ELEMENT_ARRAY_BUFFER,
            &index_data,
            Gl::STATIC_DRAW,
        );
        let stride = 8 * 4;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 3, Gl::FLOAT, false, stride, 12);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_with_i32(3, 2, Gl::FLOAT, false, stride, 24);
        gl.bind_vertex_array(None);
        let _keep: (WebGlBuffer, WebGlBuffer) = (vbo, ibo);
        std::mem::forget(_keep);
        Ok(GpuMesh {
            vao,
            index_count: indices.len() as i32,
        })
    }
}

fn link(gl: &Gl, vertex: &str, fragment: &str) -> Result<WebGlProgram, wasm_bindgen::JsValue> {
    let program = gl
        .create_program()
        .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create program"))?;
    let vs = compile(gl, Gl::VERTEX_SHADER, vertex)?;
    let fs = compile(gl, Gl::FRAGMENT_SHADER, fragment)?;
    gl.attach_shader(&program, &vs);
    gl.attach_shader(&program, &fs);
    gl.link_program(&program);
    let ok = gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .as_bool()
        .unwrap_or(false);
    if !ok {
        let log = gl.get_program_info_log(&program).unwrap_or_default();
        return Err(wasm_bindgen::JsValue::from_str(&format!(
            "link error: {log}"
        )));
    }
    gl.delete_shader(Some(&vs));
    gl.delete_shader(Some(&fs));
    Ok(program)
}

fn compile(gl: &Gl, kind: u32, source: &str) -> Result<WebGlShader, wasm_bindgen::JsValue> {
    let shader = gl
        .create_shader(kind)
        .ok_or_else(|| wasm_bindgen::JsValue::from_str("could not create shader"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    let ok = gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false);
    if !ok {
        let log = gl.get_shader_info_log(&shader).unwrap_or_default();
        return Err(wasm_bindgen::JsValue::from_str(&format!("{log}\n{source}")));
    }
    Ok(shader)
}

fn loc(
    gl: &Gl,
    program: &WebGlProgram,
    name: &str,
) -> Result<WebGlUniformLocation, wasm_bindgen::JsValue> {
    gl.get_uniform_location(program, name)
        .ok_or_else(|| wasm_bindgen::JsValue::from_str(&format!("missing uniform {name}")))
}
