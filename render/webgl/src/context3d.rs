use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
};

use naga_agal::AgalError;
use ruffle_render::{
    backend::{
        BufferUsage, Context3D, Context3DBlendFactor, Context3DCommand, Context3DCompareMode,
        Context3DMipFilter, Context3DProfile, Context3DStencilAction, Context3DTextureFilter,
        Context3DTextureFormat, Context3DTriangleFace, Context3DWrapMode, IndexBuffer, ProgramType,
        ShaderModule, Texture, VertexBuffer,
    },
    bitmap::BitmapHandle,
    error::Error,
};
use swf::{Rectangle, Twips};
use wasm_bindgen::JsCast;
use web_sys::{
    WebGl2RenderingContext as Gl2, WebGlBuffer, WebGlFramebuffer, WebGlRenderbuffer,
    WebGlRenderingContext as Gl, WebGlSampler, WebGlTexture, WebGlVertexArrayObject,
};

use crate::RegistryData;

const COMPRESSED_RGBA_S3TC_DXT5_EXT: u32 = 0x83F3;

struct RenderTarget {
    gl: Gl,
    framebuffer: WebGlFramebuffer,
    resolve_framebuffer: Option<WebGlFramebuffer>,
    color: Option<WebGlRenderbuffer>,
    depth_stencil: Option<WebGlRenderbuffer>,
    bitmap: BitmapHandle,
}

struct TextureRenderTarget {
    gl: Gl,
    framebuffer: WebGlFramebuffer,
    resolve_framebuffer: Option<WebGlFramebuffer>,
    color: Option<WebGlRenderbuffer>,
    depth_stencil: Option<WebGlRenderbuffer>,
    _texture: Rc<dyn Texture>,
    width: u32,
    height: u32,
}

impl Drop for TextureRenderTarget {
    fn drop(&mut self) {
        self.gl.delete_framebuffer(Some(&self.framebuffer));
        if let Some(framebuffer) = &self.resolve_framebuffer {
            self.gl.delete_framebuffer(Some(framebuffer));
        }
        if let Some(color) = &self.color {
            self.gl.delete_renderbuffer(Some(color));
        }
        if let Some(depth_stencil) = &self.depth_stencil {
            self.gl.delete_renderbuffer(Some(depth_stencil));
        }
    }
}

impl Drop for RenderTarget {
    fn drop(&mut self) {
        self.gl.delete_framebuffer(Some(&self.framebuffer));
        if let Some(framebuffer) = &self.resolve_framebuffer {
            self.gl.delete_framebuffer(Some(framebuffer));
        }
        if let Some(color) = &self.color {
            self.gl.delete_renderbuffer(Some(color));
        }
        if let Some(depth_stencil) = &self.depth_stencil {
            self.gl.delete_renderbuffer(Some(depth_stencil));
        }
    }
}

#[derive(Debug)]
struct WebGlTextureResource {
    gl: Gl,
    texture: Option<WebGlTexture>,
    width: u32,
    height: u32,
    streaming_mip_level: Cell<u32>,
    max_uploaded_mip_level: Cell<u32>,
    is_cube: bool,
    format: Context3DTextureFormat,
}

impl Drop for WebGlTextureResource {
    fn drop(&mut self) {
        if let Some(texture) = &self.texture {
            self.gl.delete_texture(Some(texture));
        }
    }
}

impl Texture for WebGlTextureResource {
    fn width(&self) -> u32 {
        self.width
    }

    fn height(&self) -> u32 {
        self.height
    }
}

struct WebGlSamplerResource {
    gl: Gl2,
    sampler: WebGlSampler,
}

impl Drop for WebGlSamplerResource {
    fn drop(&mut self) {
        self.gl.delete_sampler(Some(&self.sampler));
    }
}

struct WebGlIndexBuffer {
    gl: Gl,
    buffer: Option<WebGlBuffer>,
    num_indices: u32,
    size_bytes: usize,
}

impl Drop for WebGlIndexBuffer {
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            self.gl.delete_buffer(Some(buffer));
        }
    }
}

impl IndexBuffer for WebGlIndexBuffer {}

struct WebGlVertexBuffer {
    gl: Gl,
    buffer: Option<WebGlBuffer>,
    data_32_per_vertex: u8,
    size_bytes: usize,
}

impl Drop for WebGlVertexBuffer {
    fn drop(&mut self) {
        if let Some(buffer) = &self.buffer {
            self.gl.delete_buffer(Some(buffer));
        }
    }
}

impl VertexBuffer for WebGlVertexBuffer {}

fn webgl_blend_factors(factor: Context3DBlendFactor) -> (u32, u32) {
    match factor {
        Context3DBlendFactor::DestinationAlpha => (Gl::DST_ALPHA, Gl::DST_ALPHA),
        Context3DBlendFactor::DestinationColor => (Gl::DST_COLOR, Gl::DST_ALPHA),
        Context3DBlendFactor::One => (Gl::ONE, Gl::ONE),
        Context3DBlendFactor::OneMinusDestinationAlpha => {
            (Gl::ONE_MINUS_DST_ALPHA, Gl::ONE_MINUS_DST_ALPHA)
        }
        Context3DBlendFactor::OneMinusDestinationColor => {
            (Gl::ONE_MINUS_DST_COLOR, Gl::ONE_MINUS_DST_ALPHA)
        }
        Context3DBlendFactor::OneMinusSourceAlpha => {
            (Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA)
        }
        Context3DBlendFactor::OneMinusSourceColor => {
            (Gl::ONE_MINUS_SRC_COLOR, Gl::ONE_MINUS_SRC_ALPHA)
        }
        Context3DBlendFactor::SourceAlpha => (Gl::SRC_ALPHA, Gl::SRC_ALPHA),
        Context3DBlendFactor::SourceColor => (Gl::SRC_COLOR, Gl::SRC_ALPHA),
        Context3DBlendFactor::Zero => (Gl::ZERO, Gl::ZERO),
    }
}

fn get_gl_enum(gl: &Gl, parameter: u32) -> Option<u32> {
    gl.get_parameter(parameter)
        .ok()
        .and_then(|value| value.as_f64())
        .map(|value| value as u32)
}

fn get_color_mask(gl: &Gl) -> Option<[bool; 4]> {
    let mask = gl
        .get_parameter(Gl::COLOR_WRITEMASK)
        .ok()?
        .dyn_into::<js_sys::Array>()
        .ok()?;
    Some([
        mask.get(0).as_bool()?,
        mask.get(1).as_bool()?,
        mask.get(2).as_bool()?,
        mask.get(3).as_bool()?,
    ])
}

fn webgl_compare_mode(compare_mode: Context3DCompareMode) -> u32 {
    match compare_mode {
        Context3DCompareMode::Never => Gl::NEVER,
        Context3DCompareMode::Less => Gl::LESS,
        Context3DCompareMode::Equal => Gl::EQUAL,
        Context3DCompareMode::LessEqual => Gl::LEQUAL,
        Context3DCompareMode::Greater => Gl::GREATER,
        Context3DCompareMode::NotEqual => Gl::NOTEQUAL,
        Context3DCompareMode::GreaterEqual => Gl::GEQUAL,
        Context3DCompareMode::Always => Gl::ALWAYS,
    }
}

fn webgl_stencil_action(action: Context3DStencilAction) -> u32 {
    match action {
        Context3DStencilAction::DecrementSaturate => Gl::DECR,
        Context3DStencilAction::DecrementWrap => Gl::DECR_WRAP,
        Context3DStencilAction::IncrementSaturate => Gl::INCR,
        Context3DStencilAction::IncrementWrap => Gl::INCR_WRAP,
        Context3DStencilAction::Invert => Gl::INVERT,
        Context3DStencilAction::Keep => Gl::KEEP,
        Context3DStencilAction::Set => Gl::REPLACE,
        Context3DStencilAction::Zero => Gl::ZERO,
    }
}

fn get_stencil_face_state(gl: &Gl, face: u32) -> Option<[u32; 7]> {
    let parameters = if face == Gl::FRONT {
        [
            Gl::STENCIL_FUNC,
            Gl::STENCIL_REF,
            Gl::STENCIL_VALUE_MASK,
            Gl::STENCIL_WRITEMASK,
            Gl::STENCIL_FAIL,
            Gl::STENCIL_PASS_DEPTH_FAIL,
            Gl::STENCIL_PASS_DEPTH_PASS,
        ]
    } else {
        [
            Gl::STENCIL_BACK_FUNC,
            Gl::STENCIL_BACK_REF,
            Gl::STENCIL_BACK_VALUE_MASK,
            Gl::STENCIL_BACK_WRITEMASK,
            Gl::STENCIL_BACK_FAIL,
            Gl::STENCIL_BACK_PASS_DEPTH_FAIL,
            Gl::STENCIL_BACK_PASS_DEPTH_PASS,
        ]
    };
    Some([
        get_gl_enum(gl, parameters[0])?,
        get_gl_enum(gl, parameters[1])?,
        get_gl_enum(gl, parameters[2])?,
        get_gl_enum(gl, parameters[3])?,
        get_gl_enum(gl, parameters[4])?,
        get_gl_enum(gl, parameters[5])?,
        get_gl_enum(gl, parameters[6])?,
    ])
}

fn restore_stencil_face_state(gl: &Gl, face: u32, state: [u32; 7]) {
    gl.stencil_func_separate(face, state[0], state[1] as i32, state[2]);
    gl.stencil_mask_separate(face, state[3]);
    gl.stencil_op_separate(face, state[4], state[5], state[6]);
}

fn stage3d_sampler_config(
    wrap: Context3DWrapMode,
    filter: Context3DTextureFilter,
    mip_filter: Context3DMipFilter,
) -> naga_agal::SamplerConfig {
    naga_agal::SamplerConfig {
        wrapping: match wrap {
            Context3DWrapMode::Clamp => naga_agal::Wrapping::Clamp,
            Context3DWrapMode::ClampURepeatV => naga_agal::Wrapping::ClampURepeatV,
            Context3DWrapMode::Repeat => naga_agal::Wrapping::Repeat,
            Context3DWrapMode::RepeatUClampV => naga_agal::Wrapping::RepeatUClampV,
        },
        filter: match filter {
            Context3DTextureFilter::Linear => naga_agal::Filter::Linear,
            Context3DTextureFilter::Nearest => naga_agal::Filter::Nearest,
            Context3DTextureFilter::Anisotropic2X => naga_agal::Filter::Anisotropic2x,
            Context3DTextureFilter::Anisotropic4X => naga_agal::Filter::Anisotropic4x,
            Context3DTextureFilter::Anisotropic8X => naga_agal::Filter::Anisotropic8x,
            Context3DTextureFilter::Anisotropic16X => naga_agal::Filter::Anisotropic16x,
        },
        mipmap: match mip_filter {
            Context3DMipFilter::None => naga_agal::Mipmap::Disable,
            Context3DMipFilter::Nearest => naga_agal::Mipmap::Nearest,
            Context3DMipFilter::Linear => naga_agal::Mipmap::Linear,
        },
    }
}

