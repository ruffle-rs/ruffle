use crate::avm2::Activation;
use crate::avm2::Error;
use crate::avm2::TObject as _;
use crate::avm2::Value;
use crate::avm2::error::{
    make_error_2008, make_error_3669, make_error_3670, make_error_3671, make_error_3681,
    make_error_3682, make_error_3692, make_error_3745, make_error_3762, make_error_3771,
    make_error_3772, make_error_3773, make_error_3780, make_error_3781,
};
use crate::avm2::function::FunctionArgs;
use crate::avm2::globals::slots::flash_geom_rectangle as rectangle_slots;
use crate::avm2::parameters::ParametersExt;
use crate::avm2_stub_method;
use ruffle_macros::istr;
use ruffle_render::backend::BufferUsage;
use ruffle_render::backend::{Context3DProfile, Context3DTextureFilter, Context3DTextureFormat};
use ruffle_render::bitmap::{PixelRegion, PixelSnapping};
use ruffle_render::commands::{CommandHandler, CommandList};
use ruffle_render::quality::StageQuality;
use ruffle_render::transform::Transform;
use swf::{Rectangle, Twips};

pub fn create_index_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // FIXME - get bufferUsage and pass it through
        let num_indices = args.get_u32(0);

        if num_indices == 0 {
            return Err(make_error_3671(activation));
        }

        return Ok(context.create_index_buffer(num_indices, activation));
    }
    Ok(Value::Undefined)
}

pub fn create_vertex_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // FIXME - get bufferUsage and pass it through
        let num_vertices = args.get_u32(0);
        let data_32_per_vertex = args.get_u32(1);

        if data_32_per_vertex > 64 {
            return Err(make_error_3670(activation));
        } else if data_32_per_vertex == 0 {
            return Err(make_error_3671(activation));
        }

        return Ok(context.create_vertex_buffer(
            num_vertices,
            data_32_per_vertex as u8,
            BufferUsage::DynamicDraw,
            activation,
        ));
    }
    Ok(Value::Undefined)
}

pub fn configure_back_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let width = args.get_u32(0);
        let height = args.get_u32(1);
        let anti_alias = args.get_u32(2);
        let enable_depth_and_stencil = args.get_bool(3);

        let old_swf = activation.context.root_swf.version() < 30;

        if old_swf && width == 0 && height == 0 && anti_alias == 0 && !enable_depth_and_stencil {
            return Ok(Value::Undefined);
        }

        if width < 32 || width > 16384 {
            return Err(if old_swf {
                make_error_3669(activation)
            } else {
                make_error_3780(activation)
            });
        }

        if height < 32 || height > 16384 {
            return Err(if old_swf {
                make_error_3669(activation)
            } else {
                make_error_3781(activation)
            });
        }

        let wants_best_resolution = args.get_bool(4);
        let wants_best_resolution_on_browser_zoom = args.get_bool(5);

        if wants_best_resolution {
            avm2_stub_method!(
                activation,
                "flash.display3D.Context3D",
                "configureBackBuffer",
                "wantsBestResolution"
            );
        }
        if wants_best_resolution_on_browser_zoom {
            avm2_stub_method!(
                activation,
                "flash.display3D.Context3D",
                "configureBackBuffer",
                "wantsBestResolutionOnBrowserZoom"
            );
        }

        context.configure_back_buffer(
            width,
            height,
            anti_alias,
            enable_depth_and_stencil,
            wants_best_resolution,
            wants_best_resolution_on_browser_zoom,
        );
    }
    Ok(Value::Undefined)
}

pub fn set_vertex_buffer_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let index = args.get_u32(0);
        let buffer = args.try_get_object(1);

        let buffer = if let Some(buffer) = buffer {
            // Note - we only check the format string if the buffer is non-null
            let format = args
                .get_string(activation, 3)
                .parse()
                .map_err(|_| make_error_2008(activation, "vertexStreamFormat"))?;

            Some((buffer.as_vertex_buffer().unwrap(), format))
        } else {
            None
        };

        let buffer_offset = args.get_u32(2);

        context.set_vertex_buffer_at(index, buffer, buffer_offset);
    }
    Ok(Value::Undefined)
}

pub fn create_program<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        return Ok(context.create_program(activation));
    }
    Ok(Value::Undefined)
}

pub fn set_program<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let program = args.try_get_object(0).map(|p| p.as_program_3d().unwrap());
        context.set_program(program);
    }
    Ok(Value::Undefined)
}

