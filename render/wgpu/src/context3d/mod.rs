use naga_agal::AgalError;
use ruffle_render::backend::{
    Context3D, Context3DBlendFactor, Context3DCommand, Context3DProfile, Context3DTextureFormat,
    Context3DVertexBufferFormat, IndexBuffer, ProgramType, ShaderModule,
    Texture as Context3DTexture, VertexBuffer,
};
use ruffle_render::bitmap::BitmapHandle;
use ruffle_render::error::Error;
use std::any::Any;
use std::cell::{Cell, RefCell};
use swf::{Rectangle, Twips};

use wgpu::util::StagingBelt;
use wgpu::{
    BindGroup, BufferDescriptor, BufferUsages, COPY_BUFFER_ALIGNMENT, COPY_BYTES_PER_ROW_ALIGNMENT,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor,
};
use wgpu::{CommandEncoder, Extent3d, RenderPass};

use crate::Texture;
use crate::context3d::current_pipeline::{AGAL_FLOATS_PER_REGISTER, BoundTextureData, IntoWgpu};
use crate::descriptors::Descriptors;
use crate::utils::supported_sample_count;

use std::num::NonZeroU64;
use std::rc::Rc;
use std::sync::Arc;
use tracing::instrument;

mod current_pipeline;
mod shader_pair;

use current_pipeline::CurrentPipeline;

use self::shader_pair::ShaderPairAgal;

const COLOR_MASK: u32 = 1 << 0;
const DEPTH_MASK: u32 = 1 << 1;
const STENCIL_MASK: u32 = 1 << 2;

/// A wgpu-based implementation of `Context3D`.
pub struct WgpuContext3D {
    // We only use some of the fields from `Descriptors`, but we
    // store an entire `Arc<Descriptors>` rather than wrapping the fields
    // we need in individual `Arc`s.
    descriptors: Arc<Descriptors>,
    profile: Context3DProfile,

    buffer_staging_belt: StagingBelt,

    current_texture_view: Option<wgpu::TextureView>,
    current_texture_size: Option<Extent3d>,
    current_depth_texture_view: Option<wgpu::TextureView>,
    current_texture_resolve_view: Option<wgpu::TextureView>,
    current_render_texture: Option<Rc<dyn Context3DTexture>>,

    back_buffer_sample_count: u32,
    back_buffer_size: Option<Extent3d>,
    back_buffer_texture_view: Option<wgpu::TextureView>,
    back_buffer_depth_texture_view: Option<wgpu::TextureView>,
    back_buffer_resolve_texture_view: Option<wgpu::TextureView>,

    front_buffer_texture_view: Option<wgpu::TextureView>,
    front_buffer_depth_texture_view: Option<wgpu::TextureView>,
    front_buffer_resolve_texture_view: Option<wgpu::TextureView>,

    back_buffer_raw_texture_handle: BitmapHandle,
    front_buffer_raw_texture_handle: BitmapHandle,

    current_pipeline: CurrentPipeline,
    compiled_pipeline: Option<wgpu::RenderPipeline>,
    bind_group: Option<BindGroup>,

    vertex_attributes: [Option<VertexAttributeInfo>; MAX_VERTEX_ATTRIBUTES],

    buffer_command_encoder: CommandEncoder,
    // We may re-create `render_pass` multiple times while processing
    // `commands`. If we do, then we only want to perform a clear if there
    // was an explicit `Clear` command. Otherwise, we want to preserve the
    // contents of the previous render pass.
    //
    // This variable gets set to `Some` when we encounter a `Clear` command,
    // and then gets set to `None` when we create a new render pass.
    clear_color: Option<ClearColor>,
    // After a call to 'present()', the Context3D API requires a call to 'clear'
    // before any new calls to 'drawTriangles'. This tracks whether we've
    // seen a `Context3DCommand::Clear` so far. Note that this is separate from
    // `clear_color`, which may be `None` even if we've seen a `Clear` command.
    seen_clear_command: bool,

    scissor_rectangle: Option<Rectangle<Twips>>,
}

