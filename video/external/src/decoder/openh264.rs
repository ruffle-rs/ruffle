use core::slice;
use std::ffi::{c_int, c_uchar};
use std::fmt::Display;
use std::fs::File;
use std::io::copy;
use std::path::{Path, PathBuf};
use std::ptr;
use std::rc::Rc;

use crate::decoder::VideoDecoder;
use crate::decoder::openh264_sys::{
    self, ISVCDecoder, ISVCDecoder__bindgen_vtable as DecoderVtable, OpenH264, videoFormatI420,
};

use ruffle_render::bitmap::BitmapFormat;
use ruffle_video::error::Error;
use ruffle_video::frame::{DecodedFrame, EncodedFrame, FrameDependency};

use bzip2::read::BzDecoder;
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, PartialEq, Eq)]
pub struct OpenH264Version(u32, u32, u32);

impl Display for OpenH264Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)?;
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum OpenH264Error {
    #[error("Error while loading OpenH264: {0}")]
    LibraryLoadingError(#[from] ::libloading::Error),

    #[error("OpenH264 version mismatch, expected {0}, was {1}")]
    VersionMismatchError(OpenH264Version, OpenH264Version),
}

/// OpenH264 codec representation.
pub struct OpenH264Codec {
    openh264: Rc<OpenH264>,
}

impl OpenH264Codec {
    const VERSION: OpenH264Version = OpenH264Version(2, 7, 0);

    /// Returns the OpenH264 library data for the current platform.
    fn get_data() -> Result<OpenH264Data, Box<dyn std::error::Error>> {
        const OS: &str = std::env::consts::OS;
        const ARCH: &str = std::env::consts::ARCH;

        let local_filenames = match OS {
            "linux" => ["libopenh264.so.8", "libopenh264.so.2.7.0", "libopenh264.so"].as_slice(),
            // TODO: investigate other OSes
            _ => [].as_slice(),
        };

        // Source: https://github.com/cisco/openh264/releases/tag/v2.7.0
        let (download_filename, download_sha256) = match (OS, ARCH) {
            ("linux", "x86") => (
                "libopenh264-2.7.0-linux32.8.so",
                "7d095448e75ea49799e48cc11f079091f4c61b127dd71ece27b3496359102ecf",
            ),
            ("linux", "x86_64") => (
                "libopenh264-2.7.0-linux64.8.so",
                "1522f873a482923c5ec018a4415e1866898197528828c50f90fd300c94620df3",
            ),
            ("linux", "arm") => (
                "libopenh264-2.7.0-linux-arm.8.so",
                "c9702982cad7ae0da05ca1e62834666f56b0290484af463f0887c8c48043e82b",
            ),
            ("linux", "aarch64") => (
                "libopenh264-2.7.0-linux-arm64.8.so",
                "9ac664b0154fd0868491c2a904397b8a05779874c0603b8b1f16ad15de1ffd82",
            ),
            ("macos", "x86_64") => (
                "libopenh264-2.7.0-mac-x64.dylib",
                "31d38bcbe9348e9b44ca38dd08fa1e2af79ffce6521276449ef05e3cd39136f4",
            ),
            ("macos", "aarch64") => (
                "libopenh264-2.7.0-mac-arm64.dylib",
                "2e1ae3cd10c08328ca03a1f304fd2a1a2a7e5658c6d5a8582101a963f7995ef0",
            ),
            ("windows", "x86") => (
                "openh264-2.7.0-win32.dll",
                "ee34d9606c5cc96cdea694a6bc95ed1b6230b9854689f56c7fa30d211daf48b0",
            ),
            ("windows", "x86_64") => (
                "openh264-2.7.0-win64.dll",
                "0ef5e7f3b38753b15c13afa0418d4d7805fa228e6adfd3e425bbf758cff1c288",
            ),
            ("windows", "aarch64") => (
                "openh264-2.7.0-win-arm64.dll",
                "2f8f11a40d1450fd5c7afc1c5e38b9f6ba6c95c47582845b16c0bfe154ed75a4",
            ),
            (os, arch) => return Err(format!("Unsupported OS/arch: {os}/{arch}").into()),
        };

        Ok(OpenH264Data {
            local_filenames,
            download_filename,
            download_sha256,
        })
    }

    /// Downloads the OpenH264 library if it doesn't exist yet, and verifies its SHA256 hash.
    fn fetch_and_verify(
        openh264_data: &OpenH264Data,
        directory: &Path,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        // See the license at: https://www.openh264.org/BINARY_LICENSE.txt
        const URL_BASE: &str = "https://ciscobinary.openh264.org/";
        const URL_SUFFIX: &str = ".bz2";

        let (filename, sha256sum) = (
            openh264_data.download_filename,
            openh264_data.download_sha256,
        );

        std::fs::create_dir_all(directory)?;
        let filepath = directory.join(filename);

        // If the binary doesn't exist in the expected location, download it.
        if !filepath.is_file() {
            tracing::info!("Downloading OpenH264 library");
            let url = format!("{URL_BASE}{filename}{URL_SUFFIX}");
            let response = reqwest::blocking::get(url)?;
            let mut bzip2_reader = BzDecoder::new(response);

            let mut tempfile = tempfile::NamedTempFile::with_prefix_in(filename, directory)?;
            copy(&mut bzip2_reader, &mut tempfile)?;

            // Close the file before moving it into place: on Windows, loading a library fails
            // while it's open for writing, and other processes may load it as soon as it's in place.
            let temp_path = tempfile.into_temp_path();

            // Let's assume that if this fails, it's because another process has already put it there
            // and loaded it, therefore it can't be overwritten (on Windows at least), but in the end,
            // all's fine - the hash will still be checked before attempting to load the library.
            let _ = temp_path.persist(&filepath);
        }

        // Regardless of whether the library was already there, or we just downloaded it, let's check the MD5 hash.
        let mut sha256 = Sha256::new();
        copy(&mut File::open(filepath.clone())?, &mut sha256)?;
        let sha256digest = sha256.finalize();
        let result: [u8; 32] = sha256digest.into();

        if result[..] != hex::decode(sha256sum)?[..] {
            let size = filepath.metadata().map(|f| f.len()).unwrap_or_default();
            return Err(format!(
                "SHA256 checksum mismatch for {filename}; expected {sha256sum}, found {sha256digest:x} (with a size of {size} bytes)",
            )
            .into());
        }

        Ok(filepath)
    }

    /// Loads an existing OpenH264 library from the given path.
    fn load_existing<P>(filename: P) -> Result<Self, OpenH264Error>
    where
        P: AsRef<::std::ffi::OsStr>,
    {
        let openh264 = unsafe { OpenH264::new(filename)? };

        let version = unsafe { openh264.WelsGetCodecVersion() };
        let version = OpenH264Version(version.uMajor, version.uMinor, version.uRevision);

        if Self::VERSION != version {
            return Err(OpenH264Error::VersionMismatchError(Self::VERSION, version));
        }

        Ok(Self {
            openh264: Rc::new(openh264),
        })
    }

    /// Loads the OpenH264 library - first trying one installed on the system (on supported platforms),
    /// then falling back to a local file in `directory`, downloading it into there if necessary.
    pub fn load(directory: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let openh264_data = Self::get_data()?;

        for filename in openh264_data.local_filenames {
            match OpenH264Codec::load_existing(filename) {
                Ok(codec) => return Ok(codec),
                Err(err) => {
                    tracing::warn!(
                        "Failed to load system OpenH264 library {}: {}",
                        filename,
                        err
                    );
                }
            }
        }

        let filename = Self::fetch_and_verify(&openh264_data, directory)?;
        tracing::info!("Using OpenH264 at {:?}", filename);
        Ok(OpenH264Codec::load_existing(&filename)?)
    }
}

/// Zero-initialized decoding output information, like
/// `memset(&sDstBufInfo, 0, sizeof(SBufferInfo));` in OpenH264's codec_api.h.
impl Default for openh264_sys::SBufferInfo {
    fn default() -> Self {
        Self {
            iBufferStatus: 0,
            uiInBsTimeStamp: 0,
            uiOutYuvTimeStamp: 0,
            UsrData: openh264_sys::TagBufferInfo__bindgen_ty_1 {
                sSystemBuffer: openh264_sys::SSysMEMBuffer {
                    iWidth: 0,
                    iHeight: 0,
                    iFormat: 0,
                    iStride: [0; 2],
                },
            },
            pDst: [ptr::null_mut(); 3],
        }
    }
}

/// H264 video decoder.
pub struct H264Decoder {
    /// How many bytes are used to store the length of the NALU (1, 2, 3, or 4).
    length_size: u8,

    openh264: Rc<OpenH264>,
    decoder: *mut ISVCDecoder,

    scratch: Vec<u8>,
}

struct OpenH264Data {
    local_filenames: &'static [&'static str],
    download_filename: &'static str,
    download_sha256: &'static str,
}

