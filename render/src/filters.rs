use crate::bitmap::BitmapHandle;
use crate::pixel_bender::PixelBenderShaderHandle;
use crate::pixel_bender_support::PixelBenderShaderArgument;
use std::{any::Any, fmt::Debug};
use swf::{Color, Rectangle, Twips};

#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    BevelFilter(swf::BevelFilter),
    BlurFilter(swf::BlurFilter),
    ColorMatrixFilter(swf::ColorMatrixFilter),
    ConvolutionFilter(swf::ConvolutionFilter),
    DisplacementMapFilter(DisplacementMapFilter),
    DropShadowFilter(swf::DropShadowFilter),
    GlowFilter(swf::GlowFilter),
    GradientBevelFilter(swf::GradientFilter),
    GradientGlowFilter(swf::GradientFilter),
    ShaderFilter(ShaderFilter<'static>),
}

#[derive(Debug, Clone)]
pub struct ShaderFilter<'a> {
    pub bottom_extension: i32,
    pub left_extension: i32,
    pub right_extension: i32,
    pub top_extension: i32,
    /// The AVM2 `flash.display.Shader` object that we extracted
    /// the `shader` and `shader_args` fields from. This is used when
    /// we reconstruct a `ShaderFilter` object in the AVM2 `DisplayObject.filters`
    /// (Flash re-uses the same object)
    pub shader_object: Box<dyn ShaderObject>,
    pub shader: PixelBenderShaderHandle,
    pub shader_args: Vec<PixelBenderShaderArgument<'a>>,
}

impl PartialEq for ShaderFilter<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.bottom_extension == other.bottom_extension
            && self.left_extension == other.left_extension
            && self.right_extension == other.right_extension
            && self.top_extension == other.top_extension
            && self.shader_object.equals(other.shader_object.as_ref())
            && self.shader == other.shader
            && self.shader_args == other.shader_args
    }
}

pub trait ShaderObject: Any + Debug {
    fn clone_box(&self) -> Box<dyn ShaderObject>;

    fn equals(&self, other: &dyn ShaderObject) -> bool;
}

impl Clone for Box<dyn ShaderObject> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

impl Filter {
    pub const fn name(&self) -> &'static str {
        match self {
            Filter::BevelFilter(_) => "Bevel",
            Filter::BlurFilter(_) => "Blur",
            Filter::ColorMatrixFilter(_) => "Color Matrix",
            Filter::ConvolutionFilter(_) => "Convolution",
            Filter::DisplacementMapFilter(_) => "Displacement Map",
            Filter::DropShadowFilter(_) => "Drop Shadow",
            Filter::GlowFilter(_) => "Glow",
            Filter::GradientBevelFilter(_) => "Gradient Bevel",
            Filter::GradientGlowFilter(_) => "Gradient Glow",
            Filter::ShaderFilter(_) => "Shader",
        }
    }

    pub fn scale(&mut self, x: f32, y: f32) {
        match self {
            Filter::BevelFilter(filter) => filter.scale(x, y),
            Filter::BlurFilter(filter) => filter.scale(x, y),
            Filter::DropShadowFilter(filter) => filter.scale(x, y),
            Filter::GlowFilter(filter) => filter.scale(x, y),
            Filter::GradientBevelFilter(filter) => filter.scale(x, y),
            Filter::GradientGlowFilter(filter) => filter.scale(x, y),
            Filter::DisplacementMapFilter(filter) => filter.scale(x, y),
            _ => {}
        }
    }

    pub fn calculate_dest_rect(&self, source_rect: Rectangle<Twips>) -> Rectangle<Twips> {
        // Filters don't give an empty object any bounds. Growing an invalid
        // rectangle would also turn it into a huge valid one.
        if !source_rect.is_valid() {
            return source_rect;
        }

        match self {
            Filter::BlurFilter(filter) => filter.calculate_dest_rect(source_rect),
            Filter::GlowFilter(filter) => filter.calculate_dest_rect(source_rect),
            Filter::DropShadowFilter(filter) => filter.calculate_dest_rect(source_rect),
            Filter::BevelFilter(filter) => filter.calculate_dest_rect(source_rect),
            Filter::DisplacementMapFilter(filter) => filter.calculate_dest_rect(source_rect),
            _ => source_rect,
        }
    }

    /// Checks if this filter is impotent.
    /// Impotent filters will have no effect if applied, and can safely be skipped.
    pub fn impotent(&self) -> bool {
        // TODO: There's more cases here, find them!
        match self {
            Filter::BlurFilter(filter) => filter.impotent(),
            Filter::ColorMatrixFilter(filter) => filter.impotent(),
            _ => false,
        }
    }
}

