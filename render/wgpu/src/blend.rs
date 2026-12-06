use enum_map::Enum;

use ruffle_render::commands::{Command, CommandList, RenderBlendMode};
use ruffle_render::matrix::Matrix;
use ruffle_render::pixel_bender::PixelBenderShaderHandle;
use ruffle_render::transform::Transform;
use swf::{BlendMode, Color, ColorTransform, Fixed8};

#[derive(Enum, Debug, Copy, Clone)]
pub enum ComplexBlend {
    Multiply,   // Can't be trivial, 0 alpha is special case
    Lighten,    // Might be trivial but I can't reproduce the right colors
    Darken,     // Might be trivial but I can't reproduce the right colors
    Difference, // Can't be trivial, relies on abs operation
    Invert,     // May be trivial using a constant? Hard because it's without premultiplied alpha
    Alpha,      // Can't be trivial, requires layer tracking
    Erase,      // Can't be trivial, requires layer tracking
    Overlay,    // Can't be trivial, big math expression
    HardLight,  // Can't be trivial, big math expression
}

#[derive(Debug, Clone)]
pub enum BlendType {
    /// Trivial blends can be expressed with just a "draw bitmap" with blend states
    Trivial(TrivialBlend),

    /// Complex blends require a shader to express, so they are separated out into their own render
    Complex(ComplexBlend),

    /// Invoke a custom `PixelBender` shader.
    Shader(PixelBenderShaderHandle),
}

impl BlendType {
    pub fn from(mode: RenderBlendMode) -> BlendType {
        match mode {
            RenderBlendMode::Builtin(BlendMode::Normal) => BlendType::Trivial(TrivialBlend::Normal),
            RenderBlendMode::Builtin(BlendMode::Layer) => BlendType::Trivial(TrivialBlend::Normal),
            RenderBlendMode::Builtin(BlendMode::Multiply) => {
                BlendType::Complex(ComplexBlend::Multiply)
            }
            RenderBlendMode::Builtin(BlendMode::Screen) => BlendType::Trivial(TrivialBlend::Screen),
            RenderBlendMode::Builtin(BlendMode::Lighten) => {
                BlendType::Complex(ComplexBlend::Lighten)
            }
            RenderBlendMode::Builtin(BlendMode::Darken) => BlendType::Complex(ComplexBlend::Darken),
            RenderBlendMode::Builtin(BlendMode::Difference) => {
                BlendType::Complex(ComplexBlend::Difference)
            }
            RenderBlendMode::Builtin(BlendMode::Add) => BlendType::Trivial(TrivialBlend::Add),
            RenderBlendMode::Builtin(BlendMode::Subtract) => {
                BlendType::Trivial(TrivialBlend::Subtract)
            }
            RenderBlendMode::Builtin(BlendMode::Invert) => BlendType::Complex(ComplexBlend::Invert),
            RenderBlendMode::Builtin(BlendMode::Alpha) => BlendType::Complex(ComplexBlend::Alpha),
            RenderBlendMode::Builtin(BlendMode::Erase) => BlendType::Complex(ComplexBlend::Erase),
            RenderBlendMode::Builtin(BlendMode::Overlay) => {
                BlendType::Complex(ComplexBlend::Overlay)
            }
            RenderBlendMode::Builtin(BlendMode::HardLight) => {
                BlendType::Complex(ComplexBlend::HardLight)
            }
            RenderBlendMode::Shader(shader) => BlendType::Shader(shader),
        }
    }

    pub fn default_color(&self) -> wgpu::Color {
        wgpu::Color::TRANSPARENT
    }
}

#[derive(Enum, Debug, Copy, Clone, PartialEq)]
pub enum TrivialBlend {
    Normal,
    Add,
    Subtract,
    Screen,
}

impl TrivialBlend {
    pub fn blend_state(self) -> wgpu::BlendState {
        // out = <src_factor> * src <operation> <dst_factor> * dst
        match self {
            TrivialBlend::Normal => wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            TrivialBlend::Add => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
            TrivialBlend::Screen => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrc,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
            TrivialBlend::Subtract => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::ReverseSubtract,
                },
                alpha: wgpu::BlendComponent::OVER,
            },
        }
    }
}

/// How the commands of an object drawn with `BlendMode::Alpha` are redrawn by
/// [`alpha_blend_source`].
#[derive(Copy, Clone)]
enum AlphaBlendPass {
    /// Everything the object draws is opaque white, whatever alpha it has.
    Coverage,

    /// Everything the object draws is black and keeps its alpha.
    Alpha,
}