impl H264Decoder {
    pub fn new(h264: &OpenH264Codec) -> Result<Self, Error> {
        let mut decoder: *mut ISVCDecoder = ptr::null_mut();
        // SAFETY: `WelsCreateDecoder` writes the new decoder through its
        // `ppDecoder` argument (codec_api.h), and `&mut decoder` points to a
        // live local `*mut ISVCDecoder`.
        let ret = unsafe { h264.openh264.WelsCreateDecoder(&mut decoder) };

        if ret != 0 {
            return Err(Error::DecoderError(
                format!("Creating the decoder failed with status code: {ret}").into(),
            ));
        }

        // SAFETY: `WelsCreateDecoder` returned 0, which codec_api.h documents
        // as success, so `decoder` points to the created decoder object, and
        // `h264` keeps the library loaded for as long as this function runs.
        let vtable = unsafe { decoder_vtable(decoder) };

        let dec_param = openh264_sys::SDecodingParam {
            pFileNameRestructed: ptr::null_mut(),
            uiCpuLoad: 0,
            uiTargetDqLayer: 0,
            eEcActiveIdc: openh264_sys::ERROR_CON_DISABLE,
            bParseOnly: false,
            sVideoProperty: openh264_sys::SVideoProperty {
                size: 0,
                eVideoBsType: openh264_sys::VIDEO_BITSTREAM_AVC,
            },
        };

        // SAFETY: `Initialize` takes the decoder created by
        // `WelsCreateDecoder` and a pointer to an `SDecodingParam`
        // (codec_api.h); `dec_param` is fully initialized above.
        let ret = unsafe { (vtable.ISVCDecoder_Initialize)(decoder, &dec_param) };

        if ret != 0 {
            // SAFETY: `decoder` was created by `WelsCreateDecoder` and isn't
            // used after this call. No `H264Decoder` owns it yet, so `Drop`
            // won't destroy it again.
            unsafe { h264.openh264.WelsDestroyDecoder(decoder) };

            return Err(Error::DecoderError(
                format!("Initializing the decoder failed with status code: {ret}").into(),
            ));
        }

        Ok(Self {
            length_size: 0,
            openh264: h264.openh264.clone(),
            decoder,
            scratch: Vec::new(),
        })
    }