fn configure_webgl_sampler(gl: &Gl2, sampler: &WebGlSampler, config: naga_agal::SamplerConfig) {
    let (wrap_s, wrap_t) = match config.wrapping {
        naga_agal::Wrapping::Clamp => (Gl2::CLAMP_TO_EDGE, Gl2::CLAMP_TO_EDGE),
        naga_agal::Wrapping::ClampURepeatV => (Gl2::CLAMP_TO_EDGE, Gl2::REPEAT),
        naga_agal::Wrapping::Repeat => (Gl2::REPEAT, Gl2::REPEAT),
        naga_agal::Wrapping::RepeatUClampV => (Gl2::REPEAT, Gl2::CLAMP_TO_EDGE),
    };
    let filter = match config.filter {
        naga_agal::Filter::Nearest => Gl2::NEAREST,
        naga_agal::Filter::Linear
        | naga_agal::Filter::Anisotropic2x
        | naga_agal::Filter::Anisotropic4x
        | naga_agal::Filter::Anisotropic8x
        | naga_agal::Filter::Anisotropic16x => Gl2::LINEAR,
    };
    let min_filter = match (config.mipmap, filter) {
        (naga_agal::Mipmap::Disable, filter) => filter,
        (naga_agal::Mipmap::Nearest, Gl2::NEAREST) => Gl2::NEAREST_MIPMAP_NEAREST,
        (naga_agal::Mipmap::Nearest, _) => Gl2::LINEAR_MIPMAP_NEAREST,
        (naga_agal::Mipmap::Linear, Gl2::NEAREST) => Gl2::NEAREST_MIPMAP_LINEAR,
        (naga_agal::Mipmap::Linear, _) => Gl2::LINEAR_MIPMAP_LINEAR,
    };

    gl.sampler_parameteri(sampler, Gl2::TEXTURE_WRAP_S, wrap_s as i32);
    gl.sampler_parameteri(sampler, Gl2::TEXTURE_WRAP_T, wrap_t as i32);
    gl.sampler_parameteri(sampler, Gl2::TEXTURE_MIN_FILTER, min_filter as i32);
    gl.sampler_parameteri(sampler, Gl2::TEXTURE_MAG_FILTER, filter as i32);
}

fn get_scissor_box(gl: &Gl) -> Option<[i32; 4]> {
    let scissor_box = gl
        .get_parameter(Gl::SCISSOR_BOX)
        .ok()?
        .dyn_into::<js_sys::Int32Array>()
        .ok()?;
    Some([
        scissor_box.get_index(0),
        scissor_box.get_index(1),
        scissor_box.get_index(2),
        scissor_box.get_index(3),
    ])
}

struct WebGlUniformBuffer {
    gl: Gl2,
    buffer: WebGlBuffer,
}

impl Drop for WebGlUniformBuffer {
    fn drop(&mut self) {
        self.gl.delete_buffer(Some(&self.buffer));
    }
}

struct WebGlShaderModule {
    gl: Gl,
    gl2: Option<Gl2>,
    vertex_shader: naga_agal::ParsedBytecode,
    fragment_shader: naga_agal::ParsedBytecode,
    fragment_sampler_configs: [Option<naga_agal::SamplerConfig>; naga_agal::MAX_TEXTURES],
    programs: RefCell<
        HashMap<
            [Option<naga_agal::VertexAttributeFormat>; naga_agal::MAX_VERTEX_ATTRIBUTES],
            web_sys::WebGlProgram,
        >,
    >,
}

impl ShaderModule for WebGlShaderModule {}

impl WebGlShaderModule {
    fn create_program(
        &self,
        vertex_attributes: [Option<naga_agal::VertexAttributeFormat>;
            naga_agal::MAX_VERTEX_ATTRIBUTES],
    ) -> Result<web_sys::WebGlProgram, String> {
        if let Some(program) = self.programs.borrow().get(&vertex_attributes) {
            return Ok(program.clone());
        }
        let gl = &self.gl;
        let vertex_source = naga_glsl_source(
            &self.vertex_shader,
            vertex_attributes,
            naga::ShaderStage::Vertex,
        )?;
        let fragment_source = naga_glsl_source(
            &self.fragment_shader,
            vertex_attributes,
            naga::ShaderStage::Fragment,
        )?;
        let vertex_shader = compile_webgl_shader(gl, Gl::VERTEX_SHADER, &vertex_source)?;
        let fragment_shader = match compile_webgl_shader(gl, Gl::FRAGMENT_SHADER, &fragment_source)
        {
            Ok(shader) => shader,
            Err(error) => {
                gl.delete_shader(Some(&vertex_shader));
                return Err(error);
            }
        };
        let program = gl
            .create_program()
            .ok_or_else(|| "WebGL could not create a Stage3D program".to_string())?;
        gl.attach_shader(&program, &vertex_shader);
        gl.attach_shader(&program, &fragment_shader);
        gl.link_program(&program);
        gl.delete_shader(Some(&vertex_shader));
        gl.delete_shader(Some(&fragment_shader));
        if gl
            .get_program_parameter(&program, Gl::LINK_STATUS)
            .as_bool()
            != Some(true)
        {
            let error = gl
                .get_program_info_log(&program)
                .unwrap_or_else(|| "unknown WebGL link error".to_string());
            gl.delete_program(Some(&program));
            return Err(format!("Stage3D shader link failed: {error}"));
        }
        let previous_program = gl
            .get_parameter(Gl::CURRENT_PROGRAM)
            .ok()
            .and_then(|value| value.dyn_into::<web_sys::WebGlProgram>().ok());
        gl.use_program(Some(&program));
        for sampler in 0..naga_agal::MAX_TEXTURES {
            let uniform_name = format!(
                "_group_0_binding_{}_fs",
                naga_agal::TEXTURE_START_BIND_INDEX + sampler as u32
            );
            if let Some(location) = gl.get_uniform_location(&program, &uniform_name) {
                gl.uniform1i(Some(&location), sampler as i32);
            }
        }
        gl.use_program(previous_program.as_ref());
        if let Some(gl2) = &self.gl2 {
            let block_count = gl
                .get_program_parameter(&program, Gl2::ACTIVE_UNIFORM_BLOCKS)
                .as_f64()
                .unwrap_or_default() as u32;
            for block_index in 0..block_count {
                let Some(block_name) = gl2.get_active_uniform_block_name(&program, block_index)
                else {
                    continue;
                };
                let binding = if block_name.ends_with("Vertex") {
                    0
                } else if block_name.ends_with("Fragment") {
                    1
                } else {
                    log::warn!("Unknown Stage3D uniform block name: {block_name}");
                    continue;
                };
                gl2.uniform_block_binding(&program, block_index, binding);
            }
        }
        self.programs
            .borrow_mut()
            .insert(vertex_attributes, program.clone());
        Ok(program)
    }
}

fn create_uniform_buffer(gl2: &Gl2, size: i32) -> Result<WebGlUniformBuffer, Error> {
    let buffer = gl2.create_buffer().ok_or_else(|| {
        Error::Unimplemented("WebGL could not create Stage3D program constants".into())
    })?;
    let previous_uniform_buffer = gl2
        .get_parameter(Gl2::UNIFORM_BUFFER_BINDING)
        .ok()
        .and_then(|value| value.dyn_into::<WebGlBuffer>().ok());
    gl2.bind_buffer(Gl2::UNIFORM_BUFFER, Some(&buffer));
    gl2.buffer_data_with_i32(Gl2::UNIFORM_BUFFER, size, Gl2::DYNAMIC_DRAW);
    gl2.bind_buffer(Gl2::UNIFORM_BUFFER, previous_uniform_buffer.as_ref());
    Ok(WebGlUniformBuffer {
        gl: gl2.clone(),
        buffer,
    })
}

impl Drop for WebGlShaderModule {
    fn drop(&mut self) {
        for program in self.programs.get_mut().values() {
            self.gl.delete_program(Some(program));
        }
    }
}

fn naga_glsl_source(
    shader: &naga_agal::ParsedBytecode,
    vertex_attributes: [Option<naga_agal::VertexAttributeFormat>; naga_agal::MAX_VERTEX_ATTRIBUTES],
    stage: naga::ShaderStage,
) -> Result<String, String> {
    let module = naga_agal::agal_to_naga(shader, &vertex_attributes)
        .map_err(|error| format!("AGAL to Naga conversion failed: {error:?}"))?;
    let module_info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|error| format!("AGAL shader validation failed: {error:?}"))?;
    let options = naga::back::glsl::Options {
        version: naga::back::glsl::Version::new_gles(300),
        writer_flags: naga::back::glsl::WriterFlags::empty(),
        binding_map: Default::default(),
        zero_initialize_workgroup_memory: true,
    };
    let pipeline_options = naga::back::glsl::PipelineOptions {
        shader_stage: stage,
        entry_point: naga_agal::SHADER_ENTRY_POINT.to_string(),
        multiview: None,
    };
    let mut source = String::new();
    naga::back::glsl::Writer::new(
        &mut source,
        &module,
        &module_info,
        &options,
        &pipeline_options,
        naga::proc::BoundsCheckPolicies::default(),
    )
    .map_err(|error| format!("AGAL GLSL generation failed: {error:?}"))?
    .write()
    .map_err(|error| format!("AGAL GLSL generation failed: {error:?}"))?;
    Ok(source)
}

fn compile_webgl_shader(gl: &Gl, kind: u32, source: &str) -> Result<web_sys::WebGlShader, String> {
    let shader = gl
        .create_shader(kind)
        .ok_or_else(|| "WebGL could not create a Stage3D shader".to_string())?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .as_bool()
        != Some(true)
    {
        let error = gl
            .get_shader_info_log(&shader)
            .unwrap_or_else(|| "unknown WebGL shader compile error".to_string());
        gl.delete_shader(Some(&shader));
        return Err(format!("Stage3D shader compilation failed: {error}"));
    }
    Ok(shader)
}

#[derive(Clone)]
struct WebGlVertexAttribute {
    buffer: Rc<WebGlVertexBuffer>,
    format: ruffle_render::backend::Context3DVertexBufferFormat,
    offset: u32,
}

pub(crate) struct WebGlContext3D {
    gl: Gl,
    gl2: Option<Gl2>,
    s3tc_supported: bool,
    vertex_array: Option<WebGlVertexArrayObject>,
    shader_module: Option<Rc<WebGlShaderModule>>,
    vertex_constants: Option<WebGlUniformBuffer>,
    fragment_constants: Option<WebGlUniformBuffer>,
    vertex_attributes: [Option<WebGlVertexAttribute>; naga_agal::MAX_VERTEX_ATTRIBUTES],
    textures: [Option<Rc<dyn Texture>>; naga_agal::MAX_TEXTURES],
    samplers: [Option<WebGlSamplerResource>; naga_agal::MAX_TEXTURES],
    sampler_configs: [naga_agal::SamplerConfig; naga_agal::MAX_TEXTURES],
    required_samplers: [bool; naga_agal::MAX_TEXTURES],
    culling: Context3DTriangleFace,
    color_mask: [bool; 4],
    blend_factors: (Context3DBlendFactor, Context3DBlendFactor),
    depth_mask: bool,
    depth_compare_mode: Context3DCompareMode,
    stencil_face: Context3DTriangleFace,
    stencil_compare_mode: Context3DCompareMode,
    stencil_actions: (
        Context3DStencilAction,
        Context3DStencilAction,
        Context3DStencilAction,
    ),
    stencil_reference_value: u32,
    stencil_read_mask: u32,
    stencil_write_mask: u32,
    scissor_rectangle: Option<Rectangle<Twips>>,
    profile: Context3DProfile,
    front: Option<RenderTarget>,
    back: Option<RenderTarget>,
    render_to_texture: Option<TextureRenderTarget>,
    placeholder: BitmapHandle,
    width: u32,
    height: u32,
    buffers_cleared: bool,
}

