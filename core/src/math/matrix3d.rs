use crate::player::EmulatedPlatform;
use ruffle_macros::Avm2Enum;
use ruffle_render::matrix3d::Matrix3D;
use std::iter::zip;

/// A value of `flash.geom.Orientation3D`: how `Matrix3D.recompose` and
/// `decompose` represent a rotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Avm2Enum)]
pub enum Orientation3D {
    /// Rotations around the X, Y and Z axes in radians, applied in this
    /// order.
    #[avm2_variant("eulerAngles")]
    EulerAngles,

    /// An axis `[x, y, z]` and an angle in radians.
    #[avm2_variant("axisAngle")]
    AxisAngle,

    /// A quaternion `[x, y, z, w]`.
    #[avm2_variant("quaternion")]
    Quaternion,
}

impl EmulatedPlatform {
    /// Splits a matrix into its translation, rotation and scale components,
    /// as `Matrix3D.decompose` returns them in `Vector3D`s, with the rotation
    /// in `orientation`, like `decompose` in Flash Player for this platform.
    ///
    /// Flash Player's results match removing skew from the columns with
    /// Gram-Schmidt at f32 precision, with the lengths of the columns only
    /// using their X, Y and Z components, but the projections onto the
    /// previous columns using their W components too, so the axes are only
    /// orthonormal when the W components are 0.
    pub(crate) fn decompose_matrix(
        self,
        matrix: &Matrix3D,
        orientation: Orientation3D,
    ) -> [[f64; 4]; 3] {
        let raw = matrix.raw_data;
        let translation = [raw[12], raw[13], raw[14]];

        let normalize = |v: [f32; 4], length: f32| {
            let inverse = 1.0 / length;

            v.map(|c| c * inverse)
        };

        let (columns, _) = raw.as_chunks::<4>();
        let [x_column, y_column, z_column] = [columns[0], columns[1], columns[2]];

        let scale_x = dot(&x_column[..3], &x_column[..3]).sqrt();
        let x_axis = normalize(x_column, scale_x);

        let xy = dot(&x_axis, &y_column);
        let y_axis: [f32; 4] = std::array::from_fn(|i| y_column[i] - xy * x_axis[i]);

        let scale_y = dot(&y_axis[..3], &y_axis[..3]).sqrt();
        let y_axis = normalize(y_axis, scale_y);

        let xz = dot(&x_axis, &z_column);
        let yz = dot(&y_axis, &z_column);

        let z_axis: [f32; 4] =
            std::array::from_fn(|i| z_column[i] - xz * x_axis[i] - yz * y_axis[i]);
        let scale_z = dot(&z_axis[..3], &z_axis[..3]).sqrt();
        let mut z_axis = normalize(z_axis, scale_z);

        // Scales close to 1 are reported as exactly 1, also before the Z scale
        // is negated for mirrored axes.
        let mut scale = [scale_x, scale_y, scale_z].map(snap_to_one);

        // The axes are only treated as mirrored when their triple product is
        // within 0.00001 of -1, which it might not be for mirrored axes when
        // the W components are used, or when a squared length is subnormal.
        let cross = [
            y_axis[1] * z_axis[2] - y_axis[2] * z_axis[1],
            y_axis[2] * z_axis[0] - y_axis[0] * z_axis[2],
            y_axis[0] * z_axis[1] - y_axis[1] * z_axis[0],
        ];
        let triple_product = dot(&x_axis[..3], &cross);

        if triple_product > -1.00001 && triple_product < -0.99999 {
            scale[2] = -scale[2];
            z_axis = z_axis.map(|c| -c);
        }

        let axes = [x_axis, y_axis, z_axis].map(|[x, y, z, _]| [x, y, z]);

        let rotation = match orientation {
            Orientation3D::Quaternion => self.quaternion(axes).map(f64::from),
            Orientation3D::AxisAngle => self.axis_angle(axes),
            Orientation3D::EulerAngles => {
                let [x, y, z] = self.euler_angles(axes);

                [x, y, z, 0.0]
            }
        };
        let [translation_x, translation_y, translation_z] = translation;
        let [scale_x, scale_y, scale_z] = scale;

        // All results are rounded to f32.
        [
            [translation_x, translation_y, translation_z, 0.0].map(f64::from),
            rotation.map(|v| f64::from(v as f32)),
            [scale_x, scale_y, scale_z, 0.0].map(f64::from),
        ]
    }