impl AlphaBlendPass {
    fn color_transform(self, color_transform: ColorTransform) -> ColorTransform {
        match self {
            AlphaBlendPass::Coverage => ColorTransform {
                r_multiply: Fixed8::ZERO,
                g_multiply: Fixed8::ZERO,
                b_multiply: Fixed8::ZERO,
                a_multiply: Fixed8::ZERO,
                r_add: 255,
                g_add: 255,
                b_add: 255,
                a_add: 255,
            },
            AlphaBlendPass::Alpha => ColorTransform {
                r_multiply: Fixed8::ZERO,
                g_multiply: Fixed8::ZERO,
                b_multiply: Fixed8::ZERO,
                r_add: 0,
                g_add: 0,
                b_add: 0,
                ..color_transform
            },
        }
    }

    fn transform(self, transform: Transform) -> Transform {
        Transform {
            color_transform: self.color_transform(transform.color_transform),
            ..transform
        }
    }

    fn color(self, color: Color) -> Color {
        match self {
            AlphaBlendPass::Coverage => Color::WHITE,
            AlphaBlendPass::Alpha => Color::from_rgb(0, color.a),
        }
    }

    fn append(self, commands: &CommandList, out: &mut CommandList) {
        for command in &commands.commands {
            out.commands.push(match command.clone() {
                Command::RenderBitmap {
                    transform,
                    pixel_snapping,
                    region,
                    ..
                } if matches!(self, AlphaBlendPass::Coverage) => {
                    // A bitmap covers all of its rectangle, its fully
                    // transparent pixels too, which no color transform makes
                    // opaque.
                    let mut matrix = transform.matrix;
                    pixel_snapping.apply(&mut matrix);
                    matrix *= Matrix::scale(region.width() as f32, region.height() as f32);
                    Command::DrawRect {
                        color: Color::WHITE,
                        matrix,
                    }
                }
                Command::RenderBitmap {
                    bitmap,
                    transform,
                    smoothing,
                    pixel_snapping,
                    region,
                } => Command::RenderBitmap {
                    bitmap,
                    transform: self.transform(transform),
                    smoothing,
                    pixel_snapping,
                    region,
                },
                Command::RenderStage3D { bitmap, transform } => Command::RenderStage3D {
                    bitmap,
                    transform: self.transform(transform),
                },
                Command::RenderShape { shape, transform } => Command::RenderShape {
                    shape,
                    transform: self.transform(transform),
                },
                Command::RenderAlphaMask {
                    maskee_commands,
                    mask_commands,
                } => {
                    let mut maskee = CommandList::new();
                    self.append(&maskee_commands, &mut maskee);
                    Command::RenderAlphaMask {
                        maskee_commands: maskee,
                        mask_commands,
                    }
                }
                Command::DrawRect { color, matrix } => Command::DrawRect {
                    color: self.color(color),
                    matrix,
                },
                Command::DrawLine { color, matrix } => Command::DrawLine {
                    color: self.color(color),
                    matrix,
                },
                Command::DrawLineRect { color, matrix } => Command::DrawLineRect {
                    color: self.color(color),
                    matrix,
                },
                Command::Blend(commands, blend_mode, color_transform) => {
                    let mut blended = CommandList::new();
                    self.append(&commands, &mut blended);
                    // A group is marked by what it draws, whatever alpha its
                    // color transform leaves it with.
                    let color_transform = match self {
                        AlphaBlendPass::Coverage => ColorTransform::IDENTITY,
                        AlphaBlendPass::Alpha => self.color_transform(color_transform),
                    };
                    Command::Blend(blended, blend_mode, color_transform)
                }
                command @ (Command::PushMask
                | Command::ActivateMask
                | Command::DeactivateMask
                | Command::PopMask) => command,
            });
        }
    }
}

/// Turns the commands of an object drawn with `BlendMode::Alpha` into commands
/// that draw how much of what is under the object each pixel takes away, in
/// the color channels.
///
/// The alpha of the object alone doesn't tell that: where the object has no
/// alpha, a pixel that it draws clears what is under it, and a pixel that it
/// doesn't draw leaves what is under it as it is. So the object is drawn
/// twice. First all in opaque white, which marks the pixels that it draws.
/// Then all in black, with the alpha that it has, which takes that alpha back
/// out of the white. What is left of the white is what the blend removes.
pub fn alpha_blend_source(commands: &CommandList) -> CommandList {
    let mut out = CommandList::new();
    AlphaBlendPass::Coverage.append(commands, &mut out);
    AlphaBlendPass::Alpha.append(commands, &mut out);
    out
}
