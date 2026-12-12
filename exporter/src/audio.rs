use ruffle_core::backend::audio::{
    AudioBackend, AudioMixer, DecodeError, RegisterError, SoundHandle, SoundInstanceHandle,
    SoundStreamInfo, SoundTransform, swf,
};
use ruffle_core::impl_audio_mixer_backend;

pub struct BufferAudioBackend {
    mixer: AudioMixer,
    pub buffer: Vec<f32>,
}

impl BufferAudioBackend {
    pub const NUM_CHANNELS: u8 = 2;
    pub const SAMPLE_RATE: u32 = 44100;
    pub const WAV_SPEC: hound::WavSpec = hound::WavSpec {
        channels: Self::NUM_CHANNELS as u16,
        sample_rate: Self::SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    pub fn new() -> BufferAudioBackend {
        BufferAudioBackend {
            mixer: AudioMixer::new(Self::NUM_CHANNELS, Self::SAMPLE_RATE),
            buffer: vec![],
        }
    }
}

impl AudioBackend for BufferAudioBackend {
    impl_audio_mixer_backend!(mixer);

    fn play(&mut self) {}
    fn pause(&mut self) {}

    fn set_frame_rate(&mut self, frame_rate: f64) {
        let new_buffer_size =
            ((Self::NUM_CHANNELS as u32 * Self::SAMPLE_RATE) as f64 / frame_rate).round() as usize;
        self.buffer.resize(new_buffer_size, 0.0);
    }

    fn tick(&mut self) {
        debug_assert!(!self.buffer.is_empty());
        self.mixer.mix::<f32>(self.buffer.as_mut());
    }
}
