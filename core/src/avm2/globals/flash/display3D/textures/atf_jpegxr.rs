use crate::avm2::activation::Activation;
use crate::avm2::bytearray::ByteArrayStorage;
use crate::avm2::error::{Error, make_error_3675, make_error_3679};
use crate::avm2::object::{Object, TextureObject};
use lzma_rs::decompress::{Options, UnpackedSize};
use lzma_rs::error::Error as LzmaError;
use ruffle_render::atf::ATFTexture;
use ruffle_render::atf::ATFTextureData;
use ruffle_render::jpegxr;

pub fn do_compressed_upload<'gc>(
    activation: &mut Activation<'_, 'gc>,
    texture: TextureObject<'gc>,
    data: Object<'gc>,
    byte_array_offset: usize,
    is_cube: bool,
) -> Result<(), Error<'gc>> {
    let bytes = data.as_bytearray().unwrap();
    let raw_atf = ByteArrayStorage::bytes(&bytes)
        .get(byte_array_offset..)
        .ok_or_else(|| String::from("Invalid ATF byte array offset"))?;

    let atf_texture = ATFTexture::from_bytes(raw_atf)
        .map_err(|error| format!("Failed to parse ATF texture: {error:?}"))?;

    if atf_texture.width != texture.handle().width()
        || atf_texture.height != texture.handle().height()
    {
        return Err(make_error_3679(activation));
    }

    if is_cube != atf_texture.cubemap {
        return Err(make_error_3675(activation));
    }

    let face_count = if is_cube { 6 } else { 1 };
    if atf_texture.face_mip_data.len() != face_count {
        return Err("ATF texture face count does not match texture type".into());
    }
    let mip_level_count = atf_texture.face_mip_data[0].len();
    let max_mip_level_count = u32::BITS
        - texture
            .handle()
            .width()
            .max(texture.handle().height())
            .leading_zeros();
    if mip_level_count == 0
        || mip_level_count > max_mip_level_count as usize
        || atf_texture
            .face_mip_data
            .iter()
            .any(|face| face.len() != mip_level_count)
    {
        return Err("ATF texture has an invalid mip level count".into());
    }

    for (layer, face_mip_data) in atf_texture.face_mip_data.iter().enumerate() {
        for (mip_level, mip) in face_mip_data.iter().enumerate() {
            let mip_width = (atf_texture.width >> mip_level).max(1);
            let mip_height = (atf_texture.height >> mip_level).max(1);
            let bitmap = decode_atf_mip(&atf_texture, mip, mip_width, mip_height)?;
            texture.context3d().copy_pixels_to_texture(
                bitmap,
                texture.handle(),
                layer as u32,
                mip_level as u32,
            );
        }
    }

    Ok(())
}