    /// The rotation as a quaternion `[x, y, z, w]`, calculated at f32
    /// precision to match Flash Player's results.
    fn quaternion(self, axes: [[f32; 3]; 3]) -> [f32; 4] {
        let [[m0, m1, m2], [m4, m5, m6], [m8, m9, m10]] = axes;
        let trace = m0 + m5 + m10;
        let half_sqrt = |v: f32| (v + 1.0).sqrt() / 2.0;

        if trace > 0.0 {
            let w = half_sqrt(trace);
            let k = 1.0 / (4.0 * w);

            [(m6 - m9) * k, (m8 - m2) * k, (m1 - m4) * k, w]
        } else if m0 >= m5 && m0 >= m10 {
            let x = half_sqrt(m0 - (m5 + m10));
            let k = 1.0 / (4.0 * x);

            [x, (m1 + m4) * k, (m8 + m2) * k, (m6 - m9) * k]
        } else if m5 >= m10 {
            let y = half_sqrt(m5 - (m0 + m10));
            let k = 1.0 / (4.0 * y);

            [(m1 + m4) * k, y, (m6 + m9) * k, (m8 - m2) * k]
        } else {
            let z = half_sqrt(m10 - (m0 + m5));
            let k = 1.0 / (4.0 * z);

            [(m8 + m2) * k, (m6 + m9) * k, z, (m1 - m4) * k]
        }
    }

    /// The rotation as an axis and an angle in radians `[x, y, z, angle]`,
    /// calculated at f64 precision from [`EmulatedPlatform::quaternion`], with the
    /// `libm` crate so that the results don't depend on the host.
    fn axis_angle(self, axes: [[f32; 3]; 3]) -> [f64; 4] {
        let [x, y, z, w] = self.quaternion(axes).map(f64::from);
        let half_angle = libm::acos(w);
        // Flash Player's results match dividing by the sine of the half
        // angle, not by `sqrt(1 - w * w)`, which differ when w is -1, and
        // returning a zero axis when w is 1.
        let sin = libm::sin(half_angle);

        if sin == 0.0 {
            [0.0, 0.0, 0.0, 2.0 * half_angle]
        } else {
            [x / sin, y / sin, z / sin, 2.0 * half_angle]
        }
    }

    /// The rotation as Euler angles in radians, i.e. the rotation around the
    /// X axis, then the Y axis, then the Z axis, calculated with the `libm`
    /// crate so that the results don't depend on the host.
    fn euler_angles(self, axes: [[f32; 3]; 3]) -> [f64; 3] {
        let [[m0, m1, m2], [m4, m5, m6], [_, _, m10]] = axes;
        let [m0, m1, m2, m4, m5, m6, m10] = [m0, m1, m2, m4, m5, m6, m10].map(f64::from);
        let rotation_y = libm::asin(-m2);

        // When m2 is NaN or outside [-1, 1].
        if rotation_y.is_nan() {
            [libm::atan2(m4, m5), rotation_y, 0.0]
        } else {
            [libm::atan2(m6, m10), rotation_y, libm::atan2(m1, m0)]
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    zip(a, b).map(|(a, b)| a * b).sum()
}

/// Flash Player's results match reporting scales within 0.001 of 1 as
/// exactly 1.
fn snap_to_one(s: f32) -> f32 {
    if (s - 1.0).abs() < 0.001 { 1.0 } else { s }
}
