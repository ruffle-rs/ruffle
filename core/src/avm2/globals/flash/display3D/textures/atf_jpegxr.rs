use crate::avm2::activation::Activation;
use crate::avm2::bytearray::ByteArrayStorage;
use crate::avm2::error::{Error, make_error_3675, make_error_3679};
use crate::avm2::object::{Object, TextureObject};
use crate::avm2_stub_method;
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
    let raw_atf = &ByteArrayStorage::bytes(&bytes)[byte_array_offset..];

    let atf_texture = ATFTexture::from_bytes(raw_atf).expect("Failed to parse ATF texture");

    if atf_texture.width != texture.handle().width()
        || atf_texture.height != texture.handle().height()
    {
        return Err(make_error_3679(activation));
    }

    if is_cube != atf_texture.cubemap {
        return Err(make_error_3675(activation));
    }

    // Just use the first mip level for now. We ignore the builtin format - the JPEG-XR format
    // appears to override it
    let bitmap = match &atf_texture.face_mip_data[0][0] {
        ATFTextureData::JpegXR(bytes) => {
            check_size(bytes, atf_texture.width, atf_texture.height);
            jpegxr::decode_rgba8(bytes)
                .expect("Failed to decode JPEG-XR image")
                .data
        }
        ATFTextureData::CompressedAlpha {
            dxt1_alpha_compressed,
            jpegxr_alpha: orig_jpegxr_alpha,
            dxt5_rgb_compressed,
            jpegxr_bgr: orig_jpegxr_bgr,
        } => {
            let dxt1_alpha =
                decompress_lzma(dxt1_alpha_compressed).expect("Failed to decompress DXT1 alpha");
            let dxt5_rgb =
                decompress_lzma(dxt5_rgb_compressed).expect("Failed to decompress DXT5 RGB");

            // 'COMPRESSED_ALPHA' images are encoded in a very strange way. The LZMA-compressed DXT1/DXT5
            // sections just hold the DXT lookup table block. The associated values for each block
            // are stored in JPEG-XR images, which are optionally compressed
            check_size(
                orig_jpegxr_alpha,
                atf_texture.width / 4,
                atf_texture.height / 2,
            );
            assert!(
                jpegxr::is_gray8(orig_jpegxr_alpha).expect("Failed to parse JPEG-XR image"),
                "Unexpected JPEG-XR alpha format"
            );
            let jpegxr_alpha = jpegxr::decode_rgba8(orig_jpegxr_alpha)
                .expect("Failed to decode JPEG-XR image")
                .data;

            check_size(
                orig_jpegxr_bgr,
                atf_texture.width / 4,
                atf_texture.height / 2,
            );
            let jpegxr_bgr = jpegxr::decode_rgb565(orig_jpegxr_bgr)
                .expect("Failed to decode JPEG-XR image")
                .data;

            let alpha_tables = dxt1_alpha.as_chunks::<6>().0;
            let color_tables = dxt5_rgb.as_chunks::<4>().0;
            // Decoded as RGBA, but the image is grayscale, so all color channels are the same.
            let alphas = jpegxr_alpha.as_chunks::<4>().0;
            let colors = jpegxr_bgr.as_chunks::<2>().0;

            let num_blocks = alpha_tables.len();

            assert_eq!(num_blocks, color_tables.len(), "Bad DXT data");
            assert_eq!(num_blocks, alphas.len() / 2, "Bad JPEG-XR alpha data");
            assert_eq!(num_blocks, colors.len() / 2, "Bad JPEG-XR color data");

            // The two values of each block are split across the upper and lower halves of the images.
            // See https://github.com/adobe/dds2atf/blob/cbc479be2e77daa273306161af571f8255aec78d/pvr2atfcore.cpp#L884
            let (alphas_0, alphas_1) = alphas.split_at(num_blocks);
            let (colors_0, colors_1) = colors.split_at(num_blocks);

            let mut dxt5 = Vec::with_capacity(num_blocks * 16);

            for (i, alpha_table) in alpha_tables.iter().enumerate() {
                dxt5.extend([alphas_0[i][0], alphas_1[i][0]]);
                dxt5.extend(alpha_table);
                dxt5.extend(colors_0[i]);
                dxt5.extend(colors_1[i]);
                dxt5.extend(color_tables[i]);
            }

            dxt5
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
                avm2_stub_method!(
                    activation,
                    "flash.display3D.textures.Texture",
                    "uploadCompressedTextureFromByteArray",
                    "with empty DXT5 data in CompressedRawAlpha"
                );
            }
            dxt5.clone()
        }
        ATFTextureData::Unknown(_) => {
            return Err(format!("Unsupported ATF format: {:?}", atf_texture.format).into());
        }
    };

    texture
        .context3d()
        .copy_pixels_to_texture(bitmap, texture.handle(), 0);

    Ok(())
}

/// Asserts that a JPEG-XR image's header dimensions match the ones from the ATF
/// header. Called before decoding, so a bogus header can't make us decode a
/// huge image just to reject it afterwards.
fn check_size(data: &[u8], atf_width: u32, atf_height: u32) {
    let (width, height) = jpegxr::dimensions(data).expect("Failed to parse JPEG-XR image");
    assert_eq!(width, atf_width, "Mismatched JPEG-XR width");
    assert_eq!(height, atf_height, "Mismatched JPEG-XR height");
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
