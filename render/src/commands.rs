use crate::backend::ShapeHandle;
use crate::bitmap::{BitmapHandle, PixelRegion, PixelSnapping};
use crate::matrix::Matrix;
use crate::pixel_bender::PixelBenderShaderHandle;
use crate::transform::Transform;
use swf::{BlendMode, Color, ColorTransform};

pub trait CommandHandler {
    fn render_bitmap(
        &mut self,
        bitmap: BitmapHandle,
        transform: Transform,
        smoothing: bool,
        pixel_snapping: PixelSnapping,
        region: PixelRegion,
    );
    fn render_stage3d(&mut self, bitmap: BitmapHandle, transform: Transform);
    fn render_shape(&mut self, shape: ShapeHandle, transform: Transform);
    fn render_alpha_mask(&mut self, maskee_commands: CommandList, mask_commands: CommandList);
    fn draw_rect(&mut self, color: Color, matrix: Matrix);
    fn draw_line(&mut self, color: Color, matrix: Matrix);
    fn draw_line_rect(&mut self, color: Color, matrix: Matrix);
    fn push_mask(&mut self);
    fn activate_mask(&mut self);
    fn deactivate_mask(&mut self);
    fn pop_mask(&mut self);

    /// Draws `commands` as one group with the given blend mode.
    ///
    /// The commands are those of an object that has a blend mode. They don't
    /// include `color_transform`, the color transform that the object is
    /// drawn with: it applies to the group as a whole, not to each command.
    fn blend(
        &mut self,
        commands: CommandList,
        blend_mode: RenderBlendMode,
        color_transform: ColorTransform,
    );
}

/// Holds either a normal BlendMode, or the shader for BlendMode.SHADER.
///
/// We cannot store the `PixelBenderShaderHandle` directly in `ExtendedBlendMode`,
/// since we need to remember the shader even if the blend mode is changed
/// to something else (so that the shader will still be used if we switch back)
#[derive(Debug, Clone)]
pub enum RenderBlendMode {
    Builtin(BlendMode),
    Shader(PixelBenderShaderHandle),
}

#[derive(Debug, Default, Clone)]
pub struct CommandList {
    pub commands: Vec<Command>,

    /// The number of mask regions in the process of being drawn.
    /// This is used to discard drawing commands of nested maskers, which Flash does not support.
    maskers_in_progress: u32,
}

impl CommandList {
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Applies a color transform to each of the commands, as if it had been
    /// part of what they were drawn with.
    ///
    /// This is for a renderer that draws the commands of a blend one by one,
    /// and so can't apply the color transform of the blend to the group.
    pub fn apply_color_transform(&mut self, color_transform: &ColorTransform) {
        if *color_transform == ColorTransform::IDENTITY {
            return;
        }

        for command in &mut self.commands {
            match command {
                Command::RenderBitmap { transform, .. }
                | Command::RenderStage3D { transform, .. }
                | Command::RenderShape { transform, .. } => {
                    transform.color_transform = *color_transform * transform.color_transform;
                }
                Command::RenderAlphaMask {
                    maskee_commands, ..
                } => maskee_commands.apply_color_transform(color_transform),
                Command::DrawRect { color, .. }
                | Command::DrawLine { color, .. }
                | Command::DrawLineRect { color, .. } => {
                    *color = color_transform * *color;
                }
                Command::Blend(_, _, blend_color_transform) => {
                    *blend_color_transform = *color_transform * *blend_color_transform;
                }
                Command::PushMask
                | Command::ActivateMask
                | Command::DeactivateMask
                | Command::PopMask => {}
            }
        }
    }

    pub fn execute(self, handler: &mut impl CommandHandler) {
        for command in self.commands {
            match command {
                Command::RenderBitmap {
                    bitmap,
                    transform,
                    smoothing,
                    pixel_snapping,
                    region,
                } => handler.render_bitmap(bitmap, transform, smoothing, pixel_snapping, region),
                Command::RenderShape { shape, transform } => handler.render_shape(shape, transform),
                Command::RenderStage3D { bitmap, transform } => {
                    handler.render_stage3d(bitmap, transform)
                }
                Command::DrawRect { color, matrix } => handler.draw_rect(color, matrix),
                Command::DrawLine { color, matrix } => handler.draw_line(color, matrix),
                Command::DrawLineRect { color, matrix } => handler.draw_line_rect(color, matrix),
                Command::PushMask => handler.push_mask(),
                Command::ActivateMask => handler.activate_mask(),
                Command::DeactivateMask => handler.deactivate_mask(),
                Command::PopMask => handler.pop_mask(),
                Command::Blend(commands, blend_mode, color_transform) => {
                    handler.blend(commands, blend_mode, color_transform)
                }
                Command::RenderAlphaMask {
                    maskee_commands,
                    mask_commands,
                } => handler.render_alpha_mask(maskee_commands, mask_commands),
            }
        }
    }

    pub fn drawing_mask(&self) -> bool {
        self.maskers_in_progress > 0
    }
}

impl CommandHandler for CommandList {
    #[inline]
    fn render_bitmap(
        &mut self,
        bitmap: BitmapHandle,
        transform: Transform,
        smoothing: bool,
        pixel_snapping: PixelSnapping,
        region: PixelRegion,
    ) {
        if self.maskers_in_progress <= 1 {
            self.commands.push(Command::RenderBitmap {
                bitmap,
                transform,
                smoothing,
                pixel_snapping,
                region,
            });
        }
    }

