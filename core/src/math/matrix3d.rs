use crate::player::EmulatedPlatform;
use ruffle_macros::Avm2Enum;
use ruffle_render::matrix3d::Matrix3D;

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
    /// in `orientation`.
    ///
    /// Based on OpenFL: https://github.com/openfl/openfl/blob/971a4c9e43b5472fd84d73920a2b7c1b3d8d9257/src/openfl/geom/Matrix3D.hx#L437
    pub(crate) fn decompose_matrix(
        self,
        matrix: &Matrix3D,
        orientation: Orientation3D,
    ) -> [[f64; 4]; 3] {
        let mut mr = matrix.raw_data.map(|f| f as f64);

        let translation = [mr[12], mr[13], mr[14], 0.0];

        let scale_x = (mr[0] * mr[0] + mr[1] * mr[1] + mr[2] * mr[2]).sqrt();
        let scale_y = (mr[4] * mr[4] + mr[5] * mr[5] + mr[6] * mr[6]).sqrt();
        let mut scale_z = (mr[8] * mr[8] + mr[9] * mr[9] + mr[10] * mr[10]).sqrt();

        if mr[0] * (mr[5] * mr[10] - mr[6] * mr[9]) - mr[1] * (mr[4] * mr[10] - mr[6] * mr[8])
            + mr[2] * (mr[4] * mr[9] - mr[5] * mr[8])
            < 0.0
        {
            scale_z = -scale_z;
        }

        mr[0] /= scale_x;
        mr[1] /= scale_x;
        mr[2] /= scale_x;
        mr[4] /= scale_y;
        mr[5] /= scale_y;
        mr[6] /= scale_y;
        mr[8] /= scale_z;
        mr[9] /= scale_z;
        mr[10] /= scale_z;

        let mut rotation = [0.0; 4];

        match orientation {
            Orientation3D::AxisAngle => {
                rotation[3] = ((mr[0] + mr[5] + mr[10] - 1.0) / 2.0).acos();

                let length = ((mr[6] - mr[9]) * (mr[6] - mr[9])
                    + (mr[8] - mr[2]) * (mr[8] - mr[2])
                    + (mr[1] - mr[4]) * (mr[1] - mr[4]))
                    .sqrt();

                if length != 0.0 {
                    rotation[0] = (mr[6] - mr[9]) / length;
                    rotation[1] = (mr[8] - mr[2]) / length;
                    rotation[2] = (mr[1] - mr[4]) / length;
                }
            }

            Orientation3D::Quaternion => {
                let trace = mr[0] + mr[5] + mr[10];

                if trace > 0.0 {
                    rotation[3] = (1.0 + trace).sqrt() / 2.0;

                    rotation[0] = (mr[6] - mr[9]) / (4.0 * rotation[3]);
                    rotation[1] = (mr[8] - mr[2]) / (4.0 * rotation[3]);
                    rotation[2] = (mr[1] - mr[4]) / (4.0 * rotation[3]);
                } else if mr[0] > mr[5] && mr[0] > mr[10] {
                    rotation[0] = (1.0 + mr[0] - mr[5] - mr[10]).sqrt() / 2.0;

                    rotation[3] = (mr[6] - mr[9]) / (4.0 * rotation[0]);
                    rotation[1] = (mr[1] + mr[4]) / (4.0 * rotation[0]);
                    rotation[2] = (mr[8] + mr[2]) / (4.0 * rotation[0]);
                } else if mr[5] > mr[10] {
                    rotation[1] = (1.0 + mr[5] - mr[0] - mr[10]).sqrt() / 2.0;

                    rotation[0] = (mr[1] + mr[4]) / (4.0 * rotation[1]);
                    rotation[3] = (mr[8] - mr[2]) / (4.0 * rotation[1]);
                    rotation[2] = (mr[6] + mr[9]) / (4.0 * rotation[1]);
                } else {
                    rotation[2] = (1.0 + mr[10] - mr[0] - mr[5]).sqrt() / 2.0;

                    rotation[0] = (mr[8] + mr[2]) / (4.0 * rotation[2]);
                    rotation[1] = (mr[6] + mr[9]) / (4.0 * rotation[2]);
                    rotation[3] = (mr[1] - mr[4]) / (4.0 * rotation[2]);
                }
            }

            Orientation3D::EulerAngles => {
                rotation[1] = (-mr[2]).asin();

                if mr[2] != 1.0 && mr[2] != -1.0 {
                    rotation[0] = mr[6].atan2(mr[10]);
                    rotation[2] = mr[1].atan2(mr[0]);
                } else {
                    rotation[2] = 0.0;
                    rotation[0] = mr[4].atan2(mr[5]);
                }
            }
        }

        [translation, rotation, [scale_x, scale_y, scale_z, 0.0]]
    }
}
