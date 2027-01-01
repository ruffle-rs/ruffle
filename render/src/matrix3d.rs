use crate::matrix::Matrix;
use std::iter::zip;
use swf::Twips;

/// The transformation matrix for 3D used by Flash display objects.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Matrix3D {
    /// 4x4 matrix elements.
    pub raw_data: [f32; 16],
}

impl Matrix3D {
    pub const IDENTITY: Self = Self {
        raw_data: [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ],
    };

    pub fn scale(x: f32, y: f32, z: f32) -> Self {
        Self {
            raw_data: [
                x, 0.0, 0.0, 0.0, //
                0.0, y, 0.0, 0.0, //
                0.0, 0.0, z, 0.0, //
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    pub fn translate(x: f32, y: f32, z: f32) -> Self {
        Self {
            raw_data: [
                1.0, 0.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, //
                x, y, z, 1.0,
            ],
        }
    }

    pub fn from_matrix(matrix: Matrix) -> Self {
        Self {
            raw_data: [
                // 1st column
                matrix.a,
                matrix.b,
                0.0,
                0.0,
                // 2nd column
                matrix.c,
                matrix.d,
                0.0,
                0.0,
                // 3rd column
                0.0,
                0.0,
                1.0,
                0.0,
                // 4th column
                matrix.tx.to_pixels() as f32,
                matrix.ty.to_pixels() as f32,
                0.0,
                1.0,
            ],
        }
    }

    pub fn to_matrix(self) -> Matrix {
        Matrix {
            a: self.raw_data[0],
            b: self.raw_data[1],
            c: self.raw_data[4],
            d: self.raw_data[5],
            tx: Twips::from_pixels(self.raw_data[12] as f64),
            ty: Twips::from_pixels(self.raw_data[13] as f64),
        }
    }

    pub fn transpose_in_place(&mut self) {
        self.raw_data.swap(1, 4);
        self.raw_data.swap(2, 8);
        self.raw_data.swap(3, 12);
        self.raw_data.swap(6, 9);
        self.raw_data.swap(7, 13);
        self.raw_data.swap(11, 14);
    }

    pub fn determinant(&self) -> f32 {
        let m = &self.raw_data;

        /// The determinant of a 3x3 matrix, stored in column-major order.
        fn determinant_3x3(m: [f32; 9]) -> f32 {
            m[0] * (m[4] * m[8] - m[7] * m[5]) - m[3] * (m[1] * m[8] - m[7] * m[2])
                + m[6] * (m[1] * m[5] - m[4] * m[2])
        }

        // When projection is 0, Flash ignores translation, suggesting there is
        // a fast path here.
        if m[3] == 0.0 && m[7] == 0.0 && m[11] == 0.0 {
            // This is equivalent to doing a Laplace expansion over the last
            // column, but considering only the last row is non-zero, we can
            // skip other rows.
            //
            // Usually we'd calculate the determinant of the inner 3x3 matrix
            // and multiply by the last element, but Flash appears to factor the
            // last element into the formula (observable when it's +-Infinity).
            determinant_3x3([
                m[0],
                m[1],
                m[2] * m[15],
                m[4],
                m[5],
                m[6] * m[15],
                m[8],
                m[9],
                m[10] * m[15],
            ])
        } else {
            // Based on the condition above, it looks like we should do the
            // Laplace expansion over the last column, but that's not what
            // happens. This is observable when using +-Infinity in a dense
            // matrix; infinities are preserved only in the first row, which
            // means that no two infinities are subtracted in the expression,
            // suggesting we should do the Laplace expansion over that row.
            let det0 = determinant_3x3([m[5], m[6], m[7], m[9], m[10], m[11], m[13], m[14], m[15]]);
            let det4 = determinant_3x3([m[1], m[2], m[3], m[9], m[10], m[11], m[13], m[14], m[15]]);
            let det8 = determinant_3x3([m[1], m[2], m[3], m[5], m[6], m[7], m[13], m[14], m[15]]);
            let det12 = determinant_3x3([m[1], m[2], m[3], m[5], m[6], m[7], m[9], m[10], m[11]]);
            m[0] * det0 - m[4] * det4 + m[8] * det8 - m[12] * det12
        }
    }

    pub fn invert(&self) -> Option<Self> {
        let d = self.determinant();
        let invertible = d.abs() > 0.00000000001;

        if !invertible {
            return None;
        }

        let d = 1.0 / d;

        let m = self.raw_data;
        let m11 = m[0];
        let m21 = m[4];
        let m31 = m[8];
        let m41 = m[12];
        let m12 = m[1];
        let m22 = m[5];
        let m32 = m[9];
        let m42 = m[13];
        let m13 = m[2];
        let m23 = m[6];
        let m33 = m[10];
        let m43 = m[14];
        let m14 = m[3];
        let m24 = m[7];
        let m34 = m[11];
        let m44 = m[15];

        #[rustfmt::skip]
        let raw_data = [
             d * (m22 * (m33 * m44 - m43 * m34) - m32 * (m23 * m44 - m43 * m24) + m42 * (m23 * m34 - m33 * m24)),
            -d * (m12 * (m33 * m44 - m43 * m34) - m32 * (m13 * m44 - m43 * m14) + m42 * (m13 * m34 - m33 * m14)),
             d * (m12 * (m23 * m44 - m43 * m24) - m22 * (m13 * m44 - m43 * m14) + m42 * (m13 * m24 - m23 * m14)),
            -d * (m12 * (m23 * m34 - m33 * m24) - m22 * (m13 * m34 - m33 * m14) + m32 * (m13 * m24 - m23 * m14)),
            -d * (m21 * (m33 * m44 - m43 * m34) - m31 * (m23 * m44 - m43 * m24) + m41 * (m23 * m34 - m33 * m24)),
             d * (m11 * (m33 * m44 - m43 * m34) - m31 * (m13 * m44 - m43 * m14) + m41 * (m13 * m34 - m33 * m14)),
            -d * (m11 * (m23 * m44 - m43 * m24) - m21 * (m13 * m44 - m43 * m14) + m41 * (m13 * m24 - m23 * m14)),
             d * (m11 * (m23 * m34 - m33 * m24) - m21 * (m13 * m34 - m33 * m14) + m31 * (m13 * m24 - m23 * m14)),
             d * (m21 * (m32 * m44 - m42 * m34) - m31 * (m22 * m44 - m42 * m24) + m41 * (m22 * m34 - m32 * m24)),
            -d * (m11 * (m32 * m44 - m42 * m34) - m31 * (m12 * m44 - m42 * m14) + m41 * (m12 * m34 - m32 * m14)),
             d * (m11 * (m22 * m44 - m42 * m24) - m21 * (m12 * m44 - m42 * m14) + m41 * (m12 * m24 - m22 * m14)),
            -d * (m11 * (m22 * m34 - m32 * m24) - m21 * (m12 * m34 - m32 * m14) + m31 * (m12 * m24 - m22 * m14)),
            -d * (m21 * (m32 * m43 - m42 * m33) - m31 * (m22 * m43 - m42 * m23) + m41 * (m22 * m33 - m32 * m23)),
             d * (m11 * (m32 * m43 - m42 * m33) - m31 * (m12 * m43 - m42 * m13) + m41 * (m12 * m33 - m32 * m13)),
            -d * (m11 * (m22 * m43 - m42 * m23) - m21 * (m12 * m43 - m42 * m13) + m41 * (m12 * m23 - m22 * m13)),
             d * (m11 * (m22 * m33 - m32 * m23) - m21 * (m12 * m33 - m32 * m13) + m31 * (m12 * m23 - m22 * m13)),
        ];

        Some(Self { raw_data })
    }

    pub fn multiply(&self, rhs: &Self) -> Self {
        let lhs = &self.raw_data;
        let rhs = &rhs.raw_data;
        let mut result = [0.0; 16];

        for column in 0..4 {
            for row in 0..4 {
                result[column * 4 + row] = lhs[row] * rhs[column * 4]
                    + lhs[4 + row] * rhs[column * 4 + 1]
                    + lhs[8 + row] * rhs[column * 4 + 2]
                    + lhs[12 + row] * rhs[column * 4 + 3];
            }
        }

        Self { raw_data: result }
    }

    /// Splits this matrix into its translation, scale and rotation, like
    /// `Matrix3D.decompose` in Flash Player.
    ///
    /// Flash Player's results match removing any skew by orthonormalizing the
    /// columns at f32 precision (Gram-Schmidt), with the lengths of the columns
    /// only using their X, Y and Z components, but the projections onto the
    /// previous columns using their W components too.
    pub fn decompose(&self) -> Decomposed {
        let raw = self.raw_data;
        let translation = [raw[12], raw[13], raw[14]].map(f64::from);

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
        let mut scale = [scale_x, scale_y, scale_z].map(|s| {
            if (f64::from(s) - 1.0).abs() < 0.001 {
                1.0
            } else {
                f64::from(s)
            }
        });

        // The axes are only treated as mirrored when their triple product is
        // below -0.99999, which it might not be for mirrored axes when the W
        // components are used.
        let cross = [
            y_axis[1] * z_axis[2] - y_axis[2] * z_axis[1],
            y_axis[2] * z_axis[0] - y_axis[0] * z_axis[2],
            y_axis[0] * z_axis[1] - y_axis[1] * z_axis[0],
        ];

        if dot(&x_axis[..3], &cross) < -0.99999 {
            scale[2] = -scale[2];
            z_axis = z_axis.map(|c| -c);
        }

        let axes = [x_axis, y_axis, z_axis].map(|[x, y, z, _]| [x, y, z]);

        Decomposed {
            translation,
            scale,
            axes,
        }
    }

    pub fn tz(&self) -> f32 {
        self.raw_data[14]
    }
    pub fn set_tz(&mut self, tz: f32) {
        self.raw_data[14] = tz;
    }
}

/// The parts of a [`Matrix3D`], as returned by [`Matrix3D::decompose`].
#[derive(Copy, Clone, Debug)]
pub struct Decomposed {
    pub translation: [f64; 3],
    pub scale: [f64; 3],
    /// The orthonormal X, Y and Z axes of the rotation, i.e. the columns of
    /// the matrix with the scale and skew removed.
    pub axes: [[f32; 3]; 3],
}

impl Decomposed {
    /// The rotation as a quaternion `[x, y, z, w]`, calculated at f32
    /// precision to match Flash Player's results.
    pub fn quaternion(&self) -> [f32; 4] {
        let [[m0, m1, m2], [m4, m5, m6], [m8, m9, m10]] = self.axes;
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

    /// The rotation as Euler angles in radians, i.e. the rotation around the
    /// X axis, then the Y axis, then the Z axis.
    pub fn euler_angles(&self) -> [f64; 3] {
        let [[m0, m1, m2], [m4, m5, m6], [_, _, m10]] = self.axes;
        let [m0, m1, m2, m4, m5, m6, m10] = [m0, m1, m2, m4, m5, m6, m10].map(f64::from);
        let rotation_y = (-m2).asin();

        // When m2 is NaN or outside [-1, 1].
        if rotation_y.is_nan() {
            [m4.atan2(m5), rotation_y, 0.0]
        } else {
            [m6.atan2(m10), rotation_y, m1.atan2(m0)]
        }
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    zip(a, b).map(|(a, b)| a * b).sum()
}