impl WebGlContext3D {
    pub(crate) fn new(gl: Gl, gl2: Option<Gl2>, profile: Context3DProfile) -> Result<Self, Error> {
        let s3tc_supported = gl
            .get_extension("WEBGL_compressed_texture_s3tc")
            .ok()
            .flatten()
            .is_some();
        let texture = gl.create_texture().ok_or_else(|| {
            Error::Unimplemented("WebGL could not create Stage3D placeholder texture".into())
        })?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            1,
            1,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            None,
        )
        .map_err(|_| Error::Unimplemented("WebGL Stage3D texture allocation failed".into()))?;
        let placeholder = BitmapHandle(Arc::new(RegistryData {
            gl: gl.clone(),
            width: 1,
            height: 1,
            texture,
        }));

        let vertex_array = gl2.as_ref().and_then(|gl2| gl2.create_vertex_array());
        let vertex_constants = gl2
            .as_ref()
            .map(|gl2| create_uniform_buffer(gl2, 128 * 16))
            .transpose()?;
        let fragment_constants = gl2
            .as_ref()
            .map(|gl2| create_uniform_buffer(gl2, 28 * 16))
            .transpose()?;
        let samplers = std::array::from_fn(|_| {
            gl2.as_ref().and_then(|gl2| {
                gl2.create_sampler().map(|sampler| WebGlSamplerResource {
                    gl: gl2.clone(),
                    sampler,
                })
            })
        });
        Ok(Self {
            gl,
            gl2,
            s3tc_supported,
            vertex_array,
            shader_module: None,
            vertex_constants,
            fragment_constants,
            vertex_attributes: std::array::from_fn(|_| None),
            textures: std::array::from_fn(|_| None),
            samplers,
            sampler_configs: [naga_agal::SamplerConfig::default(); naga_agal::MAX_TEXTURES],
            required_samplers: [false; naga_agal::MAX_TEXTURES],
            culling: Context3DTriangleFace::None,
            color_mask: [true; 4],
            blend_factors: (Context3DBlendFactor::One, Context3DBlendFactor::Zero),
            depth_mask: true,
            depth_compare_mode: Context3DCompareMode::LessEqual,
            stencil_face: Context3DTriangleFace::None,
            stencil_compare_mode: Context3DCompareMode::Always,
            stencil_actions: (
                Context3DStencilAction::Keep,
                Context3DStencilAction::Keep,
                Context3DStencilAction::Keep,
            ),
            stencil_reference_value: 0,
            stencil_read_mask: u32::MAX,
            stencil_write_mask: u32::MAX,
            scissor_rectangle: None,
            profile,
            front: None,
            back: None,
            render_to_texture: None,
            placeholder,
            width: 0,
            height: 0,
            buffers_cleared: false,
        })
    }
    fn draw_triangles(
        &self,
        index_buffer: &dyn IndexBuffer,
        first_index: usize,
        num_triangles: isize,
    ) {
        let (Some(gl2), Some(vertex_array), Some(shader_module)) = (
            self.gl2.as_ref(),
            self.vertex_array.as_ref(),
            self.shader_module.as_ref(),
        ) else {
            log::warn!("WebGL Stage3D drawing requires WebGL2 and uploaded shaders");
            return;
        };
        let Some(index_buffer) = <dyn Any>::downcast_ref::<WebGlIndexBuffer>(index_buffer) else {
            log::error!("WebGL Context3D received a foreign index buffer for drawTriangles");
            return;
        };
        let Some(index_gl_buffer) = index_buffer.buffer.as_ref() else {
            log::warn!("Ignoring drawTriangles with a disposed WebGL index buffer");
            return;
        };
        let Some(num_indices) = usize::try_from(num_triangles)
            .ok()
            .and_then(|triangles| triangles.checked_mul(3))
        else {
            log::warn!("Ignoring WebGL drawTriangles with an invalid triangle count");
            return;
        };
        let Some(end_index) = first_index.checked_add(num_indices) else {
            log::warn!("Ignoring WebGL drawTriangles with an oversized index range");
            return;
        };
        if end_index > index_buffer.num_indices as usize {
            log::warn!("Ignoring out-of-range WebGL drawTriangles index range");
            return;
        }
        let Some(index_count) = i32::try_from(num_indices).ok() else {
            log::warn!("Ignoring WebGL drawTriangles with too many indices");
            return;
        };
        let Some(index_offset) = first_index
            .checked_mul(std::mem::size_of::<u16>())
            .and_then(|offset| i32::try_from(offset).ok())
        else {
            log::warn!("Ignoring WebGL drawTriangles with an oversized index offset");
            return;
        };
        let vertex_formats = std::array::from_fn(|index| {
            self.vertex_attributes[index]
                .as_ref()
                .map(|attribute| match attribute.format {
                    ruffle_render::backend::Context3DVertexBufferFormat::Float1 => {
                        naga_agal::VertexAttributeFormat::Float1
                    }
                    ruffle_render::backend::Context3DVertexBufferFormat::Float2 => {
                        naga_agal::VertexAttributeFormat::Float2
                    }
                    ruffle_render::backend::Context3DVertexBufferFormat::Float3 => {
                        naga_agal::VertexAttributeFormat::Float3
                    }
                    ruffle_render::backend::Context3DVertexBufferFormat::Float4 => {
                        naga_agal::VertexAttributeFormat::Float4
                    }
                    ruffle_render::backend::Context3DVertexBufferFormat::Bytes4 => {
                        naga_agal::VertexAttributeFormat::Bytes4
                    }
                })
        });
        let program = match shader_module.create_program(vertex_formats) {
            Ok(program) => program,
            Err(error) => {
                log::error!("{error}");
                return;
            }
        };
        for (index, required) in self.required_samplers.iter().enumerate() {
            if !required {
                continue;
            }
            let Some(texture) = self.textures[index].as_ref() else {
                log::warn!(
                    "Skipping WebGL Stage3D draw with an unbound texture at sampler {index}"
                );
                return;
            };
            let Some(texture) = <dyn Any>::downcast_ref::<WebGlTextureResource>(texture.as_ref())
            else {
                log::error!("WebGL Context3D has a foreign texture at sampler {index}");
                return;
            };
            if texture.texture.is_none() {
                log::warn!(
                    "Skipping WebGL Stage3D draw with a disposed texture at sampler {index}"
                );
                return;
            }
            if self.samplers[index].is_none() {
                log::error!("WebGL could not create Stage3D sampler {index}");
                return;
            }
        }
        let Some((framebuffer, width, height, has_depth_stencil)) = self.current_render_target()
        else {
            log::warn!("Ignoring WebGL drawTriangles without an active render target");
            return;
        };

        self.gl
            .bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
        self.gl.viewport(0, 0, width as i32, height as i32);
        gl2.bind_vertex_array(Some(vertex_array));
        if let Some(vertex_constants) = &self.vertex_constants {
            gl2.bind_buffer_base(Gl2::UNIFORM_BUFFER, 0, Some(&vertex_constants.buffer));
        }
        if let Some(fragment_constants) = &self.fragment_constants {
            gl2.bind_buffer_base(Gl2::UNIFORM_BUFFER, 1, Some(&fragment_constants.buffer));
        }
        self.gl.use_program(Some(&program));

        for (index, attribute) in self.vertex_attributes.iter().enumerate() {
            let index = index as u32;
            let Some(attribute) = attribute else {
                self.gl.disable_vertex_attrib_array(index);
                continue;
            };
            let Some(buffer) = attribute.buffer.buffer.as_ref() else {
                self.gl.use_program(None);
                gl2.bind_vertex_array(None);
                log::warn!("Ignoring WebGL drawTriangles with a disposed vertex buffer");
                return;
            };
            let Some(stride) = (attribute.buffer.data_32_per_vertex as i32).checked_mul(4) else {
                self.gl.use_program(None);
                gl2.bind_vertex_array(None);
                log::warn!("Ignoring WebGL drawTriangles with an invalid vertex stride");
                return;
            };
            let Some(offset) = attribute
                .offset
                .checked_mul(4)
                .and_then(|offset| i32::try_from(offset).ok())
            else {
                self.gl.use_program(None);
                gl2.bind_vertex_array(None);
                log::warn!("Ignoring WebGL drawTriangles with an invalid vertex offset");
                return;
            };
            let (size, kind, normalized) = match attribute.format {
                ruffle_render::backend::Context3DVertexBufferFormat::Float1 => {
                    (1, Gl::FLOAT, false)
                }
                ruffle_render::backend::Context3DVertexBufferFormat::Float2 => {
                    (2, Gl::FLOAT, false)
                }
                ruffle_render::backend::Context3DVertexBufferFormat::Float3 => {
                    (3, Gl::FLOAT, false)
                }
                ruffle_render::backend::Context3DVertexBufferFormat::Float4 => {
                    (4, Gl::FLOAT, false)
                }
                ruffle_render::backend::Context3DVertexBufferFormat::Bytes4 => {
                    (4, Gl::UNSIGNED_BYTE, true)
                }
            };
            self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(buffer));
            self.gl
                .vertex_attrib_pointer_with_i32(index, size, kind, normalized, stride, offset);
            self.gl.enable_vertex_attrib_array(index);
        }

        self.gl
            .bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(index_gl_buffer));
        let cull_enabled = self.gl.is_enabled(Gl::CULL_FACE);
        let cull_mode = self
            .gl
            .get_parameter(Gl::CULL_FACE_MODE)
            .ok()
            .and_then(|value| value.as_f64())
            .map(|value| value as u32);
        let front_face = self
            .gl
            .get_parameter(Gl::FRONT_FACE)
            .ok()
            .and_then(|value| value.as_f64())
            .map(|value| value as u32);
        let previous_color_mask = get_color_mask(&self.gl);
        let blend_enabled = self.gl.is_enabled(Gl::BLEND);
        let depth_test_enabled = self.gl.is_enabled(Gl::DEPTH_TEST);
        let previous_depth_write_mask = self
            .gl
            .get_parameter(Gl::DEPTH_WRITEMASK)
            .ok()
            .and_then(|value| value.as_bool());
        let previous_depth_func = get_gl_enum(&self.gl, Gl::DEPTH_FUNC);
        let scissor_enabled = self.gl.is_enabled(Gl::SCISSOR_TEST);
        let previous_scissor_box = get_scissor_box(&self.gl);
        let previous_active_texture = get_gl_enum(&self.gl, Gl::ACTIVE_TEXTURE);
        let mut previous_texture_bindings = Vec::with_capacity(naga_agal::MAX_TEXTURES);
        for index in 0..naga_agal::MAX_TEXTURES {
            self.gl.active_texture(Gl::TEXTURE0 + index as u32);
            let texture_2d = self
                .gl
                .get_parameter(Gl::TEXTURE_BINDING_2D)
                .ok()
                .and_then(|value| value.dyn_into::<WebGlTexture>().ok());
            let texture_cube = self
                .gl
                .get_parameter(Gl::TEXTURE_BINDING_CUBE_MAP)
                .ok()
                .and_then(|value| value.dyn_into::<WebGlTexture>().ok());
            let sampler = gl2
                .get_parameter(Gl2::SAMPLER_BINDING)
                .ok()
                .and_then(|value| value.dyn_into::<WebGlSampler>().ok());
            previous_texture_bindings.push((texture_2d, texture_cube, sampler));
        }
        let previous_blend_state = [
            get_gl_enum(&self.gl, Gl::BLEND_SRC_RGB),
            get_gl_enum(&self.gl, Gl::BLEND_DST_RGB),
            get_gl_enum(&self.gl, Gl::BLEND_SRC_ALPHA),
            get_gl_enum(&self.gl, Gl::BLEND_DST_ALPHA),
            get_gl_enum(&self.gl, Gl::BLEND_EQUATION_RGB),
            get_gl_enum(&self.gl, Gl::BLEND_EQUATION_ALPHA),
        ];

        self.gl.color_mask(
            self.color_mask[0],
            self.color_mask[1],
            self.color_mask[2],
            self.color_mask[3],
        );
        self.gl.enable(Gl::BLEND);
        self.gl.blend_equation_separate(Gl::FUNC_ADD, Gl::FUNC_ADD);
        let (source_rgb, source_alpha) = webgl_blend_factors(self.blend_factors.0);
        let (destination_rgb, destination_alpha) = webgl_blend_factors(self.blend_factors.1);
        self.gl
            .blend_func_separate(source_rgb, destination_rgb, source_alpha, destination_alpha);
        if has_depth_stencil {
            self.gl.enable(Gl::DEPTH_TEST);
            self.gl.depth_mask(self.depth_mask);
            self.gl
                .depth_func(webgl_compare_mode(self.depth_compare_mode));
        } else {
            self.gl.disable(Gl::DEPTH_TEST);
        }
        if let Some(rect) = &self.scissor_rectangle {
            if self.scissor_rectangle_is_valid() {
                self.gl.scissor(
                    rect.x_min.to_pixels() as i32,
                    height as i32 - rect.y_max.to_pixels() as i32,
                    rect.width().to_pixels() as i32,
                    rect.height().to_pixels() as i32,
                );
                self.gl.enable(Gl::SCISSOR_TEST);
            } else {
                log::error!("Ignoring invalid WebGL Stage3D scissor rectangle: {rect:?}");
                self.gl.disable(Gl::SCISSOR_TEST);
            }
        } else {
            self.gl.disable(Gl::SCISSOR_TEST);
        }
        for index in 0..naga_agal::MAX_TEXTURES {
            self.gl.active_texture(Gl::TEXTURE0 + index as u32);
            let texture = self.textures[index].as_ref().and_then(|texture| {
                <dyn Any>::downcast_ref::<WebGlTextureResource>(texture.as_ref()).and_then(
                    |texture| {
                        texture
                            .texture
                            .as_ref()
                            .map(|gl_texture| (texture, gl_texture))
                    },
                )
            });
            let (texture_2d, texture_cube) = match texture {
                Some((resource, texture)) if resource.is_cube => (None, Some(texture)),
                Some((_, texture)) => (Some(texture), None),
                None => (None, None),
            };
            self.gl.bind_texture(Gl::TEXTURE_2D, texture_2d);
            self.gl.bind_texture(Gl::TEXTURE_CUBE_MAP, texture_cube);
            if let Some(sampler) = &self.samplers[index] {
                configure_webgl_sampler(gl2, &sampler.sampler, self.sampler_configs[index]);
                gl2.bind_sampler(index as u32, Some(&sampler.sampler));
            } else {
                gl2.bind_sampler(index as u32, None);
            }
        }

        self.gl.front_face(Gl::CW);
        match self.culling {
            Context3DTriangleFace::None => self.gl.disable(Gl::CULL_FACE),
            Context3DTriangleFace::Back => {
                self.gl.enable(Gl::CULL_FACE);
                self.gl.cull_face(Gl::BACK);
            }
            Context3DTriangleFace::Front => {
                self.gl.enable(Gl::CULL_FACE);
                self.gl.cull_face(Gl::FRONT);
            }
            Context3DTriangleFace::FrontAndBack => {
                self.gl.enable(Gl::CULL_FACE);
                self.gl.cull_face(Gl::FRONT_AND_BACK);
            }
        }
        let stencil_test_enabled = self.gl.is_enabled(Gl::STENCIL_TEST);
        let previous_stencil_front = get_stencil_face_state(&self.gl, Gl::FRONT);
        let previous_stencil_back = get_stencil_face_state(&self.gl, Gl::BACK);
        if has_depth_stencil && !matches!(self.stencil_face, Context3DTriangleFace::None) {
            self.gl.enable(Gl::STENCIL_TEST);
            self.gl
                .stencil_mask_separate(Gl::FRONT_AND_BACK, self.stencil_write_mask);
            for (face, enabled) in [
                (
                    Gl::FRONT,
                    matches!(
                        self.stencil_face,
                        Context3DTriangleFace::Front | Context3DTriangleFace::FrontAndBack
                    ),
                ),
                (
                    Gl::BACK,
                    matches!(
                        self.stencil_face,
                        Context3DTriangleFace::Back | Context3DTriangleFace::FrontAndBack
                    ),
                ),
            ] {
                if enabled {
                    self.gl.stencil_func_separate(
                        face,
                        webgl_compare_mode(self.stencil_compare_mode),
                        self.stencil_reference_value as i32,
                        self.stencil_read_mask,
                    );
                    self.gl.stencil_op_separate(
                        face,
                        webgl_stencil_action(self.stencil_actions.2),
                        webgl_stencil_action(self.stencil_actions.1),
                        webgl_stencil_action(self.stencil_actions.0),
                    );
                } else {
                    self.gl.stencil_func_separate(face, Gl::ALWAYS, 0, u32::MAX);
                    self.gl
                        .stencil_op_separate(face, Gl::KEEP, Gl::KEEP, Gl::KEEP);
                }
            }
        } else {
            self.gl.disable(Gl::STENCIL_TEST);
        }
        self.gl.draw_elements_with_i32(
            Gl::TRIANGLES,
            index_count,
            Gl::UNSIGNED_SHORT,
            index_offset,
        );
        if let Some(state) = previous_stencil_front {
            restore_stencil_face_state(&self.gl, Gl::FRONT, state);
        } else {
            log::warn!("Could not restore WebGL front stencil state after Stage3D draw");
        }
        if let Some(state) = previous_stencil_back {
            restore_stencil_face_state(&self.gl, Gl::BACK, state);
        } else {
            log::warn!("Could not restore WebGL back stencil state after Stage3D draw");
        }
        if stencil_test_enabled {
            self.gl.enable(Gl::STENCIL_TEST);
        } else {
            self.gl.disable(Gl::STENCIL_TEST);
        }
        if let Some(cull_mode) = cull_mode {
            self.gl.cull_face(cull_mode);
        } else {
            log::warn!("Could not restore WebGL cull mode after Stage3D draw");
        }
        if let Some(front_face) = front_face {
            self.gl.front_face(front_face);
        } else {
            log::warn!("Could not restore WebGL front-face winding after Stage3D draw");
        }
        if cull_enabled {
            self.gl.enable(Gl::CULL_FACE);
        } else {
            self.gl.disable(Gl::CULL_FACE);
        }
        if let Some(color_mask) = previous_color_mask {
            self.gl
                .color_mask(color_mask[0], color_mask[1], color_mask[2], color_mask[3]);
        } else {
            log::warn!("Could not restore WebGL color mask after Stage3D draw");
        }
        if let [
            Some(source_rgb),
            Some(destination_rgb),
            Some(source_alpha),
            Some(destination_alpha),
            Some(equation_rgb),
            Some(equation_alpha),
        ] = previous_blend_state
        {
            self.gl.blend_func_separate(
                source_rgb,
                destination_rgb,
                source_alpha,
                destination_alpha,
            );
            self.gl
                .blend_equation_separate(equation_rgb, equation_alpha);
        } else {
            log::warn!("Could not restore WebGL blend state after Stage3D draw");
        }
        if blend_enabled {
            self.gl.enable(Gl::BLEND);
        } else {
            self.gl.disable(Gl::BLEND);
        }
        if let Some(depth_write_mask) = previous_depth_write_mask {
            self.gl.depth_mask(depth_write_mask);
        } else {
            log::warn!("Could not restore WebGL depth write mask after Stage3D draw");
        }
        if let Some(depth_func) = previous_depth_func {
            self.gl.depth_func(depth_func);
        } else {
            log::warn!("Could not restore WebGL depth function after Stage3D draw");
        }
        if depth_test_enabled {
            self.gl.enable(Gl::DEPTH_TEST);
        } else {
            self.gl.disable(Gl::DEPTH_TEST);
        }
        if let Some(scissor_box) = previous_scissor_box {
            self.gl.scissor(
                scissor_box[0],
                scissor_box[1],
                scissor_box[2],
                scissor_box[3],
            );
        } else {
            log::warn!("Could not restore WebGL scissor rectangle after Stage3D draw");
        }
        if scissor_enabled {
            self.gl.enable(Gl::SCISSOR_TEST);
        } else {
            self.gl.disable(Gl::SCISSOR_TEST);
        }
        for (index, (texture_2d, texture_cube, sampler)) in
            previous_texture_bindings.into_iter().enumerate()
        {
            self.gl.active_texture(Gl::TEXTURE0 + index as u32);
            self.gl.bind_texture(Gl::TEXTURE_2D, texture_2d.as_ref());
            self.gl
                .bind_texture(Gl::TEXTURE_CUBE_MAP, texture_cube.as_ref());
            gl2.bind_sampler(index as u32, sampler.as_ref());
        }
        if let Some(active_texture) = previous_active_texture {
            self.gl.active_texture(active_texture);
        } else {
            log::warn!("Could not restore active WebGL texture unit after Stage3D draw");
        }
        self.gl.use_program(None);
        gl2.bind_vertex_array(None);
    }

    fn create_texture_resource(
        &self,
        width: u32,
        height: u32,
        format: Context3DTextureFormat,
        streaming_levels: u32,
        is_cube: bool,
    ) -> Result<Rc<dyn Texture>, Error> {
        let Some(gl2) = &self.gl2 else {
            return Err(Error::Unimplemented(
                "WebGL Stage3D textures require WebGL2".into(),
            ));
        };
        if width == 0 || height == 0 || (is_cube && width != height) {
            return Err(Error::Unimplemented(
                "Invalid WebGL Stage3D texture dimensions".into(),
            ));
        }
        let is_dxt5 = matches!(format, Context3DTextureFormat::CompressedAlpha);
        if !matches!(
            format,
            Context3DTextureFormat::Bgra
                | Context3DTextureFormat::BgraPacked
                | Context3DTextureFormat::BgrPacked
                | Context3DTextureFormat::CompressedAlpha
        ) {
            return Err(Error::Unimplemented(
                format!("WebGL Stage3D texture format {format:?}").into(),
            ));
        }
        if is_dxt5 && !self.s3tc_supported {
            return Err(Error::Unimplemented(
                "WebGL S3TC extension is required for compressedAlpha textures".into(),
            ));
        }
        let max_texture_size = self
            .gl
            .get_parameter(Gl::MAX_TEXTURE_SIZE)
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0) as u32;
        if width > max_texture_size || height > max_texture_size {
            return Err(Error::Unimplemented(
                "WebGL Stage3D texture exceeds the maximum texture size".into(),
            ));
        }
        let max_streaming_level = u32::BITS - width.min(height).leading_zeros() - 1;
        if streaming_levels > max_streaming_level {
            return Err(Error::Unimplemented(
                format!("invalid streamingLevels={streaming_levels}").into(),
            ));
        }

        let target = if is_cube {
            Gl::TEXTURE_CUBE_MAP
        } else {
            Gl::TEXTURE_2D
        };
        let binding_parameter = if is_cube {
            Gl::TEXTURE_BINDING_CUBE_MAP
        } else {
            Gl::TEXTURE_BINDING_2D
        };
        let previous_texture = self
            .gl
            .get_parameter(binding_parameter)
            .ok()
            .and_then(|value| value.dyn_into::<WebGlTexture>().ok());
        let texture = self
            .gl
            .create_texture()
            .ok_or_else(|| Error::Unimplemented("WebGL could not create Stage3D texture".into()))?;
        self.gl.bind_texture(target, Some(&texture));

        let mip_level_count = u32::BITS - width.max(height).leading_zeros();
        let allocation_result = (|| {
            if !is_dxt5 {
                for mip_level in 0..mip_level_count {
                    let mip_width = (width >> mip_level).max(1) as i32;
                    let mip_height = (height >> mip_level).max(1) as i32;
                    if is_cube {
                        for face in 0..6 {
                            self.gl
                                .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                                    Gl::TEXTURE_CUBE_MAP_POSITIVE_X + face,
                                    mip_level as i32,
                                    Gl::RGBA as i32,
                                    mip_width,
                                    mip_height,
                                    0,
                                    Gl::RGBA,
                                    Gl::UNSIGNED_BYTE,
                                    None,
                                )
                                .map_err(|_| {
                                    Error::Unimplemented(
                                        "WebGL Stage3D texture allocation failed".into(),
                                    )
                                })?;
                        }
                    } else {
                        self.gl
                            .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                                target,
                                mip_level as i32,
                                Gl::RGBA as i32,
                                mip_width,
                                mip_height,
                                0,
                                Gl::RGBA,
                                Gl::UNSIGNED_BYTE,
                                None,
                            )
                            .map_err(|_| {
                                Error::Unimplemented("WebGL Stage3D texture allocation failed".into())
                            })?;
                    }
                }
            }
            gl2.tex_parameteri(target, Gl2::TEXTURE_BASE_LEVEL, streaming_levels as i32);
            Ok(())
        })();
        self.gl.bind_texture(target, previous_texture.as_ref());
        if let Err(error) = allocation_result {
            self.gl.delete_texture(Some(&texture));
            return Err(error);
        }

        Ok(Rc::new(WebGlTextureResource {
            gl: self.gl.clone(),
            texture: Some(texture),
            width,
            height,
            streaming_mip_level: Cell::new(streaming_levels),
            max_uploaded_mip_level: Cell::new(0),
            is_cube,
            format,
        }))
    }

    fn make_target(
        &self,
        width: u32,
        height: u32,
        depth_and_stencil: bool,
        anti_alias: u32,
    ) -> Result<RenderTarget, Error> {
        let sample_count = self.validate_sample_count(anti_alias)?;
        let texture = self
            .gl
            .create_texture()
            .ok_or_else(|| Error::Unimplemented("WebGL could not create Stage3D texture".into()))?;

        self.gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        self.gl
            .tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
        self.gl
            .tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        self.gl
            .tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
        self.gl
            .tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
        self.gl
            .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA as i32,
                width as i32,
                height as i32,
                0,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                None,
            )
            .map_err(|_| {
                self.gl.delete_texture(Some(&texture));
                Error::Unimplemented("WebGL Stage3D texture allocation failed".into())
            })?;

        let Some(framebuffer) = self.gl.create_framebuffer() else {
            self.gl.delete_texture(Some(&texture));
            return Err(Error::Unimplemented(
                "WebGL could not create Stage3D framebuffer".into(),
            ));
        };

        let previous_framebuffer = self
            .gl
            .get_parameter(Gl::FRAMEBUFFER_BINDING)
            .ok()
            .and_then(|value| value.dyn_into::<WebGlFramebuffer>().ok());
        let previous_renderbuffer = self.gl2.as_ref().and_then(|gl2| {
            gl2.get_parameter(Gl2::RENDERBUFFER_BINDING)
                .ok()
                .and_then(|value| value.dyn_into::<WebGlRenderbuffer>().ok())
        });
        let mut resolve_framebuffer = None;
        let mut color = None;
        let mut depth_stencil_buffer = None;
        self.gl
            .bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
        let allocation_result = (|| {
            if sample_count > 1 {
                let gl2 = self.gl2.as_ref().ok_or_else(|| {
                    Error::Unimplemented("WebGL2 is required for multisampling".into())
                })?;
                let multisample_color = gl2.create_renderbuffer().ok_or_else(|| {
                    Error::Unimplemented(
                        "WebGL could not create multisample Stage3D color buffer".into(),
                    )
                })?;
                color = Some(multisample_color);
                gl2.bind_renderbuffer(Gl2::RENDERBUFFER, color.as_ref());
                gl2.renderbuffer_storage_multisample(
                    Gl2::RENDERBUFFER,
                    sample_count as i32,
                    Gl2::RGBA8,
                    width as i32,
                    height as i32,
                );
                gl2.framebuffer_renderbuffer(
                    Gl2::FRAMEBUFFER,
                    Gl2::COLOR_ATTACHMENT0,
                    Gl2::RENDERBUFFER,
                    color.as_ref(),
                );
            } else {
                self.gl.framebuffer_texture_2d(
                    Gl::FRAMEBUFFER,
                    Gl::COLOR_ATTACHMENT0,
                    Gl::TEXTURE_2D,
                    Some(&texture),
                    0,
                );
            }

            if depth_and_stencil {
                let gl2 = self.gl2.as_ref().ok_or_else(|| {
                    Error::Unimplemented("WebGL Stage3D depth/stencil requires WebGL2".into())
                })?;
                let depth_stencil = gl2.create_renderbuffer().ok_or_else(|| {
                    Error::Unimplemented(
                        "WebGL could not create Stage3D depth/stencil buffer".into(),
                    )
                })?;
                depth_stencil_buffer = Some(depth_stencil);
                gl2.bind_renderbuffer(Gl2::RENDERBUFFER, depth_stencil_buffer.as_ref());
                if sample_count > 1 {
                    gl2.renderbuffer_storage_multisample(
                        Gl2::RENDERBUFFER,
                        sample_count as i32,
                        Gl2::DEPTH24_STENCIL8,
                        width as i32,
                        height as i32,
                    );
                } else {
                    gl2.renderbuffer_storage(
                        Gl2::RENDERBUFFER,
                        Gl2::DEPTH24_STENCIL8,
                        width as i32,
                        height as i32,
                    );
                }
                gl2.framebuffer_renderbuffer(
                    Gl2::FRAMEBUFFER,
                    Gl2::DEPTH_STENCIL_ATTACHMENT,
                    Gl2::RENDERBUFFER,
                    depth_stencil_buffer.as_ref(),
                );
            }

            if self.gl.check_framebuffer_status(Gl::FRAMEBUFFER) != Gl::FRAMEBUFFER_COMPLETE {
                return Err(Error::Unimplemented(
                    "WebGL Stage3D framebuffer is incomplete".into(),
                ));
            }

            if sample_count > 1 {
                let resolve = self.gl.create_framebuffer().ok_or_else(|| {
                    Error::Unimplemented(
                        "WebGL could not create Stage3D resolve framebuffer".into(),
                    )
                })?;
                resolve_framebuffer = Some(resolve);
                self.gl
                    .bind_framebuffer(Gl::FRAMEBUFFER, resolve_framebuffer.as_ref());
                self.gl.framebuffer_texture_2d(
                    Gl::FRAMEBUFFER,
                    Gl::COLOR_ATTACHMENT0,
                    Gl::TEXTURE_2D,
                    Some(&texture),
                    0,
                );
                if self.gl.check_framebuffer_status(Gl::FRAMEBUFFER) != Gl::FRAMEBUFFER_COMPLETE {
                    return Err(Error::Unimplemented(
                        "WebGL Stage3D resolve framebuffer is incomplete".into(),
                    ));
                }
            }
            Ok(())
        })();
        self.gl
            .bind_framebuffer(Gl::FRAMEBUFFER, previous_framebuffer.as_ref());
        if let Some(gl2) = &self.gl2 {
            gl2.bind_renderbuffer(Gl2::RENDERBUFFER, previous_renderbuffer.as_ref());
        }
        if let Err(error) = allocation_result {
            self.gl.delete_framebuffer(Some(&framebuffer));
            self.gl.delete_texture(Some(&texture));
            if let Some(resolve) = &resolve_framebuffer {
                self.gl.delete_framebuffer(Some(resolve));
            }
            if let Some(color) = &color {
                self.gl.delete_renderbuffer(Some(color));
            }
            if let Some(depth_stencil_buffer) = &depth_stencil_buffer {
                self.gl.delete_renderbuffer(Some(depth_stencil_buffer));
            }
            return Err(error);
        }

        let bitmap = BitmapHandle(Arc::new(RegistryData {
            gl: self.gl.clone(),
            width,
            height,
            texture,
        }));

        Ok(RenderTarget {
            gl: self.gl.clone(),
            framebuffer,
            resolve_framebuffer,
            color,
            depth_stencil: depth_stencil_buffer,
            bitmap,
        })
    }

    fn validate_sample_count(&self, anti_alias: u32) -> Result<u32, Error> {
        let sample_count = anti_alias.max(1);
        if sample_count <= 1 {
            return Ok(sample_count);
        }
        let Some(gl2) = &self.gl2 else {
            return Err(Error::Unimplemented(
                "WebGL2 is required for Stage3D multisampling".into(),
            ));
        };
        let max_samples = gl2
            .get_parameter(Gl2::MAX_SAMPLES)
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0) as u32;
        if sample_count > max_samples {
            return Err(Error::Unimplemented(
                format!("WebGL Stage3D antiAlias={sample_count} exceeds MAX_SAMPLES={max_samples}")
                    .into(),
            ));
        }
        Ok(sample_count)
    }

    fn resolve_back_buffer(&self, target: &RenderTarget) {
        let Some(resolve_framebuffer) = &target.resolve_framebuffer else {
            return;
        };
        let Some(gl2) = &self.gl2 else {
            log::error!("WebGL2 is required to resolve the multisampled Stage3D back buffer");
            return;
        };
        let previous_read_framebuffer = gl2
            .get_parameter(Gl2::READ_FRAMEBUFFER_BINDING)
            .ok()
            .and_then(|value| value.dyn_into::<WebGlFramebuffer>().ok());
        let previous_draw_framebuffer = gl2
            .get_parameter(Gl2::DRAW_FRAMEBUFFER_BINDING)
            .ok()
            .and_then(|value| value.dyn_into::<WebGlFramebuffer>().ok());
        gl2.bind_framebuffer(Gl2::READ_FRAMEBUFFER, Some(&target.framebuffer));
        gl2.bind_framebuffer(Gl2::DRAW_FRAMEBUFFER, Some(resolve_framebuffer));
        gl2.blit_framebuffer(
            0,
            0,
            self.width as i32,
            self.height as i32,
            0,
            0,
            self.width as i32,
            self.height as i32,
            Gl2::COLOR_BUFFER_BIT,
            Gl2::NEAREST,
        );
        gl2.bind_framebuffer(Gl2::READ_FRAMEBUFFER, previous_read_framebuffer.as_ref());
        gl2.bind_framebuffer(Gl2::DRAW_FRAMEBUFFER, previous_draw_framebuffer.as_ref());
    }

    fn make_texture_render_target(
        &self,
        texture: Rc<dyn Texture>,
        enable_depth_and_stencil: bool,
        surface_selector: u32,
        anti_alias: u32,
    ) -> Result<TextureRenderTarget, Error> {
        let Some(resource) = <dyn Any>::downcast_ref::<WebGlTextureResource>(texture.as_ref())
        else {
            return Err(Error::Unimplemented(
                "WebGL received a foreign Stage3D render texture".into(),
            ));
        };
        let Some(gl_texture) = resource.texture.as_ref() else {
            return Err(Error::Unimplemented(
                "WebGL cannot render to a disposed Stage3D texture".into(),
            ));
        };
        if matches!(resource.format, Context3DTextureFormat::CompressedAlpha) {
            return Err(Error::Unimplemented(
                "WebGL cannot render to compressedAlpha textures".into(),
            ));
        }
        let width = resource.width;
        let height = resource.height;
        let is_cube = resource.is_cube;
        if resource.width == 0
            || resource.height == 0
            || (is_cube && surface_selector >= 6)
            || (!is_cube && surface_selector != 0)
        {
            return Err(Error::Unimplemented(
                "Invalid WebGL Stage3D render texture surface".into(),
            ));
        }
        let sample_count = self.validate_sample_count(anti_alias)?;
        let gl2 = if enable_depth_and_stencil || sample_count > 1 {
            Some(self.gl2.as_ref().ok_or_else(|| {
                Error::Unimplemented(
                    "WebGL Stage3D multisampling and depth/stencil require WebGL2".into(),
                )
            })?)
        } else {
            None
        };

        let previous_framebuffer = self
            .gl
            .get_parameter(Gl::FRAMEBUFFER_BINDING)
            .ok()
            .and_then(|value| value.dyn_into::<WebGlFramebuffer>().ok());
        let previous_renderbuffer = self.gl2.as_ref().and_then(|gl2| {
            gl2.get_parameter(Gl2::RENDERBUFFER_BINDING)
                .ok()
                .and_then(|value| value.dyn_into::<WebGlRenderbuffer>().ok())
        });
        let Some(framebuffer) = self.gl.create_framebuffer() else {
            return Err(Error::Unimplemented(
                "WebGL could not create Stage3D render texture framebuffer".into(),
            ));
        };
        let image_target = if is_cube {
            Gl::TEXTURE_CUBE_MAP_POSITIVE_X + surface_selector
        } else {
            Gl::TEXTURE_2D
        };
        let mut resolve_framebuffer = None;
        let mut color = None;
        let mut depth_stencil = None;
        self.gl
            .bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
        let allocation_result = (|| {
            if sample_count > 1 {
                let gl2 = gl2.ok_or_else(|| {
                    Error::Unimplemented("WebGL2 is required for multisampling".into())
                })?;
                let multisample_color = gl2.create_renderbuffer().ok_or_else(|| {
                    Error::Unimplemented(
                        "WebGL could not create multisample Stage3D color buffer".into(),
                    )
                })?;
                color = Some(multisample_color);
                gl2.bind_renderbuffer(Gl2::RENDERBUFFER, color.as_ref());
                gl2.renderbuffer_storage_multisample(
                    Gl2::RENDERBUFFER,
                    sample_count as i32,
                    Gl2::RGBA8,
                    width as i32,
                    height as i32,
                );
                gl2.framebuffer_renderbuffer(
                    Gl2::FRAMEBUFFER,
                    Gl2::COLOR_ATTACHMENT0,
                    Gl2::RENDERBUFFER,
                    color.as_ref(),
                );
            } else {
                self.gl.framebuffer_texture_2d(
                    Gl::FRAMEBUFFER,
                    Gl::COLOR_ATTACHMENT0,
                    image_target,
                    Some(gl_texture),
                    0,
                );
            }

            if enable_depth_and_stencil {
                let gl2 = gl2.ok_or_else(|| {
                    Error::Unimplemented("WebGL2 is required for depth/stencil".into())
                })?;
                let renderbuffer = gl2.create_renderbuffer().ok_or_else(|| {
                    Error::Unimplemented(
                        "WebGL could not create Stage3D render texture depth/stencil buffer".into(),
                    )
                })?;
                depth_stencil = Some(renderbuffer);
                gl2.bind_renderbuffer(Gl2::RENDERBUFFER, depth_stencil.as_ref());
                if sample_count > 1 {
                    gl2.renderbuffer_storage_multisample(
                        Gl2::RENDERBUFFER,
                        sample_count as i32,
                        Gl2::DEPTH24_STENCIL8,
                        width as i32,
                        height as i32,
                    );
                } else {
                    gl2.renderbuffer_storage(
                        Gl2::RENDERBUFFER,
                        Gl2::DEPTH24_STENCIL8,
                        width as i32,
                        height as i32,
                    );
                }
                gl2.framebuffer_renderbuffer(
                    Gl2::FRAMEBUFFER,
                    Gl2::DEPTH_STENCIL_ATTACHMENT,
                    Gl2::RENDERBUFFER,
                    depth_stencil.as_ref(),
                );
            }

            if self.gl.check_framebuffer_status(Gl::FRAMEBUFFER) != Gl::FRAMEBUFFER_COMPLETE {
                return Err(Error::Unimplemented(
                    "WebGL Stage3D render texture framebuffer is incomplete".into(),
                ));
            }

            if sample_count > 1 {
                let resolve = self.gl.create_framebuffer().ok_or_else(|| {
                    Error::Unimplemented(
                        "WebGL could not create Stage3D resolve framebuffer".into(),
                    )
                })?;
                resolve_framebuffer = Some(resolve);
                self.gl
                    .bind_framebuffer(Gl::FRAMEBUFFER, resolve_framebuffer.as_ref());
                self.gl.framebuffer_texture_2d(
                    Gl::FRAMEBUFFER,
                    Gl::COLOR_ATTACHMENT0,
                    image_target,
                    Some(gl_texture),
                    0,
                );
                if self.gl.check_framebuffer_status(Gl::FRAMEBUFFER) != Gl::FRAMEBUFFER_COMPLETE {
                    return Err(Error::Unimplemented(
                        "WebGL Stage3D resolve framebuffer is incomplete".into(),
                    ));
                }
            }
            Ok(())
        })();
        self.gl
            .bind_framebuffer(Gl::FRAMEBUFFER, previous_framebuffer.as_ref());
        if let Some(gl2) = &self.gl2 {
            gl2.bind_renderbuffer(Gl2::RENDERBUFFER, previous_renderbuffer.as_ref());
        }
        if let Err(error) = allocation_result {
            self.gl.delete_framebuffer(Some(&framebuffer));
            if let Some(resolve) = &resolve_framebuffer {
                self.gl.delete_framebuffer(Some(resolve));
            }
            if let Some(color) = &color {
                self.gl.delete_renderbuffer(Some(color));
            }
            if let Some(depth_stencil) = &depth_stencil {
                self.gl.delete_renderbuffer(Some(depth_stencil));
            }
            return Err(error);
        }

        Ok(TextureRenderTarget {
            gl: self.gl.clone(),
            framebuffer,
            resolve_framebuffer,
            color,
            depth_stencil,
            _texture: texture,
            width,
            height,
        })
    }

    fn resolve_render_to_texture(&self) {
        let Some(target) = &self.render_to_texture else {
            return;
        };
        let Some(resolve_framebuffer) = &target.resolve_framebuffer else {
            return;
        };
        let Some(gl2) = &self.gl2 else {
            log::error!("WebGL2 is required to resolve a multisampled Stage3D texture");
            return;
        };
        gl2.bind_framebuffer(Gl2::READ_FRAMEBUFFER, Some(&target.framebuffer));
        gl2.bind_framebuffer(Gl2::DRAW_FRAMEBUFFER, Some(resolve_framebuffer));
        gl2.blit_framebuffer(
            0,
            0,
            target.width as i32,
            target.height as i32,
            0,
            0,
            target.width as i32,
            target.height as i32,
            Gl2::COLOR_BUFFER_BIT,
            Gl2::NEAREST,
        );
    }

    fn current_render_target(&self) -> Option<(WebGlFramebuffer, u32, u32, bool)> {
        if let Some(target) = &self.render_to_texture {
            return Some((
                target.framebuffer.clone(),
                target.width,
                target.height,
                target.depth_stencil.is_some(),
            ));
        }
        self.back.as_ref().map(|target| {
            (
                target.framebuffer.clone(),
                self.width,
                self.height,
                target.depth_stencil.is_some(),
            )
        })
    }

    fn bind_current_render_target(&self) -> bool {
        let Some((framebuffer, width, height, _)) = self.current_render_target() else {
            return false;
        };
        self.gl
            .bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
        self.gl.viewport(0, 0, width as i32, height as i32);
        true
    }

    fn set_render_to_back_buffer(&mut self) {
        self.resolve_render_to_texture();
        self.render_to_texture = None;
        self.bind_current_render_target();
    }

    fn configure_back_buffer(
        &mut self,
        width: u32,
        height: u32,
        anti_alias: u32,
        depth_and_stencil: bool,
    ) {
        if width == 0 || height == 0 {
            log::warn!("Ignoring zero-sized WebGL Stage3D back buffer");
            return;
        }
        match (
            self.make_target(width, height, depth_and_stencil, anti_alias),
            self.make_target(width, height, depth_and_stencil, anti_alias),
        ) {
            (Ok(front), Ok(back)) => {
                self.resolve_render_to_texture();
                self.width = width;
                self.height = height;
                self.front = Some(front);
                self.back = Some(back);
                self.render_to_texture = None;
                self.buffers_cleared = false;
                self.bind_current_render_target();
            }
            (Err(error), _) | (_, Err(error)) => log::error!("{error}"),
        }
    }
}