impl WgpuContext3D {
    pub fn new(descriptors: Arc<Descriptors>, profile: Context3DProfile) -> Self {
        let make_dummy_handle = || {
            let texture_label = create_debug_label!("Render target texture");
            let format = wgpu::TextureFormat::Rgba8Unorm;
            let dummy_texture = descriptors.device.create_texture(&wgpu::TextureDescriptor {
                label: texture_label.as_deref(),
                size: Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                view_formats: &[format],
                usage: wgpu::TextureUsages::COPY_SRC,
            });

            BitmapHandle(Arc::new(Texture {
                repeating_linear: Default::default(),
                repeating_nearest: Default::default(),
                clamped_linear: Default::default(),
                clamped_nearest: Default::default(),
                view: dummy_texture.create_view(&Default::default()),
                texture: dummy_texture,
                copy_count: Cell::new(0),
            }))
        };

        let back_buffer_raw_texture_handle = make_dummy_handle();
        let front_buffer_raw_texture_handle = make_dummy_handle();

        // FIXME - determine the best chunk size for this
        let buffer_staging_belt = StagingBelt::new(descriptors.device.clone(), 1024);
        let current_pipeline = CurrentPipeline::new(&descriptors);

        let buffer_command_encoder =
            descriptors
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: create_debug_label!("Buffer command encoder").as_deref(),
                });

        Self {
            profile,
            descriptors,
            buffer_staging_belt,
            back_buffer_raw_texture_handle,
            front_buffer_raw_texture_handle,
            current_pipeline,
            compiled_pipeline: None,
            bind_group: None,
            vertex_attributes: std::array::from_fn(|_| None),

            current_texture_view: None,
            current_texture_size: None,
            current_depth_texture_view: None,
            current_texture_resolve_view: None,
            current_render_texture: None,

            back_buffer_sample_count: 1,
            back_buffer_size: None,
            back_buffer_texture_view: None,
            back_buffer_depth_texture_view: None,
            back_buffer_resolve_texture_view: None,

            front_buffer_texture_view: None,
            front_buffer_depth_texture_view: None,
            front_buffer_resolve_texture_view: None,

            buffer_command_encoder,
            clear_color: None,
            seen_clear_command: false,
            scissor_rectangle: None,
        }
    }

    fn create_depth_texture(&self, width: u32, height: u32, sample_count: u32) -> TextureView {
        self.descriptors
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Context3D depth texture"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: TextureDimension::D2,
                format: wgpu::TextureFormat::Depth24PlusStencil8,
                view_formats: &[wgpu::TextureFormat::Depth24PlusStencil8],
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            })
            .create_view(&Default::default())
    }

    // This restores rendering to our normal buffer. It can be triggered explicitly
    // from ActionScript via Context3D.setRenderToBackBuffer(), or automatically
    // when calling Context3D.present()
    fn set_render_to_back_buffer(&mut self) {
        self.current_render_texture = None;
        self.current_texture_size = self.back_buffer_size;
        self.current_texture_view = self.back_buffer_texture_view.clone();
        self.current_texture_resolve_view = self.back_buffer_resolve_texture_view.clone();
        self.current_depth_texture_view = self.back_buffer_depth_texture_view.clone();
        self.current_pipeline
            .update_has_depth_texture(self.current_depth_texture_view.is_some());
        self.current_pipeline
            .update_sample_count(self.back_buffer_sample_count);
        self.current_pipeline
            .update_target_format(TextureFormat::Rgba8Unorm);
    }

    fn make_render_pass<'a>(
        &'a mut self,
        command_encoder: &'a mut CommandEncoder,
    ) -> RenderPass<'a> {
        // Subsequent draw calls (without an intermediate 'clear()' call)
        // will use a clear color of None. This ensures that by itself,
        // re-creating the render pass has no effect on the output
        let clear_color = self.clear_color.take();
        let color_load = match clear_color {
            Some(clear) if clear.mask & COLOR_MASK != 0 => wgpu::LoadOp::Clear(clear.rgb),
            _ => wgpu::LoadOp::Load,
        };

        let depth_load = match clear_color {
            Some(clear) if clear.mask & DEPTH_MASK != 0 => wgpu::LoadOp::Clear(clear.depth),
            _ => wgpu::LoadOp::Load,
        };

        let stencil_load = match clear_color {
            Some(clear) if clear.mask & STENCIL_MASK != 0 => wgpu::LoadOp::Clear(clear.stencil),
            _ => wgpu::LoadOp::Load,
        };

        let depth_stencil_attachment = if let Some(depth_view) = &self.current_depth_texture_view {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: depth_load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: Some(wgpu::Operations {
                    load: stencil_load,
                    store: wgpu::StoreOp::Store,
                }),
            })
        } else {
            None
        };

        let mut pass = command_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Context3D render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: self.current_texture_view.as_ref().unwrap(),
                resolve_target: self.current_texture_resolve_view.as_ref(),
                ops: wgpu::Operations {
                    load: color_load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment,
            ..Default::default()
        });
        if let Some(bind_group) = self.bind_group.as_ref() {
            pass.set_bind_group(0, bind_group, &[]);
        }
        if let Some(compiled_pipeline) = self.compiled_pipeline.as_ref() {
            pass.set_pipeline(compiled_pipeline);
        }
        if let Some(rect) = &self.scissor_rectangle {
            let current_size = self.current_texture_size.unwrap();
            if !self.scissor_rectangle_is_valid() {
                tracing::error!(
                    "Invalid scissor rectangle {:?} for texture size {:?}",
                    rect,
                    current_size
                );
                self.scissor_rectangle = None;
            } else {
                pass.set_scissor_rect(
                    rect.x_min.to_pixels() as u32,
                    rect.y_min.to_pixels() as u32,
                    rect.width().to_pixels() as u32,
                    rect.height().to_pixels() as u32,
                );
            }
        }

        pass.set_stencil_reference(self.current_pipeline.stencil_ref_value());

        let mut seen = Vec::new();

        // Create a binding for each unique buffer that we encounter.
        // TODO - deduplicate this with the similar logic in set_pipelines
        let mut i = 0;
        for attr in self.vertex_attributes.iter().flatten() {
            if !seen.iter().any(|b| Rc::ptr_eq(b, &attr.buffer)) {
                pass.set_vertex_buffer(i as u32, attr.buffer.buffer.slice(..));
                seen.push(attr.buffer.clone());
                i += 1;
            }
        }
        pass
    }
}

pub struct IndexBufferWrapper {
    pub buffer: wgpu::Buffer,
    /// A cpu-side copy of the buffer data. This is used to allow us to
    /// perform unaligned writes to the GPU buffer, which is required by ActionScript.
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub struct VertexBufferWrapper {
    pub buffer: wgpu::Buffer,
    pub data_32_per_vertex: u8,
}

#[derive(Debug)]
pub struct TextureWrapper {
    texture: wgpu::Texture,
    streaming_mip_level: Cell<u32>,
    max_uploaded_mip_level: Cell<u32>,
}

impl TextureWrapper {
    fn update_uploaded_mip_level(&self, mip_level: u32) -> bool {
        let mut changed = false;
        if mip_level < self.streaming_mip_level.get() {
            self.streaming_mip_level.set(mip_level);
            changed = true;
        }
        if mip_level > self.max_uploaded_mip_level.get() {
            self.max_uploaded_mip_level.set(mip_level);
            changed = true;
        }
        changed
    }

    fn create_view(&self, cube: bool) -> TextureView {
        let base_mip_level = self.streaming_mip_level.get();
        let max_uploaded = self.max_uploaded_mip_level.get();
        // Only expose mip levels that have actually been uploaded. Otherwise
        // sampling with a mip filter would read uninitialized levels and turn
        // minified textures black.
        let mip_level_count = (max_uploaded.saturating_sub(base_mip_level) + 1)
            .min(self.texture.mip_level_count() - base_mip_level);
        let mut view = TextureViewDescriptor {
            base_mip_level,
            mip_level_count: Some(mip_level_count),
            ..Default::default()
        };
        if cube {
            view.dimension = Some(wgpu::TextureViewDimension::Cube);
            view.array_layer_count = Some(6);
        }
        self.texture.create_view(&view)
    }
}

impl IndexBuffer for IndexBufferWrapper {}
impl VertexBuffer for VertexBufferWrapper {}
impl ruffle_render::backend::Texture for TextureWrapper {
    fn width(&self) -> u32 {
        self.texture.width()
    }
    fn height(&self) -> u32 {
        self.texture.height()
    }
}

// Context3D.setVertexBufferAt supports up to 8 vertex buffer attributes
const MAX_VERTEX_ATTRIBUTES: usize = 8;

#[derive(Clone, Debug)]
pub struct VertexAttributeInfo {
    // An offset in units of buffer entries (f32 or u8)
    offset_in_32bit_units: u64,
    format: Context3DVertexBufferFormat,
    buffer: Rc<VertexBufferWrapper>,
}

impl Context3D for WgpuContext3D {
    fn profile(&self) -> Context3DProfile {
        self.profile
    }
    fn driver_info(&self) -> String {
        let adapter = self.descriptors.adapter.get_info();
        format!("WGPU ({:?}: {})", adapter.backend, adapter.name)
    }
    fn max_back_buffer_width(&self) -> u32 {
        self.descriptors.limits.max_texture_dimension_2d
    }
    fn max_back_buffer_height(&self) -> u32 {
        self.descriptors.limits.max_texture_dimension_2d
    }
    fn scissor_rectangle_is_valid(&self) -> bool {
        let Some(rect) = &self.scissor_rectangle else {
            return true;
        };
        let Some(current_size) = self.current_texture_size else {
            return false;
        };

        rect.x_min.to_pixels() >= 0.0
            && rect.y_min.to_pixels() >= 0.0
            && (rect.x_max.to_pixels() as u32) <= current_size.width
            && (rect.y_max.to_pixels() as u32) <= current_size.height
            && rect.x_min != rect.x_max
            && rect.y_min != rect.y_max
    }
    fn missing_vertex_attribute_data(&mut self) -> bool {
        if !self.current_pipeline.has_shaders()
            || self.current_pipeline.has_unbound_required_textures()
        {
            return false;
        }

        match self
            .current_pipeline
            .rebuild_pipeline(&self.descriptors, &self.vertex_attributes)
        {
            Ok(Some((pipeline, bind_group))) => {
                self.compiled_pipeline = Some(pipeline);
                self.bind_group = Some(bind_group);
                false
            }
            Ok(None) => false,
            Err(naga_agal::Error::MissingVertexAttributeData) => true,
            Err(error) => {
                tracing::error!("Failed to compile AGAL shaders during validation: {error:?}");
                false
            }
        }
    }
    fn bitmap_handle(&self) -> BitmapHandle {
        self.front_buffer_raw_texture_handle.clone()
    }
    fn back_buffer_handle(&self) -> Option<BitmapHandle> {
        self.back_buffer_size
            .map(|_| self.back_buffer_raw_texture_handle.clone())
    }
    fn back_buffer_size(&self) -> Option<(u32, u32)> {
        self.back_buffer_size.map(|size| (size.width, size.height))
    }
    fn buffers_cleared(&self) -> bool {
        self.seen_clear_command
    }
    fn should_render(&self) -> bool {
        // If this is None, we haven't called configureBackBuffer yet.
        self.current_texture_view.is_some()
    }