pub fn draw_triangles<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let index_buffer = args
            .get_object(activation, 0, "indexBuffer")?
            .as_index_buffer()
            .unwrap();

        let first_index = args.get_u32(1);
        let num_triangles = args.get_u32(2) as i32;

        context.draw_triangles(index_buffer, first_index, num_triangles);
    }
    Ok(Value::Undefined)
}

pub fn present<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        context.present();
    }
    Ok(Value::Undefined)
}

pub fn draw_to_bitmap_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let destination = args
            .get_object(activation, 0, "destination")?
            .as_bitmap_data()
            .unwrap();

        // Before the back buffer is configured, Flash silently does nothing.
        let Some(source_handle) = context.with_context_3d(|ctx| ctx.back_buffer_handle()) else {
            return Ok(Value::Undefined);
        };

        // Flash requires every buffer to be cleared each frame before drawing.
        // `present` resets that state, so reading the back buffer with no
        // intervening `clear` throws Error #3692, just like `drawTriangles`.
        if !context.with_context_3d(|ctx| ctx.buffers_cleared()) {
            return Err(make_error_3692(activation));
        }

        // Read the current back buffer (the content rendered since the last
        // `present`), matching Flash's `drawToBitmapData`. Blit it into the
        // destination BitmapData's GPU target, then mark it dirty so the pixels
        // are read back on next access.
        let (source_width, source_height) = context
            .with_context_3d(|ctx| ctx.back_buffer_size())
            .unwrap_or_default();

        let mut commands = CommandList::new();
        commands.render_bitmap(
            source_handle,
            Transform::default(),
            false,
            PixelSnapping::Never,
            PixelRegion::for_whole_size(source_width, source_height),
        );

        let handle = destination.bitmap_handle(activation.gc(), activation.context.renderer);

        let (destination, _) = destination.overwrite_cpu_pixels_from_gpu(activation.gc());
        let mut write = destination.borrow_mut(activation.gc());

        let dirty_region = PixelRegion::for_whole_size(write.width(), write.height());

        let image = activation.context.renderer.render_offscreen(
            handle,
            commands,
            StageQuality::High,
            dirty_region,
        );

        if let Some(sync_handle) = image {
            write.set_gpu_dirty(activation.gc(), sync_handle, dirty_region);
        } else {
            return Err("Render backend does not support Context3D.drawToBitmapData".into());
        }
    }
    Ok(Value::Undefined)
}

pub fn get_profile<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let profile = match context.with_context_3d(|context| context.profile()) {
            Context3DProfile::Baseline => istr!("baseline"),
            Context3DProfile::BaselineConstrained => istr!("baselineConstrained"),
            Context3DProfile::BaselineExtended => istr!("baselineExtended"),
            Context3DProfile::Standard => istr!("standard"),
            Context3DProfile::StandardConstrained => istr!("standardConstrained"),
            Context3DProfile::StandardExtended => istr!("standardExtended"),
        };

        return Ok(profile.into());
    }
    Ok(Value::Undefined)
}

pub fn set_culling<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let culling = args
            .get_string_non_null(activation, 0, "triangleFaceToCull")?
            .parse()
            .map_err(|_| make_error_2008(activation, "triangleFaceToCull"))?;

        context.set_culling(culling);
    }
    Ok(Value::Undefined)
}

pub fn set_program_constants_from_matrix<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let program_type = args
            .get_string_non_null(activation, 0, "programType")?
            .parse()
            .map_err(|_| make_error_2008(activation, "programType"))?;

        let first_register = args.get_u32(1);

        let mut matrix = args
            .get_object(activation, 2, "matrix")?
            .as_matrix3d_object()
            .unwrap()
            .matrix();

        let user_transposed_matrix = args.get_bool(3);

        // Hack - we store in column-major form, but we need it in row-major form
        // So, do the *opposite* of what the user pasess in`
        // or that's what I thought, but doing this seems to work???
        //
        // It seems like the documentation is wrong - we really copy to the registers
        // in column-major order.
        // See https://github.com/openfl/openfl/blob/971a4c9e43b5472fd84d73920a2b7c1b3d8d9257/src/openfl/display3D/Context3D.hx#L1532-L1550
        if user_transposed_matrix {
            matrix.transpose_in_place();
        }

        let matrix_raw_data = matrix
            .raw_data
            .iter()
            .map(|&val| val.to_le_bytes())
            .collect::<Vec<[u8; 4]>>();

        context.set_program_constants(program_type, first_register, &matrix_raw_data);
    }
    Ok(Value::Undefined)
}

