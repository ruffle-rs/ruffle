use ruffle_render::backend::Context3DTextureFormat;

use crate::avm2::Activation;
use crate::avm2::Error;
use crate::avm2::Value;
use crate::avm2::error::make_error_3694;
use crate::avm2::function::FunctionArgs;
use crate::avm2::globals::flash::display3D::textures::atf_jpegxr::do_compressed_upload;
use crate::avm2::parameters::ParametersExt;
use crate::avm2_stub_method;

use super::texture::do_copy;

pub fn upload_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    // This should work, but it's currently untested
    avm2_stub_method!(
        activation,
        "flash.display3D.textures.CubeTexture",
        "uploadFromByteArray"
    );
    let texture = this.as_texture().unwrap();
    let data = args.get_object(activation, 0, "data")?;
    let byte_array_offset = args.get_u32(1);
    let side = args.get_u32(2);
    let mip_level = args.get_u32(3);

    do_copy(
        activation,
        data,
        texture,
        byte_array_offset,
        side,
        mip_level,
    )?;
    Ok(Value::Undefined)
}

pub fn upload_compressed_texture_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    // This should work, but it's currently untested
    avm2_stub_method!(
        activation,
        "flash.display3D.textures.CubeTexture",
        "uploadCompressedTextureFromByteArray"
    );

    let texture = this.as_texture().unwrap();
    let data = args.get_object(activation, 0, "data")?;
    let byte_array_offset = args.get_u32(1) as usize;
    let async_ = args.get_bool(2);
    if async_ {
        avm2_stub_method!(
            activation,
            "flash.display3D.textures.CubeTexture",
            "uploadCompressedTextureFromByteArray",
            "with async"
        );
    }

    if !matches!(texture.original_format(), Context3DTextureFormat::Bgra) {
        avm2_stub_method!(
            activation,
            "flash.display3D.textures.CubeTexture",
            "uploadCompressedTextureFromByteArray",
            "with unsupported format"
        );
        return Ok(Value::Undefined);
    }

    do_compressed_upload(activation, texture, data, byte_array_offset, true)?;
    Ok(Value::Undefined)
}

pub fn upload_from_bitmap_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(texture) = this.as_texture() {
        let source_obj = args.get_object(activation, 0, "source")?;

        if let Some(source) = source_obj.as_bitmap_data() {
            let side = args.get_u32(1);
            let mip_level = args.get_u32(2);
            if mip_level == 0 {
                let Some(handle) = texture.handle() else {
                    return Err(make_error_3694(activation));
                };
                texture.context3d().copy_bitmapdata_to_texture(
                    &source.sync(activation.context.renderer).borrow(),
                    handle,
                    // FIXME - is this right?
                    side,
                );
            } else {
                avm2_stub_method!(
                    activation,
                    "flash.display3D.textures.CubeTexture",
                    "uploadFromBitmapData",
                    "with miplevel != 0"
                );
            }
        } else {
            unreachable!("Argument is BitmapData-typed");
        }
    }
    Ok(Value::Undefined)
}
