use super::decoders::{
    self, AdpcmDecoder, Decoder, G711ALawDecoder, G711MuLawDecoder, PcmDecoder, SeekableDecoder,
};
use super::{SoundHandle, SoundInstanceHandle, SoundStreamInfo, SoundTransform};
use crate::backend::audio::{DecodeError, RegisterError};
use crate::tag_utils::SwfSlice;
use ruffle_common::buffer::Substream;
use ruffle_common::duration::FloatDuration;
use slotmap::SlotMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex, RwLock};
use swf::AudioCompression;

/// Holds the last 2048 output audio frames. Frames can be written to it one by
/// one, and the last completely filled 1024-wide window can be read from it.
struct CircBuf {
    pub samples: [[f32; 2]; 2048],
    pub pos: usize,
}

impl CircBuf {
    /// Creates an empty circular buffer.
    pub fn new() -> Self {
        Self {
            samples: [[0.0; 2]; 2048],
            pos: 0,
        }
    }

    /// Writes a value into the buffer, pushing the write position forward.
    pub fn push(&mut self, sample: [f32; 2]) {
        self.samples[self.pos] = sample;
        self.pos = (self.pos + 1) % 2048;
    }

    /// Returns one half of the inner buffer, the one that is not currently
    /// being written to.
    pub fn get(&self) -> &[[f32; 2]; 1024] {
        if self.pos < 1024 {
            self.samples[1024..2048]
                .try_into()
                .expect("Length is 1024, cast is infallible")
        } else {
            self.samples[0..1024]
                .try_into()
                .expect("Length is 1024, cast is infallible")
        }
    }
}

/// An audio mixer for a Flash movie.
///
/// `AudioMixer` manages the audio state for a Flash movie. This can be used by any backend that
/// can output a raw audio stream.
///
/// An `AudioBackend` can forward audio events to the `AudioMixer`, and it will track the state of
// all sounds and mix the audio into an output buffer audio stream.
pub struct AudioMixer {
    /// The currently registered sounds.
    sounds: SlotMap<SoundHandle, Sound>,

    /// The list of actively playing sound instances.
    sound_instances: Arc<Mutex<SlotMap<SoundInstanceHandle, SoundInstance>>>,

    /// The master volume of the audio from [0.0, 1.0].
    volume: Arc<RwLock<f32>>,

    /// The number of channels in the output stream. Must be 1 or 2.
    num_output_channels: u8,

    /// The sample rate of the output stream in Hz.
    output_sample_rate: u32,

    /// The last two windows of output samples.
    output_memory: Arc<RwLock<CircBuf>>,
}

/// An audio stream.
trait Stream: dasp::signal::Signal<Frame = [i16; 2]> + Send + Sync {
    /// The position of this stream in sample frames.
    ///
    /// For infinite streams, this will be the number of sample frames since the start of the
    /// stream, starting from 0.
    /// For finite streams, this will be the sample position in the underlying audio data. This may
    /// not start from 0 if this sound did not start playing from the beginning.
    fn source_position(&self) -> u32;

    /// The sample rate of the underlying audio source of this stream. For example, this will return
    /// 22050 when playing a 22KHz audio file, even if the output rate is 44KHz.
    fn source_sample_rate(&self) -> u16;
}

/// A stream that wraps a `Decoder`.
struct DecoderStream<D> {
    decoder: D,
    position: u32,
    is_exhausted: bool,
}

impl<D> DecoderStream<D> {
    /// Creates a `DecoderStream` using the given decoder as a source.
    fn new(decoder: D) -> Self {
        Self {
            decoder,
            position: 0,
            is_exhausted: false,
        }
    }
}

impl<D: Decoder> Stream for DecoderStream<D> {
    #[inline]
    fn source_position(&self) -> u32 {
        self.position
    }

    #[inline]
    fn source_sample_rate(&self) -> u16 {
        self.decoder.sample_rate()
    }
}

impl<D: Decoder> dasp::signal::Signal for DecoderStream<D> {
    type Frame = [i16; 2];

    #[inline]
    fn next(&mut self) -> [i16; 2] {
        if let Some(frame) = self.decoder.next() {
            self.position += 1;
            frame
        } else {
            self.is_exhausted = true;
            Default::default()
        }
    }

    #[inline]
    fn is_exhausted(&self) -> bool {
        self.is_exhausted
    }
}

/// Contains the data and metadata for a sound in an SWF file.
///
/// A sound is defined by the `DefineSound` SWF tags and contains the audio data for the sound.
struct Sound {
    /// The format of the sound, including sample rate and compression format.
    format: swf::SoundFormat,

    /// The audio data of this sound.
    ///
    /// This will be compressed in the format indicated by `format.compression`.
    data: Arc<[u8]>,

    /// Number of samples in this audio.
    /// This does not include `skip_sample_frames`.
    num_sample_frames: u32,

    /// Whether the declared sample count is authoritative for extraction.
    extract_sample_count_exact: bool,

    /// The number of sample frames to skip to reach the start of the audio.
    ///
    /// MP3 encoders introduce some silence at the beginning of the audio due to encoder delay.
    /// `skip_sample_frames` indicates how many sample frames to skip to bypass the delay.
    /// This is `0` unless `format.compression` is `AudioCompression::Mp3`.
    skip_sample_frames: u16,
}

/// An actively playing instance of a sound.
/// This sound can be either an event sound (`StartSound`) or
/// a stream sound (`SoundStreamBlock`).
/// The audio thread will iterate through all `SoundInstance`s
/// to fill the audio buffer.
struct SoundInstance {
    /// The handle the sound definition inside `sounds`.
    /// `None` if this is a stream sound.
    #[expect(dead_code)]
    handle: Option<SoundHandle>,

    /// The audio stream. Call `next()` to yield sample frames.
    stream: Box<dyn Stream>,

    /// Flag indicating whether this sound is still playing.
    /// If this flag is false, the sound will be cleaned up during the
    /// next loop of the sound thread.
    active: bool,

    /// The transform for the left channel of this sound instance.
    left_transform: [f32; 2],

