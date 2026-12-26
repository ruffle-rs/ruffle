//! `flash.display3D.textures` namespace

#[cfg(feature = "jpegxr")]
pub(crate) mod atf_jpegxr;
#[cfg(not(feature = "jpegxr"))]
#[path = "textures/atf_jpegxr_stub.rs"]
pub(crate) mod atf_jpegxr;

pub mod cube_texture;
pub mod rectangle_texture;
pub mod texture;
