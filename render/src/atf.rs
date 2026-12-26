use std::io::{Error as IoError, ErrorKind, Read};

use byteorder::{BigEndian, ReadBytesExt};
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;

pub struct ATFTexture {
    pub width: u32,
    pub height: u32,
    pub cubemap: bool,
    pub format: ATFFormat,
    pub mip_count: u8,
    // A nested array of `[0..num_faces][0..mip_count]`, where each
    // entry is the texture data for that mip level and face.
    pub face_mip_data: Vec<Vec<ATFTextureData>>,
}

#[derive(Clone)]
pub enum ATFTextureData {
    Unknown(Vec<u8>),
    JpegXR(Vec<u8>),
    CompressedAlpha {
        jpegxr_alpha: Vec<u8>,
        dxt1_alpha_compressed: Vec<u8>,
        jpegxr_bgr: Vec<u8>,
        dxt5_rgb_compressed: Vec<u8>,
    },
    CompressedRawAlpha {
        dxt5: Vec<u8>,
        pvrtc: Vec<u8>,
        etc1: Vec<u8>,
        etc2: Vec<u8>,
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

impl ATFTexture {
    pub fn from_bytes(mut bytes: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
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

        if bytes.get(3) == Some(&0xFF) {
            let header = *bytes;
            actual_mip_count = Some(header[2] >> 1);
            if actual_mip_count == Some(0) {
                actual_mip_count = None;
            }
            version = *header
                .get(4)
                .ok_or_else(|| IoError::from(ErrorKind::UnexpectedEof))?;
            *bytes = &header[5..];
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
        let width_exponent = bytes.read_u8()? as u32;
        let height_exponent = bytes.read_u8()? as u32;
        let width = 1u32
            .checked_shl(width_exponent)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "Invalid ATF width"))?;
        let height = 1u32
            .checked_shl(height_exponent)
            .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "Invalid ATF height"))?;

        let mip_count = bytes.read_u8()?;
        let mip_count = actual_mip_count.unwrap_or(mip_count);
        let num_faces = if cubemap { 6 } else { 1 };

        let mut face_mip_data = vec![vec![]; num_faces];

        #[expect(clippy::needless_range_loop)]
        for face in 0..num_faces {
            for _ in 0..mip_count {
                let read_len = |bytes: &mut &[u8]| -> Result<u32, Box<dyn std::error::Error>> {
                    if version == 0 {
                        Ok(read_uint24(bytes)?)
                    } else {
                        Ok(bytes.read_u32::<BigEndian>()?)
                    }
                };

                match format {
                    ATFFormat::RGB888 | ATFFormat::RGBA8888 => {
                        let len = read_len(bytes)?;
                        let data = take_bytes(bytes, len)?;
                        face_mip_data[face].push(ATFTextureData::JpegXR(data));
                    }
                    ATFFormat::CompressedAlpha => {
                        let dxt1_alpha_len = read_len(bytes)?;
                        let dxt1_alpha_compressed = take_bytes(bytes, dxt1_alpha_len)?;

                        let alpha_jpegxr_len = read_len(bytes)?;
                        let alpha_jpegxr = take_bytes(bytes, alpha_jpegxr_len)?;

                        let dxt5_rgb_len = read_len(bytes)?;
                        let dxt5_rgb_compressed = take_bytes(bytes, dxt5_rgb_len)?;

                        let bgr_jpegxr_len = read_len(bytes)?;
                        let bgr_jpegxr = take_bytes(bytes, bgr_jpegxr_len)?;

                        for _ in 0..12 {
                            let len = read_len(bytes)?;
                            skip_bytes(bytes, len)?;
                        }

                        face_mip_data[face].push(ATFTextureData::CompressedAlpha {
                            jpegxr_alpha: alpha_jpegxr,
                            dxt1_alpha_compressed,
                            jpegxr_bgr: bgr_jpegxr,
                            dxt5_rgb_compressed,
                        });
                    }
                    ATFFormat::RawCompressedAlpha => {
                        let dxt5_len = read_len(bytes)?;
                        let dxt5 = take_bytes(bytes, dxt5_len)?;

                        let pvrtc_len = read_len(bytes)?;
                        let pvrtc = take_bytes(bytes, pvrtc_len)?;

                        let etc1_len = read_len(bytes)?;
                        let etc1 = take_bytes(bytes, etc1_len)?;

                        let etc2_len = read_len(bytes)?;
                        let etc2 = take_bytes(bytes, etc2_len)?;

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
                            let len = read_len(bytes)?;
                            all_data.extend(take_bytes(bytes, len)?);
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

fn read_uint24<R: Read>(data: &mut R) -> Result<u32, Box<dyn std::error::Error>> {
    let ch1 = data.read_u8()? as u32;
    let ch2 = data.read_u8()? as u32;
    let ch3 = data.read_u8()? as u32;
    Ok(ch3 | (ch2 << 8) | (ch1 << 16))
}

fn take_bytes(data: &mut &[u8], len: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let len = len as usize;
    if len > data.len() {
        return Err(IoError::from(ErrorKind::UnexpectedEof).into());
    }

    let remaining = *data;
    let (taken, rest) = remaining.split_at(len);
    *data = rest;
    Ok(taken.to_vec())
}

fn skip_bytes(data: &mut &[u8], len: u32) -> Result<(), Box<dyn std::error::Error>> {
    let len = len as usize;
    if len > data.len() {
        return Err(IoError::from(ErrorKind::UnexpectedEof).into());
    }

    let remaining = *data;
    *data = &remaining[len..];
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ATFTexture;

    #[test]
    fn malformed_atf_data_returns_errors() {
        let inputs: &[&[u8]] = &[
            b"",
            b"ATF",
            b"ATF\xFF",
            b"ATF\xFF\x00\x00",
            b"ATF\x00\x00\x00\x01\xFF",
            b"ATF\x00\x00\x00\x01\x00\x00\x01\xFF\xFF\xFF",
        ];

        for input in inputs {
            assert!(ATFTexture::from_bytes(input).is_err());
        }
    }
}