    fn create_index_buffer(
        &mut self,
        _ruffle_usage: ruffle_render::backend::BufferUsage,
        num_indices: u32,
    ) -> Box<dyn IndexBuffer> {
        let size = align_copy_buffer_size(num_indices as usize * std::mem::size_of::<u16>()) as u32;
        let buffer = self.descriptors.device.create_buffer(&BufferDescriptor {
            label: None,
            size: size as u64,
            usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Box::new(IndexBufferWrapper {
            buffer,
            data: vec![0; size as usize],
        })
    }

    fn create_vertex_buffer(
        &mut self,
        _usage: ruffle_render::backend::BufferUsage,
        num_vertices: u32,
        data_32_per_vertex: u8,
    ) -> Rc<dyn VertexBuffer> {
        let buffer = self.descriptors.device.create_buffer(&BufferDescriptor {
            label: None,
            // Each data value is 4 bytes
            size: num_vertices as u64 * data_32_per_vertex as u64 * 4,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Rc::new(VertexBufferWrapper {
            buffer,
            data_32_per_vertex,
        })
    }

    fn disposed_index_buffer_handle(&self) -> Box<dyn IndexBuffer> {
        let buffer = self.descriptors.device.create_buffer(&BufferDescriptor {
            label: Some("Disposed Context3D index buffer"),
            size: 4,
            usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Box::new(IndexBufferWrapper {
            buffer,
            data: vec![0; 4],
        })
    }

    fn disposed_vertex_buffer_handle(&self) -> Rc<dyn VertexBuffer> {
        let buffer = self.descriptors.device.create_buffer(&BufferDescriptor {
            label: Some("Disposed Context3D vertex buffer"),
            size: 16,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Rc::new(VertexBufferWrapper {
            buffer,
            data_32_per_vertex: 4,
        })
    }

    fn disposed_texture_handle(&self) -> Rc<dyn Context3DTexture> {
        let format = TextureFormat::Rgba8Unorm;
        let texture = self.descriptors.device.create_texture(&TextureDescriptor {
            label: Some("Disposed Context3D texture"),
            size: Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            view_formats: &[format],
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
        });
        Rc::new(TextureWrapper {
            texture,
            streaming_mip_level: Cell::new(0),
            max_uploaded_mip_level: Cell::new(0),
        })
    }

    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        format: ruffle_render::backend::Context3DTextureFormat,
        _optimize_for_render_to_texture: bool,
        streaming_levels: u32,
    ) -> Result<Rc<dyn ruffle_render::backend::Texture>, Error> {
        let format = convert_texture_format(format);

        if width == 0 || height == 0 {
            return Err(Error::Unimplemented("zero-sized Context3D texture".into()));
        }

        // Wgpu doesn't support using this as a render attachment. Hopefully no swfs try
        // to use it as one.
        let render_attachment = if matches!(format, TextureFormat::Bc3RgbaUnorm) {
            TextureUsages::empty()
        } else {
            TextureUsages::RENDER_ATTACHMENT
        };

        let max_streaming_level = u32::BITS - width.min(height).leading_zeros() - 1;
        if streaming_levels > max_streaming_level {
            return Err(Error::Unimplemented(
                format!("invalid streamingLevels={streaming_levels}").into(),
            ));
        }

        let texture = self.descriptors.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: u32::BITS - width.max(height).leading_zeros(),
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            view_formats: &[format],
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | render_attachment,
        });
        Ok(Rc::new(TextureWrapper {
            texture,
            streaming_mip_level: Cell::new(streaming_levels),
            max_uploaded_mip_level: Cell::new(0),
        }))
    }

    fn create_cube_texture(
        &mut self,
        size: u32,
        format: ruffle_render::backend::Context3DTextureFormat,
        _optimize_for_render_to_texture: bool,
        streaming_levels: u32,
    ) -> Result<Rc<dyn ruffle_render::backend::Texture>, Error> {
        let format = convert_texture_format(format);

        if size == 0 {
            return Err(Error::Unimplemented(
                "zero-sized Context3D cube texture".into(),
            ));
        }

        let max_streaming_level = u32::BITS - size.leading_zeros() - 1;
        if streaming_levels > max_streaming_level {
            return Err(Error::Unimplemented(
                format!("invalid streamingLevels={streaming_levels}").into(),
            ));
        }

        let texture = self.descriptors.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: u32::BITS - size.leading_zeros(),
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            view_formats: &[format],
            // Note - `optimize_for_render_to_texture` is just a hint, so
            // have to use `TextureUsages::TEXTURE_BINDING` even if the hint
            // is `false`.
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_DST
                | TextureUsages::RENDER_ATTACHMENT,
        });
        Ok(Rc::new(TextureWrapper {
            texture,
            streaming_mip_level: Cell::new(streaming_levels),
            max_uploaded_mip_level: Cell::new(0),
        }))
    }

    fn upload_shaders(
        &mut self,
        module: &RefCell<Option<Rc<dyn ShaderModule>>>,
        vertex_shader_agal: Vec<u8>,
        fragment_shader_agal: Vec<u8>,
    ) -> Result<(), AgalError> {
        let shader_pair = ShaderPairAgal::new(vertex_shader_agal, fragment_shader_agal)?;

        *module.borrow_mut() = Some(Rc::new(shader_pair));

        Ok(())
    }

    fn process_command(&mut self, command: Context3DCommand<'_>) {
        match command {
            Context3DCommand::Clear {
                red,
                green,
                blue,
                alpha,
                depth,
                stencil,
                mask,
            } => {
                self.clear_color = Some(ClearColor {
                    rgb: wgpu::Color {
                        r: red,
                        g: green,
                        b: blue,
                        a: alpha,
                    },
                    mask,
                    depth: depth as f32,
                    stencil,
                });
                self.seen_clear_command = true;
            }
            Context3DCommand::ConfigureBackBuffer {
                width,
                height,
                anti_alias,
                depth_and_stencil,
                wants_best_resolution: _,
                wants_best_resolution_on_browser_zoom: _,
            } => {
                self.current_render_texture = None;
                let format = wgpu::TextureFormat::Rgba8Unorm;

                let mut sample_count = anti_alias;
                if sample_count == 0 {
                    sample_count = 1;
                }
                let next_pot = sample_count.next_power_of_two();
                if sample_count != next_pot {
                    // Round down to nearest power of 2
                    sample_count = next_pot / 2;
                }
                sample_count =
                    supported_sample_count(&self.descriptors.adapter, sample_count, format);

                let texture_label = create_debug_label!("Render target texture");

                let make_it = || {
                    // TODO - see if we can deduplicate this with the code in `CommandTarget`
                    let wgpu_texture =
                        self.descriptors
                            .device
                            .create_texture(&wgpu::TextureDescriptor {
                                label: texture_label.as_deref(),
                                size: Extent3d {
                                    width,
                                    height,
                                    depth_or_array_layers: 1,
                                },
                                mip_level_count: 1,
                                sample_count,
                                dimension: wgpu::TextureDimension::D2,
                                format,
                                view_formats: &[format],
                                usage: if sample_count > 1 {
                                    wgpu::TextureUsages::RENDER_ATTACHMENT
                                } else {
                                    wgpu::TextureUsages::RENDER_ATTACHMENT
                                        | wgpu::TextureUsages::COPY_SRC
                                        | wgpu::TextureUsages::TEXTURE_BINDING
                                },
                            });

                    let resolve_texture = if sample_count > 1 {
                        Some(
                            self.descriptors
                                .device
                                .create_texture(&wgpu::TextureDescriptor {
                                    label: texture_label.as_deref(),
                                    size: Extent3d {
                                        width,
                                        height,
                                        depth_or_array_layers: 1,
                                    },
                                    mip_level_count: 1,
                                    sample_count: 1,
                                    dimension: wgpu::TextureDimension::D2,
                                    format,
                                    view_formats: &[format],
                                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                                        | wgpu::TextureUsages::COPY_SRC
                                        | wgpu::TextureUsages::TEXTURE_BINDING,
                                }),
                        )
                    } else {
                        None
                    };
                    (wgpu_texture, resolve_texture)
                };

                let (back_buffer_texture, back_buffer_resolve_texture) = make_it();
                let (front_buffer_texture, front_buffer_resolve_texture) = make_it();

                self.current_texture_view =
                    Some(back_buffer_texture.create_view(&Default::default()));

                if depth_and_stencil {
                    self.back_buffer_depth_texture_view =
                        Some(self.create_depth_texture(width, height, sample_count));
                    self.front_buffer_depth_texture_view =
                        Some(self.create_depth_texture(width, height, sample_count));
                    self.current_depth_texture_view = self.back_buffer_depth_texture_view.clone();
                } else {
                    self.back_buffer_depth_texture_view = None;
                    self.front_buffer_depth_texture_view = None;
                    self.current_depth_texture_view = None;
                }

                // Keep track of the texture/depth views, so that we can later
                // restore them in `set_render_to_back_buffer`
                self.back_buffer_sample_count = sample_count;
                self.back_buffer_size = Some(Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                });
                self.current_texture_size = self.back_buffer_size;
                self.back_buffer_texture_view = self.current_texture_view.clone();
                self.back_buffer_resolve_texture_view = back_buffer_resolve_texture
                    .as_ref()
                    .map(|t| t.create_view(&Default::default()));

                self.front_buffer_texture_view =
                    Some(front_buffer_texture.create_view(&Default::default()));
                self.front_buffer_resolve_texture_view = front_buffer_resolve_texture
                    .as_ref()
                    .map(|t| t.create_view(&Default::default()));

                if sample_count > 1 {
                    self.current_texture_resolve_view = Some(
                        back_buffer_resolve_texture
                            .as_ref()
                            .unwrap()
                            .create_view(&Default::default()),
                    );

                    // We always use a non-multisampled texture as our raw texture handle,
                    // which is what the Stage rendering code expects. In multisample mode,
                    // this is our resolve texture.
                    self.back_buffer_raw_texture_handle = BitmapHandle(Arc::new(Texture {
                        view: self.back_buffer_resolve_texture_view.clone().unwrap(),
                        texture: back_buffer_resolve_texture.unwrap(),
                        repeating_linear: Default::default(),
                        repeating_nearest: Default::default(),
                        clamped_linear: Default::default(),
                        clamped_nearest: Default::default(),
                        copy_count: Cell::new(0),
                    }));
                    self.front_buffer_raw_texture_handle = BitmapHandle(Arc::new(Texture {
                        view: self.front_buffer_resolve_texture_view.clone().unwrap(),
                        texture: front_buffer_resolve_texture.unwrap(),
                        repeating_linear: Default::default(),
                        repeating_nearest: Default::default(),
                        clamped_linear: Default::default(),
                        clamped_nearest: Default::default(),
                        copy_count: Cell::new(0),
                    }));
                } else {
                    // In non-multisample mode, we don't have a separate resolve buffer,
                    // so our main texture gets used as the raw texture handle.

                    self.back_buffer_raw_texture_handle = BitmapHandle(Arc::new(Texture {
                        view: self.back_buffer_texture_view.clone().unwrap(),
                        texture: back_buffer_texture,
                        repeating_linear: Default::default(),
                        repeating_nearest: Default::default(),
                        clamped_linear: Default::default(),
                        clamped_nearest: Default::default(),
                        copy_count: Cell::new(0),
                    }));
                    self.front_buffer_raw_texture_handle = BitmapHandle(Arc::new(Texture {
                        view: self.front_buffer_texture_view.clone().unwrap(),
                        texture: front_buffer_texture,
                        repeating_linear: Default::default(),
                        repeating_nearest: Default::default(),
                        clamped_linear: Default::default(),
                        clamped_nearest: Default::default(),
                        copy_count: Cell::new(0),
                    }));
                    self.current_texture_resolve_view = None;
                }

                self.current_pipeline
                    .update_has_depth_texture(depth_and_stencil);
                self.current_pipeline.update_sample_count(sample_count);

                // The new buffers have to be cleared before they're used.
                self.seen_clear_command = false;
            }
            Context3DCommand::UploadToIndexBuffer {
                buffer,
                start_offset,
                data,
            } => {
                if data.is_empty() {
                    return;
                }
                let buffer: &mut IndexBufferWrapper = <dyn Any>::downcast_mut(buffer).unwrap();

                // Unfortunately, ActionScript works with 2-byte indices, while wgpu requires
                // copy offsets and sizes to have 4-byte alignment. To support this, we need
                // to keep a copy of the data on the CPU side. We round *down* the offset to
                // the closest multiple of 4 bytes, and round *up* the length to the closest
                // multiple of 4 bytes. We then perform a copy from our CPU-side buffer, which
                // which uses the existing data (at the beginning or end) to fill out the copy
                // to the required length and offset. Without this, we would lose data in the CPU
                // buffer whenever we performed a copy with an unalignd offset or length.
                let offset_bytes = start_offset * std::mem::size_of::<u16>();
                let rounded_down_offset =
                    offset_bytes - (offset_bytes % COPY_BUFFER_ALIGNMENT as usize);
                let rounded_up_length = align_copy_buffer_size(data.len());

                buffer.data[offset_bytes..(offset_bytes + data.len())].copy_from_slice(data);
                self.buffer_staging_belt
                    .write_buffer(
                        &mut self.buffer_command_encoder,
                        &buffer.buffer,
                        rounded_down_offset as u64,
                        NonZeroU64::new(rounded_up_length as u64).unwrap(),
                    )
                    .copy_from_slice(
                        &buffer.data
                            [rounded_down_offset..(rounded_down_offset + rounded_up_length)],
                    );
            }

            Context3DCommand::UploadToVertexBuffer {
                buffer,
                start_vertex,
                data32_per_vertex,
                data,
            } => {
                if data.is_empty() {
                    return;
                }

                let buffer: Rc<VertexBufferWrapper> =
                    Rc::<dyn Any>::downcast(buffer.clone()).unwrap();

                // ActionScript can only work with 32-bit chunks of data, so our `write_buffer`
                // offset and size will always be a multiple of `COPY_BUFFER_ALIGNMENT` (4 bytes)
                self.buffer_staging_belt
                    .write_buffer(
                        &mut self.buffer_command_encoder,
                        &buffer.buffer,
                        (start_vertex * (data32_per_vertex as usize) * std::mem::size_of::<f32>())
                            as u64,
                        NonZeroU64::new(data.len() as u64).unwrap(),
                    )
                    .slice(..data.len())
                    .copy_from_slice(data);
            }

            Context3DCommand::SetRenderToTexture {
                texture,
                enable_depth_and_stencil,
                anti_alias,
                surface_selector,
            } => {
                let texture_wrapper =
                    <dyn Any>::downcast_ref::<TextureWrapper>(texture.as_ref()).unwrap();
                let mut sample_count = anti_alias;
                if sample_count == 0 {
                    sample_count = 1;
                }
                #[cfg(target_family = "wasm")]
                {
                    if sample_count > 1
                        && matches!(
                            self.descriptors.adapter.get_info().backend,
                            wgpu::Backend::Gl
                        )
                        && (texture_wrapper.texture.dimension() != wgpu::TextureDimension::D2
                            || texture_wrapper.texture.depth_or_array_layers() != 1)
                    {
                        tracing::warn!(
                            "Context.setRenderToTexture with antiAlias > 1 is only supported for single-layer 2D textures on WebGL"
                        );
                        sample_count = 1;
                    }
                }
                sample_count = supported_sample_count(
                    &self.descriptors.adapter,
                    sample_count,
                    texture_wrapper.texture.format(),
                );
                self.current_texture_size = Some(Extent3d {
                    width: texture_wrapper.texture.width(),
                    height: texture_wrapper.texture.height(),
                    depth_or_array_layers: texture_wrapper.texture.depth_or_array_layers(),
                });

                let view_desc = TextureViewDescriptor {
                    base_array_layer: surface_selector,
                    array_layer_count: Some(1),
                    mip_level_count: Some(1),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    ..Default::default()
                };

                if sample_count != 1 {
                    let texture_label = create_debug_label!("Render target texture MSAA");

                    let msaa_texture =
                        self.descriptors
                            .device
                            .create_texture(&wgpu::TextureDescriptor {
                                label: texture_label.as_deref(),
                                size: Extent3d {
                                    width: texture_wrapper.texture.width(),
                                    height: texture_wrapper.texture.height(),
                                    depth_or_array_layers: texture_wrapper
                                        .texture
                                        .depth_or_array_layers(),
                                },
                                mip_level_count: 1,
                                sample_count,
                                dimension: texture_wrapper.texture.dimension(),
                                format: texture_wrapper.texture.format(),
                                view_formats: &[texture_wrapper.texture.format()],
                                // The MSAA texture is only a render attachment.
                                // The resolve target is the sampled texture below.
                                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            });

                    self.current_texture_resolve_view =
                        Some(texture_wrapper.texture.create_view(&view_desc));
                    self.current_texture_view = Some(msaa_texture.create_view(&view_desc));
                } else {
                    self.current_texture_resolve_view = None;
                    self.current_texture_view =
                        Some(texture_wrapper.texture.create_view(&view_desc));
                }

                if enable_depth_and_stencil {
                    self.current_depth_texture_view = Some(self.create_depth_texture(
                        texture_wrapper.texture.width(),
                        texture_wrapper.texture.height(),
                        sample_count,
                    ));
                } else {
                    self.current_depth_texture_view = None;
                }

                self.current_pipeline
                    .update_has_depth_texture(enable_depth_and_stencil);
                self.current_pipeline.remove_texture(&texture);
                self.current_render_texture = Some(texture.clone());
                self.current_pipeline.update_sample_count(sample_count);
                self.current_pipeline
                    .update_target_format(texture_wrapper.texture.format());
            }

            Context3DCommand::SetRenderToBackBuffer => {
                self.set_render_to_back_buffer();
            }

            Context3DCommand::DrawTriangles {
                index_buffer,
                first_index,
                num_triangles,
            } => {
                let index_buffer: &IndexBufferWrapper =
                    <dyn Any>::downcast_ref(index_buffer).unwrap();

                let indices =
                    (first_index as u32)..((first_index as u32) + (num_triangles as u32 * 3));

                let (can_draw, new_pipeline) =
                    if self.current_pipeline.has_unbound_required_textures() {
                        (false, None)
                    } else {
                        match self
                            .current_pipeline
                            .rebuild_pipeline(&self.descriptors, &self.vertex_attributes)
                        {
                            Ok(new_pipeline) => (true, new_pipeline),
                            // Flash skips the draw when the vertex shader reads
                            // an attribute that has no vertex buffer bound.
                            Err(naga_agal::Error::MissingVertexAttributeData) => (false, None),
                            Err(e) => {
                                tracing::error!("Failed to compile AGAL shaders: {e:?}");
                                (false, None)
                            }
                        }
                    };

                if !self.seen_clear_command {
                    tracing::warn!(
                        "Context3D::present: drawTriangles called without first calling clear()"
                    );
                }

                self.buffer_staging_belt.finish();
                let new_encoder = self.descriptors.device.create_command_encoder(
                    &wgpu::CommandEncoderDescriptor {
                        label: create_debug_label!("Buffer command encoder").as_deref(),
                    },
                );
                let finished_buffer_command_encoder =
                    std::mem::replace(&mut self.buffer_command_encoder, new_encoder);

                // Note - we need to unconditionally re-create the render pass, since we had to submit the
                // buffer command encoder above.

                if let Some((new_pipeline, new_bind_group)) = new_pipeline {
                    self.compiled_pipeline = Some(new_pipeline);
                    self.bind_group = Some(new_bind_group);
                }

                let mut render_command_encoder = self.descriptors.device.create_command_encoder(
                    &wgpu::CommandEncoderDescriptor {
                        label: create_debug_label!("Render command encoder").as_deref(),
                    },
                );

                let mut render_pass = self.make_render_pass(&mut render_command_encoder);

                render_pass
                    .set_index_buffer(index_buffer.buffer.slice(..), wgpu::IndexFormat::Uint16);

                if can_draw {
                    render_pass.draw_indexed(indices, 0, 0..1);
                }

                // A `RenderPass` needs to hold references to several fields in `self`, so we can't
                // easily re-use it across multiple `DrawTriangles` calls.
                drop(render_pass);

                self.descriptors.queue.submit([
                    finished_buffer_command_encoder.finish(),
                    render_command_encoder.finish(),
                ]);
                self.buffer_staging_belt.recall();
            }

            Context3DCommand::SetVertexBufferAt {
                index,
                buffer,
                buffer_offset,
            } => {
                let info = if let Some((buffer, format)) = buffer {
                    let buffer =
                        Rc::<dyn Any>::downcast::<VertexBufferWrapper>(buffer.clone()).unwrap();

                    Some(VertexAttributeInfo {
                        buffer,
                        offset_in_32bit_units: buffer_offset as u64,
                        format,
                    })
                } else {
                    None
                };

                self.vertex_attributes[index as usize] = info;
                self.current_pipeline
                    .update_vertex_buffer_at(index as usize);
            }
            Context3DCommand::DisposeVertexBuffer { buffer } => {
                let buffer_ptr = Rc::as_ptr(&buffer) as *const ();
                let mut changed = false;
                for attribute in &mut self.vertex_attributes {
                    if attribute.as_ref().is_some_and(|attribute| {
                        Rc::as_ptr(&attribute.buffer) as *const () == buffer_ptr
                    }) {
                        *attribute = None;
                        changed = true;
                    }
                }
                if changed {
                    self.current_pipeline.update_vertex_buffer_at(0);
                }
            }

            Context3DCommand::SetShaders { module } => {
                let shaders = module.map(|shader| Rc::<dyn Any>::downcast(shader).unwrap());

                self.current_pipeline.set_shaders(shaders)
            }
            Context3DCommand::SetProgramConstants {
                program_type,
                first_register,
                matrix_raw_data_column_major,
            } => {
                if matrix_raw_data_column_major.is_empty() {
                    return;
                }
                let buffer = match program_type {
                    ProgramType::Vertex => &self.current_pipeline.vertex_shader_uniforms,
                    ProgramType::Fragment => &self.current_pipeline.fragment_shader_uniforms,
                };

                let offset = first_register as u64
                    * AGAL_FLOATS_PER_REGISTER
                    * std::mem::size_of::<f32>() as u64;

                let mut buffer_view = self.buffer_staging_belt.write_buffer(
                    &mut self.buffer_command_encoder,
                    buffer,
                    offset,
                    NonZeroU64::new(std::mem::size_of_val(matrix_raw_data_column_major) as u64)
                        .unwrap(),
                );
                // Despite what the docs claim, we copy in *column* major order, rather than *row* major order.
                // See this code in OpenFL: https://github.com/openfl/openfl/blob/971a4c9e43b5472fd84d73920a2b7c1b3d8d9257/src/openfl/display3D/Context3D.hx#L1532-L1550
                // When the 'transposedMatrix' flag is false, it copies data *directly* from matrix.rawData,
                // which is stored in column-major order
                buffer_view.copy_from_slice(matrix_raw_data_column_major.as_flattened());
            }
            Context3DCommand::SetCulling { face } => {
                self.current_pipeline.set_culling(face);
            }
            Context3DCommand::CopyBitmapToTexture {
                source,
                source_width,
                source_height,
                dest,
                layer,
                mip_level,
            } => {
                let dest = Rc::<dyn Any>::downcast::<TextureWrapper>(dest).unwrap();

                // Unfortunately, we need to copy from the CPU data, rather than using the GPU texture.
                // The GPU side of a BitmapData can be updated at any time from non-Stage3D code.
                // If we were to use `self.buffer_command_encoder.copy_texture_to_texture`, the
                // BitmapData's gpu texture might be modified before we actually submit
                // `buffer_command_encoder` to the device.
                let dest_format = dest.texture.format();
                let (block_width, block_height) = dest_format.block_dimensions();
                // Compressed copies use the physical mip size, rounded up to whole
                // blocks. In particular, a 2x2 DXT5 mip still occupies one 4x4 block.
                let copy_width = source_width.div_ceil(block_width) * block_width;
                let copy_height = source_height.div_ceil(block_height) * block_height;
                let blocks_wide = copy_width / block_width;
                let rows_per_image = copy_height / block_height;
                let src_bytes_per_row = dest_format.block_copy_size(None).unwrap() * blocks_wide;

                let is_webgl_compressed = cfg!(target_family = "wasm")
                    && dest_format.is_compressed()
                    && self.descriptors.backend == wgpu::Backend::Gl;
                if is_webgl_compressed {
                    // WebGL requires the exact compressed byte count and does not
                    // support row padding in compressed uploads. Queue::write_texture
                    // accepts an unpadded layout and stages it using the GL backend's
                    // actual alignment instead of COPY_BYTES_PER_ROW_ALIGNMENT.
                    self.descriptors.queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &dest.texture,
                            mip_level,
                            origin: wgpu::Origin3d {
                                x: 0,
                                y: 0,
                                z: layer,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        source,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(src_bytes_per_row),
                            rows_per_image: Some(rows_per_image),
                        },
                        wgpu::Extent3d {
                            width: copy_width,
                            height: copy_height,
                            depth_or_array_layers: 1,
                        },
                    );
                } else {
                    // Wgpu requires us to pad the image rows to a multiple of
                    // COPY_BYTES_PER_ROW_ALIGNMENT on the other backends.
                    let dest_bytes_per_row =
                        src_bytes_per_row.next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
                    let dest_size = dest_bytes_per_row as u64 * rows_per_image as u64;
                    assert!(
                        dest_bytes_per_row >= src_bytes_per_row && dest_size >= source.len() as u64
                    );

                    let texture_buffer = self.descriptors.device.create_buffer(&BufferDescriptor {
                        label: None,
                        size: dest_size,
                        usage: BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });

                    // Chrome/Dawn fails `createBuffer` with `mappedAtCreation == true`
                    // even for small buffers, so upload through `writeBuffer` instead
                    // of mapping the buffer. `dest_bytes_per_row` is a multiple of
                    // COPY_BYTES_PER_ROW_ALIGNMENT (256), hence `dest_size` satisfies
                    // writeBuffer's 4-byte alignment requirement.
                    let mut padded_source = vec![0; dest_size as usize];
                    if dest_bytes_per_row == src_bytes_per_row {
                        // No padding, we can copy everything in one go.
                        padded_source[..source.len()].copy_from_slice(source);
                    } else {
                        // Copy row by row.
                        for (row, src) in
                            source.chunks_exact(src_bytes_per_row as usize).enumerate()
                        {
                            let row_start = row * dest_bytes_per_row as usize;
                            padded_source[row_start..row_start + src_bytes_per_row as usize]
                                .copy_from_slice(src);
                        }
                    }
                    self.descriptors
                        .queue
                        .write_buffer(&texture_buffer, 0, &padded_source);

                    self.buffer_command_encoder.copy_buffer_to_texture(
                        wgpu::TexelCopyBufferInfo {
                            buffer: &texture_buffer,
                            // The copy source uses the padded image data, with larger rows
                            layout: wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(dest_bytes_per_row),
                                rows_per_image: Some(rows_per_image),
                            },
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &dest.texture,
                            mip_level,
                            origin: wgpu::Origin3d {
                                x: 0,
                                y: 0,
                                z: layer,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        // The copy size uses the physical image extent.
                        wgpu::Extent3d {
                            width: copy_width,
                            height: copy_height,
                            depth_or_array_layers: 1,
                        },
                    );
                }

                if dest.update_uploaded_mip_level(mip_level) {
                    let texture_id: Rc<dyn Context3DTexture> = dest.clone();
                    self.current_pipeline
                        .update_texture_views(&texture_id, |cube| dest.create_view(cube));
                    self.bind_group = None;
                }
            }
            Context3DCommand::SetTextureAt {
                sampler,
                texture,
                cube,
            } => {
                let bound_texture = if let Some(texture) = texture {
                    let texture_wrapper =
                        <dyn Any>::downcast_ref::<TextureWrapper>(texture.as_ref()).unwrap();

                    Some(BoundTextureData {
                        view: texture_wrapper.create_view(cube),
                        id: texture,
                        cube,
                    })
                } else {
                    None
                };

                self.current_pipeline
                    .update_texture_at(sampler as usize, bound_texture);
            }
            Context3DCommand::DisposeTexture { texture } => {
                self.current_pipeline.remove_texture(&texture);
                self.bind_group = None;
                if self
                    .current_render_texture
                    .as_ref()
                    .is_some_and(|render_texture| Rc::ptr_eq(render_texture, &texture))
                {
                    self.set_render_to_back_buffer();
                }
            }
            Context3DCommand::SetColorMask {
                red,
                green,
                blue,
                alpha,
            } => {
                let mut color_mask = wgpu::ColorWrites::empty();
                color_mask.set(wgpu::ColorWrites::RED, red);
                color_mask.set(wgpu::ColorWrites::GREEN, green);
                color_mask.set(wgpu::ColorWrites::BLUE, blue);
                color_mask.set(wgpu::ColorWrites::ALPHA, alpha);
                self.current_pipeline.update_color_mask(color_mask);
            }
            Context3DCommand::SetDepthTest {
                depth_mask,
                pass_compare_mode,
            } => {
                self.current_pipeline
                    .update_depth(depth_mask, pass_compare_mode.into_wgpu());
            }
            Context3DCommand::SetBlendFactors {
                source_factor,
                destination_factor,
            } => {
                // This returns (color_blend_factor, alpha_blend_factor)
                let convert_blend_factor =
                    |factor: Context3DBlendFactor| -> (wgpu::BlendFactor, wgpu::BlendFactor) {
                        match factor {
                            Context3DBlendFactor::Zero => {
                                (wgpu::BlendFactor::Zero, wgpu::BlendFactor::Zero)
                            }
                            Context3DBlendFactor::One => {
                                (wgpu::BlendFactor::One, wgpu::BlendFactor::One)
                            }
                            Context3DBlendFactor::OneMinusSourceAlpha => (
                                wgpu::BlendFactor::OneMinusSrcAlpha,
                                wgpu::BlendFactor::OneMinusSrcAlpha,
                            ),
                            Context3DBlendFactor::SourceAlpha => {
                                (wgpu::BlendFactor::SrcAlpha, wgpu::BlendFactor::SrcAlpha)
                            }
                            Context3DBlendFactor::OneMinusDestinationAlpha => (
                                wgpu::BlendFactor::OneMinusDstAlpha,
                                wgpu::BlendFactor::OneMinusDstAlpha,
                            ),
                            Context3DBlendFactor::DestinationAlpha => {
                                (wgpu::BlendFactor::DstAlpha, wgpu::BlendFactor::DstAlpha)
                            }

                            Context3DBlendFactor::OneMinusSourceColor => (
                                wgpu::BlendFactor::OneMinusSrc,
                                wgpu::BlendFactor::OneMinusSrcAlpha,
                            ),
                            Context3DBlendFactor::SourceColor => {
                                (wgpu::BlendFactor::Src, wgpu::BlendFactor::SrcAlpha)
                            }
                            Context3DBlendFactor::OneMinusDestinationColor => (
                                wgpu::BlendFactor::OneMinusDst,
                                wgpu::BlendFactor::OneMinusDstAlpha,
                            ),
                            Context3DBlendFactor::DestinationColor => {
                                (wgpu::BlendFactor::Dst, wgpu::BlendFactor::DstAlpha)
                            }
                        }
                    };
                let (source_blend_factor, source_alpha_blend_factor) =
                    convert_blend_factor(source_factor);
                let (destination_blend_factor, destination_alpha_blend_factor) =
                    convert_blend_factor(destination_factor);
                // The operation is always Add for Stage3D
                self.current_pipeline.update_blend_factors(
                    wgpu::BlendComponent {
                        src_factor: source_blend_factor,
                        dst_factor: destination_blend_factor,
                        operation: wgpu::BlendOperation::Add,
                    },
                    wgpu::BlendComponent {
                        src_factor: source_alpha_blend_factor,
                        dst_factor: destination_alpha_blend_factor,
                        operation: wgpu::BlendOperation::Add,
                    },
                );
            }
            Context3DCommand::SetSamplerStateAt {
                sampler,
                wrap,
                filter,
                mip_filter,
            } => {
                self.current_pipeline.update_sampler_state_at(
                    sampler as usize,
                    wrap,
                    filter,
                    mip_filter,
                );
            }
            Context3DCommand::SetScissorRectangle { rect } => {
                self.scissor_rectangle = rect;
            }
            Context3DCommand::SetStencilActions {
                triangle_face,
                compare_mode,
                on_both_pass,
                on_depth_fail,
                on_depth_pass_stencil_fail,
            } => {
                self.current_pipeline.update_stencil_actions(
                    triangle_face,
                    compare_mode,
                    on_both_pass,
                    on_depth_fail,
                    on_depth_pass_stencil_fail,
                );
            }
            Context3DCommand::SetStencilReferenceValue {
                reference_value,
                read_mask,
                write_mask,
            } => {
                self.current_pipeline.update_stencil_reference_value(
                    reference_value,
                    read_mask,
                    write_mask,
                );
            }
        }
    }

    fn copy_bitmap_handle_to_texture(
        &mut self,
        source: BitmapHandle,
        source_width: u32,
        source_height: u32,
        dest: Rc<dyn Context3DTexture>,
        layer: u32,
        mip_level: u32,
    ) -> bool {
        let source = crate::as_texture(&source);
        let Ok(dest) = Rc::<dyn Any>::downcast::<TextureWrapper>(dest) else {
            return false;
        };
        if source.texture.format() != dest.texture.format() || dest.texture.format().is_compressed()
        {
            return false;
        }
        self.buffer_command_encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &source.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &dest.texture,
                mip_level,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            Extent3d {
                width: source_width,
                height: source_height,
                depth_or_array_layers: 1,
            },
        );
        if dest.update_uploaded_mip_level(mip_level) {
            let texture_id: Rc<dyn Context3DTexture> = dest.clone();
            self.current_pipeline
                .update_texture_views(&texture_id, |cube| dest.create_view(cube));
            self.bind_group = None;
        }
        true
    }

    fn flush(&mut self) {
        // DrawTriangles submits its commands immediately, but a clear is
        // deferred until the next render pass. Flush both the buffer uploads
        // and that pending clear before another operation reads the target.
        self.buffer_staging_belt.finish();
        let new_encoder =
            self.descriptors
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: create_debug_label!("Buffer command encoder").as_deref(),
                });
        let finished_buffer_command_encoder =
            std::mem::replace(&mut self.buffer_command_encoder, new_encoder);