    /// The transform for the right channel of this sound instance.
    right_transform: [f32; 2],

    /// Stores the per-channel "peak amplitude" (volume) of this sound
    /// over the last completely mixed 1024-frame long window.
    /// Updated whenever a new buffer is filled completely.
    peak: [f32; 2],

    /// Accumulates the per-channel minimum and maximum sample values
    /// (respectively) of this sound over the buffer currently being
    /// mixed. Used to compute `peak`, and is reset after every time.
    range: ([f32; 2], [f32; 2]),
}

impl SoundInstance {
    /// Creates a new `SoundInstance` from a `Stream`, with a SoundHandle.
    fn new_sound(handle: SoundHandle, stream: Box<dyn Stream>) -> Self {
        SoundInstance {
            handle: Some(handle),
            stream,
            active: true,
            left_transform: [1.0, 0.0],
            right_transform: [0.0, 1.0],
            peak: [0.0, 0.0],
            range: ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]),
        }
    }

    /// Creates a new `SoundInstance` from a `Stream`, for stream sounds.
    ///
    /// Substream-backed sounds also use this.
    fn new_stream(stream: Box<dyn Stream>) -> Self {
        SoundInstance {
            handle: None,
            stream,
            active: true,
            left_transform: [1.0, 0.0],
            right_transform: [0.0, 1.0],
            peak: [0.0, 0.0],
            range: ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]),
        }
    }

    /// Updates `peak` from `range`, and resets the latter to default.
    fn update_peak(&mut self) {
        self.peak[0] = (self.range.1[0] - self.range.0[0]) / 2.0;
        self.peak[1] = (self.range.1[1] - self.range.0[1]) / 2.0;

        self.range = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    }
}

impl AudioMixer {
    /// Creates a new `AudioMixer` with the given number of channels and sample rate.
    pub fn new(num_output_channels: u8, output_sample_rate: u32) -> Self {
        Self {
            sounds: SlotMap::with_key(),
            sound_instances: Arc::new(Mutex::new(SlotMap::with_key())),
            volume: Arc::new(RwLock::new(1.0)),
            num_output_channels,
            output_sample_rate,
            output_memory: Arc::new(RwLock::new(CircBuf::new())),
        }
    }

    /// Creates a proxy that may be sent to a different thread.
    pub fn proxy(&self) -> AudioMixerProxy {
        AudioMixerProxy {
            sound_instances: Arc::clone(&self.sound_instances),
            volume: Arc::clone(&self.volume),
            num_output_channels: self.num_output_channels,
            output_memory: Arc::clone(&self.output_memory),
        }
    }

    /// Mixes audio into the given `output_buffer`.
    ///
    /// All playing sound instances will be sampled and mixed to fill `output_buffer`.
    /// `output_buffer` is expected to be in 2-channel interleaved format.
    pub fn mix<'a, T>(&mut self, output_buffer: &mut [T])
    where
        T: 'a
            + Default
            + dasp::Sample<Signed = T>
            + dasp::sample::ToSample<f32>
            + dasp::sample::FromSample<i16>,
    {
        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        let volume = *self.volume.read().expect("Cannot be called reentrant");
        let mut output_memory = self
            .output_memory
            .write()
            .expect("Cannot be called reentrant");
        Self::mix_audio::<T>(
            &mut sound_instances,
            volume,
            self.num_output_channels,
            output_buffer,
            &mut output_memory,
        );
    }

    /// Instantiate a seekable decoder for audio data with the given format.
    ///
    /// A seekable decoder is used for:
    ///  * "Event" sounds on the timeline with custom start/loop settings
    ///  * ActionScript sounds that may have a custom start and loop setting
    fn make_seekable_decoder(
        format: &swf::SoundFormat,
        data: Cursor<ArcAsRef>,
    ) -> Result<Box<dyn SeekableDecoder>, decoders::Error> {
        let decoder: Box<dyn SeekableDecoder> = match format.compression {
            AudioCompression::UncompressedUnknownEndian => {
                // Cross fingers that it's little endian.
                tracing::warn!("make_decoder: PCM sound is unknown endian; assuming little endian");
                Box::new(PcmDecoder::new(
                    data,
                    format.is_stereo,
                    format.sample_rate,
                    format.is_16_bit,
                ))
            }
            AudioCompression::Uncompressed => Box::new(PcmDecoder::new(
                data,
                format.is_stereo,
                format.sample_rate,
                format.is_16_bit,
            )),
            AudioCompression::Adpcm => Box::new(AdpcmDecoder::new(
                data,
                format.is_stereo,
                format.sample_rate,
            )?),
            #[cfg(feature = "mp3")]
            AudioCompression::Mp3 => Box::new(decoders::Mp3Decoder::new_seekable(data)?),
            #[cfg(feature = "nellymoser")]
            AudioCompression::Nellymoser => Box::new(decoders::NellymoserDecoder::new(
                data,
                format.sample_rate.into(),
            )),
            AudioCompression::G711ALawPCM => Box::new(G711ALawDecoder::new(data)),
            AudioCompression::G711MuLawPCM => Box::new(G711MuLawDecoder::new(data)),
            _ => return Err(decoders::Error::UnhandledCompression(format.compression)),
        };
        Ok(decoder)
    }

    /// Transforms a `Stream` into a new `Stream` that matches the output sample rate.
    fn make_resampler<S: Stream>(&self, mut stream: S) -> impl Stream + use<S> {
        // TODO: Allow interpolator to be user-configurable?
        let left = stream.next();
        let right = stream.next();
        let interpolator = dasp::interpolate::linear::Linear::new(left, right);
        let sample_rate = stream.source_sample_rate().into();
        ConverterStream(dasp::signal::interpolate::Converter::from_hz_to_hz(
            stream,
            interpolator,
            sample_rate,
            self.output_sample_rate.into(),
        ))
    }

