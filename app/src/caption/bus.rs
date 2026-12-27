//! Non-blocking audio tap: stereo 48 kHz PCM → 16 kHz mono resampler,
//! lightweight RMS VAD gate, and bounded drop-oldest ring buffer.
use std::collections::VecDeque;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
/// Maximum buffered audio (~10 seconds at 16 kHz mono).
const MAX_RING_SAMPLES: usize = TARGET_SAMPLE_RATE as usize * 10;

/// Bounded ring buffer for 16 kHz mono PCM samples (drops oldest when full).
pub struct CaptionBus {
    ring: VecDeque<i16>,
    /// Fractional sample accumulator for 48 kHz → 16 kHz downsampling (ratio 3:1).
    downsample_acc: i64,
    downsample_count: usize,
    pub vad_threshold: f32,
    pub last_rms: f32,
    pub speech_active: bool,
    pub dropped_samples: u64,
    pub audio_pts_ms: u64,
}

impl Default for CaptionBus {
    fn default() -> Self {
        Self {
            ring: VecDeque::with_capacity(TARGET_SAMPLE_RATE as usize * 2),
            downsample_acc: 0,
            downsample_count: 0,
            vad_threshold: 0.015,
            last_rms: 0.0,
            speech_active: false,
            dropped_samples: 0,
            audio_pts_ms: 0,
        }
    }
}

impl CaptionBus {
    /// Pushes interleaved stereo i16 frames (48 kHz) into the ring buffer as 16 kHz mono.
    /// Never blocks; drops oldest samples when full.
    pub fn push_stereo_48k(&mut self, samples: &[[i16; 2]]) {
        if samples.is_empty() {
            return;
        }
        let mut sq_sum = 0.0_f64;
        let mut pushed = 0usize;
        for &[l, r] in samples {
            let mono = (i32::from(l) + i32::from(r)) / 2;
            self.downsample_acc += i64::from(mono);
            self.downsample_count += 1;
            if self.downsample_count >= 3 {
                let avg = (self.downsample_acc / self.downsample_count as i64)
                    .clamp(i64::from(i16::MIN), i64::from(i16::MAX))
                    as i16;
                self.downsample_acc = 0;
                self.downsample_count = 0;
                let norm = f64::from(avg) / 32768.0;
                sq_sum += norm * norm;
                pushed += 1;
                if self.ring.len() >= MAX_RING_SAMPLES {
                    self.ring.pop_front();
                    self.dropped_samples += 1;
                }
                self.ring.push_back(avg);
            }
        }
        if pushed > 0 {
            let rms = (sq_sum / pushed as f64).sqrt() as f32;
            self.last_rms = rms * 0.35 + self.last_rms * 0.65;
            self.speech_active = self.last_rms >= self.vad_threshold;
            self.audio_pts_ms = self
                .audio_pts_ms
                .saturating_add((pushed as u64 * 1000) / u64::from(TARGET_SAMPLE_RATE));
        }
    }

    pub fn drain_chunk(&mut self, max_samples: usize) -> Vec<i16> {
        let count = self.ring.len().min(max_samples);
        self.ring.drain(..count).collect()
    }

    #[cfg(test)]
    pub fn buffered_samples(&self) -> usize {
        self.ring.len()
    }

    #[cfg(test)]
    pub fn drain_all(&mut self) -> Vec<i16> {
        self.ring.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsamples_48k_stereo_to_16k_mono_and_detects_speech() {
        let mut bus = CaptionBus::default();
        let loud = vec![[12_000i16, 12_000i16]; 480];
        bus.push_stereo_48k(&loud);
        assert_eq!(bus.buffered_samples(), 160);
        assert!(bus.speech_active);
        assert!(bus.audio_pts_ms >= 10);
        let drained = bus.drain_all();
        assert_eq!(drained.len(), 160);
        assert_eq!(drained[0], 12_000);
    }

    #[test]
    fn drops_oldest_when_ring_is_full() {
        let mut bus = CaptionBus::default();
        let chunk = vec![[1000i16, 1000i16]; 3 * (TARGET_SAMPLE_RATE as usize * 11)];
        bus.push_stereo_48k(&chunk);
        assert_eq!(bus.buffered_samples(), MAX_RING_SAMPLES);
        assert!(bus.dropped_samples > 0);
    }
}