    /// Returns the vtable of `self.decoder`.
    fn vtable(&self) -> &DecoderVtable {
        // SAFETY: `self.decoder` points to the decoder object created in
        // `new`, which is only destroyed when `self` is dropped, and
        // `self.openh264` keeps the library loaded for as long as `self`
        // lives.
        unsafe { decoder_vtable(self.decoder) }
    }
}

/// Returns the vtable of an OpenH264 decoder object.
///
/// OpenH264 implements the decoder as `CWelsDecoder`, a C++ class that
/// overrides all of the pure virtual methods of `ISVCDecoder`, so none of the
/// entries in the vtable is null.
///
/// # Safety
///
/// The caller guarantees that `decoder` points to a decoder object created by
/// `WelsCreateDecoder` and not yet destroyed, and that the library stays
/// loaded for `'a`.
unsafe fn decoder_vtable<'a>(decoder: *mut ISVCDecoder) -> &'a DecoderVtable {
    // SAFETY: The caller guarantees that `decoder` points to a live decoder
    // object.
    let vtable = unsafe { (*decoder).vtable_ };

    // SAFETY: The decoder object's vtable is read-only and belongs to the
    // library, which the caller guarantees stays loaded for `'a`.
    unsafe { &*vtable }
}

impl Drop for H264Decoder {
    fn drop(&mut self) {
        // SAFETY: `self.decoder` was created by `WelsCreateDecoder` and
        // initialized in `new`, and isn't used after this.
        unsafe { (self.vtable().ISVCDecoder_Uninitialize)(self.decoder) };

        // SAFETY: `self.decoder` was created by `WelsCreateDecoder`, has
        // been uninitialized above, and isn't used after this.
        unsafe { self.openh264.WelsDestroyDecoder(self.decoder) };
    }
}

