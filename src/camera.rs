//! Orbit camera for the 3D viewport.

use glam::{Mat4, Vec3};

#[derive(Clone, Debug, PartialEq)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub distance: f32,
    /// Rotation around the vertical axis, in radians.
    pub yaw: f32,
    /// Elevation above the horizon, in radians.
    pub pitch: f32,
    /// Vertical field of view, in degrees.
    pub fov_degrees: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 3.2, 0.0),
            distance: 13.0,
            yaw: 0.6,
            pitch: 0.22,
            fov_degrees: 45.0,
        }
    }
}

impl OrbitCamera {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        self.target
            + Vec3::new(
                self.distance * cp * self.yaw.sin(),
                self.distance * self.pitch.sin(),
                self.distance * cp * self.yaw.cos(),
            )
    }

    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        let eye = self.eye();
        let view = Mat4::look_at_rh(eye, self.target, Vec3::Y);
        let fov = self.fov_degrees.clamp(10.0, 100.0).to_radians();
        let projection = Mat4::perspective_rh(fov, aspect.max(0.01), 0.05, 500.0);
        projection * view
    }

    pub fn orbit(&mut self, delta: [f32; 2]) {
        self.yaw -= delta[0] * 0.008;
        self.pitch = (self.pitch + delta[1] * 0.006).clamp(-1.45, 1.45);
    }

    /// Move the look-at point in the view plane. Speeds are in fractions of the
    /// viewport height so the drag follows the point under the cursor.
    pub fn pan(&mut self, delta: [f32; 2]) {
        let eye = self.eye();
        let forward = (self.target - eye).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward);
        let scale = self.distance * 0.0018;
        self.target += (-right * delta[0] + up * delta[1]) * scale;
    }

    pub fn zoom(&mut self, delta: f32) {
        if delta == 0.0 {
            return;
        }
        self.distance = (self.distance * (-delta * 0.0016).exp()).clamp(0.4, 200.0);
    }

    /// Aim at a tree with the given height and set a distance that frames it.
    pub fn frame(&mut self, height: f32) {
        let height = height.clamp(0.5, 60.0);
        self.target = Vec3::new(0.0, height * 0.42, 0.0);
        self.distance = height * 1.7;
        self.yaw = 0.6;
        self.pitch = 0.22;
    }
}
