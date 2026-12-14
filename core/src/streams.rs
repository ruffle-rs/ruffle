//! NetStream implementation

use crate::avm1::{
    Activation as Avm1Activation, ActivationIdentifier as Avm1ActivationIdentifier,
    ExecutionReason as Avm1ExecutionReason, FlvValueAvm1Ext, Object as Avm1Object,
};
use crate::avm2::object::NetStreamObject;
use crate::avm2::{
    Activation as Avm2Activation, Avm2, Error as Avm2Error, EventObject as Avm2EventObject,
    FlvValueAvm2Ext, FunctionArgs, Object as Avm2Object, Value as Avm2Value,
};
use crate::backend::audio::{
    DecodeError, SoundInstanceHandle, SoundStreamInfo, SoundStreamWrapping,
};
use crate::backend::navigator::Request;
use crate::context::UpdateContext;
use crate::display_object::{MovieClip, TDisplayObject};
use crate::loader::Error;
use crate::string::AvmString;
use flv_rs::{
    AudioData as FlvAudioData, AudioDataType as FlvAudioDataType, Error as FlvError, FlvReader,
    FrameType as FlvFrameType, Header as FlvHeader, ScriptData as FlvScriptData,
    SoundFormat as FlvSoundFormat, SoundRate as FlvSoundRate, SoundSize as FlvSoundSize,
    SoundType as FlvSoundType, Tag as FlvTag, TagData as FlvTagData, Value as FlvValue,
    VideoData as FlvVideoData, VideoPacket as FlvVideoPacket,
};
use gc_arena::barrier::unlock;
use gc_arena::{Collect, DynamicRoot, Gc, Lock, Mutation, Rootable};
use ruffle_common::buffer::{Buffer, Slice, Substream, SubstreamError};
use ruffle_common::duration::FloatDuration;
use ruffle_macros::istr;
use ruffle_render::bitmap::BitmapInfo;
use ruffle_video::VideoStreamHandle;
use ruffle_video::frame::EncodedFrame;
use std::cell::{Cell, RefCell};
use std::cmp::max;
use std::io::{Cursor, Seek, SeekFrom};
use std::rc::Rc;
use swf::{AudioCompression, SoundFormat, VideoCodec, VideoDeblocking};
use thiserror::Error;
use url::Url;

/// How far ahead of the stream time (in ms) F4V audio samples are fed to the
/// audio backend.
///
/// The backend ends a sound as soon as it runs out of data, so some slack is
/// needed to bridge the gaps between ticks. Comparable to the 5 tags of audio
/// lookahead in FLVs (about 116 ms of AAC at 44.1 kHz), plus some margin.
const F4V_AUDIO_LOOKAHEAD_MS: f64 = 150.0;

/// The MPEG-4 Audio object type indication, as found in the `esds` box of an
/// `mp4a` sample entry.
///
/// An `mp4a` entry does not imply AAC on its own: MP3, for one, is carried in
/// the same entry, told apart only by this value (0x6B there, or 0x69 for
/// MPEG-2 Audio).
const F4V_OBJECT_TYPE_MPEG4_AUDIO: u8 = 0x40;

/// The four-character code of an F4V track's sample entry.
fn f4v_sample_entry_name(stsd: &re_mp4::StsdBoxContent) -> String {
    match stsd {
        re_mp4::StsdBoxContent::Unknown(fourcc) => fourcc.to_string(),
        re_mp4::StsdBoxContent::Av01(_) => "av01".into(),
        re_mp4::StsdBoxContent::Avc1(_) => "avc1".into(),
        re_mp4::StsdBoxContent::Hev1(_) => "hev1".into(),
        re_mp4::StsdBoxContent::Hvc1(_) => "hvc1".into(),
        re_mp4::StsdBoxContent::Vp08(_) => "vp08".into(),
        re_mp4::StsdBoxContent::Vp09(_) => "vp09".into(),
        re_mp4::StsdBoxContent::Mp4a(_) => "mp4a".into(),
        re_mp4::StsdBoxContent::Tx3g(_) => "tx3g".into(),
    }
}

/// The video codec of an F4V track's sample entry, if Ruffle can play it.
fn f4v_video_codec(stsd: &re_mp4::StsdBoxContent) -> Option<VideoCodec> {
    match stsd {
        re_mp4::StsdBoxContent::Avc1(_) => Some(VideoCodec::H264),
        // Video File Format Specification Version 10, page 35: VP6F, VP60, VP61
        // and VP62 all hold On2 VP6 video, and Flash Player plays all four of
        // them the same way, from the bare VP6 bitstream - unlike in FLVs, the
        // samples carry no horizontal/vertical adjustment byte.
        re_mp4::StsdBoxContent::Unknown(fourcc)
            if matches!(&fourcc.value, b"VP6F" | b"VP60" | b"VP61" | b"VP62") =>
        {
            Some(VideoCodec::Vp6)
        }
        // VP6A is VP6 with an alpha channel, its samples prefixed with the same
        // 3-byte offset to the alpha data as in SWF `VideoFrame` tags.
        re_mp4::StsdBoxContent::Unknown(fourcc) if &fourcc.value == b"VP6A" => {
            Some(VideoCodec::Vp6WithAlpha)
        }
        _ => None,
    }
}

/// The audio compression of an F4V track's sample entry, if Ruffle can play it.
fn f4v_audio_compression(stsd: &re_mp4::StsdBoxContent) -> Option<AudioCompression> {
    match stsd {
        re_mp4::StsdBoxContent::Mp4a(mp4a)
            if mp4a
                .esds
                .as_ref()
                .map(|esds| esds.es_desc.dec_config.object_type_indication)
                == Some(F4V_OBJECT_TYPE_MPEG4_AUDIO) =>
        {
            Some(AudioCompression::Aac)
        }
        // Video File Format Specification Version 10, page 35: the leading dot
        // is part of the four-character code.
        re_mp4::StsdBoxContent::Unknown(fourcc) if &fourcc.value == b".mp3" => {
            Some(AudioCompression::Mp3)
        }
        _ => None,
    }
}

#[derive(Debug, Error)]
enum NetstreamError {
    #[error("Decoding failed because {0}")]
    DecodeError(DecodeError),

    #[error("Substream management error {0}")]
    SubstreamError(SubstreamError),

    #[error("Unknown codec")]
    UnknownCodec,
}

impl From<DecodeError> for NetstreamError {
    fn from(err: DecodeError) -> NetstreamError {
        NetstreamError::DecodeError(err)
    }
}

impl From<SubstreamError> for NetstreamError {
    fn from(err: SubstreamError) -> NetstreamError {
        NetstreamError::SubstreamError(err)
    }
}

/// Manager for all media streams.
///
/// This does *not* handle data transport; which is delegated to `LoadManager`.
/// `StreamManager` *only* handles decoding or encoding of relevant media
/// streams.
#[derive(Collect)]
#[collect(no_drop)]
pub struct StreamManager<'gc> {
    /// List of streams that need tick processing.
    ///
    /// This is not the total list of all created NetStreams; only the ones
    /// that have been configured to play media.
    ///
    /// A stream becomes active if it is either playing streaming media or is
    /// doing other tick-time processing such as seeking.
    active_streams: Vec<NetStream<'gc>>,
}

impl Default for StreamManager<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'gc> StreamManager<'gc> {
    pub fn new() -> Self {
        StreamManager {
            active_streams: Vec::new(),
        }
    }

    /// Activate a `NetStream`.
    ///
    /// This can be called at any time to flag that a `NetStream` has work to
    /// do, and called multiple times. The `NetStream` will determine what to
    /// do at tick time.
    pub fn activate(context: &mut UpdateContext<'gc>, stream: NetStream<'gc>) {
        if !context.stream_manager.active_streams.contains(&stream) {
            context.stream_manager.active_streams.push(stream);
        }
    }

    /// Deactivate a `NetStream`.
    ///
    /// This should only ever be called at tick time if the stream itself has
    /// determined there is no future work for it to do.
    pub fn deactivate(context: &mut UpdateContext<'gc>, stream: NetStream<'gc>) {
        let index = context
            .stream_manager
            .active_streams
            .iter()
            .position(|x| *x == stream);
        if let Some(index) = index {
            context.stream_manager.active_streams.remove(index);
        }
    }

    /// Process all active media streams.
    ///
    /// This is an unlocked timestep; the `dt` parameter indicates how many
    /// milliseconds have elapsed since the last tick. This is intended to
    /// support video framerates separate from the Stage frame rate.
    ///
    /// This does not borrow `&mut self` as we need the `UpdateContext`, too.
    pub fn tick(context: &mut UpdateContext<'gc>, dt: FloatDuration) {
        let streams = context.stream_manager.active_streams.clone();
        for stream in streams {
            stream.tick(context, dt)
        }
    }
}

