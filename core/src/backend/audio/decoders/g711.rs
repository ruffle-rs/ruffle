use super::{Decoder, SeekableDecoder};
use byteorder::ReadBytesExt;
use std::io::{Cursor, Read};

const ALAW_TABLE: [i16; 256] = [
    -5504, -5248, -6016, -5760, -4480, -4224, -4992, -4736, -7552, -7296, -8064, -7808, -6528,
    -6272, -7040, -6784, -2752, -2624, -3008, -2880, -2240, -2112, -2496, -2368, -3776, -3648,
    -4032, -3904, -3264, -3136, -3520, -3392, -22016, -20992, -24064, -23040, -17920, -16896,
    -19968, -18944, -30208, -29184, -32256, -31232, -26112, -25088, -28160, -27136, -11008, -10496,
    -12032, -11520, -8960, -8448, -9984, -9472, -15104, -14592, -16128, -15616, -13056, -12544,
    -14080, -13568, -344, -328, -376, -360, -280, -264, -312, -296, -472, -456, -504, -488, -408,
    -392, -440, -424, -88, -72, -120, -104, -24, -8, -56, -40, -216, -200, -248, -232, -152, -136,
    -184, -168, -1376, -1312, -1504, -1440, -1120, -1056, -1248, -1184, -1888, -1824, -2016, -1952,
    -1632, -1568, -1760, -1696, -688, -656, -752, -720, -560, -528, -624, -592, -944, -912, -1008,
    -976, -816, -784, -880, -848, 5504, 5248, 6016, 5760, 4480, 4224, 4992, 4736, 7552, 7296, 8064,
    7808, 6528, 6272, 7040, 6784, 2752, 2624, 3008, 2880, 2240, 2112, 2496, 2368, 3776, 3648, 4032,
    3904, 3264, 3136, 3520, 3392, 22016, 20992, 24064, 23040, 17920, 16896, 19968, 18944, 30208,
    29184, 32256, 31232, 26112, 25088, 28160, 27136, 11008, 10496, 12032, 11520, 8960, 8448, 9984,
    9472, 15104, 14592, 16128, 15616, 13056, 12544, 14080, 13568, 344, 328, 376, 360, 280, 264,
    312, 296, 472, 456, 504, 488, 408, 392, 440, 424, 88, 72, 120, 104, 24, 8, 56, 40, 216, 200,
    248, 232, 152, 136, 184, 168, 1376, 1312, 1504, 1440, 1120, 1056, 1248, 1184, 1888, 1824, 2016,
    1952, 1632, 1568, 1760, 1696, 688, 656, 752, 720, 560, 528, 624, 592, 944, 912, 1008, 976, 816,
    784, 880, 848,
];

const MULAW_TABLE: [i16; 256] = [
    -32124, -31100, -30076, -29052, -28028, -27004, -25980, -24956, -23932, -22908, -21884, -20860,
    -19836, -18812, -17788, -16764, -15996, -15484, -14972, -14460, -13948, -13436, -12924, -12412,
    -11900, -11388, -10876, -10364, -9852, -9340, -8828, -8316, -7932, -7676, -7420, -7164, -6908,
    -6652, -6396, -6140, -5884, -5628, -5372, -5116, -4860, -4604, -4348, -4092, -3900, -3772,
    -3644, -3516, -3388, -3260, -3132, -3004, -2876, -2748, -2620, -2492, -2364, -2236, -2108,
    -1980, -1884, -1820, -1756, -1692, -1628, -1564, -1500, -1436, -1372, -1308, -1244, -1180,
    -1116, -1052, -988, -924, -876, -844, -812, -780, -748, -716, -684, -652, -620, -588, -556,
    -524, -492, -460, -428, -396, -372, -356, -340, -324, -308, -292, -276, -260, -244, -228, -212,
    -196, -180, -164, -148, -132, -120, -112, -104, -96, -88, -80, -72, -64, -56, -48, -40, -32,
    -24, -16, -8, 0, 32124, 31100, 30076, 29052, 28028, 27004, 25980, 24956, 23932, 22908, 21884,
    20860, 19836, 18812, 17788, 16764, 15996, 15484, 14972, 14460, 13948, 13436, 12924, 12412,
    11900, 11388, 10876, 10364, 9852, 9340, 8828, 8316, 7932, 7676, 7420, 7164, 6908, 6652, 6396,
    6140, 5884, 5628, 5372, 5116, 4860, 4604, 4348, 4092, 3900, 3772, 3644, 3516, 3388, 3260, 3132,
    3004, 2876, 2748, 2620, 2492, 2364, 2236, 2108, 1980, 1884, 1820, 1756, 1692, 1628, 1564, 1500,
    1436, 1372, 1308, 1244, 1180, 1116, 1052, 988, 924, 876, 844, 812, 780, 748, 716, 684, 652,
    620, 588, 556, 524, 492, 460, 428, 396, 372, 356, 340, 324, 308, 292, 276, 260, 244, 228, 212,
    196, 180, 164, 148, 132, 120, 112, 104, 96, 88, 80, 72, 64, 56, 48, 40, 32, 24, 16, 8, 0,
];