    /// Creates a `Stream` for an "event" that decodes and resamples the audio stream to the
    /// output format.
    ///
    /// This also applies the custom envelope, start/end, and looping parameters from `settings`.
    fn make_stream_from_event_sound(
        &self,
        sound: &Sound,
        settings: &swf::SoundInfo,
        data: Cursor<ArcAsRef>,
    ) -> Result<Box<dyn Stream>, DecodeError> {
        // Instantiate a decoder for the compression that the sound data uses.
        let decoder = Self::make_seekable_decoder(&sound.format, data)?;

        // Wrap the decoder into an event sound stream (controls looping/envelope)
        let stream = EventSoundStream::new_with_settings(
            decoder,
            settings,
            sound.num_sample_frames,
            sound.skip_sample_frames,
        );
        // Resample the stream to the output sample rate.
        let stream = self.make_resampler(stream);
        if let Some(envelope) = &settings.envelope {
            let envelope_signal = EnvelopeSignal::new(&envelope[..], self.output_sample_rate);
            Ok(Box::new(MulAmpStream::new(stream, envelope_signal)) as Box<dyn Stream>)
        } else {
            Ok(Box::new(stream) as Box<dyn Stream>)
        }
    }

    /// Creates a `Stream` for a simple "event" sound that decodes and resamples the audio stream
    /// to the output format.
    ///
    /// This is used for cases where there is no custom envelope or looping on the sound instance.
    /// Otherwise, `AudioMixer::make_stream_from_event_sound` should be used.
    fn make_stream_from_simple_event_sound<R: 'static + std::io::Read + Send + Sync>(
        &self,
        format: &swf::SoundFormat,
        data_stream: R,
    ) -> Result<Box<dyn Stream>, DecodeError> {
        // Instantiate a decoder for the compression that the sound data uses.
        let decoder = decoders::make_decoder(format, data_stream)?;

        // Convert the `Decoder` to a `Stream`, and resample it to output sample rate.
        let stream = DecoderStream::new(decoder);
        let stream = self.make_resampler(stream);
        Ok(Box::new(stream))
    }

    /// Creates a `Stream` that decodes and resamples a timeline "stream" sound.
    fn make_stream_from_swf_slice(
        &self,
        stream_info: &swf::SoundStreamHead,
        data_stream: SwfSlice,
    ) -> Result<Box<dyn Stream>, DecodeError> {
        // Instantiate a decoder for the compression that the sound data uses.
        let clip_stream_decoder = decoders::make_stream_decoder(stream_info, data_stream)?;

        // Convert the `Decoder` to a `Stream`, and resample it to the output sample rate.
        let stream = DecoderStream::new(clip_stream_decoder);
        let stream = Box::new(self.make_resampler(stream));
        Ok(stream)
    }

    fn make_stream_from_buffer_substream(
        &self,
        stream_info: &SoundStreamInfo,
        data_stream: Substream,
    ) -> Result<Box<dyn Stream>, DecodeError> {
        // Instantiate a decoder for the compression that the sound data uses.
        let clip_stream_decoder = decoders::make_substream_decoder(stream_info, data_stream)?;

        // Convert the `Decoder` to a `Stream`, and resample it to the output sample rate.
        let stream = DecoderStream::new(clip_stream_decoder);
        let stream = Box::new(self.make_resampler(stream));
        Ok(stream)
    }

    /// Callback to the audio thread.
    /// Refill the output buffer by stepping through all active sounds
    /// and mixing in their output.
    fn mix_audio<'a, T>(
        sound_instances: &mut SlotMap<SoundInstanceHandle, SoundInstance>,
        volume: f32,
        num_channels: u8,
        mut output_buffer: &mut [T],
        output_memory: &mut CircBuf,
    ) where
        T: 'a
            + Default
            + dasp::Sample<Signed = T>
            + dasp::sample::ToSample<f32>
            + dasp::sample::FromSample<i16>,
    {
        use dasp::{
            Sample,
            frame::{Frame, Stereo},
        };
        use std::ops::DerefMut;

        // Adapt the volume for logarithmic hearing.
        let volume = ((10_f32.powf(81_f32.log10() * volume) - 1.0) / 80.0).to_sample();

        // For each sample, mix the samples from all active sound instances.
        for buf_frame in output_buffer
            .deref_mut()
            .chunks_exact_mut(num_channels.into())
        {
            let mut output_frame = Stereo::<T::Signed>::EQUILIBRIUM;
            for (_, sound) in sound_instances.iter_mut() {
                if sound.active && !sound.stream.is_exhausted() {
                    let sound_frame = sound.stream.next();
                    let [left_0, left_1] = sound_frame.mul_amp(sound.left_transform);
                    let [right_0, right_1] = sound_frame.mul_amp(sound.right_transform);
                    let mut sound_frame: Stereo<T> = [
                        Sample::add_amp(left_0, left_1).to_sample(),
                        Sample::add_amp(right_0, right_1).to_sample(),
                    ];
                    sound_frame = sound_frame.scale_amp(volume);

                    sound.range.0[0] = sound.range.0[0].min(sound_frame[0].to_sample());
                    sound.range.0[1] = sound.range.0[1].min(sound_frame[1].to_sample());

                    sound.range.1[0] = sound.range.1[0].max(sound_frame[0].to_sample());
                    sound.range.1[1] = sound.range.1[1].max(sound_frame[1].to_sample());

                    output_frame = output_frame.add_amp(sound_frame);
                } else {
                    sound.active = false;
                }
            }

            output_memory.push([output_frame[0].to_sample(), output_frame[1].to_sample()]);

            if output_memory.pos == 0 || output_memory.pos == 1024 {
                for (_, sound) in sound_instances.iter_mut() {
                    sound.update_peak();
                }
            }

            for (buf_sample, output_sample) in buf_frame.iter_mut().zip(output_frame.iter()) {
                *buf_sample = *output_sample;
            }
        }

        // Remove all dead sounds.
        sound_instances.retain(|_, sound| sound.active);
    }

    pub fn get_sample_history(&self) -> [[f32; 2]; 1024] {
        let output_memory = self
            .output_memory
            .read()
            .expect("Cannot be called reentrant");

        *output_memory.get()
    }

    /// Registers an embedded SWF sound with the audio mixer.
    pub fn register_sound(&mut self, swf_sound: &swf::Sound) -> Result<SoundHandle, RegisterError> {
        // Slice off latency seek for MP3 data.
        let (skip_sample_frames, data) = if swf_sound.format.compression == AudioCompression::Mp3 {
            if swf_sound.data.len() < 2 {
                return Err(RegisterError::ShortMp3);
            }
            let skip_sample_frames = u16::from_le_bytes([swf_sound.data[0], swf_sound.data[1]]);
            (skip_sample_frames, &swf_sound.data[2..])
        } else {
            (0, swf_sound.data)
        };

        let sound = Sound {
            format: swf_sound.format.clone(),
            data: Arc::from(data),
            num_sample_frames: swf_sound.num_samples,
            extract_sample_count_exact: true,
            skip_sample_frames,
        };
        Ok(self.sounds.insert(sound))
    }

    /// Registers an external MP3 with the audio mixer.
    #[cfg(feature = "mp3")]
    pub fn register_mp3(&mut self, data: &[u8]) -> Result<SoundHandle, DecodeError> {
        let data = Arc::from(data);
        // Validate that this is actually MP3 data, and calculate duration and sample rate.
        let metadata = decoders::mp3_metadata(&data)?;
        let sound = Sound {
            format: swf::SoundFormat {
                compression: AudioCompression::Mp3,
                sample_rate: metadata.sample_rate,
                is_stereo: true,
                is_16_bit: true,
            },
            data,
            num_sample_frames: metadata.num_sample_frames,
            extract_sample_count_exact: false,
            skip_sample_frames: 0,
        };
        Ok(self.sounds.insert(sound))
    }

    #[cfg(not(feature = "mp3"))]
    pub fn register_mp3(&mut self, _data: &[u8]) -> Result<SoundHandle, DecodeError> {
        Err(decoders::Error::UnhandledCompression(AudioCompression::Mp3))
    }

    /// Extract decoded stereo samples at the Flash API sample rate.
    pub fn extract_sound_pcm(
        &self,
        handle: SoundHandle,
        start: usize,
        length: usize,
        emit: &mut dyn FnMut([f32; 2]) -> bool,
    ) -> Option<usize> {
        let sound = self.sounds.get(handle)?;
        let mut decoder =
            Self::make_seekable_decoder(&sound.format, Cursor::new(ArcAsRef(sound.data.clone())))
                .map_err(|e| tracing::warn!("Sound.extract decoder: {e:?}"))
                .ok()?;
        let rate = decoder.sample_rate() as usize;
        if rate == 0 {
            return None;
        }
        let length = if sound.extract_sample_count_exact {
            let total = usize::try_from((sound.num_sample_frames as u64 * 44100) / rate as u64)
                .unwrap_or(usize::MAX);
            length.min(total.saturating_sub(start))
        } else {
            length
        };
        if length == 0 {
            return Some(0);
        }
        // Large ActionScript positions must not overflow on native 64-bit builds.
        let Ok(source) = usize::try_from(start as u128 * rate as u128 / 44100) else {
            return Some(0);
        };
        let Some(skip) = source.checked_add(sound.skip_sample_frames as usize) else {
            return Some(0);
        };
        // Use exact byte seeking only for decoders with a verified fixed-width
        // seek implementation. Preserve linear decoding for compressed MP3/ADPCM
        // (MP3 bit reservoirs can affect samples following a seek), and for
        // 8-bit PCM, whose existing seek implementation assumes 16-bit samples.
        let direct = match sound.format.compression {
            AudioCompression::Uncompressed | AudioCompression::UncompressedUnknownEndian => {
                sound.format.is_16_bit
            }
            AudioCompression::G711ALawPCM | AudioCompression::G711MuLawPCM => true,
            _ => false,
        };
        let skip = if direct && let Ok(frame) = u32::try_from(skip) {
            decoder.seek_to_sample_frame(frame);
            0
        } else {
            skip
        };
        let mut frames = decoder.by_ref().skip(skip);
        Some(visit_resampled_frames(
            &mut frames,
            rate,
            start,
            length,
            emit,
        ))
    }

    /// Starts a timeline audio stream.
    pub fn start_stream(
        &mut self,
        clip_data: SwfSlice,
        stream_info: &swf::SoundStreamHead,
    ) -> Result<SoundInstanceHandle, DecodeError> {
        // The audio data for stream sounds is distributed among the frames of a
        // movie clip. The stream tag reader will parse through the SWF and
        // feed the decoder audio data on the fly.
        let stream = self.make_stream_from_swf_slice(stream_info, clip_data)?;

        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        let handle = sound_instances.insert(SoundInstance::new_stream(stream));
        Ok(handle)
    }

    /// Starts a sound.
    ///
    /// The sound must have been registered using `AudioMixer::register_sound`.
    pub fn start_sound(
        &mut self,
        sound_handle: SoundHandle,
        settings: &swf::SoundInfo,
    ) -> Result<SoundInstanceHandle, DecodeError> {
        let sound = &self.sounds[sound_handle];
        let data = Cursor::new(ArcAsRef(Arc::clone(&sound.data)));
        // Create a stream that decodes and resamples the sound.
        let stream = if sound.skip_sample_frames == 0
            && settings.in_sample.is_none()
            && settings.out_sample.is_none()
            && settings.num_loops <= 1
            && settings.envelope.is_none()
        {
            // For simple event sounds, use a standard decoder stream.
            self.make_stream_from_simple_event_sound(&sound.format, data)?
        } else {
            // For event sounds with envelopes/other properties, wrap it in `EventSoundStream`.
            self.make_stream_from_event_sound(sound, settings, data)?
        };

        // Add sound instance to active list.
        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        let handle = sound_instances.insert(SoundInstance::new_sound(sound_handle, stream));
        Ok(handle)
    }

    /// Starts a `Substream` backed audio stream.
    pub fn start_substream(
        &mut self,
        stream_data: Substream,
        stream_info: &SoundStreamInfo,
    ) -> Result<SoundInstanceHandle, DecodeError> {
        // The audio data for substream sounds is already de-multiplexed by the
        // caller. The substream tag reader will feed the decoder audio data
        // from each chunk.
        let stream = self.make_stream_from_buffer_substream(stream_info, stream_data)?;

        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        let handle = sound_instances.insert(SoundInstance::new_stream(stream));
        Ok(handle)
    }

    /// Stops a playing sound instance.
    pub fn stop_sound(&mut self, sound: SoundInstanceHandle) {
        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        sound_instances.remove(sound);
    }

    pub fn stop_all_sounds(&mut self) {
        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        sound_instances.clear();
    }

    /// Returns the position of a playing sound in milliseconds.
    ///
    ////// Returns `None` if the sound is no longer playing.
    pub fn get_sound_position(&self, instance: SoundInstanceHandle) -> Option<f64> {
        let sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        sound_instances.get(instance).map(|instance| {
            // Get the current sample position from the underlying audio source.
            let num_sample_frames: f64 = instance.stream.source_position().into();
            let sample_rate: f64 = instance.stream.source_sample_rate().into();
            num_sample_frames * 1000.0 / sample_rate
        })
    }

    pub fn get_sound_peak(&self, instance: SoundInstanceHandle) -> Option<[f32; 2]> {
        let sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        sound_instances.get(instance).map(|instance| instance.peak)
    }

    /// Returns the duration of a registered sound.
    ///
    /// Returns `None` if the sound is not registered or invalid.
    pub fn get_sound_duration(&self, sound: SoundHandle) -> Option<FloatDuration> {
        if let Some(sound) = self.sounds.get(sound) {
            // AS duration does not subtract `skip_sample_frames`.
            let num_sample_frames: f64 = sound.num_sample_frames.into();
            let sample_rate: f64 = sound.format.sample_rate.into();
            let ms = num_sample_frames * 1000.0 / sample_rate;
            Some(FloatDuration::from_millis(ms))
        } else {
            None
        }
    }

    pub fn get_sound_size(&self, sound: SoundHandle) -> Option<u32> {
        self.sounds.get(sound).map(|s| s.data.len() as u32)
    }

    pub fn get_sound_format(&self, sound: SoundHandle) -> Option<&swf::SoundFormat> {
        self.sounds.get(sound).map(|s| &s.format)
    }

    /// Sets the sound transform for the given playing sound.
    pub fn set_sound_transform(
        &mut self,
        instance: SoundInstanceHandle,
        transform: SoundTransform,
    ) {
        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        if let Some(instance) = sound_instances.get_mut(instance) {
            instance.left_transform = [transform.left_to_left, transform.right_to_left];
            instance.right_transform = [transform.left_to_right, transform.right_to_right];
        }
    }

    pub fn volume(&self) -> f32 {
        *self.volume.read().expect("Cannot be called reentrant")
    }

    pub fn set_volume(&mut self, volume: f32) {
        *self.volume.write().expect("Cannot be called reentrant") = volume
    }
}