impl From<&swf::Filter> for Filter {
    fn from(value: &swf::Filter) -> Self {
        match value {
            swf::Filter::DropShadowFilter(filter) => {
                Filter::DropShadowFilter(filter.as_ref().to_owned())
            }
            swf::Filter::BlurFilter(filter) => Filter::BlurFilter(filter.as_ref().to_owned()),
            swf::Filter::GlowFilter(filter) => Filter::GlowFilter(filter.as_ref().to_owned()),
            swf::Filter::BevelFilter(filter) => Filter::BevelFilter(filter.as_ref().to_owned()),
            swf::Filter::GradientGlowFilter(filter) => {
                Filter::GradientGlowFilter(filter.as_ref().to_owned())
            }
            swf::Filter::ConvolutionFilter(filter) => {
                Filter::ConvolutionFilter(filter.as_ref().to_owned())
            }
            swf::Filter::ColorMatrixFilter(filter) => {
                Filter::ColorMatrixFilter(filter.as_ref().to_owned())
            }
            swf::Filter::GradientBevelFilter(filter) => {
                Filter::GradientBevelFilter(filter.as_ref().to_owned())
            }
        }
    }
}

impl Default for Filter {
    fn default() -> Self {
        // A default colormatrix is a filter that essentially does nothing,
        // making it a useful default in situations that we need a dummy filter
        Filter::ColorMatrixFilter(swf::ColorMatrixFilter::default())
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(u32)]
pub enum DisplacementMapFilterComponent {
    Alpha = 8,
    Blue = 4,
    Green = 2,
    Red = 1,
}

impl DisplacementMapFilterComponent {
    /// The channel that a component value selects, if any.
    pub const fn from_value(value: u32) -> Option<Self> {
        match value {
            1 => Some(Self::Red),
            2 => Some(Self::Green),
            4 => Some(Self::Blue),
            8 => Some(Self::Alpha),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub enum DisplacementMapFilterMode {
    Clamp,
    Color,
    Ignore,
    #[default]
    Wrap,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplacementMapFilter {
    pub color: Color,
    pub component_x: u32,
    pub component_y: u32,
    pub map_bitmap: Option<BitmapHandle>,
    pub map_point: (i32, i32),
    pub mode: DisplacementMapFilterMode,
    pub scale_x: f32,
    pub scale_y: f32,
    pub viewscale_x: f32,
    pub viewscale_y: f32,
}

impl DisplacementMapFilter {
    pub fn scale(&mut self, x: f32, y: f32) {
        self.viewscale_x *= x;
        self.viewscale_y *= y;
    }

    pub const fn calculate_dest_rect(&self, source_rect: Rectangle<Twips>) -> Rectangle<Twips> {
        source_rect
        // [NA] TODO: This *appears* to be correct, but I'm not entirely sure why Flash does this.
        // This is commented out for now because Flash actually might need us to resize the texture *after* we make it,
        // which is unsupported in our current architecture as of time of writing.

        // if filter.mode == DisplacementMapFilterMode::Color {
        //     Rectangle {
        //         x_min: source_rect.x_min - ((filter.scale_x / 2.0).floor() as i32),
        //         x_max: source_rect.x_max + (filter.scale_x.floor() as i32),
        //         y_min: source_rect.y_min - ((filter.scale_y / 2.0).floor() as i32),
        //         y_max: source_rect.y_max + (filter.scale_y.floor() as i32),
        //     }
        // } else {
        //     source_rect
        // }
    }
}