fn decode_atf_mip<'gc>(
    atf_texture: &ATFTexture,
    mip: &ATFTextureData,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, Error<'gc>> {
    // Ignore the built-in format - JPEG-XR data appears to override it.
    let bitmap = match mip {
        ATFTextureData::JpegXR(bytes) => {
            check_size(bytes, width, height)?;
            jpegxr::decode_rgba8(bytes)
                .map_err(|error| format!("Failed to decode JPEG-XR image: {error:?}"))?
                .data
        }
        ATFTextureData::CompressedAlpha {
            dxt1_alpha_compressed,
            jpegxr_alpha: orig_jpegxr_alpha,
            dxt5_rgb_compressed,
            jpegxr_bgr: orig_jpegxr_bgr,
        } => {
            let dxt1_alpha = decompress_lzma(dxt1_alpha_compressed)
                .map_err(|error| format!("Failed to decompress DXT1 alpha: {error}"))?;
            let dxt5_rgb = decompress_lzma(dxt5_rgb_compressed)
                .map_err(|error| format!("Failed to decompress DXT5 RGB: {error}"))?;

            // 'COMPRESSED_ALPHA' images are encoded in a very strange way. The LZMA-compressed DXT1/DXT5
            // sections just hold the DXT lookup table block. The associated values for each block
            // are stored in JPEG-XR images, which are optionally compressed
            // DXT blocks cover 4x4 pixels, so tiny mips still need at least one
            // block in each dimension. The two values per block are stored in
            // the top and bottom halves of the JPEG-XR image.
            let blocks_wide = width.div_ceil(4);
            let blocks_high = height.div_ceil(4);
            check_size(orig_jpegxr_alpha, blocks_wide, blocks_high * 2)?;
            if !jpegxr::is_gray8(orig_jpegxr_alpha)
                .map_err(|error| format!("Failed to parse JPEG-XR alpha image: {error:?}"))?
            {
                return Err("Unexpected JPEG-XR alpha format".into());
            }
            let jpegxr_alpha = jpegxr::decode_rgba8(orig_jpegxr_alpha)
                .map_err(|error| format!("Failed to decode JPEG-XR alpha image: {error:?}"))?
                .data;

            check_size(orig_jpegxr_bgr, blocks_wide, blocks_high * 2)?;
            let jpegxr_bgr = jpegxr::decode_rgb565(orig_jpegxr_bgr)
                .map_err(|error| format!("Failed to decode JPEG-XR BGR image: {error:?}"))?
                .data;

            let mut reconstructed_dxt = vec![];

            if dxt1_alpha.len() % 6 != 0
                || dxt5_rgb.len() % 4 != 0
                || jpegxr_alpha.len() % 8 != 0
                || jpegxr_bgr.len() % 4 != 0
            {
                return Err("Invalid compressed alpha ATF data length".into());
            }
            if dxt1_alpha.len() / 6 != dxt5_rgb.len() / 4
                || dxt1_alpha.len() / 6 != jpegxr_alpha.len() / 8
                || jpegxr_alpha.len() / 8 != jpegxr_bgr.len() / 4
            {
                return Err("Compressed alpha ATF data lengths do not match".into());
            }

            let second_half = (blocks_wide * blocks_high) as usize;

            // The two values for each pixels are split across the upper and lower halves of the image.
            // See https://github.com/adobe/dds2atf/blob/cbc479be2e77daa273306161af571f8255aec78d/pvr2atfcore.cpp#L884
            for i in 0..(dxt1_alpha.len() / 6) {
                let alpha_lookup_table = &dxt1_alpha[i * 6..(i + 1) * 6];
                let jpegxr_alpha_first = &jpegxr_alpha[i * 4..(i + 1) * 4];
                // Each pixel is 4 bytes (RGBA), so multiply the pixel index by 4
                let jpegxr_alpha_second =
                    &jpegxr_alpha[((second_half + i) * 4)..((second_half + i + 1) * 4)];

                let rgb_lookup_table = &dxt5_rgb[i * 4..(i + 1) * 4];
                let jpegxr_bgr_first = &jpegxr_bgr[(i * 2)..((i + 1) * 2)];
                // Each pixel is 2 bytes, so multiply second_half by 2 to get the correct
                // start of the second half of the image
                let jpegxr_bgr_second =
                    &jpegxr_bgr[(second_half * 2 + (i * 2))..(second_half * 2 + ((i + 1) * 2))];

                // We decoded as grayscale, so just use the red values (all of the rgb values
                // should be the same)
                reconstructed_dxt.push(jpegxr_alpha_first[0]);
                reconstructed_dxt.push(jpegxr_alpha_second[0]);
                // Copy the corresponding lookup table
                reconstructed_dxt.extend(alpha_lookup_table);

                // Copy the two 16-bit values
                reconstructed_dxt.extend(jpegxr_bgr_first);
                reconstructed_dxt.extend(jpegxr_bgr_second);

                // Copy the lookup table
                reconstructed_dxt.extend(rgb_lookup_table);
            }

            reconstructed_dxt
        }
        ATFTextureData::CompressedRawAlpha {
            dxt5,
            pvrtc: _,
            etc1: _,
            etc2: _,
        } => {
            // DXT5 seems to be the most widely supported, so let's use that for now.
            // TODO - fallback to other formats if DXT5 data isn't present
            // (or if we're on Android/iOS).
            if dxt5.is_empty() {
                return Err("ATF texture contains no DXT5 data".into());
            }
            dxt5.clone()
        }
        ATFTextureData::Unknown(_) => {
            return Err(format!("Unsupported ATF format: {:?}", atf_texture.format).into());
        }
    };

    Ok(bitmap)
}

/// Validates JPEG-XR dimensions before decoding to reject mismatched images early.
fn check_size<'gc>(data: &[u8], atf_width: u32, atf_height: u32) -> Result<(), Error<'gc>> {
    let (width, height) = jpegxr::dimensions(data)
        .map_err(|error| format!("Failed to parse JPEG-XR image dimensions: {error:?}"))?;
    if width != atf_width || height != atf_height {
        return Err("JPEG-XR dimensions do not match ATF header".into());
    }
    Ok(())
}
/// Decompresses LZMA data from an ATF file, whose header doesn't store the
/// uncompressed size (see <https://github.com/adobe/dds2atf/issues/5>).
fn decompress_lzma(mut data: &[u8]) -> Result<Vec<u8>, LzmaError> {
    let options = Options {
        unpacked_size: UnpackedSize::UseProvided(None),
        ..Default::default()
    };

    let mut output = Vec::with_capacity(data.len());
    lzma_rs::lzma_decompress_with_options(&mut data, &mut output, &options)?;

    Ok(output)
}
