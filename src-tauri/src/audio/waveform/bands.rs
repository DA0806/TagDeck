use crate::audio::waveform::filters::{ButterworthKind, SosCascade, SosSection};

/// Frequency definitions matching Tidal-Extractor's Rekordbox `club` preset:
/// - Low:  Butterworth 2nd-order lowpass @ 250 Hz (12 dB/oct)
/// - Mid:  Butterworth 2nd-order highpass @ 250 Hz cascaded with 2nd-order lowpass @ 1200 Hz
/// - High: Butterworth 2nd-order highpass @ 2000 Hz cascaded with 2nd-order lowpass @ 3000 Hz
pub const CLUB_LOW_LP_HZ: f64 = 250.0;
pub const CLUB_MID_HP_HZ: f64 = 250.0;
pub const CLUB_MID_LP_HZ: f64 = 1200.0;
pub const CLUB_HIGH_HP_HZ: f64 = 2000.0;
pub const CLUB_HIGH_LP_HZ: f64 = 3000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandKind {
    Low,
    Mid,
    High,
}

#[derive(Debug, Clone)]
pub struct ClubChannelFilters {
    pub low: SosCascade,
    pub mid: SosCascade,
    pub high: SosCascade,
}

impl ClubChannelFilters {
    pub fn new(sample_rate_hz: f64) -> Self {
        let low = SosCascade::new(vec![SosSection::from_butterworth(
            ButterworthKind::Lowpass,
            CLUB_LOW_LP_HZ,
            sample_rate_hz,
        )]);

        let mid = SosCascade::new(vec![
            SosSection::from_butterworth(ButterworthKind::Highpass, CLUB_MID_HP_HZ, sample_rate_hz),
            SosSection::from_butterworth(ButterworthKind::Lowpass, CLUB_MID_LP_HZ, sample_rate_hz),
        ]);

        let high = SosCascade::new(vec![
            SosSection::from_butterworth(
                ButterworthKind::Highpass,
                CLUB_HIGH_HP_HZ,
                sample_rate_hz,
            ),
            SosSection::from_butterworth(ButterworthKind::Lowpass, CLUB_HIGH_LP_HZ, sample_rate_hz),
        ]);

        Self { low, mid, high }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f64) -> (f64, f64, f64) {
        (
            self.low.process_sample(x),
            self.mid.process_sample(x),
            self.high.process_sample(x),
        )
    }
}

/// Multi-channel stateful `club` filter bank.
/// Each channel preserves its own SOS delay state across packet/chunk boundaries.
#[derive(Debug, Clone)]
pub struct ClubBandFilterBank {
    sample_rate_hz: f64,
    channels: Vec<ClubChannelFilters>,
}

impl ClubBandFilterBank {
    pub fn new(sample_rate_hz: f64, channel_count: usize) -> Self {
        let count = channel_count.max(1);
        let channels = (0..count)
            .map(|_| ClubChannelFilters::new(sample_rate_hz))
            .collect();
        Self {
            sample_rate_hz,
            channels,
        }
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[inline]
    pub fn process_channel_sample(&mut self, ch: usize, x: f64) -> (f64, f64, f64) {
        self.channels[ch].process_sample(x)
    }

    pub fn channel_filters(&self, ch: usize) -> &ClubChannelFilters {
        &self.channels[ch]
    }
}