        let mut render_command_encoder =
            self.descriptors
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: create_debug_label!("Render command encoder").as_deref(),
                });
        if self.clear_color.is_some() && self.current_texture_view.is_some() {
            let render_pass = self.make_render_pass(&mut render_command_encoder);
            drop(render_pass);
        }

        self.descriptors.queue.submit([
            finished_buffer_command_encoder.finish(),
            render_command_encoder.finish(),
        ]);
        self.buffer_staging_belt.recall();
    }

    #[instrument(level = "debug", skip_all)]
    fn present(&mut self) {
        std::mem::swap(
            &mut self.back_buffer_raw_texture_handle,
            &mut self.front_buffer_raw_texture_handle,
        );
        std::mem::swap(
            &mut self.back_buffer_texture_view,
            &mut self.front_buffer_texture_view,
        );
        std::mem::swap(
            &mut self.back_buffer_resolve_texture_view,
            &mut self.front_buffer_resolve_texture_view,
        );
        std::mem::swap(
            &mut self.back_buffer_depth_texture_view,
            &mut self.front_buffer_depth_texture_view,
        );

        self.set_render_to_back_buffer();
        self.seen_clear_command = false;
        self.clear_color = None;
    }
}

#[derive(Copy, Clone)]
pub struct ClearColor {
    rgb: wgpu::Color,
    depth: f32,
    stencil: u32,
    mask: u32,
}

