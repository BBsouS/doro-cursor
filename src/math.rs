use std::f32::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    #[inline]
    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }

    #[inline]
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }

    #[inline]
    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Rotate around Y axis (yaw).
    /// Local convention: +Z = forward (facing user at yaw=0), +X = character's left (screen right at yaw=0), +Y = up.
    #[inline]
    pub fn rotate_y(self, yaw: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        Self::new(self.x * c + self.z * s, self.y, -self.x * s + self.z * c)
    }
}

/// Projected 2D screen point with depth (larger z = closer to camera / drawn on top).
#[derive(Debug, Clone, Copy, Default)]
pub struct ProjPoint {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
}

/// 2.5D top-down orthographic camera (~23.5 deg pitch).
#[derive(Debug, Clone, Copy)]
pub struct Camera25D {
    pub origin_x: f32,
    pub origin_y: f32,
    pub scale: f32,
    pub yaw: f32,
    pub cos_p: f32,
    pub sin_p: f32,
}

impl Camera25D {
    pub const PITCH_RAD: f32 = 23.5 * PI / 180.0;

    pub fn new(origin_x: f32, origin_y: f32, scale: f32, yaw: f32) -> Self {
        let (sin_p, cos_p) = Self::PITCH_RAD.sin_cos();
        Self {
            origin_x,
            origin_y,
            scale,
            yaw,
            cos_p,
            sin_p,
        }
    }

    /// Project a local 3D coordinate to 2D screen space + depth.
    #[inline]
    pub fn project(&self, local: Vec3) -> ProjPoint {
        let w = local.rotate_y(self.yaw);
        let sx = self.origin_x + w.x * self.scale;
        let sy = self.origin_y + (-w.y * self.cos_p + w.z * self.sin_p) * self.scale;
        let depth = w.z * self.cos_p + w.y * self.sin_p;
        ProjPoint { x: sx, y: sy, depth }
    }

}

/// Periodic, interpolating Catmull-Rom basis. Each landmark keeps the
/// same index and its first derivative agrees at the 315°/0° seam.
pub fn morph<const N: usize>(keys: &[[[f32; 2]; N]; 8], yaw: f32) -> [Vec2; N] {
    let u = yaw.rem_euclid(TAU) * (8. / TAU);
    let i = u as usize;
    let t = u.fract();
    let t2 = t * t;
    let t3 = t2 * t;
    let weights = [
        -0.5*t + t2 - 0.5*t3, 1. - 2.5*t2 + 1.5*t3,
        0.5*t + 2.*t2 - 1.5*t3, -0.5*t2 + 0.5*t3,
    ];
    let mut out = [Vec2::default(); N];
    for (k, w) in weights.into_iter().enumerate() {
        for (v, &[x, y]) in out.iter_mut().zip(&keys[(i + 7 + k) % 8]) {
            v.x += w * x;
            v.y += w * y;
        }
    }
    out
}

/// Wrap any angle into (-PI, PI].
#[inline]
pub fn wrap_angle(mut a: f32) -> f32 {
    a = (a + PI).rem_euclid(TAU) - PI;
    if a <= -PI {
        a + TAU
    } else {
        a
    }
}

#[cfg(test)]
/// Shortest-arc angular interpolation from `from` to `to` by factor `t` in [0, 1].
#[inline]
pub fn lerp_angle(from: f32, to: f32, t: f32) -> f32 {
    let diff = wrap_angle(to - from);
    wrap_angle(from + diff * t.clamp(0.0, 1.0))
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap_angle_boundaries() {
        assert!((wrap_angle(0.0) - 0.0).abs() < 1e-5);
        assert!((wrap_angle(TAU) - 0.0).abs() < 1e-5);
        assert!((wrap_angle(-TAU) - 0.0).abs() < 1e-5);
        assert!((wrap_angle(3.0 * PI) - PI).abs() < 1e-5);
        assert!((wrap_angle(-PI) - PI).abs() < 1e-5);
        assert!((wrap_angle(PI + 0.25) - (-PI + 0.25)).abs() < 1e-5);
    }

    #[test]
    fn test_lerp_angle_shortest_arc() {
        // Crossing the +PI / -PI seam should take the short path
        let mid = lerp_angle(PI - 0.2, -PI + 0.2, 0.5);
        assert!((mid.abs() - PI).abs() < 1e-4);
        let q = lerp_angle(0.0, PI * 0.5, 0.5);
        assert!((q - PI * 0.25).abs() < 1e-5);
    }

    #[test]
    fn test_camera_projection_and_left_right_convention() {
        let cam_front = Camera25D::new(100.0, 100.0, 1.0, 0.0);
        // At yaw=0, +X_local (character's left = hair bun side) projects to screen right (+x)
        let bun_front = cam_front.project(Vec3::new(15.0, 20.0, 0.0));
        assert!(bun_front.x > 114.0);
        assert!(bun_front.y < 100.0);

        // At yaw=PI (facing away), character's left projects to screen left (-x)
        let cam_back = Camera25D::new(100.0, 100.0, 1.0, PI);
        let bun_back = cam_back.project(Vec3::new(15.0, 20.0, 0.0));
        assert!(bun_back.x < 86.0);

        // Front nose (+Z) is closer to camera at yaw=0 than at yaw=PI
        let nose_front = cam_front.project(Vec3::new(0.0, 20.0, 15.0));
        let nose_back = cam_back.project(Vec3::new(0.0, 20.0, 15.0));
        assert!(nose_front.depth > nose_back.depth);
    }
}