impl Context3D for WebGlContext3D {
    fn profile(&self) -> Context3DProfile {
        self.profile
    }

    fn driver_info(&self) -> String {
        self.gl
            .get_parameter(Gl::RENDERER)
            .ok()
            .and_then(|value| value.as_string())
            .unwrap_or_else(|| "WebGL".to_string())
    }

    fn max_back_buffer_width(&self) -> u32 {
        self.gl
            .get_parameter(Gl::MAX_TEXTURE_SIZE)
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(2048.0) as u32
    }

    fn max_back_buffer_height(&self) -> u32 {
        self.max_back_buffer_width()
    }

    fn scissor_rectangle_is_valid(&self) -> bool {
        let Some(rect) = &self.scissor_rectangle else {
            return true;
        };
        let Some((_, width, height, _)) = self.current_render_target() else {
            return false;
        };

        let x_min = rect.x_min.to_pixels();
        let y_min = rect.y_min.to_pixels();
        let x_max = rect.x_max.to_pixels();
        let y_max = rect.y_max.to_pixels();
        x_min >= 0.0
            && y_min >= 0.0
            && x_max > x_min
            && y_max > y_min
            && x_max <= width as f64
            && y_max <= height as f64
    }

    fn missing_vertex_attribute_data(&mut self) -> bool {
        false
    }