/// A thread-safe proxy to the main `AudioMixer`, allowing for mixing audio from a different thread.
///
/// An `AudioMixerProxy` can be created via `AudioMixer::proxy`. The proxy can be sent to another thread
/// to perform audio mixing on a different thread.
pub struct AudioMixerProxy {
    /// The list of actively playing sound instances.
    sound_instances: Arc<Mutex<SlotMap<SoundInstanceHandle, SoundInstance>>>,

    /// The master volume of the audio from [0.0, 1.0].
    volume: Arc<RwLock<f32>>,

    /// The number of channels in the output stream. Must be 1 or 2.
    num_output_channels: u8,

    output_memory: Arc<RwLock<CircBuf>>,
}

impl AudioMixerProxy {
    /// Mixes audio into the given `output_buffer`.
    ///
    /// All playing sound instances will be sampled and mixed to fill `output_buffer`.
    /// `output_buffer` is expected to be in 2-channel interleaved format.
    pub fn mix<'a, T>(&self, output_buffer: &mut [T])
    where
        T: 'a
            + Default
            + dasp::Sample<Signed = T>
            + dasp::sample::ToSample<f32>
            + dasp::sample::FromSample<i16>,
    {
        let mut sound_instances = self
            .sound_instances
            .lock()
            .expect("Cannot be called reentrant");
        let volume = *self.volume.read().expect("Cannot be called reentrant");
        let mut output_memory = self
            .output_memory
            .write()
            .expect("Cannot be called reentrant");
        AudioMixer::mix_audio::<T>(
            &mut sound_instances,
            volume,
            self.num_output_channels,
            output_buffer,
            &mut output_memory,
        )
    }
}