    #[inline]
    fn render_stage3d(&mut self, bitmap: BitmapHandle, transform: Transform) {
        if self.maskers_in_progress <= 1 {
            self.commands
                .push(Command::RenderStage3D { bitmap, transform });
        }
    }

    #[inline]
    fn render_shape(&mut self, shape: ShapeHandle, transform: Transform) {
        if self.maskers_in_progress <= 1 {
            self.commands
                .push(Command::RenderShape { shape, transform });
        }
    }

    fn render_alpha_mask(&mut self, maskee_commands: CommandList, mask_commands: CommandList) {
        if self.maskers_in_progress <= 1 {
            self.commands.push(Command::RenderAlphaMask {
                maskee_commands,
                mask_commands,
            });
        }
    }

    #[inline]
    fn draw_rect(&mut self, color: Color, matrix: Matrix) {
        if self.maskers_in_progress <= 1 {
            self.commands.push(Command::DrawRect { color, matrix });
        }
    }

    #[inline]
    fn draw_line(&mut self, color: Color, matrix: Matrix) {
        if self.maskers_in_progress <= 1 {
            self.commands.push(Command::DrawLine { color, matrix });
        }
    }

    #[inline]
    fn draw_line_rect(&mut self, color: Color, matrix: Matrix) {
        if self.maskers_in_progress <= 1 {
            self.commands.push(Command::DrawLineRect { color, matrix });
        }
    }

    #[inline]
    fn push_mask(&mut self) {
        if self.maskers_in_progress == 0 {
            self.commands.push(Command::PushMask);
        }
        self.maskers_in_progress += 1;
    }

    #[inline]
    fn activate_mask(&mut self) {
        self.maskers_in_progress -= 1;
        if self.maskers_in_progress == 0 {
            self.commands.push(Command::ActivateMask);
        }
    }

    #[inline]
    fn deactivate_mask(&mut self) {
        if self.maskers_in_progress == 0 {
            self.commands.push(Command::DeactivateMask);
        }
        self.maskers_in_progress += 1;
    }

    #[inline]
    fn pop_mask(&mut self) {
        self.maskers_in_progress -= 1;
        if self.maskers_in_progress == 0 {
            self.commands.push(Command::PopMask);
        }
    }

    #[inline]
    fn blend(
        &mut self,
        commands: CommandList,
        blend_mode: RenderBlendMode,
        color_transform: ColorTransform,
    ) {
        if self.maskers_in_progress <= 1 {
            self.commands
                .push(Command::Blend(commands, blend_mode, color_transform));
        }
    }
}

#[derive(Debug, Clone)]
pub enum Command {
    RenderBitmap {
        bitmap: BitmapHandle,
        transform: Transform,
        smoothing: bool,
        pixel_snapping: PixelSnapping,
        region: PixelRegion,
    },
    RenderStage3D {
        bitmap: BitmapHandle,
        transform: Transform,
    },
    RenderShape {
        shape: ShapeHandle,
        transform: Transform,
    },
    RenderAlphaMask {
        maskee_commands: CommandList,
        mask_commands: CommandList,
    },
    DrawRect {
        color: Color,
        matrix: Matrix,
    },
    DrawLine {
        color: Color,
        matrix: Matrix,
    },
    DrawLineRect {
        color: Color,
        matrix: Matrix,
    },
    PushMask,
    ActivateMask,
    DeactivateMask,
    PopMask,
    Blend(CommandList, RenderBlendMode, ColorTransform),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitmap::BitmapHandleImpl;
    use std::sync::Arc;
    use swf::Fixed8;

    #[derive(Debug)]
    struct TestBitmap;

    impl BitmapHandleImpl for TestBitmap {}

    #[test]
    fn apply_color_transform_after_that_of_the_command() {
        let halve = ColorTransform {
            r_multiply: Fixed8::from_f32(0.5),
            ..Default::default()
        };
        let add = ColorTransform {
            r_add: 64,
            ..Default::default()
        };
        let expected = ColorTransform {
            r_multiply: Fixed8::from_f32(0.5),
            r_add: 32,
            ..Default::default()
        };

        let mut maskee = CommandList::new();
        maskee.draw_rect(Color::from_rgb(0x804020, 255), Matrix::IDENTITY);
        let mut commands = CommandList::new();
        commands.blend(
            CommandList::new(),
            RenderBlendMode::Builtin(BlendMode::Add),
            add,
        );
        commands.render_alpha_mask(maskee, CommandList::new());
        commands.render_stage3d(
            BitmapHandle(Arc::new(TestBitmap)),
            Transform {
                color_transform: add,
                ..Default::default()
            },
        );
        commands.apply_color_transform(&halve);

        let [
            Command::Blend(_, _, color_transform),
            Command::RenderAlphaMask {
                maskee_commands, ..
            },
            Command::RenderStage3D { transform, .. },
        ] = &commands.commands[..]
        else {
            panic!("Unexpected commands");
        };
        assert_eq!(*color_transform, expected);
        assert_eq!(transform.color_transform, expected);
        assert!(matches!(
            maskee_commands.commands[..],
            [Command::DrawRect { color, .. }] if color == Color::from_rgb(0x404020, 255)
        ));
    }
}
