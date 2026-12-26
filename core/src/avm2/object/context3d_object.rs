//! Object representation for Context3D objects

use crate::avm1::ExecutionReason;
use crate::avm1::NativeObject;
use crate::avm1::{Object as Avm1Object, Value as Avm1Value};
use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::object::TObject;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::value::Value;
use crate::avm2_stub_method;
use crate::bitmap::bitmap_data::{BitmapData, BitmapRawData, DirtyState};
use crate::context::{RenderContext, UpdateContext};
use crate::string::AvmString;
use crate::timer::TimerCallback;
use gc_arena::barrier::unlock;
use gc_arena::lock::{GcRefLock, Lock, RefLock};
use gc_arena::{Collect, Gc, GcWeak, Mutation};
use naga_agal::AgalError;
use ruffle_common::utils::HasPrefixField;
use ruffle_render::backend::{
    BufferUsage, Context3D, Context3DBlendFactor, Context3DCommand, Context3DCompareMode,
    Context3DMipFilter, Context3DStencilAction, Context3DTextureFormat, Context3DTriangleFace,
    Context3DVertexBufferFormat, ProgramType, RenderBackend, Texture, VertexBuffer,
};
use ruffle_render::bitmap::PixelRegion;
use ruffle_render::commands::CommandHandler;
use ruffle_render::matrix::Matrix;
use std::cell::Cell;
use std::rc::Rc;
use swf::{Rectangle, Twips};

use super::program_3d_object::Program3DObject;
use super::texture_object::TextureObject;
use super::{ClassObject, IndexBuffer3DObject, Stage3DObject, VertexBuffer3DObject};

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct Context3DObject<'gc>(pub Gc<'gc, Context3DData<'gc>>);

#[derive(Clone, Collect, Copy, Debug)]
#[collect(no_drop)]
pub struct Context3DObjectWeak<'gc>(pub GcWeak<'gc, Context3DData<'gc>>);

impl<'gc> Context3DObject<'gc> {
    pub fn from_context(
        context: &mut UpdateContext<'gc>,
        context3d: Box<dyn Context3D>,
        stage3d: Stage3DObject<'gc>,
    ) -> Self {
        let class = context.avm2.classes().context3d;

        Context3DObject(Gc::new(
            context.gc(),
            Context3DData {
                base: ScriptObjectData::new(class),
                render_context: Cell::new(Some(context3d)),
                stage3d,
                avm1_object: Lock::new(None),
                enable_error_checking: Cell::new(false),
                disposed: Cell::new(false),
                deferred_avm1_calls: Gc::new(context.gc(), RefLock::new(Vec::new())),
                avm1_blocked_bitmaps: Gc::new(context.gc(), RefLock::new(Vec::new())),
                avm1_process_scheduled: Cell::new(false),
                replaying_avm1_call: Cell::new(false),
            },
        ))
    }