fn convert_texture_format(input: Context3DTextureFormat) -> wgpu::TextureFormat {
    match input {
        // Some of these formats are unsupported by wgpu to various degrees:
        // * Bgra doesn't exist in webgl
        //
        // Instead, we just use Rgba8Unorm, which is the closest thing we have.
        // When we implement Texture.uploadFromByteArray, we'll need to convert
        // the user-supplied data to Rgba8Unorm.
        //
        // The Rgba8Unorm format stores more data for each channel, so this
        // will result in (hopefully minor) rendering differences.
        Context3DTextureFormat::Bgra => TextureFormat::Rgba8Unorm,
        Context3DTextureFormat::BgraPacked => TextureFormat::Rgba8Unorm,
        // Wgpu doesn't have 'Rgb8Unorm', so we use 'Rgba8Unorm' instead.
        // Applications *should* use an opaque Bitmap with this format, so the
        // alpha channel should be set to 1.0 and have no effect.
        // FIXME: Validate that this is actually the case, and throw an
        // error if we get an unexpected bitmap from ActionScript
        Context3DTextureFormat::BgrPacked => TextureFormat::Rgba8Unorm,
        // Starling claims that this is dxt5, which has an alpha channel
        Context3DTextureFormat::CompressedAlpha => TextureFormat::Bc3RgbaUnorm,
        // Starling claims that this is dxt1. It's unclear if there's supposed
        // to be an alpha channel, so we're relying on SWFS doing "the right thing"
        // as with BgrPacked
        Context3DTextureFormat::Compressed => TextureFormat::Rgba8Unorm,
        Context3DTextureFormat::RgbaHalfFloat => TextureFormat::Rgba16Float,
    }
}

// Rounds up 'len' to the nearest multiple of COPY_BUFFER_ALIGNMENT
fn align_copy_buffer_size(len: usize) -> usize {
    let align = COPY_BUFFER_ALIGNMENT as usize;
    (len + align - 1) & !(align - 1)
}