/// A dummy wrapper struct to implement `AsRef<[u8]>` for `Arc<Vec<u8>>`.
/// Not having this trait causes problems when trying to use `Cursor<Vec<u8>>`.
struct ArcAsRef(Arc<[u8]>);

impl AsRef<[u8]> for ArcAsRef {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Default for ArcAsRef {
    fn default() -> Self {
        ArcAsRef(Arc::new([]))
    }
}

/// A stream for event sound instances with custom envelopes, start/end point, or loop settings.
struct EventSoundStream {
    decoder: Box<dyn SeekableDecoder>,
    num_loops: u16,
    start_sample_frame: u32,
    end_sample_frame: Option<u32>,
    cur_sample_frame: u32,
    skip_sample_frames: u32,
    is_exhausted: bool,
}

impl EventSoundStream {
    fn new_with_settings(
        decoder: Box<dyn SeekableDecoder>,
        settings: &swf::SoundInfo,
        num_sample_frames: u32,
        skip_sample_frames: u16,
    ) -> Self {
        let skip_sample_frames: u32 = skip_sample_frames.into();
        let sample_divisor = 44100.0 / f64::from(decoder.sample_rate());
        let start_sample_frame = (f64::from(settings.in_sample.unwrap_or(0)) / sample_divisor)
            as u32
            + skip_sample_frames;
        let end_sample_frame = settings
            .out_sample
            .map(|n| (f64::from(n) / sample_divisor) as u32)
            .unwrap_or(num_sample_frames)
            + skip_sample_frames;

        let mut stream = Self {
            decoder,
            num_loops: settings.num_loops,
            start_sample_frame,
            end_sample_frame: Some(end_sample_frame),
            cur_sample_frame: start_sample_frame,
            skip_sample_frames,
            is_exhausted: false,
        };
        stream.next_loop();
        stream
    }