pub struct G711ALawDecoder<R: Read> {
    reader: R,
}

impl<R: Read> G711ALawDecoder<R> {
    pub const fn new(reader: R) -> Self {
        Self { reader }
    }

    #[inline]
    fn read_sample(&mut self) -> Option<i16> {
        let sample = self.reader.read_u8().ok()?;

        Some(ALAW_TABLE[sample as usize])
    }
}

impl<R: Read> Iterator for G711ALawDecoder<R> {
    type Item = [i16; 2];

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.read_sample()?;

        Some([sample, sample])
    }
}

impl<R: Read + Send + Sync> Decoder for G711ALawDecoder<R> {
    #[inline]
    fn num_channels(&self) -> u8 {
        1
    }

    #[inline]
    fn sample_rate(&self) -> u16 {
        8000
    }
}

impl<R: AsRef<[u8]> + Send + Sync> SeekableDecoder for G711ALawDecoder<Cursor<R>> {
    #[inline]
    fn reset(&mut self) {
        self.reader.set_position(0);
    }

    #[inline]
    fn seek_to_sample_frame(&mut self, frame: u32) {
        let pos = u64::from(frame);
        self.reader.set_position(pos);
    }
}

pub struct G711MuLawDecoder<R: Read> {
    reader: R,
}

impl<R: Read> G711MuLawDecoder<R> {
    pub const fn new(reader: R) -> Self {
        Self { reader }
    }

    #[inline]
    fn read_sample(&mut self) -> Option<i16> {
        let sample = self.reader.read_u8().ok()?;
        Some(MULAW_TABLE[sample as usize])
    }
}

impl<R: Read> Iterator for G711MuLawDecoder<R> {
    type Item = [i16; 2];

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.read_sample()?;
        Some([sample, sample])
    }
}

impl<R: Read + Send + Sync> Decoder for G711MuLawDecoder<R> {
    #[inline]
    fn num_channels(&self) -> u8 {
        1
    }

    #[inline]
    fn sample_rate(&self) -> u16 {
        8000
    }
}

impl<R: AsRef<[u8]> + Send + Sync> SeekableDecoder for G711MuLawDecoder<Cursor<R>> {
    #[inline]
    fn reset(&mut self) {
        self.reader.set_position(0);
    }

    #[inline]
    fn seek_to_sample_frame(&mut self, frame: u32) {
        let pos: u64 = u64::from(frame);

        self.reader.set_position(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn alaw_reset() {
        let data: Vec<u8> = (0..10).collect();
        let mut decoder = G711ALawDecoder::new(Cursor::new(data));

        let first = decoder.next().unwrap();
        decoder.next();
        decoder.reset();
        assert_eq!(decoder.next().unwrap(), first);
    }

    #[test]
    fn alaw_seek() {
        let data: Vec<u8> = (0..10).collect();
        let mut decoder = G711ALawDecoder::new(Cursor::new(data.clone()));

        // Read all samples sequentially
        let samples: Vec<_> = decoder.by_ref().collect();

        // Seeking to frame N should produce the same sample as index N
        for i in 0..data.len() as u32 {
            decoder.seek_to_sample_frame(i);
            assert_eq!(decoder.next().unwrap(), samples[i as usize]);
        }
    }

    #[test]
    fn mulaw_reset() {
        let data: Vec<u8> = (0..10).collect();
        let mut decoder = G711MuLawDecoder::new(Cursor::new(data));

        let first = decoder.next().unwrap();
        decoder.next();
        decoder.reset();
        assert_eq!(decoder.next().unwrap(), first);
    }

    #[test]
    fn mulaw_seek() {
        let data: Vec<u8> = (0..10).collect();
        let mut decoder = G711MuLawDecoder::new(Cursor::new(data.clone()));

        let samples: Vec<_> = decoder.by_ref().collect();

        for i in 0..data.len() as u32 {
            decoder.seek_to_sample_frame(i);
            assert_eq!(decoder.next().unwrap(), samples[i as usize]);
        }
    }
}