#[derive(Copy, Clone, Collect, Debug)]
#[collect(no_drop)]
enum NetStreamKind<'gc> {
    Avm2(NetStreamObject<'gc>),
    Avm1(Avm1Object<'gc>),
}

/// A stream representing download of some (audiovisual) data.
///
/// `NetStream` interacts with several different parts of player
/// infrastructure:
///
///  * `LoadManager` fills individual `NetStream` buffers with data (or, in the
///    future, empties them out for media upload)
///  * `StreamManager` processes media data in the `NetStream` buffer (in the
///    future, sending it to the audio backend or `SoundManager`)
///  * `Video` display objects linked to this `NetStream` display the latest
///    decoded frame.
///
/// It corresponds directly to the AVM1 and AVM2 `NetStream` classes; it's API
/// is intended to be a VM-agnostic version of those.
#[derive(Clone, Debug, Collect, Copy)]
#[collect(no_drop)]
pub struct NetStream<'gc>(Gc<'gc, NetStreamData<'gc>>);

impl PartialEq for NetStream<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(Gc::as_ptr(self.0), Gc::as_ptr(other.0))
    }
}

impl Eq for NetStream<'_> {}

#[derive(Clone)]
pub struct NetStreamHandle(DynamicRoot<Rootable![NetStreamData<'_>]>);

impl NetStreamHandle {
    pub fn stash<'gc>(context: &UpdateContext<'gc>, this: NetStream<'gc>) -> Self {
        Self(context.dynamic_root.stash(context.gc(), this.0))
    }

    pub fn fetch<'gc>(&self, context: &UpdateContext<'gc>) -> NetStream<'gc> {
        NetStream(context.dynamic_root.fetch(&self.0))
    }
}

/// The current type of the data in the stream buffer.
#[derive(Clone, Debug)]
pub enum NetStreamType {
    /// The stream is an FLV.
    Flv {
        #[expect(dead_code)] // set but never read
        header: FlvHeader,

        /// The currently playing video track's stream instance.
        video_stream: Option<VideoStreamHandle>,

        /// The index of the last processed frame.
        ///
        /// FLV does not store this information directly and we are not holding
        /// onto a table of data buffers like `Video` does, so we must maintain
        /// frame IDs ourselves for various API related purposes.
        frame_id: u32,
    },
    F4v {
        context: Option<Rc<re_mp4::Mp4>>,

        /// ID of the video track being played (first one with a recognized codec, if any).
        video_track_id: Option<re_mp4::TrackId>,

        /// Codec of the video track being played.
        video_codec: Option<VideoCodec>,

        /// ID of the audio track being played (first one with a recognized codec, if any).
        audio_track_id: Option<re_mp4::TrackId>,

        /// Compression of the audio track being played.
        audio_compression: Option<AudioCompression>,

        /// The currently playing video track's stream instance.
        video_stream: Option<VideoStreamHandle>,

        /// Index of the next video sample to decode.
        next_frame: u32,

        /// Index of the first audio sample not yet reached by the stream time.
        next_audio_sample: u32,

        /// Index of the next audio sample to feed into the audio substream.
        ///
        /// Runs ahead of `next_audio_sample` by up to `F4V_AUDIO_LOOKAHEAD_MS`.
        next_fed_audio_sample: u32,
    },
}

/// The state of an F4V track after advancing it in a tick.
#[derive(Clone, Copy, Debug)]
enum F4vTrackStatus {
    /// The track has been advanced up to the requested time.
    Ready,

    /// The track is waiting for a sample, at the given time (in ms), to be
    /// downloaded.
    Buffering(f64),

    /// There is no such track, or it has been played to the end.
    Exhausted,
}

#[derive(Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct NetStreamSource {
    /// All data currently loaded in the stream.
    buffer: RefCell<Buffer>,

    /// The buffer position that we are currently seeking to.
    offset: Cell<usize>,

    /// The expected length of the buffer once downloading is complete.
    ///
    /// `None` indicates that downloading is already complete and that the
    /// length of the associated `Buffer` is the final length.
    expected_length: Cell<Option<usize>>,

    /// The buffer position for processing incoming data.
    ///
    /// This points to the first byte that the stream has *never* processed
    /// before in the buffer. It should always be greater than or equal to the
    /// offset position.
    ///
    /// Certain data, such as the header or metadata of an FLV, should only
    /// ever be processed one time, even if we seek backwards to it later on.
    /// We call this data "preloaded", whether or not there is actually a
    /// separate preload step for that given format.
    preload_offset: Cell<usize>,

    /// The current stream type, if known.
    stream_type: RefCell<Option<NetStreamType>>,

    /// The current seek offset in the stream in milliseconds.
    stream_time: Cell<f64>,

    /// The next queued seek offset in milliseconds.
    ///
    /// Seeks are only executed on the next stream tick.
    queued_seek_time: Cell<Option<f64>>,

    /// The `Substream` associated with the currently playing audio track and
    /// the expected playback format of that audio.
    audio_stream: RefCell<Option<(Substream, SoundStreamInfo)>>,

    /// The currently playing sound stream
    sound_instance: Cell<Option<SoundInstanceHandle>>,
}

#[derive(Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct NetStreamData<'gc> {
    /// Stream source.
    source: Lock<Gc<'gc, NetStreamSource>>,

    /// The number of seconds of video data that should be buffered. This is
    /// currently unsupported and changing it has no effect.
    buffer_time: Cell<f64>,

    /// The last decoded bitmap.
    ///
    /// Any `Video`s on the stage will display the bitmap here when attached to
    /// this `NetStream`.
    last_decoded_bitmap: RefCell<Option<BitmapInfo>>,

    /// The AVM side of this stream.
    avm_object: Lock<Option<NetStreamKind<'gc>>>,

    /// The AVM2 client object, which corresponds to `NetStream.client`.
    avm2_client: Lock<Option<Avm2Object<'gc>>>,

    /// The URL of the requested FLV if one exists.
    url: RefCell<Option<String>>,

    /// The MovieClip this `NetStream` is attached to.
    attached_to: Lock<Option<MovieClip<'gc>>>,

    /// True if the stream should play when ticked.
    playing: Cell<bool>,
}

impl Default for NetStreamSource {
    fn default() -> Self {
        Self {
            buffer: RefCell::new(Buffer::new()),
            offset: Cell::new(0),
            expected_length: Cell::new(Some(0)),
            preload_offset: Cell::new(0),
            stream_type: RefCell::new(None),
            stream_time: Cell::new(0.0),
            queued_seek_time: Cell::new(None),
            audio_stream: RefCell::new(None),
            sound_instance: Cell::new(None),
        }
    }
}

impl<'gc> NetStream<'gc> {
    /// Create a `NetStream` for use in AVM1.
    pub fn new_avm1(gc_context: &Mutation<'gc>, avm_object: Avm1Object<'gc>) -> Self {
        Self::new(gc_context, Some(NetStreamKind::Avm1(avm_object)))
    }

    /// Create a `NetStream` for use in AVM2. The caller is expected to initialize
    /// the AVM side of the `NetStream` later, by using `set_avm2_object`.
    pub fn new_avm2(gc_context: &Mutation<'gc>) -> Self {
        Self::new(gc_context, None)
    }

    fn new(gc_context: &Mutation<'gc>, avm_object: Option<NetStreamKind<'gc>>) -> Self {
        // IMPORTANT: When adding new fields consider if they need to be
        //     added here or to NetStreamSource.
        Self(Gc::new(
            gc_context,
            NetStreamData {
                source: Lock::new(Gc::new(gc_context, Default::default())),
                buffer_time: Cell::new(0.1),
                last_decoded_bitmap: RefCell::new(None),
                avm_object: Lock::new(avm_object),
                avm2_client: Lock::new(None),
                url: RefCell::new(None),
                attached_to: Lock::new(None),
                playing: Cell::new(false),
            },
        ))
    }