impl VideoDecoder for H264Decoder {
    /// `configuration_data` should hold "AVCC (MP4) format" decoder configuration, including PPS and SPS.
    /// Make sure it has any start code emulation prevention "three bytes" removed.
    fn configure_decoder(&mut self, configuration_data: &[u8]) -> Result<(), Error> {
        unsafe {
            assert_eq!(configuration_data[0], 1, "Invalid configuration version");
            // configuration_data[0]: configuration version, always 1
            // configuration_data[1]: profile
            // configuration_data[2]: compatibility
            // configuration_data[3]: level
            // configuration_data[4]: 6 reserved bits | NALU length size - 1
            // configuration_data[5]: 3 reserved bits | number of SPSs

            self.length_size = (configuration_data[4] & 0b0000_0011) + 1;

            //input: encoded bitstream start position; should include start code prefix
            self.scratch.clear();
            let buffer: &mut Vec<c_uchar> = &mut self.scratch;

            // Converting from AVCC to Annex B (stream-like) format,
            // putting the PPS and SPS into a NALU.

            let num_sps = configuration_data[5] as usize & 0b0001_1111;
            assert_eq!(num_sps, 1, "More than one SPS is not supported");

            buffer.extend_from_slice(&[0, 0, 0, 1]);

            let sps_length = configuration_data[6] as usize * 256 + configuration_data[7] as usize;

            for i in 0..sps_length {
                buffer.push(configuration_data[8 + i]);
            }

            let num_pps = configuration_data[8 + sps_length] as usize;
            assert_eq!(num_pps, 1, "More than one PPS is not supported");

            buffer.extend_from_slice(&[0, 0, 0, 1]);

            let pps_length = configuration_data[8 + sps_length + 1] as usize * 256
                + configuration_data[8 + sps_length + 2] as usize;

            for i in 0..pps_length {
                buffer.push(configuration_data[8 + sps_length + 3 + i]);
            }

            //output: [0~2] for Y,U,V buffer
            let mut output = [ptr::null_mut() as *mut c_uchar; 3];
            let mut dest_buf_info = openh264_sys::SBufferInfo::default();

            let _ret = (self.vtable().ISVCDecoder_DecodeFrameNoDelay)(
                self.decoder,
                self.scratch.as_mut_ptr(),
                self.scratch.len() as c_int,
                output.as_mut_ptr(),
                &mut dest_buf_info as *mut openh264_sys::SBufferInfo,
            );
        }
        Ok(())
    }

    fn preload_frame(&mut self, encoded_frame: EncodedFrame<'_>) -> Result<FrameDependency, Error> {
        assert!(self.length_size > 0, "Decoder not configured");

        let nal_unit_type = encoded_frame.data[self.length_size as usize] & 0b0001_1111;

        // 3.62 instantaneous decoding refresh (IDR) picture:
        // After the decoding of an IDR picture all following coded pictures in decoding order can
        // be decoded without inter prediction from any picture decoded prior to the IDR picture.
        if nal_unit_type == openh264_sys::NAL_SLICE_IDR as u8 {
            Ok(FrameDependency::None)
        } else {
            Ok(FrameDependency::Past)
        }
    }

