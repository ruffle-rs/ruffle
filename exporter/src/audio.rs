use ruffle_core::backend::audio::{
    AudioBackend, AudioMixer, DecodeError, RegisterError, SoundHandle, SoundInstanceHandle,
    SoundStreamInfo, SoundTransform, swf,
};
use ruffle_core::impl_audio_mixer_backend;

pub struct BufferAudioBackend {
    mixer: AudioMixer,
    buffer: Vec<f32>,

    samples_per_frame: f64,
    adjustment: f64,
    len: usize,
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
            samples_per_frame: 0.0,
            adjustment: 0.0,
            len: 0,
        }
    }

    pub fn buffer(&self) -> &[f32] {
        &self.buffer[0..self.len]
    }
}

impl AudioBackend for BufferAudioBackend {
    impl_audio_mixer_backend!(mixer);

    fn play(&mut self) {}
    fn pause(&mut self) {}

    fn set_frame_rate(&mut self, frame_rate: f64) {
        self.samples_per_frame = Self::SAMPLE_RATE as f64 / frame_rate;
        self.buffer.resize(
            Self::NUM_CHANNELS as usize * (self.samples_per_frame.ceil() as usize),
            0.0,
        );
    }

    fn tick(&mut self) {
        let rounded = (self.samples_per_frame + self.adjustment).round();
        self.adjustment = self.samples_per_frame - rounded;
        self.len = Self::NUM_CHANNELS as usize * rounded as usize;
        debug_assert!(!self.buffer.is_empty());
        self.mixer.mix::<f32>(&mut self.buffer[0..self.len]);
    }
}
