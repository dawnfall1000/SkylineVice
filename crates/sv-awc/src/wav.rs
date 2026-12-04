//! Minimal 16-bit PCM WAV writer for local listening checks of decoded stems.
//! Output stays on the user's machine (title-derived audio).

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};

use crate::stems::PcmSink;

pub struct WavSet {
    files: Vec<(BufWriter<File>, u32, u16)>,
    pub error: Option<io::Error>,
}

impl WavSet {
    pub fn create(dir: &str, prefix: &str, channels: &[u16]) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut files = Vec::new();
        for (i, &ch) in channels.iter().enumerate() {
            let mut w = BufWriter::new(File::create(format!("{dir}/{prefix}-stem{i}.wav"))?);
            w.write_all(&[0u8; 44])?;
            files.push((w, 0u32, ch));
        }
        Ok(Self { files, error: None })
    }

    pub fn finish(mut self) -> io::Result<()> {
        if let Some(e) = self.error.take() {
            return Err(e);
        }
        for (w, bytes, ch) in &mut self.files {
            let rate = 48_000u32;
            let block = 2 * *ch;
            let mut h = Vec::with_capacity(44);
            h.extend_from_slice(b"RIFF");
            h.extend_from_slice(&(36 + *bytes).to_le_bytes());
            h.extend_from_slice(b"WAVEfmt ");
            h.extend_from_slice(&16u32.to_le_bytes());
            h.extend_from_slice(&1u16.to_le_bytes());
            h.extend_from_slice(&ch.to_le_bytes());
            h.extend_from_slice(&rate.to_le_bytes());
            h.extend_from_slice(&(rate * block as u32).to_le_bytes());
            h.extend_from_slice(&block.to_le_bytes());
            h.extend_from_slice(&16u16.to_le_bytes());
            h.extend_from_slice(b"data");
            h.extend_from_slice(&bytes.to_le_bytes());
            w.flush()?;
            let f = w.get_mut();
            f.seek(SeekFrom::Start(0))?;
            f.write_all(&h)?;
        }
        Ok(())
    }
}

impl PcmSink for WavSet {
    fn write(&mut self, stem: usize, pcm: &[i16]) {
        if self.error.is_some() {
            return;
        }
        let (w, bytes, _) = &mut self.files[stem];
        let mut b = Vec::with_capacity(pcm.len() * 2);
        for v in pcm {
            b.extend_from_slice(&v.to_le_bytes());
        }
        match w.write_all(&b) {
            Ok(()) => *bytes += b.len() as u32,
            Err(e) => self.error = Some(e),
        }
    }
}
