//! Isometric camera maths. Matrices are 4x4, column-major (OpenGL's layout), in f32 like `Camera.java`.

/// Matches a reference render: tilted down 37 degrees, a little steeper than true isometric, and turned
/// 3 degrees off the diagonal so the east side faces the camera a bit more than the south side.
/// At rotation 0 the camera looks from the south-east.
pub const PITCH: f32 = 37.0;
pub const YAW: f32 = 312.0;

pub type Mat4 = [f32; 16];

/// View matrix: spin by YAW + rotation degrees around the vertical axis, then tilt down.
pub fn view(rotation_degrees: i32) -> Mat4 {
    let yaw = ((YAW + rotation_degrees as f32) as f64).to_radians();
    let pitch = (PITCH as f64).to_radians();
    let (cy, sy) = (yaw.cos() as f32, yaw.sin() as f32);
    let (cp, sp) = (pitch.cos() as f32, pitch.sin() as f32);
    // rotY(yaw) followed by rotX(pitch)
    let ry = [cy, 0.0, -sy, 0.0, 0.0, 1.0, 0.0, 0.0, sy, 0.0, cy, 0.0, 0.0, 0.0, 0.0, 1.0];
    let rx = [1.0, 0.0, 0.0, 0.0, 0.0, cp, sp, 0.0, 0.0, -sp, cp, 0.0, 0.0, 0.0, 0.0, 1.0];
    mul(&rx, &ry)
}

/// Screen-space extent of the schematic's box: min x, max x, min y, max y, min z, max z.
pub fn bounds(view: &Mat4, sx: f32, sy: f32, sz: f32) -> [f32; 6] {
    let mut out = [f32::MAX, -f32::MAX, f32::MAX, -f32::MAX, f32::MAX, -f32::MAX];
    for i in 0..8 {
        let x = if i & 1 == 0 { -sx } else { sx } / 2.0;
        let y = if i & 2 == 0 { -sy } else { sy } / 2.0;
        let z = if i & 4 == 0 { -sz } else { sz } / 2.0;
        let vx = view[0] * x + view[4] * y + view[8] * z;
        let vy = view[1] * x + view[5] * y + view[9] * z;
        let vz = view[2] * x + view[6] * y + view[10] * z;
        out[0] = out[0].min(vx);
        out[1] = out[1].max(vx);
        out[2] = out[2].min(vy);
        out[3] = out[3].max(vy);
        out[4] = out[4].min(vz);
        out[5] = out[5].max(vz);
    }
    out
}

pub fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
    [
        2.0 / (r - l), 0.0, 0.0, 0.0,
        0.0, 2.0 / (t - b), 0.0, 0.0,
        0.0, 0.0, -2.0 / (f - n), 0.0,
        -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1.0,
    ]
}

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut o = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..4 {
            let mut s = 0.0f32;
            for k in 0..4 {
                s += a[k * 4 + r] * b[c * 4 + k];
            }
            o[c * 4 + r] = s;
        }
    }
    o
}

/// Where the picture of a schematic of this size goes: the transform to clip space and the picture size,
/// worked out exactly like `GpuRenderer.draw`.
pub struct Frame {
    pub view: Mat4,
    pub mvp: Mat4,
    pub width: u32,
    pub height: u32,
}

pub fn frame(size: [f32; 3], rotation_degrees: i32, image_size: u32) -> Frame {
    let view = view(rotation_degrees);
    let b = bounds(&view, size[0], size[1], size[2]);
    let (w, h) = (b[1] - b[0], b[3] - b[2]);
    let pad = w.max(h) * 0.04;
    let (l, r, bottom, t) = (b[0] - pad, b[1] + pad, b[2] - pad, b[3] + pad);
    let size = image_size as f32;
    let (width, height) = if r - l >= t - bottom {
        (image_size, java_round(size * (t - bottom) / (r - l)).max(1) as u32)
    } else {
        (java_round(size * (r - l) / (t - bottom)).max(1) as u32, image_size)
    };
    let mvp = mul(&ortho(l, r, bottom, t, -b[5] - 1.0, -b[4] + 1.0), &view);
    Frame { view, mvp, width, height }
}

/// Java's `Math.round(float)`: the closest int, halves rounding up.
fn java_round(x: f32) -> i32 {
    let f = x.floor();
    if x - f >= 0.5 { f as i32 + 1 } else { f as i32 }
}