    pub fn stage3d(self) -> Stage3DObject<'gc> {
        self.0.stage3d
    }

    pub fn avm1_object(self) -> Option<crate::avm1::Object<'gc>> {
        self.0.avm1_object.get()
    }

    pub fn set_avm1_object(self, mc: &Mutation<'gc>, object: crate::avm1::Object<'gc>) {
        unlock!(Gc::write(mc, self.0), Context3DData, avm1_object).set(Some(object));
    }

    pub fn enable_error_checking(self) -> bool {
        self.0.enable_error_checking.get()
    }

    pub fn is_disposed(self) -> bool {
        self.0.disposed.get()
    }

    pub fn dispose(self) {
        self.0.disposed.set(true);
        self.0.render_context.set(None);
    }

    pub fn set_enable_error_checking(self, enable: bool) {
        self.0.enable_error_checking.set(enable);
    }

    pub fn with_context_3d<R>(self, f: impl FnOnce(&mut dyn Context3D) -> R) -> R {
        // Temporarily take ownership of the Context3D instance.
        let cell = &self.0.render_context;
        let mut guard = scopeguard::guard(cell.take(), |stolen| cell.set(stolen));
        f(guard
            .as_deref_mut()
            .expect("Context3D is missing or already in use"))
    }

    pub fn configure_back_buffer(
        self,
        width: u32,
        height: u32,
        anti_alias: u32,
        depth_and_stencil: bool,
        wants_best_resolution: bool,
        wants_best_resolution_on_browser_zoom: bool,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::ConfigureBackBuffer {
                width,
                height,
                anti_alias,
                depth_and_stencil,
                wants_best_resolution,
                wants_best_resolution_on_browser_zoom,
            })
        });
    }

    pub fn create_index_buffer(
        self,
        num_indices: u32,
        activation: &mut Activation<'_, 'gc>,
    ) -> Value<'gc> {
        let index_buffer = self
            .with_context_3d(|ctx| ctx.create_index_buffer(BufferUsage::StaticDraw, num_indices));

        Value::Object(IndexBuffer3DObject::from_handle(
            activation,
            self,
            index_buffer,
        ))
    }

    #[expect(clippy::too_many_arguments)]
    pub fn create_texture(
        self,
        width: u32,
        height: u32,
        format: Context3DTextureFormat,
        optimize_for_render_to_texture: bool,
        streaming_levels: u32,
        class: ClassObject<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        check_texture_stub(activation, format);
        let texture = self.with_context_3d(|ctx| {
            ctx.create_texture(
                width,
                height,
                format,
                optimize_for_render_to_texture,
                streaming_levels,
            )
        })?;

        Ok(Value::Object(TextureObject::from_handle(
            activation, self, texture, format, false, class,
        )))
    }

    pub fn create_vertex_buffer(
        self,
        num_vertices: u32,
        data_32_per_vertex: u8,
        usage: BufferUsage,
        activation: &mut Activation<'_, 'gc>,
    ) -> Value<'gc> {
        let handle = self.with_context_3d(|ctx| {
            ctx.create_vertex_buffer(usage, num_vertices, data_32_per_vertex)
        });

        Value::Object(VertexBuffer3DObject::from_handle(
            activation,
            self,
            handle,
            data_32_per_vertex,
        ))
    }

    pub fn upload_vertex_buffer_data(
        self,
        buffer: VertexBuffer3DObject<'gc>,
        data: &[u8],
        start_vertex: usize,
        data32_per_vertex: u8,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::UploadToVertexBuffer {
                buffer: buffer.handle(),
                data,
                start_vertex,
                data32_per_vertex,
            })
        });
    }

    pub fn upload_index_buffer_data(
        self,
        buffer: IndexBuffer3DObject<'gc>,
        data: &[u8],
        start_offset: usize,
    ) {
        let mut handle = buffer.handle();
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::UploadToIndexBuffer {
                buffer: &mut *handle,
                data,
                start_offset,
            })
        });
    }

    pub fn set_vertex_buffer_at(
        self,
        index: u32,
        buffer: Option<(VertexBuffer3DObject<'gc>, Context3DVertexBufferFormat)>,
        buffer_offset: u32,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetVertexBufferAt {
                index,
                buffer: buffer.map(|(b, format)| (b.handle(), format)),
                buffer_offset,
            })
        });
    }

    pub fn dispose_vertex_buffer(self, buffer: Rc<dyn VertexBuffer>) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::DisposeVertexBuffer { buffer })
        });
    }

    pub fn dispose_texture(self, texture: Rc<dyn Texture>) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::DisposeTexture { texture })
        });
    }

    pub fn create_program(self, activation: &mut Activation<'_, 'gc>) -> Value<'gc> {
        Value::Object(Program3DObject::from_context(activation, self))
    }

    pub fn upload_shaders(
        self,
        program: Program3DObject<'gc>,
        vertex_shader_agal: Vec<u8>,
        fragment_shader_agal: Vec<u8>,
    ) -> Result<(), AgalError> {
        self.with_context_3d(|ctx| {
            ctx.upload_shaders(
                program.shader_module_handle(),
                vertex_shader_agal,
                fragment_shader_agal,
            )
        })
    }

    pub fn set_program(self, program: Option<Program3DObject<'gc>>) {
        let module = program.and_then(|p| p.shader_module_handle().borrow().clone());

        self.with_context_3d(|ctx| ctx.process_command(Context3DCommand::SetShaders { module }));
    }

    pub fn draw_triangles(
        self,
        index_buffer: IndexBuffer3DObject<'gc>,
        first_index: u32,
        mut num_triangles: i32,
    ) {
        if num_triangles == -1 {
            // FIXME - should we error if the number of indices isn't a multiple of 3?
            num_triangles = (index_buffer.count() / 3) as i32;
        }
        let handle = index_buffer.handle();

        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::DrawTriangles {
                index_buffer: &*handle,
                first_index: first_index as usize,
                num_triangles: num_triangles as isize,
            })
        });
    }

    pub fn set_program_constants(
        self,
        program_type: ProgramType,
        first_register: u32,
        matrix_raw_data_column_major: &[[u8; 4]],
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetProgramConstants {
                program_type,
                first_register,
                matrix_raw_data_column_major,
            })
        });
    }

    pub fn set_culling(self, face: Context3DTriangleFace) {
        self.with_context_3d(|ctx| ctx.process_command(Context3DCommand::SetCulling { face }));
    }

    pub fn set_blend_factors(
        self,
        source_factor: Context3DBlendFactor,
        destination_factor: Context3DBlendFactor,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetBlendFactors {
                source_factor,
                destination_factor,
            })
        });
    }

    pub fn set_render_to_texture(
        self,
        texture: Rc<dyn Texture>,
        enable_depth_and_stencil: bool,
        anti_alias: u32,
        surface_selector: u32,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetRenderToTexture {
                texture,
                enable_depth_and_stencil,
                anti_alias,
                surface_selector,
            })
        });
    }

    pub fn set_render_to_back_buffer(self) {
        self.with_context_3d(|ctx| ctx.process_command(Context3DCommand::SetRenderToBackBuffer));
    }

    /// Copies a BitmapData to a Stage3D texture. If its GPU readback is still
    /// pending on a non-blocking backend, uses a GPU copy when the backend
    /// supports it; otherwise retains the source and retries later instead of
    /// uploading stale CPU pixels.
    pub fn upload_bitmapdata_to_texture(
        self,
        source: BitmapData<'gc>,
        dest: Rc<dyn Texture>,
        layer: u32,
        mip_level: u32,
        mc: &Mutation<'gc>,
        renderer: &mut dyn RenderBackend,
    ) {
        let region = PixelRegion::for_whole_size(source.width(), source.height());
        let read = source.read_area(region, renderer);
        if matches!(read.dirty_state(), DirtyState::GpuModified(_, _)) {
            drop(read);
            let width = source.width();
            let height = source.height();
            let handle = source.bitmap_handle(mc, renderer);
            let copied = self.with_context_3d(|ctx| {
                let copied = ctx.copy_bitmap_handle_to_texture(
                    handle,
                    width,
                    height,
                    dest.clone(),
                    layer,
                    mip_level,
                );
                if copied {
                    // Submit the copy now so later source writes or Stage3D
                    // commands cannot change what this upload reads.
                    ctx.flush();
                }
                copied
            });
            if !copied {
                // Defering only the upload would reorder later Stage3D commands.
                // Keep the previous strict behavior for unsupported copy formats.
                let read = source.sync(renderer);
                let borrowed = read.borrow();
                self.copy_bitmapdata_to_texture(&borrowed, dest, layer, mip_level);
            }
        } else {
            self.copy_bitmapdata_to_texture(&read, dest, layer, mip_level);
        }
    }

    pub fn present(self) {
        self.with_context_3d(|ctx| ctx.present())
    }

    fn avm1_context(native: NativeObject<'gc>) -> Option<Self> {
        match native {
            NativeObject::Context3D(context) => Some(context),
            NativeObject::Texture(texture) => Some(texture.context3d()),
            NativeObject::IndexBuffer3D(buffer) => Some(buffer.context3d()),
            NativeObject::VertexBuffer3D(buffer) => Some(buffer.context3d()),
            NativeObject::Program3D(program) => Some(program.context3d()),
            _ => None,
        }
    }

    fn avm1_method_is_void(native: NativeObject<'gc>, method: AvmString<'gc>) -> bool {
        match native {
            NativeObject::Context3D(_) => {
                method.as_wstr() == b"configureBackBuffer"
                    || method.as_wstr() == b"clear"
                    || method.as_wstr() == b"present"
                    || method.as_wstr() == b"dispose"
                    || method.as_wstr() == b"drawToBitmapData"
                    || method.as_wstr() == b"setProgram"
                    || method.as_wstr() == b"setProgramConstantsFromVector"
                    || method.as_wstr() == b"setProgramConstantsFromByteArray"
                    || method.as_wstr() == b"setProgramConstantsFromMatrix"
                    || method.as_wstr() == b"setVertexBufferAt"
                    || method.as_wstr() == b"setTextureAt"
                    || method.as_wstr() == b"setSamplerStateAt"
                    || method.as_wstr() == b"setRenderToTexture"
                    || method.as_wstr() == b"setRenderToBackBuffer"
                    || method.as_wstr() == b"setScissorRectangle"
                    || method.as_wstr() == b"setStencilActions"
                    || method.as_wstr() == b"setStencilReferenceValue"
                    || method.as_wstr() == b"setCulling"
                    || method.as_wstr() == b"setColorMask"
                    || method.as_wstr() == b"setDepthTest"
                    || method.as_wstr() == b"setBlendFactors"
                    || method.as_wstr() == b"drawTriangles"
            }
            NativeObject::Texture(_) => {
                method.as_wstr() == b"uploadFromBitmapData"
                    || method.as_wstr() == b"uploadFromByteArray"
                    || method.as_wstr() == b"uploadCompressedTextureFromByteArray"
                    || method.as_wstr() == b"dispose"
            }
            NativeObject::IndexBuffer3D(_) | NativeObject::VertexBuffer3D(_) => {
                method.as_wstr() == b"uploadFromVector"
                    || method.as_wstr() == b"uploadFromByteArray"
                    || method.as_wstr() == b"dispose"
            }
            NativeObject::Program3D(_) => {
                method.as_wstr() == b"upload" || method.as_wstr() == b"dispose"
            }
            _ => false,
        }
    }

    fn pending_avm1_upload(
        native: NativeObject<'gc>,
        method: AvmString<'gc>,
        args: &[Avm1Value<'gc>],
    ) -> Option<BitmapData<'gc>> {
        if method.as_wstr() != b"uploadFromBitmapData" {
            return None;
        }
        if !matches!(native, NativeObject::Texture(_)) {
            return None;
        }
        let Some(Avm1Value::Object(object)) = args.first() else {
            return None;
        };
        let NativeObject::BitmapData(source) = object.native() else {
            return None;
        };
        source.has_pending_gpu_readback().then_some(source)
    }

    /// Defers an AVM1 Stage3D call when a dependent bitmap readback is pending.
    /// Returns true when the call was queued instead of executed.
    pub fn defer_avm1_call_if_needed(
        this: Avm1Object<'gc>,
        method: AvmString<'gc>,
        args: &[Avm1Value<'gc>],
        activation: &mut crate::avm1::Activation<'_, 'gc>,
    ) -> bool {
        let native = this.native();
        let Some(context) = Self::avm1_context(native) else {
            return false;
        };
        if context.is_disposed() || context.0.replaying_avm1_call.get() {
            return false;
        }
        // A read performed by the script may have resolved the GPU readback.
        // Poll before deciding to defer so resolved dependencies do not stall
        // unrelated Stage3D calls.
        context.poll_avm1_blockers(activation);
        let pending_upload = Self::pending_avm1_upload(native, method, args);
        let has_work = context.has_avm1_work();
        if !has_work && pending_upload.is_none() {
            return false;
        }
        if has_work && !Self::avm1_method_is_void(native, method) {
            return false;
        }
        context.defer_avm1_call(this, method, args, pending_upload, activation);
        true
    }

    fn defer_avm1_call(
        self,
        this: Avm1Object<'gc>,
        method: AvmString<'gc>,
        args: &[Avm1Value<'gc>],
        source: Option<BitmapData<'gc>>,
        activation: &mut crate::avm1::Activation<'_, 'gc>,
    ) {
        self.0
            .deferred_avm1_calls
            .borrow_mut(activation.gc())
            .push(DeferredAvm1Call {
                this,
                method,
                args: args.to_vec(),
            });
        if let Some(source) = source {
            let mut blockers = self.0.avm1_blocked_bitmaps.borrow_mut(activation.gc());
            if !blockers.iter().any(|blocker| blocker.ptr_eq(source)) {
                blockers.push(source);
            }
        }
        self.schedule_avm1_processor(activation);
    }

    fn has_avm1_blockers(self) -> bool {
        !self.0.avm1_blocked_bitmaps.borrow().is_empty()
    }

    fn has_avm1_work(self) -> bool {
        !self.0.deferred_avm1_calls.borrow().is_empty() || self.has_avm1_blockers()
    }

    fn schedule_avm1_processor(self, activation: &mut crate::avm1::Activation<'_, 'gc>) {
        if self.0.avm1_process_scheduled.get() {
            return;
        }
        let Some(this) = self.avm1_object() else {
            return;
        };
        self.0.avm1_process_scheduled.set(true);
        let callback = TimerCallback::Avm1Method {
            this,
            method_name: AvmString::new_utf8(activation.gc(), "_processDeferredStage3D"),
            params: Vec::new(),
        };
        activation
            .context
            .timers
            .add_timer_with_id(activation.gc(), callback, 0, true);
    }

    /// Registers a newly pending drawToBitmapData destination as a dependency.
    pub fn register_avm1_blocker(
        self,
        bitmap: BitmapData<'gc>,
        activation: &mut crate::avm1::Activation<'_, 'gc>,
    ) {
        let region = PixelRegion::for_whole_size(bitmap.width(), bitmap.height());
        let read = bitmap.read_area(region, activation.context.renderer);
        let pending = matches!(read.dirty_state(), DirtyState::GpuModified(_, _));
        drop(read);
        if !pending {
            return;
        }
        {
            let mut blockers = self.0.avm1_blocked_bitmaps.borrow_mut(activation.gc());
            if !blockers.iter().any(|blocker| blocker.ptr_eq(bitmap)) {
                blockers.push(bitmap);
            }
        }
        self.schedule_avm1_processor(activation);
    }

    fn poll_avm1_blockers(self, activation: &mut crate::avm1::Activation<'_, 'gc>) {
        let mut blockers = self.0.avm1_blocked_bitmaps.borrow_mut(activation.gc());
        blockers.retain(|bitmap| {
            let region = PixelRegion::for_whole_size(bitmap.width(), bitmap.height());
            let read = bitmap.read_area(region, activation.context.renderer);
            matches!(read.dirty_state(), DirtyState::GpuModified(_, _))
        });
    }

    /// Runs queued AVM1 calls in order whenever their bitmap dependencies are ready.
    pub fn process_deferred_avm1_calls(
        self,
        activation: &mut crate::avm1::Activation<'_, 'gc>,
    ) -> Result<(), crate::avm1::Error<'gc>> {
        self.0.avm1_process_scheduled.set(false);
        if self.is_disposed() {
            self.0
                .deferred_avm1_calls
                .borrow_mut(activation.gc())
                .clear();
            self.0
                .avm1_blocked_bitmaps
                .borrow_mut(activation.gc())
                .clear();
            return Ok(());
        }
        self.poll_avm1_blockers(activation);
        loop {
            if self.has_avm1_blockers() {
                break;
            }
            let call = {
                let mut calls = self.0.deferred_avm1_calls.borrow_mut(activation.gc());
                if calls.is_empty() {
                    None
                } else {
                    Some(calls.remove(0))
                }
            };
            let Some(call) = call else {
                break;
            };
            self.0.replaying_avm1_call.set(true);
            let result = call.this.call_method(
                call.method,
                &call.args,
                activation,
                ExecutionReason::Special,
            );
            self.0.replaying_avm1_call.set(false);
            if let Err(error) = result {
                if self.has_avm1_work() {
                    self.schedule_avm1_processor(activation);
                }
                return Err(error);
            }
            if self.has_avm1_blockers() {
                break;
            }
        }
        if self.has_avm1_work() {
            self.schedule_avm1_processor(activation);
        }
        Ok(())
    }

    // Renders our finalized frame to the screen, as part of the Ruffle rendering process.
    pub fn render(self, context: &mut RenderContext<'_, 'gc>) {
        self.with_context_3d(|context3d| {
            if context3d.should_render() {
                let handle = context3d.bitmap_handle();

                // FIXME - The Stage3D should not be scaled
                // when resizing the player window.
                let mut transform = context.transform_stack.transform();
                transform.matrix *= Matrix::translate(
                    Twips::from_pixels(self.stage3d().x()),
                    Twips::from_pixels(self.stage3d().y()),
                );

                context.commands.render_stage3d(handle, transform);
            }
        });
    }

    #[expect(clippy::too_many_arguments)]
    pub fn set_clear(
        self,
        red: f64,
        green: f64,
        blue: f64,
        alpha: f64,
        depth: f64,
        stencil: u32,
        mask: u32,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::Clear {
                red,
                green,
                blue,
                alpha,
                depth,
                stencil,
                mask,
            })
        });
    }

    pub(crate) fn copy_bitmapdata_to_texture(
        self,
        source: &BitmapRawData<'gc>,
        dest: Rc<dyn Texture>,
        layer: u32,
        mip_level: u32,
    ) {
        let mip_width = (dest.width() >> mip_level).max(1);
        let mip_height = (dest.height() >> mip_level).max(1);
        // Note - Flash appears to allow a source that's larger than the destination.
        // Let's leave in this assertion to see if there any real SWFS relying on this
        // behavior.
        assert!(
            source.width() <= mip_width,
            "Source width {:?} larger than dest mip width {:?}",
            source.width(),
            mip_width
        );
        assert!(
            source.height() <= mip_height,
            "Source height {:?} larger than dest mip height {:?}",
            source.height(),
            mip_height
        );

        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::CopyBitmapToTexture {
                source: source.pixels_rgba(),
                source_width: source.width(),
                source_height: source.height(),
                dest,
                layer,
                mip_level,
            })
        });
    }

    #[cfg_attr(not(feature = "jpegxr"), allow(unused))]
    pub(crate) fn copy_pixels_to_texture(
        self,
        source: Vec<u8>,
        dest: Rc<dyn Texture>,
        layer: u32,
        mip_level: u32,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::CopyBitmapToTexture {
                source: &source,
                source_width: (dest.width() >> mip_level).max(1),
                source_height: (dest.height() >> mip_level).max(1),
                dest,
                layer,
                mip_level,
            })
        });
    }

    pub(crate) fn set_texture_at(self, sampler: u32, texture: Option<Rc<dyn Texture>>, cube: bool) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetTextureAt {
                sampler,
                texture,
                cube,
            })
        });
    }

    pub(crate) fn set_color_mask(self, red: bool, green: bool, blue: bool, alpha: bool) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetColorMask {
                red,
                green,
                blue,
                alpha,
            })
        });
    }

    pub(crate) fn set_depth_test(self, depth_mask: bool, pass_compare_mode: Context3DCompareMode) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetDepthTest {
                depth_mask,
                pass_compare_mode,
            })
        });
    }

    pub(crate) fn create_cube_texture(
        self,
        size: u32,
        format: Context3DTextureFormat,
        optimize_for_render_to_texture: bool,
        streaming_levels: u32,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        check_texture_stub(activation, format);
        let texture = self.with_context_3d(|ctx| {
            ctx.create_cube_texture(
                size,
                format,
                optimize_for_render_to_texture,
                streaming_levels,
            )
        })?;

        let class = activation.avm2().classes().cubetexture;

        Ok(Value::Object(TextureObject::from_handle(
            activation, self, texture, format, true, class,
        )))
    }

    pub(crate) fn set_sampler_state_at(
        self,
        sampler: u32,
        wrap: ruffle_render::backend::Context3DWrapMode,
        filter: ruffle_render::backend::Context3DTextureFilter,
    ) {
        self.set_sampler_state_at_with_mip_filter(sampler, wrap, filter, Context3DMipFilter::None);
    }

    pub(crate) fn set_sampler_state_at_with_mip_filter(
        self,
        sampler: u32,
        wrap: ruffle_render::backend::Context3DWrapMode,
        filter: ruffle_render::backend::Context3DTextureFilter,
        mip_filter: Context3DMipFilter,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetSamplerStateAt {
                sampler,
                wrap,
                filter,
                mip_filter,
            })
        });
    }

    pub(crate) fn set_scissor_rectangle(self, rect: Option<Rectangle<Twips>>) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetScissorRectangle { rect })
        });
    }

    pub(crate) fn set_stencil_actions(
        self,
        triangle_face: Context3DTriangleFace,
        compare_mode: Context3DCompareMode,
        on_both_pass: Context3DStencilAction,
        on_depth_fail: Context3DStencilAction,
        on_depth_pass_stencil_fail: Context3DStencilAction,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetStencilActions {
                triangle_face,
                compare_mode,
                on_both_pass,
                on_depth_fail,
                on_depth_pass_stencil_fail,
            })
        });
    }

    pub(crate) fn set_stencil_reference_value(
        self,
        reference_value: u32,
        read_mask: u32,
        write_mask: u32,
    ) {
        self.with_context_3d(|ctx| {
            ctx.process_command(Context3DCommand::SetStencilReferenceValue {
                reference_value,
                read_mask,
                write_mask,
            })
        });
    }
}