    fn bitmap_handle(&self) -> BitmapHandle {
        self.front
            .as_ref()
            .or(self.back.as_ref())
            .map(|target| target.bitmap.clone())
            .unwrap_or_else(|| self.placeholder.clone())
    }

    fn back_buffer_handle(&self) -> Option<BitmapHandle> {
        self.back.as_ref().map(|target| {
            self.resolve_back_buffer(target);
            target.bitmap.clone()
        })
    }

    fn back_buffer_size(&self) -> Option<(u32, u32)> {
        self.back.as_ref().map(|_| (self.width, self.height))
    }

    fn buffers_cleared(&self) -> bool {
        self.buffers_cleared
    }

    fn should_render(&self) -> bool {
        self.front.is_some()
    }

    fn disposed_index_buffer_handle(&self) -> Box<dyn IndexBuffer> {
        Box::new(WebGlIndexBuffer {
            gl: self.gl.clone(),
            buffer: None,
            num_indices: 0,
            size_bytes: 0,
        })
    }

    fn disposed_vertex_buffer_handle(&self) -> Rc<dyn VertexBuffer> {
        Rc::new(WebGlVertexBuffer {
            gl: self.gl.clone(),
            buffer: None,
            data_32_per_vertex: 0,
            size_bytes: 0,
        })
    }