    fn decode_frame_dyn(
        &mut self,
        encoded_frame: EncodedFrame<'_>,
        callback: &mut dyn FnMut(DecodedFrame<'_>),
    ) -> Result<(), Error> {
        assert!(self.length_size > 0, "Decoder not configured");

        unsafe {
            // input: encoded bitstream start position; should include start code prefix
            // converting from AVCC (file-like) to Annex B (stream-like) format
            // Thankfully the start code emulation prevention is there in both.
            self.scratch.clear();
            let buffer: &mut Vec<c_uchar> = &mut self.scratch;
            // Not `reserve_exact`; encoded len varies from frame to frame so some slack is
            // welcome here.
            buffer.reserve(encoded_frame.data.len());

            let mut i = 0;
            while i < encoded_frame.data.len() {
                let mut length = 0;
                for j in 0..self.length_size {
                    length = (length << 8) | encoded_frame.data[i + j as usize] as usize;
                }
                i += self.length_size as usize;
                buffer.extend_from_slice(&[0, 0, 1]);
                buffer.extend_from_slice(&encoded_frame.data[i..i + length]);
                i += length;
            }

            // output: [0~2] for Y,U,V buffer
            let mut output = [ptr::null_mut() as *mut c_uchar; 3];
            let mut dest_buf_info = openh264_sys::SBufferInfo::default();

            let ret = (self.vtable().ISVCDecoder_DecodeFrameNoDelay)(
                self.decoder,
                self.scratch.as_mut_ptr(),
                self.scratch.len() as c_int,
                output.as_mut_ptr(),
                &mut dest_buf_info as *mut openh264_sys::SBufferInfo,
            );

            if ret != 0 {
                return Err(Error::DecoderError(
                    format!("Decoding failed with status code: {ret}").into(),
                ));
            }
            if dest_buf_info.iBufferStatus != 1 {
                return Err(Error::DecoderNoOutputFrame);
            }
            let buffer_info = dest_buf_info.UsrData.sSystemBuffer;
            if buffer_info.iFormat != videoFormatI420 as c_int {
                return Err(Error::DecoderError(
                    format!("Unexpected output format: {}", buffer_info.iFormat).into(),
                ));
            }

            self.scratch.clear();
            let yuv: &mut Vec<u8> = &mut self.scratch;
            yuv.reserve_exact(
                BitmapFormat::Yuv420p
                    .length_for_size(buffer_info.iWidth as usize, buffer_info.iHeight as usize),
            );

            // Copying Y
            for i in 0..buffer_info.iHeight {
                yuv.extend_from_slice(slice::from_raw_parts(
                    output[0].offset((i * buffer_info.iStride[0]) as isize),
                    buffer_info.iWidth as usize,
                ));
            }

            // Copying U
            for i in 0..buffer_info.iHeight / 2 {
                yuv.extend_from_slice(slice::from_raw_parts(
                    output[1].offset((i * buffer_info.iStride[1]) as isize),
                    buffer_info.iWidth as usize / 2,
                ));
            }

            // Copying V
            for i in 0..buffer_info.iHeight / 2 {
                yuv.extend_from_slice(slice::from_raw_parts(
                    output[2].offset((i * buffer_info.iStride[1]) as isize),
                    buffer_info.iWidth as usize / 2,
                ));
            }

            // TODO: Check whether frames are being squished/stretched, or cropped,
            // when encoded image size doesn't match declared video tag size.
            // NOTE: This will always use the BT.601 coefficients, which may or may
            // not be correct. So far I haven't seen anything to the contrary in FP.
            callback(DecodedFrame::new(
                buffer_info.iWidth as u32,
                buffer_info.iHeight as u32,
                BitmapFormat::Yuv420p,
                yuv.as_slice(),
            ));
            Ok(())
        }
    }
}