    /// Resets the decoder to the start point of the loop.
    fn next_loop(&mut self) {
        if self.num_loops > 0 {
            self.num_loops -= 1;
            self.decoder.seek_to_sample_frame(self.start_sample_frame);
            self.cur_sample_frame = self.start_sample_frame;
        } else {
            self.is_exhausted = true;
        }
    }
}

impl dasp::signal::Signal for EventSoundStream {
    type Frame = [i16; 2];

    #[inline]
    fn next(&mut self) -> Self::Frame {
        // Loop the sound if necessary, and get the next frame.
        if !self.is_exhausted {
            if let Some(frame) = self.decoder.next() {
                self.cur_sample_frame += 1;
                if let Some(end) = self.end_sample_frame
                    && self.cur_sample_frame > end
                {
                    self.next_loop();
                }
                frame
            } else {
                self.next_loop();
                self.next()
            }
        } else {
            [0, 0]
        }
    }

    #[inline]
    fn is_exhausted(&self) -> bool {
        self.is_exhausted
    }
}

impl Stream for EventSoundStream {
    #[inline]
    fn source_position(&self) -> u32 {
        self.cur_sample_frame
            .saturating_sub(self.skip_sample_frames)
    }

    #[inline]
    fn source_sample_rate(&self) -> u16 {
        self.decoder.sample_rate()
    }
}

/// A stream that converts a source stream to a different sample rate.
struct ConverterStream<S, I>(dasp::signal::interpolate::Converter<S, I>)
where
    S: Stream,
    I: dasp::interpolate::Interpolator<Frame = [i16; 2]>;

impl<S, I> Stream for ConverterStream<S, I>
where
    S: Stream,
    I: dasp::interpolate::Interpolator<Frame = [i16; 2]> + Send + Sync,
{
    #[inline]
    fn source_position(&self) -> u32 {
        self.0.source().source_position()
    }

    #[inline]
    fn source_sample_rate(&self) -> u16 {
        self.0.source().source_sample_rate()
    }
}

impl<S, I> dasp::signal::Signal for ConverterStream<S, I>
where
    S: Stream,
    I: dasp::interpolate::Interpolator<Frame = [i16; 2]> + Send + Sync,
{
    type Frame = [i16; 2];

    #[inline]
    fn next(&mut self) -> [i16; 2] {
        self.0.next()
    }

    #[inline]
    fn is_exhausted(&self) -> bool {
        self.0.is_exhausted()
    }
}

/// A stream that multiples a source stream by an amplitude stream to produce an enveloped stream.
struct MulAmpStream<S, E>
where
    S: Stream,
    E: dasp::signal::Signal<Frame = [f32; 2]> + Send + Sync,
{
    stream: S,
    envelope: E,
}

impl<S, E> MulAmpStream<S, E>
where
    S: Stream,
    E: dasp::signal::Signal<Frame = [f32; 2]> + Send + Sync,
{
    fn new(stream: S, envelope: E) -> Self {
        Self { stream, envelope }
    }
}

impl<S, E> Stream for MulAmpStream<S, E>
where
    S: Stream,
    E: dasp::signal::Signal<Frame = [f32; 2]> + Send + Sync,
{
    #[inline]
    fn source_position(&self) -> u32 {
        self.stream.source_position()
    }

    #[inline]
    fn source_sample_rate(&self) -> u16 {
        self.stream.source_sample_rate()
    }
}

impl<S, E> dasp::signal::Signal for MulAmpStream<S, E>
where
    S: Stream,
    E: dasp::signal::Signal<Frame = [f32; 2]> + Send + Sync,
{
    type Frame = [i16; 2];

    #[inline]
    fn next(&mut self) -> Self::Frame {
        dasp::frame::Frame::mul_amp(self.stream.next(), self.envelope.next())
    }

    #[inline]
    fn is_exhausted(&self) -> bool {
        self.stream.is_exhausted() || self.envelope.is_exhausted()
    }
}

/// A signal that represents the sound envelope for an event sound.
/// The sound stream gets multiplied by the envelope for volume/panning effects.
struct EnvelopeSignal {
    /// Iterator through the envelope points specified in the SWF file.
    envelope: std::vec::IntoIter<swf::SoundEnvelopePoint>,

    /// The starting envelope point.
    prev_point: swf::SoundEnvelopePoint,

    /// The ending envelope point.
    next_point: swf::SoundEnvelopePoint,

    /// The current sample index.
    cur_sample: u32,
}

impl EnvelopeSignal {
    fn new(envelope: &[swf::SoundEnvelopePoint], output_sample_rate: u32) -> Self {
        // Envelope samples are always in 44.1KHz.
        const ENVELOPE_SAMPLE_RATE: u32 = 44100;

        // Scale the envelope points from 44.1KHz to the output rate.
        let scale = f64::from(output_sample_rate) / f64::from(ENVELOPE_SAMPLE_RATE);
        let mut envelope = envelope
            .iter()
            .map(|pt| swf::SoundEnvelopePoint {
                sample: (f64::from(pt.sample) * scale) as u32,
                ..*pt
            })
            .collect::<swf::SoundEnvelope>()
            .into_iter();
        let first_point = envelope.next().unwrap_or(swf::SoundEnvelopePoint {
            sample: 0,
            left_volume: 1.0,
            right_volume: 1.0,
        });
        Self {
            // The initial volume is the first point's volume.
            prev_point: swf::SoundEnvelopePoint {
                sample: 0,
                left_volume: first_point.left_volume,
                right_volume: first_point.right_volume,
            },
            next_point: first_point,
            cur_sample: 0,
            envelope,
        }
    }
}

impl dasp::signal::Signal for EnvelopeSignal {
    type Frame = [f32; 2];

