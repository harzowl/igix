struct CutsceneFilterUniform {
    params: vec4<f32>,
    color: vec4<f32>,
    screen: vec4<f32>,
}

@group(1) @binding(0) var<uniform> material: CutsceneFilterUniform;
@group(1) @binding(1) var line_data: texture_2d<u32>;

struct UiFilterInput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

const MODE_HIDDEN: i32 = 0;
const MODE_LINE: i32 = 1;
const MODE_BAND: i32 = 2;
const MODE_HANDICAM: i32 = 3;
const FILTER_UPDATE_HZ: f32 = 30.0;
const LINE_SCANLINE_STEP: i32 = 4;
const LINE_MAX_STREAKS: i32 = 10;
const LINE_ENTRY_EMPTY: u32 = 0xffffffffu;
const HANDICAM_SCANLINE_STEP: i32 = 4;
const HANDICAM_SCANLINE_THICKNESS: i32 = 2;
const BAND_STEP_FRACTION: f32 = 0.05;
const BAND_STAGGER_THRESHOLD: f32 = 45.0;
const BAND_TEXTURE_SIZE: f32 = 16.0;
const BAND_GRADIENT_ROWS: i32 = 4;
const BAND_GRADIENT_HALF_SCALE: f32 = 0.5;

fn positive_mod(value: i32, modulus: i32) -> i32 {
    let result = value % modulus;
    return select(result + modulus, result, result >= 0);
}

fn hash01(value: f32) -> f32 {
    return fract(sin(value * 12.9898 + 78.233) * 43758.5453);
}

fn band_darken(
    pos: vec2<f32>,
    band_start: f32,
    region_height: f32,
    step: f32,
    noise_offset: f32,
    pass_seed: f32,
) -> f32 {
    if noise_offset <= 0.0 || region_height <= 0.0 || step <= 0.0 {
        return 1.0;
    }
    let tick = floor(material.screen.z * FILTER_UPDATE_HZ);
    let col = positive_mod(i32(floor(pos.x)), i32(BAND_TEXTURE_SIZE));
    let raw_row = (pos.y - band_start) * step / region_height;
    let row = positive_mod(i32(floor(raw_row)), i32(BAND_TEXTURE_SIZE));
    let texel = f32(row * i32(BAND_TEXTURE_SIZE) + col);
    let seed = texel + pass_seed * 257.0 + tick * 31.0;
    let selected = hash01(seed) < noise_offset;
    let darken = hash01(seed + 13.0);
    return select(1.0, darken, selected);
}

fn shade_band(pos: vec2<f32>, noise: f32, color: vec3<f32>) -> vec3<f32> {
    if noise <= 0.0 {
        return color;
    }
    let height = material.screen.y;
    let step = height * BAND_STEP_FRACTION;
    if step <= 0.0 {
        return vec3<f32>(1.0);
    }
    let noise_offset = material.params.z;
    let offset = select(0.0, step * 0.5, material.params.w > BAND_STAGGER_THRESHOLD);
    if pos.y < offset {
        let darken = band_darken(pos, 0.0, offset, step, noise_offset, 1.0);
        return color * darken;
    }
    let relative = pos.y - offset;
    let band = i32(floor(relative / step));
    let band_start = offset + f32(band) * step;
    if (band & 1) == 0 {
        let row = positive_mod(i32(floor(pos.y - band_start)), i32(BAND_TEXTURE_SIZE));
        let row_phase = positive_mod(row, BAND_GRADIENT_ROWS);
        let scale = select(1.0, BAND_GRADIENT_HALF_SCALE, row_phase < 2);
        let darken = band_darken(pos, band_start, step, step, noise_offset, 0.0);
        return color * scale * darken;
    }
    let darken = band_darken(pos, band_start, step, step, noise_offset, 1.0);
    return color * darken;
}

fn shade_line(pos: vec2<f32>, color: vec3<f32>, scanline_alpha: f32) -> vec4<f32> {
    var alpha = 0.0;
    var premultiplied = vec3<f32>(0.0);
    if positive_mod(i32(floor(pos.y)), LINE_SCANLINE_STEP) == 0 {
        alpha = scanline_alpha;
        premultiplied = color * alpha;
    }
    let noise = material.params.y;
    if noise > 0.0 {
        let spacing = material.screen.w;
        let row_index = i32(floor((pos.y + 0.5) / max(spacing, 0.0001)));
        let row_center = f32(row_index) * spacing;
        let row_count = material.params.w;
        if row_index >= 0 && f32(row_index) < row_count &&
            abs((pos.y + 0.5) - row_center) <= 0.5 {
            let streak_alpha = material.params.z;
            for (var index: i32 = 0; index < LINE_MAX_STREAKS; index = index + 1) {
                let entry = textureLoad(line_data, vec2<i32>(index, row_index), 0);
                if entry.x == LINE_ENTRY_EMPTY {
                    break;
                }
                let x1 = bitcast<f32>(entry.x);
                let x2 = bitcast<f32>(entry.y);
                let grey = f32(entry.z & 0xffu) / 255.0;
                if pos.x >= x1 && pos.x <= x2 {
                    premultiplied = vec3<f32>(grey) * streak_alpha +
                        premultiplied * (1.0 - streak_alpha);
                    alpha = streak_alpha + alpha * (1.0 - streak_alpha);
                }
            }
        }
    }
    if alpha <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(premultiplied / alpha, alpha);
}

fn shade_handicam(pos: vec2<f32>, color: vec3<f32>, alpha: f32) -> vec4<f32> {
    let row = positive_mod(i32(floor(pos.y)), HANDICAM_SCANLINE_STEP);
    if row < HANDICAM_SCANLINE_THICKNESS {
        return vec4<f32>(color, alpha);
    }
    return vec4<f32>(0.0);
}

@fragment
fn fragment(in: UiFilterInput) -> @location(0) vec4<f32> {
    let mode = i32(material.params.x + 0.5);
    let noise = material.params.y;
    let color = material.color.rgb;
    let alpha = material.color.a;
    let pos = in.position.xy;
    if mode == MODE_LINE {
        return shade_line(pos, color, alpha);
    } else if mode == MODE_BAND {
        return vec4<f32>(shade_band(pos, noise, color), 1.0);
    } else if mode == MODE_HANDICAM {
        return shade_handicam(pos, color, alpha);
    }
    return vec4<f32>(0.0);
}