    fn disposed_texture_handle(&self) -> Rc<dyn Texture> {
        Rc::new(WebGlTextureResource {
            gl: self.gl.clone(),
            texture: None,
            width: 0,
            height: 0,
            streaming_mip_level: Cell::new(0),
            max_uploaded_mip_level: Cell::new(0),
            is_cube: false,
            format: Context3DTextureFormat::Bgra,
        })
    }

    fn create_index_buffer(
        &mut self,
        usage: BufferUsage,
        num_indices: u32,
    ) -> Box<dyn IndexBuffer> {
        let mut buffer = self.gl.create_buffer();
        let size_bytes = (num_indices as usize).checked_mul(std::mem::size_of::<u16>());
        let mut allocation_failed = false;
        if let (Some(gl_buffer), Some(size_bytes)) = (&buffer, size_bytes) {
            if let Ok(size) = i32::try_from(size_bytes) {
                let previous_element_buffer = self
                    .gl
                    .get_parameter(Gl::ELEMENT_ARRAY_BUFFER_BINDING)
                    .ok()
                    .and_then(|value| value.dyn_into::<WebGlBuffer>().ok());
                self.gl
                    .bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(gl_buffer));
                self.gl.buffer_data_with_i32(
                    Gl::ELEMENT_ARRAY_BUFFER,
                    size,
                    match usage {
                        BufferUsage::StaticDraw => Gl::STATIC_DRAW,
                        BufferUsage::DynamicDraw => Gl::DYNAMIC_DRAW,
                    },
                );
                self.gl
                    .bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, previous_element_buffer.as_ref());
            } else {
                log::error!("Stage3D index buffer exceeds the WebGL size limit");
                self.gl.delete_buffer(Some(gl_buffer));
                allocation_failed = true;
            }
        } else {
            log::error!("WebGL could not create Stage3D index buffer");
            allocation_failed = true;
        }
        if allocation_failed {
            buffer = None;
        }

        Box::new(WebGlIndexBuffer {
            gl: self.gl.clone(),
            buffer,
            num_indices,
            size_bytes: size_bytes.unwrap_or(0),
        })
    }

    fn create_vertex_buffer(
        &mut self,
        usage: BufferUsage,
        num_vertices: u32,
        data_32_per_vertex: u8,
    ) -> Rc<dyn VertexBuffer> {
        let mut buffer = self.gl.create_buffer();
        let size_bytes = (num_vertices as usize)
            .checked_mul(data_32_per_vertex as usize)
            .and_then(|size| size.checked_mul(std::mem::size_of::<f32>()));
        let mut allocation_failed = false;
        if let (Some(gl_buffer), Some(size_bytes)) = (&buffer, size_bytes) {
            if let Ok(size) = i32::try_from(size_bytes) {
                let previous_array_buffer = self
                    .gl
                    .get_parameter(Gl::ARRAY_BUFFER_BINDING)
                    .ok()
                    .and_then(|value| value.dyn_into::<WebGlBuffer>().ok());
                self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(gl_buffer));
                self.gl.buffer_data_with_i32(
                    Gl::ARRAY_BUFFER,
                    size,
                    match usage {
                        BufferUsage::StaticDraw => Gl::STATIC_DRAW,
                        BufferUsage::DynamicDraw => Gl::DYNAMIC_DRAW,
                    },
                );
                self.gl
                    .bind_buffer(Gl::ARRAY_BUFFER, previous_array_buffer.as_ref());
            } else {
                log::error!("Stage3D vertex buffer exceeds the WebGL size limit");
                self.gl.delete_buffer(Some(gl_buffer));
                allocation_failed = true;
            }
        } else {
            log::error!("WebGL could not create Stage3D vertex buffer");
            allocation_failed = true;
        }
        if allocation_failed {
            buffer = None;
        }

        Rc::new(WebGlVertexBuffer {
            gl: self.gl.clone(),
            buffer,
            data_32_per_vertex,
            size_bytes: size_bytes.unwrap_or(0),
        })
    }

    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        format: Context3DTextureFormat,
        _optimize_for_render_to_texture: bool,
        streaming_levels: u32,
    ) -> Result<Rc<dyn Texture>, Error> {
        self.create_texture_resource(width, height, format, streaming_levels, false)
    }

    fn create_cube_texture(
        &mut self,
        size: u32,
        format: Context3DTextureFormat,
        _optimize_for_render_to_texture: bool,
        streaming_levels: u32,
    ) -> Result<Rc<dyn Texture>, Error> {
        self.create_texture_resource(size, size, format, streaming_levels, true)
    }

    fn upload_shaders(
        &mut self,
        module: &RefCell<Option<Rc<dyn ShaderModule>>>,
        vertex_shader_agal: Vec<u8>,
        fragment_shader_agal: Vec<u8>,
    ) -> Result<(), AgalError> {
        let vertex_shader = naga_agal::parse_bytecode(&vertex_shader_agal)?;
        let fragment_shader = naga_agal::parse_bytecode(&fragment_shader_agal)?;
        let fragment_sampler_configs = naga_agal::extract_sampler_configs(&fragment_shader)?;
        *module.borrow_mut() = Some(Rc::new(WebGlShaderModule {
            gl: self.gl.clone(),
            gl2: self.gl2.clone(),
            vertex_shader,
            fragment_shader,
            fragment_sampler_configs,
            programs: RefCell::new(HashMap::new()),
        }));
        Ok(())
    }

    fn process_command(&mut self, command: Context3DCommand<'_>) {
        match command {
            Context3DCommand::ConfigureBackBuffer {
                width,
                height,
                anti_alias,
                depth_and_stencil,
                ..
            } => {
                self.configure_back_buffer(width, height, anti_alias, depth_and_stencil);
            }
            Context3DCommand::SetRenderToTexture {
                texture,
                enable_depth_and_stencil,
                anti_alias,
                surface_selector,
            } => {
                match self.make_texture_render_target(
                    texture,
                    enable_depth_and_stencil,
                    surface_selector,
                    anti_alias,
                ) {
                    Ok(target) => {
                        self.resolve_render_to_texture();
                        self.render_to_texture = Some(target);
                        self.bind_current_render_target();
                    }
                    Err(error) => log::error!("{error}"),
                }
            }
            Context3DCommand::SetRenderToBackBuffer => {
                self.set_render_to_back_buffer();
            }
            Context3DCommand::Clear {
                red,
                green,
                blue,
                alpha,
                depth,
                stencil,
                mask,
            } => {
                if self.bind_current_render_target() {
                    // This GL context is shared with the stage renderer. Reset its
                    // masks so they cannot clip a Context3D clear.
                    self.gl.color_mask(true, true, true, true);
                    self.gl.depth_mask(true);
                    self.gl.stencil_mask(u32::MAX);
                    self.gl.disable(Gl::SCISSOR_TEST);
                    self.gl
                        .clear_color(red as f32, green as f32, blue as f32, alpha as f32);
                    self.gl.clear_depth(depth as f32);
                    self.gl.clear_stencil(stencil as i32);
                    let mut clear_mask = 0;
                    if mask & 1 != 0 {
                        clear_mask |= Gl::COLOR_BUFFER_BIT;
                    }
                    if mask & 2 != 0 {
                        clear_mask |= Gl::DEPTH_BUFFER_BIT;
                    }
                    if mask & 4 != 0 {
                        clear_mask |= Gl::STENCIL_BUFFER_BIT;
                    }
                    self.gl.clear(clear_mask);
                    self.buffers_cleared = true;
                }
            }
            Context3DCommand::SetShaders { module } => {
                self.shader_module = module
                    .and_then(|module| Rc::<dyn Any>::downcast::<WebGlShaderModule>(module).ok());
                self.required_samplers = [false; naga_agal::MAX_TEXTURES];
                if let Some(shader_module) = &self.shader_module {
                    for (index, sampler_config) in
                        shader_module.fragment_sampler_configs.iter().enumerate()
                    {
                        if let Some(sampler_config) = sampler_config {
                            self.sampler_configs[index] = *sampler_config;
                            self.required_samplers[index] = true;
                        }
                    }
                }
            }
            Context3DCommand::SetCulling { face } => {
                self.culling = face;
            }
            Context3DCommand::SetColorMask {
                red,
                green,
                blue,
                alpha,
            } => {
                self.color_mask = [red, green, blue, alpha];
            }
            Context3DCommand::SetBlendFactors {
                source_factor,
                destination_factor,
            } => {
                self.blend_factors = (source_factor, destination_factor);
            }
            Context3DCommand::SetDepthTest {
                depth_mask,
                pass_compare_mode,
            } => {
                self.depth_mask = depth_mask;
                self.depth_compare_mode = pass_compare_mode;
            }
            Context3DCommand::SetStencilActions {
                triangle_face,
                compare_mode,
                on_both_pass,
                on_depth_fail,
                on_depth_pass_stencil_fail,
            } => {
                self.stencil_face = triangle_face;
                self.stencil_compare_mode = compare_mode;
                self.stencil_actions = (on_both_pass, on_depth_fail, on_depth_pass_stencil_fail);
            }
            Context3DCommand::SetStencilReferenceValue {
                reference_value,
                read_mask,
                write_mask,
            } => {
                self.stencil_reference_value = reference_value;
                self.stencil_read_mask = read_mask;
                self.stencil_write_mask = write_mask;
            }
            Context3DCommand::SetScissorRectangle { rect } => {
                self.scissor_rectangle = rect;
            }
            Context3DCommand::CopyBitmapToTexture {
                source,
                source_width,
                source_height,
                dest,
                layer,
                mip_level,
            } => {
                let Some(dest) = <dyn Any>::downcast_ref::<WebGlTextureResource>(dest.as_ref())
                else {
                    log::error!("WebGL Context3D received a foreign texture for upload");
                    return;
                };
                let max_layers = if dest.is_cube { 6 } else { 1 };
                if layer >= max_layers {
                    log::warn!("Ignoring WebGL texture upload to an invalid layer");
                    return;
                }
                let Some(texture) = dest.texture.as_ref() else {
                    log::warn!("Ignoring upload to disposed WebGL texture");
                    return;
                };
                let mip_level_count = u32::BITS - dest.width.max(dest.height).leading_zeros();
                if mip_level >= mip_level_count {
                    log::warn!("Ignoring WebGL texture upload to an invalid mip level");
                    return;
                }
                let mip_width = (dest.width >> mip_level).max(1);
                let mip_height = (dest.height >> mip_level).max(1);
                let is_dxt5 = matches!(dest.format, Context3DTextureFormat::CompressedAlpha);
                if source_width == 0
                    || source_height == 0
                    || source_width > mip_width
                    || source_height > mip_height
                    || (is_dxt5 && (source_width != mip_width || source_height != mip_height))
                {
                    log::warn!("Ignoring invalid WebGL texture upload dimensions or data");
                    return;
                }
                let byte_len = if is_dxt5 {
                    let block_width = (source_width as usize).checked_add(3).map(|size| size / 4);
                    let block_height = (source_height as usize).checked_add(3).map(|size| size / 4);
                    let Some(byte_len) = block_width
                        .zip(block_height)
                        .and_then(|(width, height)| width.checked_mul(height))
                        .and_then(|blocks| blocks.checked_mul(16))
                    else {
                        log::warn!(
                            "Ignoring WebGL compressed texture upload with an oversized range"
                        );
                        return;
                    };
                    if source.len() != byte_len {
                        log::warn!(
                            "Ignoring WebGL compressed texture upload with invalid block data"
                        );
                        return;
                    }
                    byte_len
                } else {
                    let Some(byte_len) = (source_width as usize)
                        .checked_mul(source_height as usize)
                        .and_then(|pixels| pixels.checked_mul(4))
                    else {
                        log::warn!("Ignoring WebGL texture upload with an oversized data range");
                        return;
                    };
                    if source.len() < byte_len {
                        log::warn!("Ignoring invalid WebGL texture upload dimensions or data");
                        return;
                    }
                    byte_len
                };
                let Ok(source_width_i32) = i32::try_from(source_width) else {
                    log::warn!("Ignoring WebGL texture upload with an oversized width");
                    return;
                };
                let Ok(source_height_i32) = i32::try_from(source_height) else {
                    log::warn!("Ignoring WebGL texture upload with an oversized height");
                    return;
                };
                let binding_target = if dest.is_cube {
                    Gl::TEXTURE_CUBE_MAP
                } else {
                    Gl::TEXTURE_2D
                };
                let image_target = if dest.is_cube {
                    Gl::TEXTURE_CUBE_MAP_POSITIVE_X + layer
                } else {
                    Gl::TEXTURE_2D
                };
                let previous_texture = self
                    .gl
                    .get_parameter(if dest.is_cube {
                        Gl::TEXTURE_BINDING_CUBE_MAP
                    } else {
                        Gl::TEXTURE_BINDING_2D
                    })
                    .ok()
                    .and_then(|value| value.dyn_into::<WebGlTexture>().ok());
                self.gl.bind_texture(binding_target, Some(texture));
                let upload_result = if is_dxt5 {
                    self.gl.compressed_tex_image_2d_with_u8_array(
                        image_target,
                        mip_level as i32,
                        COMPRESSED_RGBA_S3TC_DXT5_EXT,
                        source_width_i32,
                        source_height_i32,
                        0,
                        &source[..byte_len],
                    );
                    Ok(())
                } else {
                    self.gl
                        .tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
                            image_target,
                            mip_level as i32,
                            0,
                            0,
                            source_width_i32,
                            source_height_i32,
                            Gl::RGBA,
                            Gl::UNSIGNED_BYTE,
                            Some(&source[..byte_len]),
                        )
                };
                if let Err(error) = upload_result {
                    log::error!("WebGL Stage3D texture upload failed: {error:?}");
                } else {
                    if is_dxt5 {
                        // Compressed textures get no mip levels allocated up front, so
                        // raise TEXTURE_MAX_LEVEL to the highest uploaded level to keep
                        // the texture mipmap complete and clamp the sampled LOD to the
                        // levels that actually have data.
                        let max_mip_level = dest.max_uploaded_mip_level.get().max(mip_level);
                        dest.max_uploaded_mip_level.set(max_mip_level);
                        if let Some(gl2) = &self.gl2 {
                            gl2.tex_parameteri(
                                binding_target,
                                Gl2::TEXTURE_MAX_LEVEL,
                                max_mip_level as i32,
                            );
                        }
                    }
                    if mip_level < dest.streaming_mip_level.get()
                        && let Some(gl2) = &self.gl2
                    {
                        gl2.tex_parameteri(
                            binding_target,
                            Gl2::TEXTURE_BASE_LEVEL,
                            mip_level as i32,
                        );
                        dest.streaming_mip_level.set(mip_level);
                    }
                }
                self.gl
                    .bind_texture(binding_target, previous_texture.as_ref());
            }
            Context3DCommand::SetTextureAt {
                sampler,
                texture,
                cube,
            } => {
                let Some(slot) = self.textures.get_mut(sampler as usize) else {
                    log::warn!("Ignoring out-of-range WebGL Stage3D texture sampler");
                    return;
                };
                if let Some(texture) = &texture {
                    let Some(resource) =
                        <dyn Any>::downcast_ref::<WebGlTextureResource>(texture.as_ref())
                    else {
                        log::error!("WebGL Context3D received a foreign texture for sampling");
                        *slot = None;
                        return;
                    };
                    if resource.is_cube != cube {
                        log::warn!("Ignoring WebGL texture binding with a mismatched dimension");
                        *slot = None;
                        return;
                    }
                }
                *slot = texture;
            }
            Context3DCommand::DisposeTexture { texture } => {
                for bound_texture in &mut self.textures {
                    if bound_texture
                        .as_ref()
                        .is_some_and(|bound_texture| Rc::ptr_eq(bound_texture, &texture))
                    {
                        *bound_texture = None;
                    }
                }
            }
            Context3DCommand::SetSamplerStateAt {
                sampler,
                wrap,
                filter,
                mip_filter,
            } => {
                let Some(config) = self.sampler_configs.get_mut(sampler as usize) else {
                    log::warn!("Ignoring out-of-range WebGL Stage3D sampler state");
                    return;
                };
                *config = stage3d_sampler_config(wrap, filter, mip_filter);
            }
            Context3DCommand::SetProgramConstants {
                program_type,
                first_register,
                matrix_raw_data_column_major,
            } => {
                if matrix_raw_data_column_major.is_empty() {
                    return;
                }
                let Some(gl2) = &self.gl2 else {
                    log::warn!("Ignoring WebGL Stage3D program constants without WebGL2");
                    return;
                };
                let (buffer, buffer_size) = match program_type {
                    ProgramType::Vertex => (&self.vertex_constants, 128 * 16),
                    ProgramType::Fragment => (&self.fragment_constants, 28 * 16),
                };
                let Some(buffer) = buffer else {
                    log::error!("WebGL Stage3D program constants buffer is unavailable");
                    return;
                };
                let byte_offset = (first_register as usize).checked_mul(16);
                let byte_len = matrix_raw_data_column_major.len().checked_mul(4);
                let Some((byte_offset, byte_len)) = byte_offset.zip(byte_len) else {
                    log::warn!("Ignoring WebGL Stage3D constants with an oversized range");
                    return;
                };
                if byte_offset > buffer_size || byte_len > buffer_size - byte_offset {
                    log::warn!("Ignoring out-of-range WebGL Stage3D program constants");
                    return;
                }
                let Ok(byte_offset) = i32::try_from(byte_offset) else {
                    log::warn!("Ignoring WebGL Stage3D constants with an oversized offset");
                    return;
                };
                let previous_uniform_buffer = gl2
                    .get_parameter(Gl2::UNIFORM_BUFFER_BINDING)
                    .ok()
                    .and_then(|value| value.dyn_into::<WebGlBuffer>().ok());
                gl2.bind_buffer(Gl2::UNIFORM_BUFFER, Some(&buffer.buffer));
                gl2.buffer_sub_data_with_i32_and_u8_array(
                    Gl2::UNIFORM_BUFFER,
                    byte_offset,
                    bytemuck::cast_slice(matrix_raw_data_column_major),
                );
                gl2.bind_buffer(Gl2::UNIFORM_BUFFER, previous_uniform_buffer.as_ref());
            }
            Context3DCommand::SetVertexBufferAt {
                index,
                buffer,
                buffer_offset,
            } => {
                let Some(slot) = self.vertex_attributes.get_mut(index as usize) else {
                    log::warn!("Ignoring out-of-range WebGL Stage3D vertex attribute {index}");
                    return;
                };
                *slot = buffer.and_then(|(buffer, format)| {
                    Rc::<dyn Any>::downcast::<WebGlVertexBuffer>(buffer)
                        .ok()
                        .map(|buffer| WebGlVertexAttribute {
                            buffer,
                            format,
                            offset: buffer_offset,
                        })
                });
            }
            Context3DCommand::DisposeVertexBuffer { buffer } => {
                let buffer_ptr = Rc::as_ptr(&buffer) as *const ();
                for attribute in &mut self.vertex_attributes {
                    if attribute.as_ref().is_some_and(|attribute| {
                        Rc::as_ptr(&attribute.buffer) as *const () == buffer_ptr
                    }) {
                        *attribute = None;
                    }
                }
            }
            Context3DCommand::DrawTriangles {
                index_buffer,
                first_index,
                num_triangles,
            } => {
                self.draw_triangles(index_buffer, first_index, num_triangles);
            }
            Context3DCommand::UploadToIndexBuffer {
                buffer,
                start_offset,
                data,
            } => {
                if data.is_empty() {
                    return;
                }
                let buffer: &mut WebGlIndexBuffer = <dyn Any>::downcast_mut(buffer)
                    .expect("WebGL Context3D received a foreign index buffer");
                let Some(gl_buffer) = &buffer.buffer else {
                    log::warn!("Ignoring upload to disposed WebGL index buffer");
                    return;
                };
                let Some(byte_offset) = start_offset.checked_mul(std::mem::size_of::<u16>()) else {
                    log::warn!("Ignoring WebGL index upload with an oversized offset");
                    return;
                };
                if byte_offset > buffer.size_bytes || data.len() > buffer.size_bytes - byte_offset {
                    log::warn!("Ignoring out-of-range WebGL index buffer upload");
                    return;
                }
                let Ok(byte_offset) = i32::try_from(byte_offset) else {
                    log::warn!("Ignoring WebGL index upload with an oversized offset");
                    return;
                };
                let previous_element_buffer = self
                    .gl
                    .get_parameter(Gl::ELEMENT_ARRAY_BUFFER_BINDING)
                    .ok()
                    .and_then(|value| value.dyn_into::<WebGlBuffer>().ok());
                self.gl
                    .bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(gl_buffer));
                self.gl.buffer_sub_data_with_i32_and_u8_array(
                    Gl::ELEMENT_ARRAY_BUFFER,
                    byte_offset,
                    data,
                );
                self.gl
                    .bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, previous_element_buffer.as_ref());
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
                let buffer: Rc<WebGlVertexBuffer> = Rc::<dyn Any>::downcast(buffer.clone())
                    .expect("WebGL Context3D received a foreign vertex buffer");
                let Some(gl_buffer) = &buffer.buffer else {
                    log::warn!("Ignoring upload to disposed WebGL vertex buffer");
                    return;
                };
                if data32_per_vertex != buffer.data_32_per_vertex {
                    log::warn!("Ignoring WebGL vertex upload with mismatched data32PerVertex");
                    return;
                }
                let byte_stride = (data32_per_vertex as usize) * std::mem::size_of::<f32>();
                let Some(byte_offset) = start_vertex.checked_mul(byte_stride) else {
                    log::warn!("Ignoring WebGL vertex upload with an oversized offset");
                    return;
                };
                if byte_offset > buffer.size_bytes || data.len() > buffer.size_bytes - byte_offset {
                    log::warn!("Ignoring out-of-range WebGL vertex buffer upload");
                    return;
                }
                let Ok(byte_offset) = i32::try_from(byte_offset) else {
                    log::warn!("Ignoring WebGL vertex upload with an oversized offset");
                    return;
                };
                let previous_array_buffer = self
                    .gl
                    .get_parameter(Gl::ARRAY_BUFFER_BINDING)
                    .ok()
                    .and_then(|value| value.dyn_into::<WebGlBuffer>().ok());
                self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(gl_buffer));
                self.gl
                    .buffer_sub_data_with_i32_and_u8_array(Gl::ARRAY_BUFFER, byte_offset, data);
                self.gl
                    .bind_buffer(Gl::ARRAY_BUFFER, previous_array_buffer.as_ref());
            }
        }
    }

    fn present(&mut self) {
        self.set_render_to_back_buffer();
        if self.front.is_some() && self.back.is_some() {
            if let Some(back) = &self.back {
                self.resolve_back_buffer(back);
            }
            std::mem::swap(&mut self.front, &mut self.back);
            self.bind_current_render_target();
            self.buffers_cleared = false;
        }
    }
}