    fn next(&mut self) -> Self::Frame {
        // Calculate interpolated volume.
        let out = if self.prev_point.sample < self.next_point.sample {
            let a: f64 = (self.cur_sample - self.prev_point.sample).into();
            let b: f64 = (self.next_point.sample - self.prev_point.sample).into();
            let lerp = a / b;
            let interpolator = dasp::interpolate::linear::Linear::new(
                [self.prev_point.left_volume, self.prev_point.right_volume],
                [self.next_point.left_volume, self.next_point.right_volume],
            );
            use dasp::interpolate::Interpolator;
            interpolator.interpolate(lerp)
        } else {
            [self.next_point.left_volume, self.next_point.right_volume]
        };

        // Update envelope endpoints.
        self.cur_sample = self.cur_sample.saturating_add(1);
        while self.cur_sample > self.next_point.sample {
            self.prev_point = self.next_point.clone();
            self.next_point = self.envelope.next().unwrap_or(swf::SoundEnvelopePoint {
                sample: u32::MAX,
                left_volume: self.prev_point.left_volume,
                right_volume: self.prev_point.right_volume,
            });

            if self.prev_point.sample > self.next_point.sample {
                self.next_point.sample = self.prev_point.sample;
                tracing::error!("Invalid sound envelope; sample indices are out of order");
            }
        }

        out
    }

    fn is_exhausted(&self) -> bool {
        false
    }
}

// The decoder is positioned at floor(start * rate / 44100).
fn visit_resampled_frames(
    frames: &mut impl Iterator<Item = [i16; 2]>,
    rate: usize,
    start: usize,
    length: usize,
    emit: &mut dyn FnMut([f32; 2]) -> bool,
) -> usize {
    if length == 0 || rate == 0 {
        return 0;
    }
    let mut output = 0;
    let Some(mut left) = frames.next() else {
        return 0;
    };
    let mut right = frames.next();
    let mut phase = (start % 44100) * (rate % 44100) % 44100;
    for _ in 0..length {
        let next = right.unwrap_or(left);
        let t = phase as f32 / 44100.0;
        let frame = std::array::from_fn(|ch| {
            (left[ch] as f32 + (next[ch] as f32 - left[ch] as f32) * t) / 32768.0
        });
        if !emit(frame) {
            return output;
        }
        output += 1;
        if output == length {
            break;
        }
        phase += rate;
        while phase >= 44100 {
            phase -= 44100;
            let Some(frame) = right else {
                return output;
            };
            left = frame;
            right = frames.next();
        }
    }
    output
}

#[cfg(test)]
mod experimental_extract_tests {
    use super::{AudioMixer, visit_resampled_frames};

    fn extract_resampled_frames(
        frames: &mut impl Iterator<Item = [i16; 2]>,
        rate: usize,
        start: usize,
        length: usize,
    ) -> Vec<[f32; 2]> {
        let mut output = Vec::new();
        let count = visit_resampled_frames(frames, rate, start, length, &mut |frame| {
            output.push(frame);
            true
        });
        assert_eq!(count, output.len());
        output
    }

    #[test]
    fn sink_rejection_stops_decoding() {
        let mut reads = 0;
        let mut input = std::iter::from_fn(|| {
            reads += 1;
            Some([16384, -16384])
        });
        let mut emitted = 0;
        let count = visit_resampled_frames(&mut input, 44100, 0, 1000000, &mut |_| {
            if emitted == 3 {
                return false;
            }
            emitted += 1;
            true
        });
        assert_eq!(count, 3);
        assert!(reads <= 5);
    }

    #[test]
    fn zero_length_does_not_read_decoder() {
        let mut input =
            std::iter::from_fn(|| -> Option<[i16; 2]> { panic!("unexpected decoder read") });
        assert_eq!(
            visit_resampled_frames(&mut input, 44100, 0, 0, &mut |_| true),
            0
        );
    }

    #[test]
    fn registered_pcm_direct_seek_matches_expected_frames() {
        let mut mixer = AudioMixer::new(2, 44100);
        let data: Vec<u8> = [0i16, 16384, -16384, 32767]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        let sound = swf::Sound {
            id: 1,
            format: swf::SoundFormat {
                compression: swf::AudioCompression::Uncompressed,
                sample_rate: 44100,
                is_stereo: false,
                is_16_bit: true,
            },
            num_samples: 4,
            data: &data,
        };
        let handle = mixer.register_sound(&sound).unwrap();
        let mut output = Vec::new();
        let count = mixer.extract_sound_pcm(handle, 1, usize::MAX, &mut |frame| {
            output.push(frame);
            true
        });
        assert_eq!(count, Some(3));
        assert_eq!(output, vec![[0.5; 2], [-0.5; 2], [32767.0 / 32768.0; 2]]);
    }
    // Model an externally loaded sound whose duration metadata is unavailable
    // or inaccurate, with PCM so that this test is independent of MP3 encoders.
    #[test]
    fn estimated_sample_count_does_not_truncate_extraction() {
        let mut mixer = AudioMixer::new(2, 44100);
        let data: Vec<u8> = [0i16, 16384, -16384, 32767]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        let sound = swf::Sound {
            id: 1,
            format: swf::SoundFormat {
                compression: swf::AudioCompression::Uncompressed,
                sample_rate: 44100,
                is_stereo: false,
                is_16_bit: true,
            },
            num_samples: 4,
            data: &data,
        };
        let handle = mixer.register_sound(&sound).unwrap();
        for estimated_count in [0, 1, 100] {
            let registered = mixer.sounds.get_mut(handle).unwrap();
            registered.num_sample_frames = estimated_count;
            registered.extract_sample_count_exact = false;
            let mut output = Vec::new();
            let count = mixer.extract_sound_pcm(handle, 1, 8, &mut |frame| {
                output.push(frame);
                true
            });
            assert_eq!(count, Some(3));
            assert_eq!(output, vec![[0.5; 2], [-0.5; 2], [32767.0 / 32768.0; 2]]);
        }
        assert_eq!(
            mixer.extract_sound_pcm(handle, 100, 8, &mut |_| panic!("past EOF")),
            Some(0)
        );
    }

