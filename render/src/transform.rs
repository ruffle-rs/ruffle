use crate::matrix::Matrix as Matrix2D;
use crate::matrix3d::Matrix3D;
use crate::perspective_projection::PerspectiveProjection;
use swf::ColorTransform;

#[derive(Clone, Debug, PartialEq)]
pub enum TransformMatrix {
    Matrix2D(Matrix2D),
    Matrix3D(Matrix3D),
}
impl TransformMatrix {
    pub fn multiply(&self, rhs: &Self) -> Self {
        match (self, rhs) {
            (TransformMatrix::Matrix2D(lm), TransformMatrix::Matrix2D(rm)) => {
                TransformMatrix::Matrix2D(*lm * *rm)
            }
            (TransformMatrix::Matrix2D(lm), TransformMatrix::Matrix3D(rm)) => {
                TransformMatrix::Matrix3D(Matrix3D::from_matrix(*lm).multiply(rm))
            }
            (TransformMatrix::Matrix3D(lm), TransformMatrix::Matrix2D(rm)) => {
                TransformMatrix::Matrix3D(lm.multiply(&Matrix3D::from_matrix(*rm)))
            }
            (TransformMatrix::Matrix3D(lm), TransformMatrix::Matrix3D(rm)) => {
                TransformMatrix::Matrix3D(lm.multiply(rm))
            }
        }
    }

    pub fn to_matrix2d(&self) -> Matrix2D {
        match self {
            TransformMatrix::Matrix2D(matrix2d) => *matrix2d,
            TransformMatrix::Matrix3D(matrix3d) => matrix3d.to_matrix(),
        }
    }

    pub fn to_matrix3d(&self) -> Matrix3D {
        match self {
            TransformMatrix::Matrix2D(matrix2d) => Matrix3D::from_matrix(*matrix2d),
            TransformMatrix::Matrix3D(matrix3d) => *matrix3d,
        }
    }
}
impl From<Matrix2D> for TransformMatrix {
    fn from(value: Matrix2D) -> Self {
        TransformMatrix::Matrix2D(value)
    }
}
impl From<Matrix3D> for TransformMatrix {
    fn from(value: Matrix3D) -> Self {
        TransformMatrix::Matrix3D(value)
    }
}

/// Represents the transform for a DisplayObject.
/// This includes both the transformation matrix and the color transform.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transform {
    pub matrix: TransformMatrix,
    pub tz: f64,
    pub color_transform: ColorTransform,
    pub perspective_projection: Option<PerspectiveProjection>,
}

impl Transform {
    pub fn set_matrix(&mut self, matrix: Matrix2D) {
        self.matrix = matrix.into();
    }
    pub fn set_matrix3d(&mut self, matrix3d: Matrix3D) {
        self.matrix = matrix3d.into();
    }
}

pub struct TransformStack(Vec<Transform>);

impl TransformStack {
    pub fn new() -> Self {
        Self(vec![Transform::default()])
    }

    pub fn push(&mut self, transform: &Transform) {
        let cur_transform = self.transform();
        let matrix = TransformMatrix::multiply(&cur_transform.matrix, &transform.matrix);
        let color_transform = cur_transform.color_transform * transform.color_transform;
        let tz = cur_transform.tz + transform.tz;
        self.0.push(Transform {
            matrix,
            color_transform,
            // TODO: Merge perspective_projections from cur_transform and transform properly
            perspective_projection: Default::default(),
            tz,
        });
    }

    pub fn pop(&mut self) {
        assert!(self.0.len() > 1, "Transform stack underflow");
        self.0.pop();
    }

    pub fn transform(&self) -> Transform {
        self.0[self.0.len() - 1].clone()
    }
}

impl Default for TransformStack {
    fn default() -> Self {
        TransformStack::new()
    }
}

impl Default for TransformMatrix {
    fn default() -> Self {
        Self::Matrix2D(Default::default())
    }
}