pub fn set_program_constants_from_vector<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let program_type = args
            .get_string_non_null(activation, 0, "programType")?
            .parse()
            .map_err(|_| make_error_2008(activation, "programType"))?;

        let first_register = args.get_u32(1);

        let vector = args.get_object(activation, 2, "vector")?;
        let vector = vector.as_vector_storage().unwrap();

        let num_registers = args.get_i32(3);

        let to_take = if num_registers != -1 {
            let required = num_registers as usize * 4;

            if vector.length() < required {
                return Err(make_error_3669(activation));
            }

            required
        } else {
            vector.length()
        };

        let raw_data = vector
            .iter()
            .map(|val| (val.as_f64() as f32).to_le_bytes())
            .take(to_take)
            .collect::<Vec<[u8; 4]>>();

        context.set_program_constants(program_type, first_register, &raw_data);
    }
    Ok(Value::Undefined)
}

pub fn set_program_constants_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let program_type = args
            .get_string_non_null(activation, 0, "programType")?
            .parse()
            .map_err(|_| make_error_2008(activation, "programType"))?;

        let first_register = args.get_u32(1);
        let num_registers = args.get_i32(2);

        let data = args.get_object(activation, 3, "data")?;
        let data = data.as_bytearray().expect("Parameter must be a ByteArray");

        let byte_offset = args.get_u32(4) as usize;

        // Negative numRegisters is invalid for ByteArray (unlike Vector which treats -1 as "use all")
        let num_registers =
            usize::try_from(num_registers).map_err(|_| make_error_3669(activation))?;

        // Stage3D reads raw little-endian floats from the ByteArray regardless
        // of its `endian` setting. See `stage3d_program_constants_bytearray_le`
        // and `stage3d_program_constants_bytearray_be` for test coverage.
        let bytes = data
            .bytes()
            .get(byte_offset..)
            .ok_or_else(|| make_error_3669(activation))?;

        let (chunks, _) = bytes.as_chunks::<4>();

        let num_floats = num_registers * 4;
        let raw_data = chunks
            .get(..num_floats)
            .ok_or_else(|| make_error_3669(activation))?;

        context.set_program_constants(program_type, first_register, raw_data);
    }

    Ok(Value::Undefined)
}

pub fn clear<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let red = args.get_f64(0);
        let green = args.get_f64(1);
        let blue = args.get_f64(2);
        let alpha = args.get_f64(3);
        let depth = args.get_f64(4);
        let stencil = args.get_u32(5);
        let mask = args.get_u32(6);

        context.set_clear(red, green, blue, alpha, depth, stencil, mask);
    }
    Ok(Value::Undefined)
}

pub fn create_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let width = args.get_i32(0);
        let height = args.get_i32(1);
        let format = args
            .get_string_non_null(activation, 2, "textureFormat")?
            .parse()
            .map_err(|_| make_error_2008(activation, "textureFormat"))?;
        let optimize_for_render_to_texture = args.get_bool(3);
        let streaming_levels = args.get_i32(4) as u32;

        let (width, height) = check_texture_size(activation, format, width, height)?;

        let class = activation.avm2().classes().texture;

        return context.create_texture(
            width,
            height,
            format,
            optimize_for_render_to_texture,
            streaming_levels,
            class,
            activation,
        );
    }
    Ok(Value::Undefined)
}

pub fn create_rectangle_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let width = args.get_i32(0);
        let height = args.get_i32(1);
        let format = args
            .get_string_non_null(activation, 2, "textureFormat")?
            .parse()
            .map_err(|_| make_error_2008(activation, "textureFormat"))?;
        let optimize_for_render_to_texture = args.get_bool(3);

        let (width, height) = check_rectangle_texture_size(activation, format, width, height)?;

        let class = activation.avm2().classes().rectangletexture;

        return context.create_texture(
            width,
            height,
            format,
            optimize_for_render_to_texture,
            0,
            class,
            activation,
        );
    }
    Ok(Value::Undefined)
}

pub fn create_cube_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let size = args.get_i32(0);
        let format = args
            .get_string_non_null(activation, 1, "textureFormat")?
            .parse()
            .map_err(|_| make_error_2008(activation, "textureFormat"))?;
        let optimize_for_render_to_texture = args.get_bool(2);
        let streaming_levels = args.get_i32(3) as u32;

        let (size, _) = check_texture_size(activation, format, size, size)?;

        return context.create_cube_texture(
            size,
            format,
            optimize_for_render_to_texture,
            streaming_levels,
            activation,
        );
    }
    Ok(Value::Undefined)
}

