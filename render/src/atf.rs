use std::error::Error;
use std::io::Read;

use byteorder::{BigEndian, ReadBytesExt};
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;

pub struct ATFTexture<'a> {
    pub width: u32,
    pub height: u32,
    pub cubemap: bool,
    pub format: ATFFormat,
    pub mip_count: u8,
    // A nested array of `[0..num_faces][0..mip_count]`, where each
    // entry is the texture data for that mip level and face.
    pub face_mip_data: Vec<Vec<ATFTextureData<'a>>>,
}

#[derive(Clone)]
pub enum ATFTextureData<'a> {
    Unknown(Vec<u8>),
    JpegXR(&'a [u8]),
    CompressedAlpha {
        jpegxr_alpha: &'a [u8],
        dxt1_alpha_compressed: &'a [u8],
        jpegxr_bgr: &'a [u8],
        dxt5_rgb_compressed: &'a [u8],
    },
    CompressedRawAlpha {
        dxt5: &'a [u8],
        pvrtc: &'a [u8],
        etc1: &'a [u8],
        etc2: &'a [u8],
    },
}

#[derive(FromPrimitive, Debug)]
pub enum ATFFormat {
    RGB888 = 0,
    RGBA8888 = 1,
    Compressed = 2,
    RawCompressed = 3,
    CompressedAlpha = 4,
    RawCompressedAlpha = 5,
    CompressedLossy = 0xc,
    CompressedLossyAlpha = 0xd,
}

impl<'a> ATFTexture<'a> {
    pub fn from_bytes(mut bytes: &'a [u8]) -> Result<Self, Box<dyn Error>> {
        // Based on https://github.com/openfl/openfl/blob/develop/src/openfl/display3D/_internal/ATFReader.hx
        let bytes = &mut bytes;

        let mut string_bytes = [0; 3];
        bytes.read_exact(&mut string_bytes)?;

        if &string_bytes != b"ATF" {
            return Err(format!("Invalid ATF signature {string_bytes:?}").into());
        }

        let version;
        let _length;
        let mut actual_mip_count = None;

        if bytes[3] == 0xFF {
            actual_mip_count = Some(bytes[2] >> 1);
            if actual_mip_count == Some(0) {
                actual_mip_count = None;
            }
            version = bytes[4];
            *bytes = &bytes[5..];
            _length = bytes.read_u32::<byteorder::LittleEndian>()?;
        } else {
            version = 0;
            _length = read_uint24(bytes)?;
        }

        let tdata = bytes.read_u8()?;
        let cubemap = (tdata >> 7) != 0;

        let format = ATFFormat::from_u8(tdata & 0x7f).ok_or_else(|| {
            format!(
                "Invalid ATF format {format} (version {version})",
                format = tdata & 0x7f,
                version = version
            )
        })?;
        let width = 1 << bytes.read_u8()?;
        let height = 1 << bytes.read_u8()?;

        let mip_count = bytes.read_u8()?;
        let mip_count = actual_mip_count.unwrap_or(mip_count);
        let num_faces = if cubemap { 6 } else { 1 };

        let mut face_mip_data = vec![vec![]; num_faces];

        #[expect(clippy::needless_range_loop)]
        for face in 0..num_faces {
            for _ in 0..mip_count {
                match format {
                    ATFFormat::RGB888 | ATFFormat::RGBA8888 => {
                        let data = read_record(bytes, version)?;
                        face_mip_data[face].push(ATFTextureData::JpegXR(data));
                    }
                    ATFFormat::CompressedAlpha => {
                        let dxt1_alpha_compressed = read_record(bytes, version)?;
                        let jpegxr_alpha = read_record(bytes, version)?;
                        let dxt5_rgb_compressed = read_record(bytes, version)?;
                        let jpegxr_bgr = read_record(bytes, version)?;

                        for _ in 0..12 {
                            read_record(bytes, version)?;
                        }

                        face_mip_data[face].push(ATFTextureData::CompressedAlpha {
                            jpegxr_alpha,
                            dxt1_alpha_compressed,
                            jpegxr_bgr,
                            dxt5_rgb_compressed,
                        });
                    }
                    ATFFormat::RawCompressedAlpha => {
                        let dxt5 = read_record(bytes, version)?;
                        let pvrtc = read_record(bytes, version)?;
                        let etc1 = read_record(bytes, version)?;
                        let etc2 = read_record(bytes, version)?;

                        face_mip_data[face].push(ATFTextureData::CompressedRawAlpha {
                            dxt5,
                            pvrtc,
                            etc1,
                            etc2,
                        });
                    }
                    _ => {
                        // All of the formats consist of a number of (u32_length, data[u32_length]) records.
                        // For now, we just combine them into a single buffer to allow parsing to succeed.
                        let num_records = match format {
                            ATFFormat::RawCompressed | ATFFormat::RawCompressedAlpha => 4,
                            ATFFormat::Compressed => 11,
                            ATFFormat::CompressedLossy => 12,
                            ATFFormat::CompressedLossyAlpha => 17,
                            ATFFormat::RGB888
                            | ATFFormat::RGBA8888
                            | ATFFormat::CompressedAlpha => unreachable!(),
                        };

                        let mut all_data = vec![];
                        for _ in 0..num_records {
                            let record = read_record(bytes, version)?;

                            all_data.extend(record);
                        }
                        face_mip_data[face].push(ATFTextureData::Unknown(all_data));
                    }
                }
            }
        }
        Ok(ATFTexture {
            width,
            height,
            cubemap,
            format,
            mip_count,
            face_mip_data,
        })
    }
}

/// Reads the next length-prefixed record.
fn read_record<'a>(bytes: &mut &'a [u8], version: u8) -> Result<&'a [u8], Box<dyn Error>> {
    let len = if version == 0 {
        read_uint24(bytes)?
    } else {
        bytes.read_u32::<BigEndian>()?
    };

    let Some((record, rest)) = bytes.split_at_checked(len as usize) else {
        return Err("ATF record is longer than the rest of the data".into());
    };
    *bytes = rest;

    Ok(record)
}

fn read_uint24<R: Read>(data: &mut R) -> Result<u32, Box<dyn Error>> {
    let ch1 = data.read_u8()? as u32;
    let ch2 = data.read_u8()? as u32;
    let ch3 = data.read_u8()? as u32;
    Ok(ch3 | (ch2 << 8) | (ch1 << 16))
}