#[derive(Clone, Collect)]
#[collect(no_drop)]
struct DeferredAvm1Call<'gc> {
    this: Avm1Object<'gc>,
    method: AvmString<'gc>,
    args: Vec<Avm1Value<'gc>>,
}

#[derive(Collect, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct Context3DData<'gc> {
    /// Base script object
    base: ScriptObjectData<'gc>,

    #[collect(require_static)]
    render_context: Cell<Option<Box<dyn Context3D>>>,

    stage3d: Stage3DObject<'gc>,

    avm1_object: Lock<Option<crate::avm1::Object<'gc>>>,

    enable_error_checking: Cell<bool>,

    disposed: Cell<bool>,

    deferred_avm1_calls: GcRefLock<'gc, Vec<DeferredAvm1Call<'gc>>>,
    avm1_blocked_bitmaps: GcRefLock<'gc, Vec<BitmapData<'gc>>>,
    avm1_process_scheduled: Cell<bool>,
    replaying_avm1_call: Cell<bool>,
}

impl<'gc> TObject<'gc> for Context3DObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}

impl std::fmt::Debug for Context3DObject<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Context3D")
    }
}

// This would ideally be placed closer to the actual usage, but
// we don't have stub support in 'render' crates
fn check_texture_stub(activation: &mut Activation<'_, '_>, format: Context3DTextureFormat) {
    match format {
        Context3DTextureFormat::BgrPacked => {
            avm2_stub_method!(
                activation,
                "flash.display3D.Context3D",
                "createTexture",
                "with BgrPacked"
            );
        }
        Context3DTextureFormat::Compressed => {
            avm2_stub_method!(
                activation,
                "flash.display3D.Context3D",
                "createTexture",
                "with Compressed"
            );
        }
        _ => {}
    }
}