fn check_texture_size<'gc>(
    activation: &mut Activation<'_, 'gc>,
    format: Context3DTextureFormat,
    width: i32,
    height: i32,
) -> Result<(u32, u32), Error<'gc>> {
    let (width, height) = positive_texture_size(activation, width, height)?;

    if !width.is_power_of_two() || !height.is_power_of_two() {
        return Err(make_error_3682(activation));
    }

    if format.is_compressed() && (width < 4 || height < 4) {
        return Err(make_error_3745(activation));
    }

    Ok((width, height))
}

fn check_rectangle_texture_size<'gc>(
    activation: &mut Activation<'_, 'gc>,
    format: Context3DTextureFormat,
    width: i32,
    height: i32,
) -> Result<(u32, u32), Error<'gc>> {
    let (width, height) = positive_texture_size(activation, width, height)?;

    if format.is_compressed() {
        return Err(make_error_3762(activation));
    }

    Ok((width, height))
}

fn positive_texture_size<'gc>(
    activation: &mut Activation<'_, 'gc>,
    width: i32,
    height: i32,
) -> Result<(u32, u32), Error<'gc>> {
    let (Ok(width @ 1..), Ok(height @ 1..)) = (u32::try_from(width), u32::try_from(height)) else {
        return Err(make_error_3681(activation));
    };

    Ok((width, height))
}

pub fn set_texture_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let sampler = args.get_i32(0) as u32;
        let mut cube = false;
        let texture_object = args.try_get_object(1);
        let texture = if let Some(texture_object) = texture_object {
            cube = texture_object.is_of_type(
                activation
                    .avm2()
                    .classes()
                    .cubetexture
                    .inner_class_definition(),
            );

            Some(texture_object.as_texture().unwrap().handle())
        } else {
            None
        };

        context.set_texture_at(sampler, texture, cube);
    }
    Ok(Value::Undefined)
}

pub fn set_color_mask<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let red = args.get_bool(0);
        let green = args.get_bool(1);
        let blue = args.get_bool(2);
        let alpha = args.get_bool(3);

        context.set_color_mask(red, green, blue, alpha);
    }
    Ok(Value::Undefined)
}

pub fn set_depth_test<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let depth_mask = args.get_bool(0);
        let pass_compare_mode = args
            .get_string_non_null(activation, 1, "passCompareMode")?
            .parse()
            .map_err(|_| make_error_2008(activation, "passCompareMode"))?;

        context.set_depth_test(depth_mask, pass_compare_mode);
    }
    Ok(Value::Undefined)
}

pub fn set_blend_factors<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let source_factor = args
            .get_string_non_null(activation, 0, "sourceFactor")?
            .parse()
            .map_err(|_| make_error_2008(activation, "sourceFactor"))?;

        let destination_factor = args
            .get_string_non_null(activation, 1, "destinationFactor")?
            .parse()
            .map_err(|_| make_error_2008(activation, "destinationFactor"))?;

        context.set_blend_factors(source_factor, destination_factor);
    }
    Ok(Value::Undefined)
}

pub fn set_render_to_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let context = this.as_context_3d().unwrap();
    let texture = args
        .get_object(activation, 0, "texture")?
        .as_texture()
        .unwrap();
    let enable_depth_and_stencil = args.get_bool(1);
    let anti_alias = args.get_u32(2);
    let surface_selector = args.get_u32(3);
    let color_output_index = args.get_u32(4);

    if texture.instance_class() == activation.avm2().class_defs().cubetexture {
        if surface_selector > 5 {
            return Err(make_error_3772(activation));
        }
    } else if texture.instance_class() == activation.avm2().class_defs().rectangletexture {
        if surface_selector != 0 {
            return Err(make_error_3773(activation));
        }
    } else {
        // normal Texture or video texture (but the latter should probably not be supported here anyway)
        if surface_selector != 0 {
            return Err(make_error_3771(activation));
        }
    }

    if anti_alias != 0 {
        avm2_stub_method!(
            activation,
            "flash.display3D.Context3D",
            "setRenderToTexture",
            "antiAlias != 0"
        );
    }

    if color_output_index != 0 {
        avm2_stub_method!(
            activation,
            "flash.display3D.Context3D",
            "setRenderToTexture",
            "colorOutputIndex != 0"
        );
    }

    context.set_render_to_texture(
        texture.handle(),
        enable_depth_and_stencil,
        anti_alias,
        surface_selector,
    );
    Ok(Value::Undefined)
}