    fn source(self) -> Gc<'gc, NetStreamSource> {
        self.0.source.get()
    }

    pub fn set_client(self, gc_context: &Mutation<'gc>, new_client: Avm2Object<'gc>) {
        unlock!(Gc::write(gc_context, self.0), NetStreamData, avm2_client).set(Some(new_client));
    }

    pub fn client(self) -> Option<Avm2Object<'gc>> {
        self.0.avm2_client.get()
    }

    pub fn set_avm2_object(self, gc_context: &Mutation<'gc>, object: NetStreamObject<'gc>) {
        let write = Gc::write(gc_context, self.0);
        unlock!(write, NetStreamData, avm_object).set(Some(NetStreamKind::Avm2(object)));
    }

    fn set_attached_to(self, gc_context: &Mutation<'gc>, attached_to: Option<MovieClip<'gc>>) {
        unlock!(Gc::write(gc_context, self.0), NetStreamData, attached_to).set(attached_to);
    }

    /// Reset the `NetStream` buffer to accept new source data.
    ///
    /// This must be done once per source change and should ideally be done
    /// immediately before the first `load_buffer` call for a particular source
    /// file.
    ///
    /// Externally visible AVM state must not be reinitialized here - i.e. the
    /// AS3 `client` doesn't go away because you played a new video file.
    fn reset_buffer(self, context: &mut UpdateContext<'gc>) {
        if let Some(instance) = self.source().sound_instance.get() {
            // We stop the sound twice because sounds may have either been
            // played through the audio manager or through the backend directly
            // depending on the attachment state at the time of first audio
            // playback.
            context.audio.stop_sound(instance);
            context.audio_manager.stop_sound(context.audio, instance);
        }

        unlock!(Gc::write(context.gc(), self.0), NetStreamData, source)
            .set(Gc::new(context.gc(), Default::default()));
    }

    /// Set the total number of bytes expected to be downloaded.
    pub fn set_expected_length(self, expected: usize) {
        let source = self.source();
        let mut buffer = source.buffer.borrow_mut();
        let len = buffer.len();

        // The subtract is to avoid reserving space for already-downloaded data.
        if expected > len {
            buffer.reserve(expected - len);
        }

        source.expected_length.set(Some(expected));
    }

    /// Append data to the `NetStream`'s current internal buffer.
    ///
    /// If you are loading data from a new source, you must first initialize
    /// the buffer, otherwise existing buffer contents will remain and be
    /// incorrectly parsed.
    ///
    /// Buffer loading can be done in chunks but must be done in such a way
    /// that all data is appended in the correct order and that data from
    /// separate streams is not mixed together.
    pub fn load_buffer(self, context: &mut UpdateContext<'gc>, data: &mut Vec<u8>) {
        self.source().buffer.borrow_mut().append(data);

        StreamManager::activate(context, self);

        // NOTE: The onMetaData event triggers before this event in Flash due to its streaming behavior.
        self.trigger_status_event(
            context,
            [("code", "NetStream.Buffer.Full"), ("level", "status")],
        );
    }

    /// Indicate that the buffer has finished loading and that no further data
    /// is expected to be downloaded to it.
    pub fn finish_buffer(self) {
        self.source().expected_length.set(None);
    }

    pub fn report_error(self, _error: Error) {
        // TODO: Report an `asyncError` to AVM1 or 2.
    }

    pub fn bytes_loaded(self) -> usize {
        self.source().buffer.borrow().len()
    }

    pub fn bytes_total(self) -> usize {
        let source = self.source();
        let buflen = source.buffer.borrow().len();
        std::cmp::max(source.expected_length.get().unwrap_or(buflen), buflen)
    }

    pub fn time(self) -> f64 {
        self.source().stream_time.get()
    }

    pub fn buffer_time(self) -> f64 {
        self.0.buffer_time.get()
    }

    pub fn set_buffer_time(self, buffer_time: f64) {
        self.0.buffer_time.set(buffer_time);
    }

    /// Queue a seek to be executed on the next frame tick.
    ///
    /// `offset` is in milliseconds.
    pub fn seek(self, context: &mut UpdateContext<'gc>, offset: f64, notify: bool) {
        self.source().queued_seek_time.set(Some(offset));
        StreamManager::activate(context, self);

        if notify {
            let trigger = format!("Start Seeking {}", offset as u64);
            self.trigger_status_event(
                context,
                [
                    ("description", trigger.as_str()),
                    ("level", "status"),
                    ("code", "NetStream.SeekStart.Notify"),
                ],
            );
        }
    }

    /// Seek to a new position in the stream.
    ///
    /// All existing audio will be paused. The stream offset will be snapped to
    /// either the prior or next keyframe depending on seek direction. If the
    /// stream is playing then new tag processing will occur when the stream
    /// ticks next.
    ///
    /// This always does an in-buffer seek. Seek-driven requests are not
    /// currently supported. When progressive download is implemented this seek
    /// algorithm will need to detect out-of-buffer seeks and trigger fresh
    /// downloads.
    ///
    /// `offset` is in milliseconds.
    ///
    /// This function should be run during stream ticks and *not* called by AVM
    /// code to service seek requests.
    pub fn execute_seek(self, context: &mut UpdateContext<'gc>, offset: f64) {
        self.trigger_status_event(
            context,
            [("code", "NetStream.Seek.Notify"), ("level", "status")],
        );

        let source = self.source();

        // Ensure the container stream type is known before continuing.
        if source.stream_type.borrow().is_none() && !self.sniff_stream_type(context) {
            return;
        }

        if source.stream_time.get() == offset {
            //Don't do anything for no-op seeks.
            return;
        }

        if let Some(sound) = source.sound_instance.get() {
            context.stop_sound(sound);
            context.audio.stop_sound(sound);

            source.sound_instance.set(None);
            source.audio_stream.replace(None);
        }

        if matches!(
            &*source.stream_type.borrow(),
            Some(NetStreamType::Flv { .. })
        ) {
            let slice = source.buffer.borrow().to_full_slice();
            let buffer = slice.data();
            let mut reader = FlvReader::from_parts(&buffer, source.offset.get());
            let skipping_back = source.stream_time.get() > offset;

            loop {
                if skipping_back {
                    let res = FlvTag::skip_back(&mut reader);
                    if matches!(res, Err(FlvError::EndOfData)) {
                        //At start of video, can't skip further back
                        break;
                    }

                    if let Err(e) = res {
                        tracing::error!("FLV tag parsing failed during seek backward: {}", e);
                        break;
                    }
                }

                let old_position = reader
                    .stream_position()
                    .expect("valid stream position when seeking");

                let tag = FlvTag::parse(&mut reader);
                if matches!(tag, Err(FlvError::EndOfData)) {
                    //At end of video, can't skip further forward
                    break;
                }

                if let Err(e) = tag {
                    tracing::error!("FLV tag parsing failed during seek forward: {}", e);
                    break;
                }

                if skipping_back {
                    //Tag position won't actually move backwards if we don't do this.
                    reader
                        .seek(SeekFrom::Start(old_position))
                        .expect("valid backseek position");
                }

                let tag = tag.unwrap();
                let stream_time = tag.timestamp as f64;
                source.stream_time.set(stream_time);

                if skipping_back && stream_time > offset || !skipping_back && stream_time < offset {
                    continue;
                }

                match tag.data {
                    FlvTagData::Video(FlvVideoData {
                        frame_type: FlvFrameType::Keyframe,
                        ..
                    }) => {
                        // If we don't backseek when we find the keyframe,
                        // we will miss the keyframe.
                        reader
                            .seek(SeekFrom::Start(old_position))
                            .expect("valid backseek position");

                        break;
                    }
                    _ => continue,
                }
            }

            let offset = reader
                .stream_position()
                .expect("FLV reader stream position") as usize;
            source.offset.set(offset);
        }

        if matches!(
            &*source.stream_type.borrow(),
            Some(NetStreamType::F4v { .. })
        ) {
            // Extract the context and video track index without holding the borrow alive,
            // so we can later take a mutable borrow to update frame_id.
            let (mp4_context, video_track_id, audio_track_id) = {
                let st = source.stream_type.borrow();
                match &*st {
                    Some(NetStreamType::F4v {
                        context,
                        video_track_id,
                        audio_track_id,
                        ..
                    }) => (context.clone(), *video_track_id, *audio_track_id),
                    _ => unreachable!(),
                }
            };

            // Find the last sync (keyframe) sample whose decode timestamp is at or before
            // the seek target. `offset` here is in milliseconds.
            let mut seek_frame: Option<u32> = None;
            let mut seek_time_ms: f64 = 0.0;
            if let Some(mp4) = &mp4_context
                && let Some(vti) = video_track_id
                && let Some(trk) = mp4.tracks().get(&vti)
            {
                for (idx, sample) in trk.samples.iter().enumerate() {
                    let sample_time_ms =
                        sample.decode_timestamp as f64 * 1000.0 / sample.timescale as f64;
                    if sample_time_ms > offset {
                        break;
                    }
                    if sample.is_sync {
                        seek_frame = Some(idx as u32);
                        seek_time_ms = sample_time_ms;
                    }
                }
            } else if let Some(mp4) = &mp4_context
                && let Some(ati) = audio_track_id
                && let Some(trk) = mp4.tracks().get(&ati)
            {
                // Without a video track, snap to the start of the audio sample
                // the seek target falls into instead.
                for sample in trk.samples.iter() {
                    let sample_time_ms =
                        sample.decode_timestamp as f64 * 1000.0 / sample.timescale as f64;
                    if sample_time_ms > offset {
                        break;
                    }
                    seek_time_ms = sample_time_ms;
                }
            }

            // Find the first audio sample at or after the seek target time.
            let mut seek_audio_sample: u32 = 0;
            if let Some(mp4) = &mp4_context
                && let Some(ati) = audio_track_id
                && let Some(trk) = mp4.tracks().get(&ati)
            {
                // If the seek target is past the end of the audio track - it can
                // be shorter than the video one - then all of it has been played.
                seek_audio_sample = trk.samples.len() as u32;
                for (idx, sample) in trk.samples.iter().enumerate() {
                    let sample_time_ms =
                        sample.decode_timestamp as f64 * 1000.0 / sample.timescale as f64;
                    if sample_time_ms >= seek_time_ms {
                        seek_audio_sample = idx as u32;
                        break;
                    }
                }
            }

            if let Some(NetStreamType::F4v {
                next_frame,
                next_audio_sample,
                next_fed_audio_sample,
                ..
            }) = &mut *source.stream_type.borrow_mut()
            {
                *next_frame = seek_frame.unwrap_or(0);
                *next_audio_sample = seek_audio_sample;
                *next_fed_audio_sample = seek_audio_sample;
            }
            source.stream_time.set(seek_time_ms);
        }

        if let Some(NetStreamKind::Avm2(_)) = self.0.avm_object.get() {
            self.trigger_status_event(
                context,
                [
                    ("description", "Seek Complete -1"),
                    ("level", "status"),
                    ("code", "NetStream.Seek.Complete"),
                ],
            );
        }
    }

    /// Start playing media from this NetStream.
    ///
    /// If `name` is specified, this will also trigger streaming download of
    /// the given resource. Otherwise, the stream will play whatever data is
    /// available in the buffer.
    pub fn play(self, context: &mut UpdateContext<'gc>, name: Option<AvmString<'gc>>) {
        if let Some(name) = name {
            let request = if let Ok(stream_url) = Url::parse(context.root_swf.url())
                .and_then(|url| url.join(name.to_string().as_str()))
            {
                Request::get(stream_url.to_string())
            } else {
                Request::get(name.to_string())
            };
            self.0.url.replace(Some(request.url().to_string()));
            self.source().preload_offset.set(0);
            self.reset_buffer(context);

            let future = crate::loader::load_netstream(context, self, request);

            context.navigator.spawn_future(future);
        }

        self.0.playing.set(true);
        StreamManager::activate(context, self);

        self.trigger_status_event(
            context,
            [("code", "NetStream.Play.Start"), ("level", "status")],
        );
    }

    /// Pause stream playback.
    pub fn pause(self, context: &mut UpdateContext<'gc>, notify: bool) {
        // NOTE: We do not deactivate the stream here as there may be other
        // work to be done at tick time.
        self.0.playing.set(false);

        if notify {
            self.trigger_status_event(
                context,
                [
                    ("description", "Pausing"),
                    ("level", "status"),
                    ("code", "NetStream.Pause.Notify"),
                ],
            );
        }
    }

    /// Resume stream playback.
    pub fn resume(self, context: &mut UpdateContext<'gc>) {
        self.0.playing.set(true);
        StreamManager::activate(context, self);
    }

    /// Resume stream playback if paused, pause otherwise.
    pub fn toggle_paused(self, context: &mut UpdateContext<'gc>) {
        self.0.playing.set(!self.0.playing.get());

        if self.0.playing.get() {
            StreamManager::activate(context, self);
        }
    }

    /// Indicates that this `NetStream`'s audio was detached from a `MovieClip` (AVM1)
    pub fn was_detached(self, context: &mut UpdateContext<'gc>) {
        let source = self.source();
        if let Some(sound_instance) = source.sound_instance.get() {
            context
                .audio_manager
                .stop_sound(context.audio, sound_instance);
        }

        source.audio_stream.replace(None);
        self.set_attached_to(context.gc(), None);
    }

    /// Indicates that this `NetStream`'s audio was attached to a `MovieClip` (AVM1)
    pub fn was_attached(self, context: &mut UpdateContext<'gc>, clip: MovieClip<'gc>) {
        let source = self.source();

        // A `NetStream` cannot be attached to two `MovieClip`s at once.
        // Stop the old sound; the new one will stream at the next tag read.
        // TODO: Change this to have `audio_manager` just switch the sound
        // transforms around
        if let Some(sound_instance) = source.sound_instance.get() {
            context
                .audio_manager
                .stop_sound(context.audio, sound_instance);
        }

        source.audio_stream.replace(None);
        self.set_attached_to(context.gc(), Some(clip));
    }

    /// Process a parsed FLV audio tag.
    ///
    /// `write` must be an active borrow of the current `NetStream`. `slice`
    /// must reference the underlying backing buffer.
    fn flv_audio_tag(
        self,
        slice: &Slice,
        audio_data: FlvAudioData<'_>,
    ) -> Result<(), NetstreamError> {
        let is_aac_sequence_header =
            matches!(audio_data.data, FlvAudioDataType::AacSequenceHeader(_));
        let data = match audio_data.data {
            FlvAudioDataType::Raw(data)
            | FlvAudioDataType::AacSequenceHeader(data)
            | FlvAudioDataType::AacRaw(data) => slice.to_subslice(data),
        };
        let source = self.source();
        let audio_stream = &mut *source.audio_stream.borrow_mut();
        let (substream, sound_stream_info) = match audio_stream {
            Some(audio_stream) => audio_stream,
            audio_stream => {
                // None
                let substream = Substream::new(slice.buffer().clone());
                let swf_format = SoundFormat {
                    compression: match audio_data.format {
                        FlvSoundFormat::LinearPCMPlatformEndian => {
                            AudioCompression::UncompressedUnknownEndian
                        }
                        FlvSoundFormat::Adpcm => AudioCompression::Adpcm,
                        FlvSoundFormat::MP3 => AudioCompression::Mp3,
                        FlvSoundFormat::LinearPCMLittleEndian => AudioCompression::Uncompressed,
                        FlvSoundFormat::Nellymoser16kHz => AudioCompression::Nellymoser16Khz,
                        FlvSoundFormat::Nellymoser8kHz => AudioCompression::Nellymoser8Khz,
                        FlvSoundFormat::Nellymoser => AudioCompression::Nellymoser,
                        FlvSoundFormat::G711ALawPCM => AudioCompression::G711ALawPCM,
                        FlvSoundFormat::G711MuLawPCM => AudioCompression::G711MuLawPCM,
                        FlvSoundFormat::Aac => AudioCompression::Aac,
                        FlvSoundFormat::Speex => AudioCompression::Speex,
                        FlvSoundFormat::MP38kHz => AudioCompression::Mp3,
                        FlvSoundFormat::DeviceSpecific => return Err(NetstreamError::UnknownCodec),
                    },
                    sample_rate: match (audio_data.format, audio_data.rate) {
                        (FlvSoundFormat::G711ALawPCM, _)
                        | (FlvSoundFormat::G711MuLawPCM, _)
                        | (FlvSoundFormat::MP38kHz, _) => 8_000,
                        (_, FlvSoundRate::R5_500) => 5_500,
                        (_, FlvSoundRate::R11_000) => 11_000,
                        (_, FlvSoundRate::R22_000) => 22_000,
                        (_, FlvSoundRate::R44_000) => 44_000,
                    },
                    is_stereo: match audio_data.sound_type {
                        FlvSoundType::Mono => false,
                        FlvSoundType::Stereo => true,
                    },
                    is_16_bit: match audio_data.size {
                        FlvSoundSize::Bits8 => false,
                        FlvSoundSize::Bits16 => true,
                    },
                };

                let sound_stream_head = SoundStreamInfo {
                    wrapping: SoundStreamWrapping::Unwrapped,
                    stream_format: swf_format,
                    num_samples_per_block: 0,
                    latency_seek: 0,
                    extra_data: None,
                };

                audio_stream.insert((substream, sound_stream_head))
            }
        };

        // An AAC sequence header carries the decoder configuration
        // (`AudioSpecificConfig`), not playable audio. We demux it out-of-band
        // into the stream info instead of appending it to the audio substream,
        // so the decoder only ever sees raw AAC access units and never has to
        // deal with FLV's packet framing.
        //
        // The decoder reads this config once, when it's constructed. A re-sent
        // header just refreshes the field (a no-op for the identical configs FLV
        // actually uses); a genuine mid-stream config *change* is not supported,
        // but doesn't occur in practice.
        if is_aac_sequence_header {
            sound_stream_info.extra_data = Some((*data.data()).into());
            return Ok(());
        }

        if substream
            .last_chunk()
            .map(|lc| lc.end() > data.start())
            .unwrap_or(false)
        {
            // Reject repeats of existing tags.
            // We need to do this because of lookahead - we will
            // encounter the same audio tag multiple times as we buffer
            // a few ahead for the audio backend.
            // This assumes that tags are processed in-order - which
            // should always be the case. Seeks should cancel the audio
            // stream before processing new tags.
            return Ok(());
        }

        Ok(substream.append(data)?)
    }

    /// Determine if the given sound is currently playing.
    fn sound_currently_playing(
        context: &mut UpdateContext<'gc>,
        sound: Option<SoundInstanceHandle>,
    ) -> bool {
        sound
            .map(|si| context.audio.is_sound_playing(si))
            .unwrap_or(false)
    }

    /// Clean up after a sound instance that has finished playing.
    ///
    /// Generally speaking, streams are only to be used once. However, the
    /// audio backend will only retain information about sounds that are
    /// currently playing, so if the sound has finished since the last tick, we
    /// need to restart it.
    ///
    /// Intended to be called at the start of tag processing, before any new
    /// audio data has been streamed.
    fn cleanup_sound_stream(self, context: &mut UpdateContext<'gc>) {
        let source = self.source();
        if !Self::sound_currently_playing(context, source.sound_instance.get()) {
            source.audio_stream.replace(None);
            source.sound_instance.set(None);
        }
    }

    /// Ensure that if we have queued up audio into a sound stream, that said
    /// stream gets sent over to the audio backend.
    ///
    /// Intended to be called at the end of tag processing. Audio processing
    /// should occur only after a minimum number of tags have been processed to
    /// avoid audio underruns.
    fn commit_sound_stream(self, context: &mut UpdateContext<'gc>) -> Result<(), NetstreamError> {
        let source = self.source();
        if !Self::sound_currently_playing(context, source.sound_instance.get())
            && let Some((substream, sound_stream_head)) = &mut *source.audio_stream.borrow_mut()
        {
            let sound_instance = if let Some(mc) = self.0.attached_to.get() {
                context.audio_manager.start_substream(
                    context.audio,
                    substream.clone(),
                    mc,
                    sound_stream_head,
                )?
            } else {
                context
                    .audio
                    .start_substream(substream.clone(), sound_stream_head)?
            };
            source.sound_instance.set(Some(sound_instance));
        }

        Ok(())
    }

    /// Attempt to sniff the stream type from data in the buffer.
    ///
    /// Returns true if the stream type was successfully sniffed. False
    /// indicates that there is either not enough data in the buffer, or the
    /// data is of an unrecognized format. This should be used as a signal to
    /// stop stream processing until new data has been retrieved.
    pub fn sniff_stream_type(self, context: &mut UpdateContext<'gc>) -> bool {
        let source = self.source();
        let slice = source.buffer.borrow().to_full_slice();
        let buffer = slice.data();

        // A nonzero preload offset indicates that we tried and failed to
        // sniff the container format, so in that case do not process the
        // stream anymore.
        if source.preload_offset.get() > 0 {
            return false;
        }

        if buffer.len() < 8 {
            return false;
        }

        match buffer.get(0..8) {
            // Only version 1 is valid.
            Some([b'F', b'L', b'V', 1, _, _, _, _]) => {
                let mut reader = FlvReader::from_parts(&buffer, source.offset.get());
                match FlvHeader::parse(&mut reader) {
                    Ok(header) => {
                        source.offset.set(reader.into_parts().1);
                        source.preload_offset.set(source.offset.get());
                        source.stream_type.replace(Some(NetStreamType::Flv {
                            header,
                            video_stream: None,
                            frame_id: 0,
                        }));
                        true
                    }
                    Err(FlvError::EndOfData) => false,
                    Err(e) => {
                        //TODO: Fire an error event to AS & stop playing too
                        tracing::error!("FLV header parsing failed: {}", e);
                        source.preload_offset.set(3);
                        false
                    }
                }
            }
            // Video File Format Specification Version 10, page 32
            // Flash Player expects a valid F4V file to begin with the one of the following top-level boxes:
            //  - ftyp (see “ftyp box” on page 18)
            //  - moov (see “moov box” on page 19)
            //  - mdat (see “mdat box” on page 32)
            // And the first 4 bytes are the length of the first box.
            Some([_, _, _, _, b'f', b't', b'y', b'p'])
            | Some([_, _, _, _, b'm', b'o', b'o', b'v'])
            | Some([_, _, _, _, b'm', b'd', b'a', b't']) => {
                source.stream_type.replace(Some(NetStreamType::F4v {
                    context: None,
                    video_track_id: None,
                    video_codec: None,
                    audio_track_id: None,
                    audio_compression: None,
                    video_stream: None,
                    next_frame: 0,
                    next_audio_sample: 0,
                    next_fed_audio_sample: 0,
                }));
                true
            }
            Some(magic) => {
                //Unrecognized signature
                //TODO: Fire an error event to AS & stop playing too
                tracing::error!("Unrecognized file signature: {:?}", magic);
                source.preload_offset.set(3);
                if let Some(url) = &*self.0.url.borrow() {
                    if url.is_empty() {
                        return false;
                    }
                    let parsed_url = match context.navigator.resolve_url(url) {
                        Ok(parsed_url) => parsed_url,
                        Err(e) => {
                            tracing::error!(
                                "Could not parse URL because of {}, the corrupt URL was: {}",
                                e,
                                url
                            );
                            return false;
                        }
                    };
                    context.ui.display_unsupported_video(parsed_url);
                }
                false
            }
            None => false, //Data not yet loaded
        }
    }

    /// Process a parsed FLV video tag.
    ///
    /// `write` must be an active borrow of the current `NetStream`. `slice`
    /// must reference the underlying backing buffer.
    ///
    /// `tag_needs_preloading` indicates that this video tag has not been
    /// encountered before.
    fn flv_video_tag(
        self,
        context: &mut UpdateContext<'gc>,
        slice: &Slice,
        video_data: FlvVideoData<'_>,
        tag_needs_preloading: bool,
    ) {
        let source = self.source();
        let Some(NetStreamType::Flv {
            video_stream: video_handle,
            frame_id,
            ..
        }) = *source.stream_type.borrow()
        else {
            unreachable!();
        };
        let codec = VideoCodec::from_u8(video_data.codec_id as u8);
        let buffer = slice.data();

        match (video_handle, codec, video_data.data) {
            (
                maybe_video_handle,
                Some(codec),
                FlvVideoPacket::Data(mut data)
                | FlvVideoPacket::Vp6Data {
                    hadjust: _,
                    vadjust: _,
                    mut data,
                },
            ) => {
                //Some movies don't actually have metadata, so let's register a
                //dummy stream just in case. All the actual data in the registration
                //is lies, of course.
                let video_handle = match maybe_video_handle {
                    Some(stream) => stream,
                    None => {
                        match context.video.register_video_stream(
                            1,
                            (8, 8),
                            codec,
                            VideoDeblocking::UseVideoPacketValue,
                        ) {
                            Ok(new_handle) => {
                                match &mut *source.stream_type.borrow_mut() {
                                    Some(NetStreamType::Flv { video_stream, .. }) => {
                                        *video_stream = Some(new_handle)
                                    }
                                    _ => unreachable!(),
                                }

                                new_handle
                            }
                            Err(e) => {
                                tracing::error!(
                                    "Got error when registering FLV video stream: {}",
                                    e
                                );
                                return; //TODO: This originally breaks and halts tag processing
                            }
                        }
                    }
                };

                if codec == VideoCodec::ScreenVideo || codec == VideoCodec::ScreenVideoV2 {
                    // ScreenVideo streams consider the FLV
                    // video data byte to be integral to their
                    // own bitstream.
                    let offset = data.as_ptr() as usize - buffer.as_ptr() as usize;
                    let len = data.len();
                    data = buffer
                        .get(offset - 1..offset + len)
                        .expect("screenvideo flvs have video data bytes");
                }

                // NOTE: Currently, no implementation of the decoder backend actually requires
                if tag_needs_preloading {
                    let encoded_frame = EncodedFrame {
                        codec,
                        data, //TODO: ScreenVideo's decoder wants the FLV header bytes
                        frame_id,
                    };

                    if let Err(e) = context
                        .video
                        .preload_video_stream_frame(video_handle, encoded_frame)
                    {
                        tracing::error!("Preloading video frame {} failed: {}", frame_id, e);
                    }
                }

                let encoded_frame = EncodedFrame {
                    codec,
                    data, //TODO: ScreenVideo's decoder wants the FLV header bytes
                    frame_id,
                };

                match context.video.decode_video_stream_frame(
                    video_handle,
                    encoded_frame,
                    context.renderer,
                ) {
                    Ok(bitmap_info) => {
                        self.0.last_decoded_bitmap.replace(Some(bitmap_info));
                        if let Some(mc) = self.0.attached_to.get() {
                            mc.invalidate_cached_bitmap();
                            *context.needs_render = true;
                        }
                    }
                    Err(e) => {
                        tracing::error!("Decoding video frame {} failed: {}", frame_id, e);
                    }
                }
            }
            (_, _, FlvVideoPacket::CommandFrame(_command)) => {
                tracing::warn!("Stub: FLV command frame processing")
            }
            (Some(video_handle), _, FlvVideoPacket::AvcSequenceHeader(data)) => {
                match context
                    .video
                    .configure_video_stream_decoder(video_handle, data)
                {
                    Ok(_) => {}
                    Err(e) => {
                        tracing::error!("Configuring video decoder {} failed: {}", frame_id, e);
                    }
                }
            }
            (
                Some(video_handle),
                Some(codec),
                FlvVideoPacket::AvcNalu {
                    composition_time_offset: _,
                    data,
                },
            ) => {
                let encoded_frame = EncodedFrame {
                    codec,
                    data,
                    frame_id,
                };

                match context.video.decode_video_stream_frame(
                    video_handle,
                    encoded_frame,
                    context.renderer,
                ) {
                    Ok(bitmap_info) => {
                        self.0.last_decoded_bitmap.replace(Some(bitmap_info));
                        if let Some(mc) = self.0.attached_to.get() {
                            mc.invalidate_cached_bitmap();
                            *context.needs_render = true;
                        }
                    }
                    Err(e) => {
                        tracing::error!("Decoding video frame {} failed: {}", frame_id, e);
                    }
                }
            }
            (_, _, FlvVideoPacket::AvcEndOfSequence) => {
                tracing::warn!("Stub: FLV AVC/H.264 End of Sequence processing")
            }
            (_, None, _) => {
                tracing::error!(
                    "FLV video tag has invalid codec id {}",
                    video_data.codec_id as u8
                )
            }
            (None, _, _) => {
                tracing::error!("No video handle")
            }
        }

        match &mut *source.stream_type.borrow_mut() {
            Some(NetStreamType::Flv { frame_id, .. }) => *frame_id += 1,
            _ => unreachable!(),
        };
    }

    /// Process a parsed FLV script tag.
    ///
    /// This function attempts to borrow the current `NetStream`, you must drop
    /// any existing borrows and pick them back up when you're done.
    ///
    /// `tag_needs_preloading` indicates that this script tag has not been
    /// encountered before.
    fn flv_script_tag(
        self,
        context: &mut UpdateContext<'gc>,
        script_data: FlvScriptData<'_>,
        tag_needs_preloading: bool,
    ) {
        let source = self.source();
        let has_stream_already = match &*source.stream_type.borrow() {
            Some(NetStreamType::Flv { video_stream, .. }) => video_stream.is_some(),
            _ => unreachable!(),
        };

        let mut width = None;
        let mut height = None;
        let mut video_codec_id = None;
        let mut frame_rate = None;
        let mut duration = None;

        for var in script_data.0 {
            if var.name == b"onMetaData" && !has_stream_already {
                match var.data.clone() {
                    FlvValue::Object(subvars) | FlvValue::EcmaArray(subvars) => {
                        for subvar in subvars {
                            match (subvar.name, subvar.data) {
                                (b"width", FlvValue::Number(val)) => width = Some(val),
                                (b"height", FlvValue::Number(val)) => height = Some(val),
                                (b"videocodecid", FlvValue::Number(val)) => {
                                    video_codec_id = Some(val)
                                }
                                (b"framerate", FlvValue::Number(val)) => frame_rate = Some(val),
                                (b"duration", FlvValue::Number(val)) => duration = Some(val),
                                _ => {}
                            }
                        }
                    }
                    _ => tracing::error!("Invalid FLV metadata tag!"),
                }
            }
            let avm_object = self.0.avm_object.get();
            // This is necessary because the script callback functions can call back into
            // these methods, (e.g. NetStream::play), so we need to avoid holding a borrow
            // while the script data is being handled.
            let _ = self.handle_script_data(avm_object, context, var.name, var.data);
            // Any errors while trying to lookup or call AVM2 properties are silently swallowed.
        }

        if tag_needs_preloading
            && let (
                Some(width),
                Some(height),
                Some(video_codec_id),
                Some(frame_rate),
                Some(duration),
            ) = (width, height, video_codec_id, frame_rate, duration)
        {
            let num_frames = frame_rate * duration;
            if let Some(video_codec) = VideoCodec::from_u8(video_codec_id as u8) {
                match context.video.register_video_stream(
                    num_frames as u32,
                    (width as u16, height as u16),
                    video_codec,
                    VideoDeblocking::UseVideoPacketValue,
                ) {
                    Ok(stream_handle) => match &mut *source.stream_type.borrow_mut() {
                        Some(NetStreamType::Flv { video_stream, .. }) => {
                            *video_stream = Some(stream_handle)
                        }
                        _ => unreachable!(),
                    },
                    Err(e) => {
                        tracing::error!("Got error when registering FLV video stream: {}", e)
                    }
                }
            } else {
                tracing::error!("FLV video stream has invalid codec ID {}", video_codec_id);
            }
        }
    }

    /// Parse the F4V (MP4) container metadata and select the tracks to play,
    /// if not done already and enough of the stream has been buffered.
    ///
    /// `slice` must reference the full stream buffer. The current stream type
    /// must be `NetStreamType::F4v`.
    ///
    /// Returns `true` if the parsed context is available.
    fn f4v_parse_context(self, slice: &Slice) -> bool {
        let source = self.source();
        let buffer = slice.data();
        let Some(NetStreamType::F4v {
            context: media_context,
            video_track_id,
            video_codec,
            audio_track_id,
            audio_compression,
            ..
        }) = &mut *source.stream_type.borrow_mut()
        else {
            unreachable!()
        };

        if media_context.is_none() && buffer.len() > source.preload_offset.get() {
            // Walk the top-level boxes with re_mp4's own header parser, advancing
            // only past boxes that are fully buffered. `BoxHeader::read` errors out
            // once fewer than a header's worth of bytes remain, and `skip_box` seeks
            // to the box end (a `Cursor` happily seeks past the buffer, so we treat
            // an out-of-bounds position as "not yet complete").
            let mut cursor = Cursor::new(&buffer[..]);
            let mut complete_boxes_len = 0;

            while let Ok(header) = re_mp4::BoxHeader::read(&mut cursor) {
                // A zero size means "extends to end of file"; in a partial stream
                // that box can never be considered complete, so stop here.
                if header.size == 0 || re_mp4::skip_box(&mut cursor, header.size).is_err() {
                    break;
                }

                let box_end = cursor.position() as usize;
                if box_end > buffer.len() {
                    break;
                }
                complete_boxes_len = box_end;
            }

            match re_mp4::Mp4::read_bytes(&buffer[..complete_boxes_len]) {
                Ok(mp4) => {
                    // `Track::kind` is only set for the sample entries `re_mp4`
                    // parses, so it is `None` for the VP6 and `.mp3` ones. Pick
                    // the tracks by their sample entry instead.
                    for (i, trak) in mp4.tracks().iter() {
                        let stsd = &trak.trak(&mp4).mdia.minf.stbl.stsd.contents;

                        if let Some(codec) = f4v_video_codec(stsd) {
                            if video_track_id.is_none() {
                                *video_track_id = Some(*i);
                                *video_codec = Some(codec);
                            }
                        } else if let Some(compression) = f4v_audio_compression(stsd) {
                            if audio_track_id.is_none() {
                                *audio_track_id = Some(*i);
                                *audio_compression = Some(compression);
                            }
                        } else if !matches!(trak.kind, Some(re_mp4::TrackKind::Subtitle)) {
                            // `codec_string` is `None` for every entry `re_mp4`
                            // doesn't parse, so name the sample entry itself.
                            tracing::warn!(
                                "Ignoring F4V track {} with an unsupported {} sample entry",
                                i,
                                f4v_sample_entry_name(stsd)
                            );
                        }
                    }

                    media_context.replace(Rc::new(mp4));
                }
                Err(_) => {
                    // moov box not yet fully buffered; skip until more data arrives.
                    source.preload_offset.set(buffer.len());
                }
            }
        }

        media_context.is_some()
    }

    /// Decode the F4V video track's samples up to `max_time` (in ms).
    ///
    /// `slice` must reference the full stream buffer. The current stream type
    /// must be `NetStreamType::F4v` with an already parsed context.
    ///
    /// Returns `Exhausted` if there is no video track, or if every sample of it
    /// has been decoded.
    fn f4v_advance_video(
        self,
        context: &mut UpdateContext<'gc>,
        slice: &Slice,
        max_time: f64,
    ) -> F4vTrackStatus {
        let source = self.source();
        let buffer = slice.data();
        // Copy out what we need without holding the borrow alive; the updated
        // `video_stream` and `next_frame` are written back at the end.
        let (mp4, video_track_id, video_codec, mut video_stream, mut next_frame) =
            match &*source.stream_type.borrow() {
                Some(NetStreamType::F4v {
                    context: Some(mp4),
                    video_track_id,
                    video_codec,
                    video_stream,
                    next_frame,
                    ..
                }) => (
                    mp4.clone(),
                    *video_track_id,
                    *video_codec,
                    *video_stream,
                    *next_frame,
                ),
                _ => unreachable!(),
            };

        // Both are set together when the track is selected.
        let (Some(vti), Some(codec)) = (video_track_id, video_codec) else {
            return F4vTrackStatus::Exhausted;
        };
        // `vti` was taken from this same immutable `Rc<Mp4>` context's
        // track map, so the lookup always succeeds.
        let trk = mp4.tracks().get(&vti).unwrap();

        // Ensure the video stream is registered before the decode loop.
        if video_stream.is_none() {
            match context.video.register_video_stream(
                1,
                (trk.width, trk.height),
                codec,
                VideoDeblocking::UseVideoPacketValue,
            ) {
                Ok(new_handle) => {
                    video_stream = Some(new_handle);
                    // Only H.264 is configured out-of-band, from the `avcC` box of
                    // its `Avc1` sample entry. VP6 carries all the decoder needs in
                    // the frames themselves, just as it does in FLVs.
                    if codec == VideoCodec::H264 {
                        // The track was only selected as `video_track_id` after
                        // confirming its sample description is `Avc1`, for which
                        // `raw_codec_config` always returns `Some`.
                        let ccfg = trk.raw_codec_config(&mp4).unwrap();
                        if let Err(e) = context
                            .video
                            .configure_video_stream_decoder(new_handle, &ccfg)
                        {
                            tracing::error!("Failed to configure H.264 decoder: {}", e);
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Got error when registering F4V video stream: {}", e);
                }
            }
        }

        let status = if let Some(video_handle) = video_stream {
            // When lagging by more than 500 ms, jump to the latest keyframe within
            // the current tick window rather than decoding every intermediate frame.
            // H.264 frames between keyframes cannot be safely skipped without
            // resetting decoder state, so we seek to the nearest sync sample instead.
            if let Some(first_smpl) = trk.samples.get(next_frame as usize) {
                let first_time_ms =
                    first_smpl.decode_timestamp as f64 * 1000.0 / first_smpl.timescale as f64;
                if first_time_ms + 500.0 < max_time {
                    let skip_to = trk
                        .samples
                        .iter()
                        .enumerate()
                        .skip(next_frame as usize)
                        .filter(|(_, s)| {
                            let t = s.decode_timestamp as f64 * 1000.0 / s.timescale as f64;
                            s.is_sync && t <= max_time
                        })
                        .map(|(i, _)| i)
                        .next_back();
                    if let Some(idx) = skip_to {
                        next_frame = idx as u32;
                    }
                }
            }

            loop {
                let sample_id = next_frame;
                let Some(smpl) = trk.samples.get(sample_id as usize) else {
                    break F4vTrackStatus::Exhausted;
                };

                let sample_time_ms = smpl.decode_timestamp as f64 * 1000.0 / smpl.timescale as f64;
                if sample_time_ms > max_time {
                    break F4vTrackStatus::Ready;
                }

                let offs = smpl.offset as usize;
                let siz = smpl.size as usize;

                if buffer.len() < offs + siz {
                    break F4vTrackStatus::Buffering(sample_time_ms);
                }
                next_frame += 1;

                let encoded_frame = EncodedFrame {
                    codec,
                    data: buffer[offs..offs + siz].as_ref(),
                    frame_id: sample_id,
                };

                match context.video.decode_video_stream_frame(
                    video_handle,
                    encoded_frame,
                    context.renderer,
                ) {
                    Ok(frame) => {
                        self.0.last_decoded_bitmap.replace(Some(frame));
                        if let Some(mc) = self.0.attached_to.get() {
                            mc.invalidate_cached_bitmap();
                            *context.needs_render = true;
                        }
                    }
                    Err(e) => {
                        tracing::error!("Decoding video frame {} failed: {}", sample_id, e);
                    }
                }
            }
        } else {
            F4vTrackStatus::Ready
        };

        if let Some(NetStreamType::F4v {
            video_stream: vs,
            next_frame: nf,
            ..
        }) = &mut *source.stream_type.borrow_mut()
        {
            *vs = video_stream;
            *nf = next_frame;
        }

        status
    }

    /// Feed the F4V audio track's samples up to `F4V_AUDIO_LOOKAHEAD_MS`
    /// past `max_time` (in ms) into the audio substream, creating it first if
    /// needed.
    ///
    /// `slice` must reference the full stream buffer. The current stream type
    /// must be `NetStreamType::F4v` with an already parsed context.
    ///
    /// Returns `Exhausted` if there is no audio track, or if every sample of it
    /// has been reached by `max_time`.
    fn f4v_advance_audio(self, slice: &Slice, max_time: f64) -> F4vTrackStatus {
        let source = self.source();
        // As in `f4v_advance_video`, the sample indices are written back at the end.
        let (
            mp4,
            audio_track_id,
            audio_compression,
            mut next_audio_sample,
            mut next_fed_audio_sample,
        ) = match &*source.stream_type.borrow() {
            Some(NetStreamType::F4v {
                context: Some(mp4),
                audio_track_id,
                audio_compression,
                next_audio_sample,
                next_fed_audio_sample,
                ..
            }) => (
                mp4.clone(),
                *audio_track_id,
                *audio_compression,
                *next_audio_sample,
                *next_fed_audio_sample,
            ),
            _ => unreachable!(),
        };

        // Both are set together when the track is selected.
        let (Some(ati), Some(compression)) = (audio_track_id, audio_compression) else {
            return F4vTrackStatus::Exhausted;
        };
        // As with the video track, `ati` indexes this same immutable context,
        // so the lookup always succeeds.
        let audio_trk = mp4.tracks().get(&ati).unwrap();

        // Initialize audio stream on first use, or after the previous one ended.
        // Once the whole track has been fed, there is nothing left to play, so
        // don't keep making empty substreams - and starting empty sounds from
        // them - on every tick for the rest of the stream.
        if source.audio_stream.borrow().is_none()
            && (next_fed_audio_sample as usize) < audio_trk.samples.len()
        {
            let stsd = &audio_trk.trak(&mp4).mdia.minf.stbl.stsd.contents;
            let (swf_format, extra_data) = match (compression, stsd) {
                (AudioCompression::Aac, re_mp4::StsdBoxContent::Mp4a(mp4a)) => {
                    // The track is only selected as the audio one once its
                    // `esds` box has been found.
                    let esds = mp4a.esds.as_ref().unwrap();
                    let ds = &esds.es_desc.dec_config.dec_specific;
                    // Reconstruct the two-byte AudioSpecificConfig from the
                    // `esds` box and hand it to the decoder out-of-band via
                    // `SoundStreamInfo::extra_data`. The substream itself then
                    // carries nothing but raw AAC access units.
                    let asc: [u8; 2] = [
                        (ds.profile << 3) | (ds.freq_index >> 1),
                        ((ds.freq_index & 1) << 7) | (ds.chan_conf << 3),
                    ];
                    (
                        SoundFormat {
                            compression: AudioCompression::Aac,
                            sample_rate: mp4a.samplerate.value(),
                            is_stereo: mp4a.channelcount == 2,
                            is_16_bit: true,
                        },
                        Some(asc.into()),
                    )
                }
                (AudioCompression::Mp3, _) => (
                    SoundFormat {
                        compression: AudioCompression::Mp3,
                        // `re_mp4` doesn't parse the `.mp3` sample entry, so
                        // these are placeholders. The MP3 decoder takes the
                        // real rate and channel count from the bitstream,
                        // and ignores what is declared here.
                        sample_rate: 44100,
                        is_stereo: true,
                        is_16_bit: true,
                    },
                    None,
                ),
                // `f4v_audio_compression` yields nothing else.
                _ => unreachable!(),
            };

            let sound_stream_info = SoundStreamInfo {
                wrapping: SoundStreamWrapping::Unwrapped,
                stream_format: swf_format,
                num_samples_per_block: 0,
                latency_seek: 0,
                extra_data,
            };
            // Draw the samples straight out of the MP4 buffer; no separate
            // buffer and no FLV-style packet framing.
            let substream = Substream::new(slice.buffer().clone());
            *source.audio_stream.borrow_mut() = Some((substream, sound_stream_info));

            // The lookahead fed into the previous substream (if any) may not
            // have been played, so start over from the stream time, just like
            // FLVs re-read their lookahead tags.
            next_fed_audio_sample = next_audio_sample;
        }

        {
            let mut audio_stream = source.audio_stream.borrow_mut();
            if let Some((substream, _)) = &mut *audio_stream {
                // Feed audio samples up to the lookahead limit.
                while let Some(smpl) = audio_trk.samples.get(next_fed_audio_sample as usize) {
                    let sample_time_ms =
                        smpl.decode_timestamp as f64 * 1000.0 / smpl.timescale as f64;
                    if sample_time_ms > max_time + F4V_AUDIO_LOOKAHEAD_MS {
                        break;
                    }
                    let offs = smpl.offset as usize;
                    let siz = smpl.size as usize;
                    // Wait for the sample to be downloaded instead of skipping it.
                    let Some(audio_slice) = slice.get(offs..offs + siz) else {
                        break;
                    };
                    next_fed_audio_sample += 1;
                    // Append the raw AAC access unit directly from the MP4 buffer.
                    let _ = substream.append(audio_slice);
                }
            }
        }

        // Advance over the fed samples that the stream time has reached.
        while next_audio_sample < next_fed_audio_sample {
            let smpl = &audio_trk.samples[next_audio_sample as usize];
            let sample_time_ms = smpl.decode_timestamp as f64 * 1000.0 / smpl.timescale as f64;
            if sample_time_ms > max_time {
                break;
            }
            next_audio_sample += 1;
        }

        if let Some(NetStreamType::F4v {
            next_audio_sample: nas,
            next_fed_audio_sample: nfas,
            ..
        }) = &mut *source.stream_type.borrow_mut()
        {
            *nas = next_audio_sample;
            *nfas = next_fed_audio_sample;
        }

        match audio_trk.samples.get(next_audio_sample as usize) {
            None => F4vTrackStatus::Exhausted,
            // The stream time has reached a sample that couldn't be fed yet.
            Some(smpl) if next_audio_sample == next_fed_audio_sample => {
                let sample_time_ms = smpl.decode_timestamp as f64 * 1000.0 / smpl.timescale as f64;
                if sample_time_ms <= max_time {
                    F4vTrackStatus::Buffering(sample_time_ms)
                } else {
                    F4vTrackStatus::Ready
                }
            }
            Some(_) => F4vTrackStatus::Ready,
        }
    }

    /// Process stream data.
    ///
    /// `dt` is the elapsed time since the last tick.
    pub fn tick(self, context: &mut UpdateContext<'gc>, dt: FloatDuration) {
        let source = self.source();
        let seek_offset = source.queued_seek_time.take();
        if let Some(offset) = seek_offset {
            self.execute_seek(context, offset);
        }

        // Paused streams deactivate themselves after seek processing.
        if !self.0.playing.get() {
            StreamManager::deactivate(context, self);
            return;
        }

        // Ensure the container stream type is known before continuing.
        if source.stream_type.borrow().is_none() && !self.sniff_stream_type(context) {
            return;
        }

        self.cleanup_sound_stream(context);
        let slice = source.buffer.borrow().to_full_slice();
        let buffer = slice.data();

        let mut max_time = source.stream_time.get() + dt.as_millis();
        let mut buffer_underrun = false;
        let mut error = false;
        let mut max_lookahead_audio_tags = 5;
        let mut is_lookahead_tag = false;

        // At this point we should know our stream type.
        if matches!(
            &*source.stream_type.borrow(),
            Some(NetStreamType::Flv { .. })
        ) {
            let mut reader = FlvReader::from_parts(&buffer, source.offset.get());

            loop {
                let tag = FlvTag::parse(&mut reader);
                if let Err(e) = tag {
                    // `is_lookahead_tag` gets set once we start reading tags
                    // after the end & won't ever be set back. We don't want
                    // error states or playback ending to trip until we run
                    // those tags "for realsies"
                    if !is_lookahead_tag && matches!(e, FlvError::EndOfData) {
                        buffer_underrun = true;
                    } else if !is_lookahead_tag {
                        //Corrupt tag or out of data
                        tracing::error!("FLV tag parsing failed: {}", e);
                        error = true;
                    }

                    break;
                }

                let tag = tag.expect("valid tag");
                is_lookahead_tag = tag.timestamp as f64 >= max_time; //FLV timestamps are also ms
                if is_lookahead_tag && max_lookahead_audio_tags == 0 {
                    break;
                }

                let tag_needs_preloading = reader.stream_position().expect("valid position")
                    as usize
                    >= source.preload_offset.get();

                match tag.data {
                    FlvTagData::Audio(audio_data) => {
                        if is_lookahead_tag {
                            max_lookahead_audio_tags -= 1;
                        }

                        if let Err(e) = self.flv_audio_tag(&slice, audio_data) {
                            //TODO: Fire an error event at AS.
                            tracing::error!("Error committing sound stream: {}", e);
                        }
                    }
                    FlvTagData::Video(video_data) if !is_lookahead_tag => {
                        self.flv_video_tag(context, &slice, video_data, tag_needs_preloading)
                    }
                    FlvTagData::Script(script_data) if !is_lookahead_tag => {
                        self.flv_script_tag(context, script_data, tag_needs_preloading);
                    }
                    FlvTagData::Invalid(e) => {
                        tracing::error!("FLV data parsing failed: {}", e)
                    }
                    FlvTagData::Video(_) | FlvTagData::Script(_) => {}
                }

                if !is_lookahead_tag {
                    let offset = reader
                        .stream_position()
                        .expect("FLV reader stream position")
                        as usize;
                    source.offset.set(offset);
                    source
                        .preload_offset
                        .set(max(source.offset.get(), source.preload_offset.get()));
                }
            }
        }

        if matches!(
            &*source.stream_type.borrow(),
            Some(NetStreamType::F4v { .. })
        ) {
            if !self.f4v_parse_context(&slice) {
                return;
            }

            // Hold the stream time at the first sample that hasn't been
            // downloaded yet, instead of letting it run ahead of the data.
            let video_status = self.f4v_advance_video(context, &slice, max_time);
            if let F4vTrackStatus::Buffering(time) = video_status {
                max_time = max_time.min(time);
            }
            let audio_status = self.f4v_advance_audio(&slice, max_time);
            if let F4vTrackStatus::Buffering(time) = audio_status {
                max_time = max_time.min(time);
            }

            if matches!(video_status, F4vTrackStatus::Buffering(_))
                || matches!(audio_status, F4vTrackStatus::Buffering(_))
            {
                // Don't let the audio play on through its lookahead while the
                // stream time is held. Once the data has arrived, a new substream
                // is started from the held stream time, in sync with the video.
                if let Some(sound) = source.sound_instance.get() {
                    context.stop_sound(sound);
                    context.audio.stop_sound(sound);
                    source.sound_instance.set(None);
                }
                source.audio_stream.replace(None);
            }

            // Signal buffer underrun only when every present track is exhausted,
            // so audio-only or video-only completion doesn't cut the other track short.
            if matches!(video_status, F4vTrackStatus::Exhausted)
                && matches!(audio_status, F4vTrackStatus::Exhausted)
            {
                buffer_underrun = true;
            }
        }

        source.stream_time.set(max_time);
        if let Err(e) = self.commit_sound_stream(context) {
            //TODO: Fire an error event at AS.
            tracing::error!("Error committing sound stream: {}", e);
        }

        if buffer_underrun {
            let is_end_of_video = source.expected_length.get().is_none();

            self.trigger_status_event(
                context,
                [("code", "NetStream.Buffer.Flush"), ("level", "status")],
            );

            if is_end_of_video {
                self.trigger_status_event(
                    context,
                    [("code", "NetStream.Play.Stop"), ("level", "status")],
                );
            }

            // Check if AVM code in the event handler invoked stream.play() and replaced the source.
            if Gc::ptr_eq(source, self.source()) {
                self.trigger_status_event(
                    context,
                    [("code", "NetStream.Buffer.Empty"), ("level", "status")],
                );

                if is_end_of_video {
                    self.pause(context, false);
                }
            }
        }

        if error {
            //TODO: Fire an error event at AS.
            self.pause(context, false);
        }
    }

    pub fn last_decoded_bitmap(self) -> Option<BitmapInfo> {
        self.0.last_decoded_bitmap.borrow().clone()
    }

    /// Trigger a status event on the stream.
    pub fn trigger_status_event<'a>(
        self,
        context: &mut UpdateContext<'gc>,
        values: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) {
        let object = self.0.avm_object.get();
        match object {
            Some(NetStreamKind::Avm1(object)) => {
                let root = context.stage.root_clip().expect("root");
                let mut activation = Avm1Activation::from_nothing(
                    context,
                    Avm1ActivationIdentifier::root("[NetStream Status Event]"),
                    root,
                );
                let object_proto = activation.prototypes().object;
                let info_object = Avm1Object::new(&activation.context.strings, Some(object_proto));

                for (key, value) in values {
                    let key = AvmString::new_utf8(activation.gc(), key);
                    let value = AvmString::new_utf8(activation.gc(), value);

                    info_object
                        .set(key, value, &mut activation)
                        .expect("valid set");
                }

                if let Err(e) = object.call_method(
                    istr!("onStatus"),
                    &[info_object.into()],
                    &mut activation,
                    Avm1ExecutionReason::Special,
                ) {
                    tracing::error!(
                        "Got error when dispatching AVM1 onStatus event from NetStream: {}",
                        e
                    );
                }
            }
            Some(NetStreamKind::Avm2(object)) => {
                let domain = context.avm2.stage_domain();
                let mut activation = Avm2Activation::from_domain(context, domain);
                let net_status_event = Avm2EventObject::net_status_event(&mut activation, values);
                Avm2::dispatch_event(activation.context, net_status_event, object.into());
            }
            None => {}
        }
    }

    fn handle_script_data(
        self,
        avm_object: Option<NetStreamKind<'gc>>,
        context: &mut UpdateContext<'gc>,
        variable_name: &[u8],
        variable_data: FlvValue,
    ) -> Result<(), Avm2Error<'gc>> {
        match avm_object {
            Some(NetStreamKind::Avm1(object)) => {
                let avm_string_name = AvmString::new_utf8_bytes(context.gc(), variable_name);
                let activation_name = format!("[FLV {avm_string_name}]");

                let root = context.stage.root_clip().expect("root");
                let mut activation = Avm1Activation::from_nothing(
                    context,
                    Avm1ActivationIdentifier::root(&activation_name),
                    root,
                );

                let avm1_object_value = variable_data.to_avm1_value(&mut activation);

                if let Err(e) = object.call_method(
                    avm_string_name,
                    &[avm1_object_value],
                    &mut activation,
                    Avm1ExecutionReason::Special,
                ) {
                    tracing::error!(
                        "Got error when dispatching AVM1 {} script data handler from NetStream: {}",
                        avm_string_name,
                        e,
                    );
                }
            }
            Some(NetStreamKind::Avm2(_)) => {
                let mut activation = Avm2Activation::from_nothing(context);
                let client_object = self
                    .client()
                    .expect("Client should be initialized if script data is being accessed");

                let data_object = variable_data.to_avm2_value(activation.context);
                let args = &[data_object];

                Avm2Value::from(client_object).call_public_property(
                    AvmString::new_utf8_bytes(activation.gc(), variable_name),
                    FunctionArgs::from_slice(args),
                    &mut activation,
                )?;
            }
            None => {}
        };

        Ok(())
    }
}