    #[test]
    fn declared_embedded_sample_count_still_limits_extraction() {
        let mut mixer = AudioMixer::new(2, 44100);
        let data: Vec<u8> = [0i16, 16384, -16384, 32767]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        let sound = swf::Sound {
            id: 1,
            format: swf::SoundFormat {
                compression: swf::AudioCompression::Uncompressed,
                sample_rate: 44100,
                is_stereo: false,
                is_16_bit: true,
            },
            num_samples: 2,
            data: &data,
        };
        let handle = mixer.register_sound(&sound).unwrap();
        let mut output = Vec::new();
        assert_eq!(
            mixer.extract_sound_pcm(handle, 0, 8, &mut |frame| {
                output.push(frame);
                true
            }),
            Some(2)
        );
        assert_eq!(output, vec![[0.0; 2], [0.5; 2]]);
        assert_eq!(
            mixer.extract_sound_pcm(handle, 2, 8, &mut |_| panic!("past declared EOF")),
            Some(0)
        );
        mixer.sounds.get_mut(handle).unwrap().num_sample_frames = 0;
        assert_eq!(
            mixer.extract_sound_pcm(handle, 0, 8, &mut |_| panic!("empty declared sound")),
            Some(0)
        );
    }

    #[test]
    fn stereo_and_eof() {
        let mut input = [[-32768, 16384], [0, -16384]].into_iter();
        assert_eq!(
            extract_resampled_frames(&mut input, 44100, 0, 5),
            vec![[-1.0, 0.5], [0.0, -0.5]]
        );
    }
    #[test]
    fn interpolate_22050() {
        let mut input = [[0, 0], [16384, 16384]].into_iter();
        assert_eq!(
            extract_resampled_frames(&mut input, 22050, 0, 4),
            vec![[0.0; 2], [0.25; 2], [0.5; 2], [0.5; 2]]
        );
    }
    #[test]
    fn empty_input_and_zero_length() {
        assert!(extract_resampled_frames(&mut std::iter::empty(), 44100, 0, 4).is_empty());
        assert!(extract_resampled_frames(&mut [[0, 0]].into_iter(), 44100, 0, 0).is_empty());
    }
    #[test]
    fn stereo_interpolation_keeps_channels_separate() {
        let mut input = [[-16384, 16384], [16384, -16384]].into_iter();
        assert_eq!(
            extract_resampled_frames(&mut input, 22050, 0, 4),
            vec![[-0.5, 0.5], [0.0, 0.0], [0.5, -0.5], [0.5, -0.5]]
        );
    }
    #[test]
    fn fractional_start_11025() {
        let mut input = [[0, 0], [16384, 16384]].into_iter();
        assert_eq!(
            extract_resampled_frames(&mut input, 11025, 1, 2),
            vec![[0.125; 2], [0.25; 2]]
        );
    }
}

#[macro_export]
macro_rules! impl_audio_mixer_backend {
    ($mixer:ident) => {
        fn extract_sound_pcm(
            &self,
            sound: $crate::backend::audio::SoundHandle,
            start: usize,
            length: usize,
            emit: &mut dyn FnMut([f32; 2]) -> bool,
        ) -> Option<usize> {
            self.$mixer.extract_sound_pcm(sound, start, length, emit)
        }

        #[inline]
        fn register_sound(&mut self, swf_sound: &swf::Sound) -> Result<SoundHandle, RegisterError> {
            self.$mixer.register_sound(swf_sound)
        }

        #[inline]
        fn register_mp3(&mut self, data: &[u8]) -> Result<SoundHandle, DecodeError> {
            self.$mixer.register_mp3(data)
        }

        #[inline]
        fn start_stream(
            &mut self,
            clip_data: $crate::tag_utils::SwfSlice,
            stream_info: &swf::SoundStreamHead,
        ) -> Result<SoundInstanceHandle, DecodeError> {
            self.$mixer.start_stream(clip_data, stream_info)
        }

        #[inline]
        fn start_sound(
            &mut self,
            sound_handle: SoundHandle,
            settings: &swf::SoundInfo,
        ) -> Result<SoundInstanceHandle, DecodeError> {
            self.$mixer.start_sound(sound_handle, settings)
        }

        #[inline]
        fn start_substream(
            &mut self,
            stream_data: ruffle_core::backend::audio::Substream,
            stream_info: &SoundStreamInfo,
        ) -> Result<SoundInstanceHandle, DecodeError> {
            self.$mixer.start_substream(stream_data, stream_info)
        }

        #[inline]
        fn stop_sound(&mut self, sound: SoundInstanceHandle) {
            self.$mixer.stop_sound(sound)
        }

        #[inline]
        fn stop_all_sounds(&mut self) {
            self.$mixer.stop_all_sounds()
        }

        #[inline]
        fn get_sound_position(&self, instance: SoundInstanceHandle) -> Option<f64> {
            self.$mixer.get_sound_position(instance)
        }

        #[inline]
        fn get_sound_duration(&self, sound: SoundHandle) -> Option<$crate::FloatDuration> {
            self.$mixer.get_sound_duration(sound)
        }

        #[inline]
        fn get_sound_size(&self, sound: SoundHandle) -> Option<u32> {
            self.$mixer.get_sound_size(sound)
        }

        #[inline]
        fn get_sound_format(&self, sound: SoundHandle) -> Option<&swf::SoundFormat> {
            self.$mixer.get_sound_format(sound)
        }

        #[inline]
        fn set_sound_transform(
            &mut self,
            instance: SoundInstanceHandle,
            transform: SoundTransform,
        ) {
            self.$mixer.set_sound_transform(instance, transform)
        }

        #[inline]
        fn get_sound_peak(&mut self, instance: SoundInstanceHandle) -> Option<[f32; 2]> {
            self.$mixer.get_sound_peak(instance)
        }

        #[inline]
        fn volume(&self) -> f32 {
            self.$mixer.volume()
        }

        #[inline]
        fn set_volume(&mut self, volume: f32) {
            self.$mixer.set_volume(volume)
        }

        fn get_sample_history(&self) -> [[f32; 2]; 1024] {
            self.$mixer.get_sample_history()
        }
    };
}