pub fn set_stencil_actions<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let triangle_face = args
            .get_string_non_null(activation, 0, "triangleFace")?
            .parse()
            .map_err(|_| make_error_2008(activation, "triangleFace"))?;

        let compare_mode = args
            .get_string_non_null(activation, 1, "compareMode")?
            .parse()
            .map_err(|_| make_error_2008(activation, "compareMode"))?;

        let on_both_pass = args
            .get_string_non_null(activation, 2, "actionOnBothPass")?
            .parse()
            .map_err(|_| make_error_2008(activation, "actionOnBothPass"))?;

        let on_depth_fail = args
            .get_string_non_null(activation, 3, "actionOnDepthFail")?
            .parse()
            .map_err(|_| make_error_2008(activation, "actionOnDepthFail"))?;

        let on_depth_pass_stencil_fail = args
            .get_string_non_null(activation, 4, "actionOnDepthPassStencilFail")?
            .parse()
            .map_err(|_| make_error_2008(activation, "actionOnDepthPassStencilFail"))?;

        context.set_stencil_actions(
            triangle_face,
            compare_mode,
            on_both_pass,
            on_depth_fail,
            on_depth_pass_stencil_fail,
        );
    }

    Ok(Value::Undefined)
}

pub fn set_render_to_back_buffer<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let context = this.as_context_3d().unwrap();
    context.set_render_to_back_buffer();
    Ok(Value::Undefined)
}

// TODO: Add visual tests for setStencilReferenceValue edge cases
// (e.g. values > 255 for reference/masks on an 8-bit stencil buffer).
pub fn set_stencil_reference_value<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        let reference_value = args.get_u32(0);
        let read_mask = args.get_u32(1);
        let write_mask = args.get_u32(2);

        context.set_stencil_reference_value(reference_value, read_mask, write_mask);
    }

    Ok(Value::Undefined)
}

pub fn set_sampler_state_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(context) = this.as_context_3d() {
        // This is a native method, so all of the arguments have been checked and coerced for us
        let sampler = args.get_i32(0) as u32;

        let wrap = args
            .get_string_non_null(activation, 1, "wrap")?
            .parse()
            .map_err(|_| make_error_2008(activation, "wrap"))?;

        let filter = args
            .get_string_non_null(activation, 2, "filter")?
            .parse()
            .map_err(|_| make_error_2008(activation, "filter"))?;

        let mip_filter = args.get_string_non_null(activation, 3, "mipfilter")?;

        if matches!(
            filter,
            Context3DTextureFilter::Anisotropic2X
                | Context3DTextureFilter::Anisotropic4X
                | Context3DTextureFilter::Anisotropic8X
                | Context3DTextureFilter::Anisotropic16X
        ) {
            avm2_stub_method!(
                activation,
                "flash.display3D.Context3D",
                "setSamplerStateAt",
                "filter == 'anisotropic'"
            );
        }

        if &*mip_filter != b"mipnone" {
            avm2_stub_method!(
                activation,
                "flash.display3D.Context3D",
                "setSamplerStateAt",
                "mipFilter != 'none'"
            );
        }

        context.set_sampler_state_at(sampler, wrap, filter);
    }
    Ok(Value::Undefined)
}

pub fn set_scissor_rectangle<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let context3d = this.as_context_3d().unwrap();
    let rectangle = args.try_get_object(0);
    let rectangle = if let Some(rectangle) = rectangle {
        let x = rectangle.get_slot(rectangle_slots::X).as_f64();
        let y = rectangle.get_slot(rectangle_slots::Y).as_f64();
        let width = rectangle.get_slot(rectangle_slots::WIDTH).as_f64();
        let height = rectangle.get_slot(rectangle_slots::HEIGHT).as_f64();

        Some(Rectangle {
            x_min: Twips::from_pixels(x),
            y_min: Twips::from_pixels(y),
            x_max: Twips::from_pixels(x + width),
            y_max: Twips::from_pixels(y + height),
        })
    } else {
        None
    };

    context3d.set_scissor_rectangle(rectangle);
    Ok(Value::Undefined)
}

pub fn dispose<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    avm2_stub_method!(activation, "flash.display3D.Context3D", "dispose");
    this.as_context_3d()
        .unwrap()
        .stage3d()
        .clear_context3d(activation.gc());
    Ok(Value::Undefined)
}
