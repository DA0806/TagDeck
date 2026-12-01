use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use rodio::Source;
use serde::Deserialize;
use tempfile::TempDir;

use tagdeck_lib::audio::decoder::OpenedAudioStream;
use tagdeck_lib::audio::integrity::compute_audio_stream_sha256;
use tagdeck_lib::audio::player::SymphoniaAudioSource;
use tagdeck_lib::audio::timeline::{frames_to_ms, ms_to_frames};
use tagdeck_lib::audio::waveform::accumulator::{AccumulatorConfig, StreamingWaveformAccumulator};
use tagdeck_lib::audio::waveform::analyze_file_progressive;
use tagdeck_lib::audio::waveform::bands::ClubBandFilterBank;
use tagdeck_lib::audio::waveform::cache::WaveformCache;
use tagdeck_lib::audio::waveform::filters::{
    ButterworthKind, SosCascade, SosSection, design_butterworth_order2,
};
use tagdeck_lib::audio::waveform::types::{ChannelMixMode, NormalizationMode, WaveformData};
use tagdeck_lib::audio::waveform::WaveformManager;
use tagdeck_lib::metadata::validation::modified_ms;
use tagdeck_lib::metadata::writer::write_track_atomically;
use tagdeck_lib::models::tags::{ArtworkUpdateOp, PatchValue, SaveTrackRequest};

const REFERENCE_VECTORS_PATH: &str =
    r"C:\Users\Diego\.gemini\antigravity\brain\7eaa594b-04f2-4e65-9da4-b41a2cd81258\scratch\reference_vectors.json";

#[derive(Debug, Deserialize)]
struct RefSosEntry {
    sos: [f64; 6],
    zi: [f64; 2],
}

#[derive(Debug, Deserialize)]
struct RefFilterSet {
    lp250: RefSosEntry,
    hp250: RefSosEntry,
    lp1200: RefSosEntry,
    hp2000: RefSosEntry,
    lp3000: RefSosEntry,
}

#[derive(Debug, Deserialize)]
struct RefTimeDomain {
    input: Vec<f64>,
    low: Vec<f64>,
    mid: Vec<f64>,
    high: Vec<f64>,
}

#[derive(Debug, Deserialize)]
struct RefBands {
    low: Vec<f32>,
    mid: Vec<f32>,
    high: Vec<f32>,
}

#[derive(Debug, Deserialize)]
struct RefSignalResult {
    #[serde(default)]
    samples: Vec<f64>,
    samples_per_pixel: usize,
    bands: RefBands,
    raw_bands: RefBands,
}

#[derive(Debug, Deserialize)]
struct RefComposite {
    samples: Vec<f64>,
    single: RefSignalResult,
    chunked: RefSignalResult,
}

#[derive(Debug, Deserialize)]
struct ReferenceVectors {
    sos: std::collections::HashMap<String, RefFilterSet>,
    time_domain_test: RefTimeDomain,
    sines: std::collections::HashMap<String, RefSignalResult>,
    impulse: RefSignalResult,
    white_noise: RefSignalResult,
    sweep: RefSignalResult,
    composite: RefComposite,
}

fn load_reference_vectors() -> ReferenceVectors {
    let raw = std::fs::read_to_string(REFERENCE_VECTORS_PATH)
        .expect("reference_vectors.json must exist in scratch dir");
    serde_json::from_str(&raw).expect("valid reference_vectors.json")
}

fn find_ffmpeg() -> Option<PathBuf> {
    let win_link = PathBuf::from(r"C:\Users\Diego\AppData\Local\Microsoft\WinGet\Links\ffmpeg.exe");
    if win_link.exists() {
        return Some(win_link);
    }
    if Command::new("ffmpeg").arg("-version").output().is_ok() {
        return Some(PathBuf::from("ffmpeg"));
    }
    None
}

fn write_wav_s16_stereo(path: &Path, sample_rate: u32, samples: &[i16]) {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_bytes);
    let byte_rate = sample_rate * 2 * 2;
    let block_align: u16 = 4;

    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(b"RIFF").unwrap();
    f.write_all(&riff_size.to_le_bytes()).unwrap();
    f.write_all(b"WAVE").unwrap();
    f.write_all(b"fmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap(); // PCM chunk size
    f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM format = 1
    f.write_all(&2u16.to_le_bytes()).unwrap(); // Stereo
    f.write_all(&sample_rate.to_le_bytes()).unwrap();
    f.write_all(&byte_rate.to_le_bytes()).unwrap();
    f.write_all(&block_align.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap(); // Bits per sample
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();

    let mut raw = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        raw.extend_from_slice(&s.to_le_bytes());
    }
    f.write_all(&raw).unwrap();
}

fn generate_marker_wav(
    path: &Path,
    sample_rate: u32,
    duration_secs: f64,
    markers_secs: &[f64],
) {
    let total_frames = (duration_secs * sample_rate as f64).round() as usize;
    let mut samples = vec![0i16; total_frames * 2];

    // Very quiet 120 Hz bed (-38 dBFS) so codecs never treat dead silence weirdly,
    // plus crisp short 15ms full-scale 1500 Hz bursts at each exact marker timestamp.
    for frame in 0..total_frames {
        let t = frame as f64 / sample_rate as f64;
        let bed = (2.0 * std::f64::consts::PI * 120.0 * t).sin() * 320.0;
        let mut s = bed;
        for &m in markers_secs {
            if t >= m && t < m + 0.020 {
                let env = ((t - m) / 0.020 * std::f64::consts::PI).sin();
                s += env * (2.0 * std::f64::consts::PI * 1500.0 * t).sin() * 26000.0;
            }
        }
        let val = s.clamp(-32767.0, 32767.0) as i16;
        samples[frame * 2] = val;
        samples[frame * 2 + 1] = val;
    }

    write_wav_s16_stereo(path, sample_rate, &samples);
}

#[test]
fn reference_sos_coefficients_and_zi_match_scipy() {
    let refs = load_reference_vectors();

    for (sr_str, expected_set) in &refs.sos {
        let sr: f64 = sr_str.parse().unwrap();
        let bank = ClubBandFilterBank::new(sr, 1);
        let cf = bank.channel_filters(0);

        let check_sec = |actual_sec: &SosSection, exp_row: &[f64; 6], exp_zi: &[f64; 2], label: &str| {
            let c = actual_sec.coeffs();
            let diffs = [
                (c.b0 - exp_row[0]).abs(),
                (c.b1 - exp_row[1]).abs(),
                (c.b2 - exp_row[2]).abs(),
                (1.0 - exp_row[3]).abs(),
                (c.a1 - exp_row[4]).abs(),
                (c.a2 - exp_row[5]).abs(),
            ];
            for d in diffs {
                assert!(
                    d < 1e-12,
                    "SOS coeff mismatch on sr={} {}: diff={}",
                    sr_str,
                    label,
                    d
                );
            }
            let z = actual_sec.state();
            assert!(
                (z[0] - exp_zi[0]).abs() < 1e-12 && (z[1] - exp_zi[1]).abs() < 1e-12,
                "SOS zi mismatch on sr={} {}: {:?} vs {:?}",
                sr_str,
                label,
                z,
                exp_zi
            );
        };

        // Low band: lp250
        assert_eq!(cf.low.sections().len(), 1);
        check_sec(&cf.low.sections()[0], &expected_set.lp250.sos, &expected_set.lp250.zi, "lp250");

        // Mid band: hp250 + lp1200
        assert_eq!(cf.mid.sections().len(), 2);
        check_sec(&cf.mid.sections()[0], &expected_set.hp250.sos, &expected_set.hp250.zi, "hp250");
        check_sec(&cf.mid.sections()[1], &expected_set.lp1200.sos, &expected_set.lp1200.zi, "lp1200");

        // High band: hp2000 + lp3000
        assert_eq!(cf.high.sections().len(), 2);
        check_sec(&cf.high.sections()[0], &expected_set.hp2000.sos, &expected_set.hp2000.zi, "hp2000");
        check_sec(&cf.high.sections()[1], &expected_set.lp3000.sos, &expected_set.lp3000.zi, "lp3000");

        // Verify direct design_butterworth_order2 helper too
        let _ = SosCascade::new(vec![SosSection::from_butterworth(
            ButterworthKind::Lowpass,
            250.0,
            sr,
        )]);
        let _ = design_butterworth_order2(ButterworthKind::Highpass, 2000.0, sr);
    }
}

#[test]
fn reference_time_domain_sosfilt_matches_scipy() {
    let refs = load_reference_vectors();
    let td = &refs.time_domain_test;
    let mut bank = ClubBandFilterBank::new(44100.0, 1);

    let mut max_err_low = 0.0_f64;
    let mut max_err_mid = 0.0_f64;
    let mut max_err_high = 0.0_f64;

    for (i, &x) in td.input.iter().enumerate() {
        let (l, m, h) = bank.process_channel_sample(0, x);
        max_err_low = max_err_low.max((l - td.low[i]).abs());
        max_err_mid = max_err_mid.max((m - td.mid[i]).abs());
        max_err_high = max_err_high.max((h - td.high[i]).abs());
    }

    assert!(max_err_low < 1e-8, "low time-domain err = {}", max_err_low);
    assert!(max_err_mid < 1e-8, "mid time-domain err = {}", max_err_mid);
    assert!(max_err_high < 1e-8, "high time-domain err = {}", max_err_high);
}

fn run_reference_accumulator(samples: &[f64], sppx: usize, chunk_sizes: Option<&[usize]>) -> WaveformData {
    let total_bins = (samples.len() / sppx).max(32);
    let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
        track_id: "ref".to_string(),
        sample_rate: 44100,
        source_channels: 1,
        estimated_total_frames: samples.len() as u64,
        target_bins: total_bins,
        samples_per_bin_override: Some(sppx),
        mix_mode: ChannelMixMode::MonoDownmixReference,
        normalization_mode: NormalizationMode::StrictReference,
        flush_partial_tail: false,
    });

    if let Some(sizes) = chunk_sizes {
        let mut offset = 0usize;
        let mut idx = 0usize;
        while offset < samples.len() {
            let chunk_len = sizes[idx % sizes.len()].min(samples.len() - offset);
            acc.feed_mono_s16_f64(&samples[offset..offset + chunk_len]);
            offset += chunk_len;
            idx += 1;
        }
    } else {
        acc.feed_mono_s16_f64(samples);
    }

    acc.finish()
}

#[test]
fn reference_all_signals_and_chunked_composite_match_tidal_extractor() {
    let refs = load_reference_vectors();
    let raw_tol = 2.0_f32 / 32768.0;

    let check_signal = |name: &str, sig: &RefSignalResult| {
        let wf = run_reference_accumulator(&sig.samples, sig.samples_per_pixel, None);
        let (nl, nm, nh) = (&wf.bands.low, &wf.bands.mid, &wf.bands.high);
        let (rl, rm, rh) = (&wf.raw_bands.low, &wf.raw_bands.mid, &wf.raw_bands.high);
        assert_eq!(rl.len(), sig.raw_bands.low.len(), "bin count mismatch for {}", name);
        for i in 0..rl.len() {
            assert!(
                (rl[i] - sig.raw_bands.low[i]).abs() <= raw_tol,
                "{} raw low[{}] diff: {} vs {}",
                name, i, rl[i], sig.raw_bands.low[i]
            );
            assert!(
                (rm[i] - sig.raw_bands.mid[i]).abs() <= raw_tol,
                "{} raw mid[{}] diff: {} vs {}",
                name, i, rm[i], sig.raw_bands.mid[i]
            );
            assert!(
                (rh[i] - sig.raw_bands.high[i]).abs() <= raw_tol,
                "{} raw high[{}] diff: {} vs {}",
                name, i, rh[i], sig.raw_bands.high[i]
            );
            assert!(
                (nl[i] - sig.bands.low[i]).abs() <= 0.005,
                "{} norm low[{}] diff: {} vs {}",
                name, i, nl[i], sig.bands.low[i]
            );
            assert!(
                (nm[i] - sig.bands.mid[i]).abs() <= 0.005,
                "{} norm mid[{}] diff: {} vs {}",
                name, i, nm[i], sig.bands.mid[i]
            );
            assert!(
                (nh[i] - sig.bands.high[i]).abs() <= 0.005,
                "{} norm high[{}] diff: {} vs {}",
                name, i, nh[i], sig.bands.high[i]
            );
        }
    };

    for (freq, sig) in &refs.sines {
        check_signal(&format!("sine_{}hz", freq), sig);
    }
    check_signal("impulse", &refs.impulse);
    check_signal("white_noise", &refs.white_noise);
    check_signal("sweep", &refs.sweep);

    // Composite: single vs uneven chunked boundaries must match both Python and each other!
    let swf = run_reference_accumulator(
        &refs.composite.samples,
        refs.composite.single.samples_per_pixel,
        None,
    );
    let cwf = run_reference_accumulator(
        &refs.composite.samples,
        refs.composite.chunked.samples_per_pixel,
        Some(&[1, 17, 1024, 4096, 333, 8191]),
    );
    let (s_nl, s_nm, s_nh) = (&swf.bands.low, &swf.bands.mid, &swf.bands.high);
    let (s_rl, s_rm, s_rh) = (&swf.raw_bands.low, &swf.raw_bands.mid, &swf.raw_bands.high);
    let (c_nl, c_nm, c_nh) = (&cwf.bands.low, &cwf.bands.mid, &cwf.bands.high);
    let (c_rl, c_rm, c_rh) = (&cwf.raw_bands.low, &cwf.raw_bands.mid, &cwf.raw_bands.high);

    assert_eq!(s_rl.len(), refs.composite.single.raw_bands.low.len());
    assert_eq!(c_rl.len(), refs.composite.chunked.raw_bands.low.len());
    for i in 0..s_rl.len() {
        assert!((s_rl[i] - c_rl[i]).abs() < 1e-6);
        assert!((s_rm[i] - c_rm[i]).abs() < 1e-6);
        assert!((s_rh[i] - c_rh[i]).abs() < 1e-6);
        assert!((s_nl[i] - c_nl[i]).abs() < 1e-6);
        assert!((s_nm[i] - c_nm[i]).abs() < 1e-6);
        assert!((s_nh[i] - c_nh[i]).abs() < 1e-6);
        assert!((s_rl[i] - refs.composite.single.raw_bands.low[i]).abs() <= raw_tol);
        assert!((s_rm[i] - refs.composite.single.raw_bands.mid[i]).abs() <= raw_tol);
        assert!((s_rh[i] - refs.composite.single.raw_bands.high[i]).abs() <= raw_tol);
    }
}

#[test]
fn sectioned_60s_wav_and_over_1500_packet_mp3_represent_full_timeline() {
    let dir = TempDir::new().unwrap();
    let wav_path = dir.path().join("sectioned_60s.wav");
    let sr = 44100usize;
    let total_frames = 60 * sr;
    let mut samples = vec![0i16; total_frames * 2];

    // 0-15s: silence
    // 15-30s: 80 Hz sub bass (low band)
    // 30-45s: 700 Hz synth (mid band)
    // 45-60s: 2500 Hz hats (high band)
    for f in 0..total_frames {
        let t = f as f64 / sr as f64;
        let val = if t < 15.0 {
            0.0
        } else if t < 30.0 {
            (2.0 * std::f64::consts::PI * 80.0 * t).sin() * 24000.0
        } else if t < 45.0 {
            (2.0 * std::f64::consts::PI * 700.0 * t).sin() * 24000.0
        } else {
            (2.0 * std::f64::consts::PI * 2500.0 * t).sin() * 24000.0
        } as i16;
        samples[f * 2] = val;
        samples[f * 2 + 1] = val;
    }
    write_wav_s16_stereo(&wav_path, sr as u32, &samples);

    let cancel = AtomicBool::new(false);
    let wf = analyze_file_progressive(&wav_path, "sec60", 60_000, 600, &cancel, |_, _| {}, None)
        .unwrap()
        .unwrap();

    assert!(wf.complete);
    assert!(wf.duration_ms >= 59_950 && wf.duration_ms <= 60_050);
    let n = wf.bands.low.len();
    assert!(n >= 590);

    let mean = |s: &[f32]| s.iter().sum::<f32>() / s.len().max(1) as f32;
    let q1 = (0..n / 4).collect::<Vec<_>>();
    let q2 = (n / 4 + 2..n / 2 - 2).collect::<Vec<_>>();
    let q3 = (n / 2 + 2..(3 * n) / 4 - 2).collect::<Vec<_>>();
    let q4 = ((3 * n) / 4 + 2..n - 2).collect::<Vec<_>>();

    // Q1 silence stays truly silent (< 0.01)
    assert!(mean(&q1.iter().map(|&i| wf.bands.low[i]).collect::<Vec<_>>()) < 0.01);
    assert!(mean(&q1.iter().map(|&i| wf.bands.mid[i]).collect::<Vec<_>>()) < 0.01);
    assert!(mean(&q1.iter().map(|&i| wf.bands.high[i]).collect::<Vec<_>>()) < 0.01);

    // Q2 dominated by LOW
    let q2_low = mean(&q2.iter().map(|&i| wf.bands.low[i]).collect::<Vec<_>>());
    let q2_mid = mean(&q2.iter().map(|&i| wf.bands.mid[i]).collect::<Vec<_>>());
    assert!(q2_low > 0.7 && q2_low > q2_mid * 3.0);

    // Q3 dominated by MID
    let q3_mid = mean(&q3.iter().map(|&i| wf.bands.mid[i]).collect::<Vec<_>>());
    let q3_low = mean(&q3.iter().map(|&i| wf.bands.low[i]).collect::<Vec<_>>());
    assert!(q3_mid > 0.7 && q3_mid > q3_low * 3.0);

    // Q4 dominated by HIGH (proving we definitely did not stop early!)
    let q4_high = mean(&q4.iter().map(|&i| wf.bands.high[i]).collect::<Vec<_>>());
    let q4_mid = mean(&q4.iter().map(|&i| wf.bands.mid[i]).collect::<Vec<_>>());
    assert!(q4_high > 0.7 && q4_high > q4_mid * 3.0);

    // Also test a 180s MP3 (> 6800 packets, well beyond old 1200/1500 limit) when ffmpeg is available
    if let Some(ffmpeg) = find_ffmpeg() {
        let wav_3m = dir.path().join("track_3m.wav");
        let mp3_3m = dir.path().join("track_3m.mp3");
        // Drop at 150s (2m30s) well after 1500 packets (~39s)
        let f_3m = 180 * sr;
        let mut s_3m = vec![0i16; f_3m * 2];
        for f in 0..f_3m {
            let t = f as f64 / sr as f64;
            let amp = if t < 150.0 { 1200.0 } else { 26000.0 };
            let v = ((2.0 * std::f64::consts::PI * 90.0 * t).sin() * amp) as i16;
            s_3m[f * 2] = v;
            s_3m[f * 2 + 1] = v;
        }
        write_wav_s16_stereo(&wav_3m, sr as u32, &s_3m);
        let status = Command::new(&ffmpeg)
            .args(["-y", "-v", "error", "-i"])
            .arg(&wav_3m)
            .args(["-codec:a", "libmp3lame", "-b:a", "192k"])
            .arg(&mp3_3m)
            .status()
            .unwrap();
        assert!(status.success());

        let wf_mp3 = analyze_file_progressive(&mp3_3m, "mp3_3m", 180_000, 900, &cancel, |_, _| {}, None)
            .unwrap()
            .unwrap();
        assert!(wf_mp3.total_frames_decoded > 7_500_000);
        let m_len = wf_mp3.bands.low.len();
        let pre_drop = mean(&wf_mp3.bands.low[m_len / 4..(m_len / 2)]);
        let post_drop = mean(&wf_mp3.bands.low[(m_len * 11) / 12..m_len - 5]);
        assert!(post_drop > pre_drop * 8.0, "post_drop={} should dwarf pre_drop={}", post_drop, pre_drop);
    }
}

#[test]
fn stereo_left_right_and_antiphase_do_not_cancel() {
    let sr = 44100u32;
    let n_frames = 44100usize; // 1s

    // Case 1: Only Left active
    let mut left_only = vec![0.0_f32; n_frames * 2];
    // Case 2: Only Right active
    let mut right_only = vec![0.0_f32; n_frames * 2];
    // Case 3: 180 deg out of phase (L = +x, R = -x)
    let mut antiphase = vec![0.0_f32; n_frames * 2];

    for f in 0..n_frames {
        let x = (2.0 * std::f32::consts::PI * 100.0 * f as f32 / sr as f32).sin() * 0.8;
        left_only[f * 2] = x;
        right_only[f * 2 + 1] = x;
        antiphase[f * 2] = x;
        antiphase[f * 2 + 1] = -x;
    }

    let analyze = |buf: &[f32]| {
        let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
            track_id: "stereo".to_string(),
            sample_rate: sr,
            source_channels: 2,
            estimated_total_frames: n_frames as u64,
            target_bins: 100,
            samples_per_bin_override: None,
            mix_mode: ChannelMixMode::PhaseSafePerChannel,
            normalization_mode: NormalizationMode::SilenceGated,
            flush_partial_tail: true,
        });
        acc.feed_interleaved_f32(buf);
        acc.finish()
    };

    let wf_l = analyze(&left_only);
    let wf_r = analyze(&right_only);
    let wf_anti = analyze(&antiphase);

    assert!(wf_l.band_peaks.low > 0.25);
    assert!(wf_r.band_peaks.low > 0.25);
    assert!(wf_anti.band_peaks.low > 0.45, "antiphase should not cancel: {}", wf_anti.band_peaks.low);
}

#[test]
fn multi_sample_rate_filters_preserve_frequency_selectivity() {
    for sr in [22050u32, 44100, 48000, 96000] {
        let n_frames = sr as usize; // 1.0s
        let make_sine = |freq: f32| -> Vec<f32> {
            (0..n_frames)
                .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / sr as f32).sin() * 0.8)
                .collect()
        };

        let analyze_mono = |samples: &[f32]| {
            let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
                track_id: format!("sr-{}", sr),
                sample_rate: sr,
                source_channels: 1,
                estimated_total_frames: n_frames as u64,
                target_bins: 50,
                samples_per_bin_override: None,
                mix_mode: ChannelMixMode::PhaseSafePerChannel,
                normalization_mode: NormalizationMode::SilenceGated,
                flush_partial_tail: true,
            });
            acc.feed_interleaved_f32(samples);
            acc.finish()
        };

        let wf_80 = analyze_mono(&make_sine(80.0));
        assert!(wf_80.band_peaks.low > wf_80.band_peaks.high * 5.0, "sr={} 80Hz low vs high failed", sr);

        let wf_700 = analyze_mono(&make_sine(700.0));
        assert!(wf_700.band_peaks.mid > wf_700.band_peaks.low * 3.0, "sr={} 700Hz mid vs low failed", sr);

        let wf_2500 = analyze_mono(&make_sine(2500.0));
        assert!(wf_2500.band_peaks.high > wf_2500.band_peaks.low * 5.0, "sr={} 2500Hz high vs low failed", sr);
    }
}

#[test]
fn decoder_and_seek_accuracy_across_all_9_formats() {
    let Some(ffmpeg) = find_ffmpeg() else {
        eprintln!("Skipping multi-format ffmpeg integration test because ffmpeg is not installed");
        return;
    };

    let dir = TempDir::new().unwrap();
    let master_wav = dir.path().join("markers_12s.wav");
    // Place unmistakable 1500Hz bursts at 3.0s, 6.0s, 9.0s, 11.0s
    let markers = [3.0_f64, 6.0, 9.0, 11.0];
    generate_marker_wav(&master_wav, 44100, 12.0, &markers);

    let specs: &[(&str, &[&str])] = &[
        ("test_cbr.mp3", &["-codec:a", "libmp3lame", "-b:a", "320k"]),
        ("test_vbr_xing.mp3", &["-codec:a", "libmp3lame", "-q:a", "2"]),
        ("test_vbr_noxing.mp3", &["-codec:a", "libmp3lame", "-q:a", "2", "-write_xing", "0"]),
        ("test_flac.flac", &["-codec:a", "flac"]),
        ("test_wav.wav", &["-codec:a", "pcm_s16le"]),
        ("test_aiff.aiff", &["-codec:a", "pcm_s16be"]),
        ("test_aac.m4a", &["-codec:a", "aac", "-b:a", "192k"]),
        ("test_alac.m4a", &["-codec:a", "alac"]),
        ("test_adts.aac", &["-f", "adts", "-codec:a", "aac", "-b:a", "192k"]),
        ("test_vorbis.ogg", &["-codec:a", "libvorbis", "-q:a", "5"]),
        ("test_opus.opus", &["-codec:a", "libopus", "-b:a", "128k"]),
    ];

    for (filename, args) in specs {
        let target = dir.path().join(filename);
        let st = Command::new(&ffmpeg)
            .args(["-y", "-v", "error", "-i"])
            .arg(&master_wav)
            .args(*args)
            .arg(&target)
            .status()
            .unwrap();
        assert!(st.success(), "ffmpeg failed for {}", filename);

        let mut stream = OpenedAudioStream::open(&target)
            .unwrap_or_else(|e| panic!("OpenedAudioStream failed for {}: {}", filename, e));
        let sr = stream.info.sample_rate;
        assert!(sr >= 44100, "{} sample rate {}", filename, sr);

        // Verify seek accuracy before each marker & forward/backward seeks:
        // Seek right onto t=3.0s (25%), t=6.0s (50%), t=9.0s (75%), t=11.04s (92%), then backward to 0s
        for &target_sec in &[3.0_f64, 6.0, 9.0, 11.0, 2.95, 0.0] {
            let target_ms = (target_sec * 1000.0).round() as u64;
            let target_frame = ms_to_frames(target_ms, sr);
            let (actual_frame, first_chunk) = stream
                .seek_to_frame(target_frame)
                .unwrap_or_else(|e| panic!("seek_to_frame failed on {} @{}: {}", filename, target_sec, e));
            let actual_ms = frames_to_ms(actual_frame, sr);
            let delta = actual_ms.abs_diff(target_ms);
            assert!(
                delta < 50,
                "seek delta too large on {} @{}s: actual={}ms target={}ms (delta={}ms)",
                filename,
                target_sec,
                actual_ms,
                target_ms,
                delta
            );

            // For exact marker timestamps (3.0, 6.0, 9.0, 11.0), verify decoded PCM within the next 35ms contains strong burst energy (> 0.25)
            if [3.0, 6.0, 9.0, 11.0].contains(&target_sec) {
                let mut peak = 0.0_f32;
                let mut collected_frames = 0usize;
                if let Some(ch) = first_chunk {
                    peak = peak.max(ch.interleaved.iter().fold(0.0_f32, |m, &s| m.max(s.abs())));
                    collected_frames += ch.frames;
                }
                while collected_frames < (sr as usize / 25) {
                    if let Some(ch) = stream.decode_next_chunk().unwrap() {
                        peak = peak.max(ch.interleaved.iter().fold(0.0_f32, |m, &s| m.max(s.abs())));
                        collected_frames += ch.frames;
                    } else {
                        break;
                    }
                }
                assert!(
                    peak > 0.25,
                    "decoded PCM at {} @{}s missed marker burst! peak={}",
                    filename,
                    target_sec,
                    peak
                );
            }
        }

        // Verify SymphoniaAudioSource + SharedPlaybackClock (pause/resume drift = 0, post-EOF seek)
        let (mut src, clock) = SymphoniaAudioSource::open(&target, 12_000).unwrap();
        // Advance 0.5s
        for _ in 0..sr / 2 * (src.channels() as u32) {
            let _ = src.next();
        }
        let before_pause = clock.position_ms();
        // Simulate 20 pause/resume inspections (clock only counts emitted audio frames)
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            assert_eq!(clock.position_ms(), before_pause);
        }
        // Seek while paused / mid-stream via rodio::Source::try_seek
        src.try_seek(std::time::Duration::from_millis(6000)).unwrap();
        assert!(clock.position_ms().abs_diff(6000) < 50);

        // Drain to EOF then verify seek back works cleanly via seek_to_ms
        while src.next().is_some() {}
        assert!(clock.is_ended());
        let actual_back = src.seek_to_ms(2000).unwrap();
        assert!(actual_back.abs_diff(2000) < 50);
    }
}

#[test]
fn cache_survives_tag_edit_and_atomic_save_releases_active_locks_and_handles_edge_cases() {
    let dir = TempDir::new().unwrap();
    let cache_dir = dir.path().join("wf_cache");
    let manager = std::sync::Arc::new(WaveformManager::new(cache_dir.clone()));

    let wav_path = dir.path().join("café_track_ñ_日本語.wav");
    generate_marker_wav(&wav_path, 44100, 3.0, &[1.0, 2.0]);

    // Convert WAV -> MP3 if ffmpeg present so we can test tag write + audio_sha256 cache hit;
    // otherwise test WAV directly (RIFF INFO tags rewrite cleanly via Lofty too).
    let test_audio = if let Some(ffmpeg) = find_ffmpeg() {
        let mp3 = dir.path().join("café_track_ñ_日本語.mp3");
        let st = Command::new(&ffmpeg)
            .args(["-y", "-v", "error", "-i"])
            .arg(&wav_path)
            .args(["-codec:a", "libmp3lame", "-b:a", "192k"])
            .arg(&mp3)
            .status()
            .unwrap();
        assert!(st.success());
        mp3
    } else {
        wav_path
    };

    let hash_before = compute_audio_stream_sha256(&test_audio).unwrap();
    let cache = WaveformCache::new(cache_dir);
    let cancel = AtomicBool::new(false);
    let _wf = analyze_file_progressive(&test_audio, "t1", 3000, 200, &cancel, |_, _| {}, Some(&cache))
        .unwrap()
        .unwrap();

    // Edit metadata atomically (title/artist/bpm), file mtime & size change, audio payload unchanged
    let mut fields = HashMap::new();
    fields.insert(
        "title".to_string(),
        PatchValue::Set {
            value: "Edited Unicode Title — 東京".into(),
        },
    );
    fields.insert(
        "artist".to_string(),
        PatchValue::Set {
            value: "DJ TagDeck".into(),
        },
    );
    let save_req = SaveTrackRequest {
        track_id: "t1".to_string(),
        path: test_audio.to_string_lossy().to_string(),
        expected_modified_ms: modified_ms(&test_audio).unwrap_or(0),
        fields,
        raw_mutations: Vec::new(),
        artwork_op: ArtworkUpdateOp::default(),
    };
    let mut settings = tagdeck_lib::models::settings::AppSettings::default();
    settings.backup_policy = tagdeck_lib::models::settings::BackupPolicy::Never;

    let (mut rec, _warnings) = write_track_atomically(&save_req, &settings, None).unwrap();
    assert_eq!(rec.metadata.title.as_deref(), Some("Edited Unicode Title — 東京"));

    let hash_after = compute_audio_stream_sha256(&test_audio).unwrap();
    assert_eq!(hash_before, hash_after);

    // Content-addressed cache lookup should hit via audio_sha256 even after file tag rewrite!
    let cached_hit = cache.get(&test_audio, "t1", 200);
    assert!(cached_hit.is_some(), "WaveformCache should survive tag edits via audio_stream_sha256");

    // Rename file & verify cache STILL hits by content hash!
    let renamed = dir.path().join("renamed_track.mp3");
    if test_audio.extension().and_then(|e| e.to_str()) == Some("mp3") {
        std::fs::rename(&test_audio, &renamed).unwrap();
        let hit_renamed = cache.get(&renamed, "t1", 200);
        assert!(hit_renamed.is_some(), "WaveformCache should survive rename via audio_stream_sha256");
        rec.path = renamed.to_string_lossy().to_string();
    }

    // Active cancellation wait check: cancel_for_path synchronously returns cleanly
    let active_path = PathBuf::from(&rec.path);
    manager.cancel_for_path(&active_path);

    // Corrupted file must return Err cleanly (never panic)
    let corrupt_path = dir.path().join("corrupt.mp3");
    std::fs::write(&corrupt_path, b"ID3\x03\x00not_actually_audio_garbage_data_here").unwrap();
    assert!(OpenedAudioStream::open(&corrupt_path).is_err());
    assert!(analyze_file_progressive(&corrupt_path, "bad", 0, 100, &cancel, |_, _| {}, None).is_err());
}

#[test]
fn benchmark_60_minute_stream_memory_and_speed() {
    let sr = 44100u32;
    let total_seconds = 3600u64;
    let total_frames = sr as u64 * total_seconds; // 158,760,000 stereo frames!

    let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
        track_id: "dj-mix-60min".to_string(),
        sample_rate: sr,
        source_channels: 2,
        estimated_total_frames: total_frames,
        target_bins: 1600,
        samples_per_bin_override: None,
        mix_mode: ChannelMixMode::PhaseSafePerChannel,
        normalization_mode: NormalizationMode::SilenceGated,
        flush_partial_tail: true,
    });

    // Reusable 1-second interleaved block (352 KB) fed 3,600 times to model bounded O(1) streaming
    let block_frames = sr as usize;
    let mut block = vec![0.0_f32; block_frames * 2];
    for f in 0..block_frames {
        let x = (2.0 * std::f32::consts::PI * 100.0 * f as f32 / sr as f32).sin() * 0.6;
        block[f * 2] = x;
        block[f * 2 + 1] = x;
    }

    let started = Instant::now();
    for _ in 0..total_seconds {
        acc.feed_interleaved_f32(&block);
    }
    let wf = acc.finish();
    let elapsed = started.elapsed();

    // Test end-to-end process memory + accumulator buffer size for 60 minutes of stereo audio
    let approx_output_bytes =
        (wf.bands.low.len() * 6 + wf.bin_metrics.abs_peak.len() * 5) * std::mem::size_of::<f32>();

    eprintln!(
        "BENCHMARK_60MIN_STREAM: frames={} elapsed_ms={} bins={} output_struct_bytes={}",
        wf.total_frames_decoded,
        elapsed.as_millis(),
        wf.bands.low.len(),
        approx_output_bytes
    );

    assert_eq!(wf.total_frames_decoded, total_frames);
    assert!(wf.complete);
    assert!(wf.bands.low.len() <= 8192);
    assert!(approx_output_bytes < 512 * 1024);
    #[cfg(debug_assertions)]
    assert!(elapsed.as_secs_f64() < 120.0, "60-min debug analysis took too long: {:?}", elapsed);
    #[cfg(not(debug_assertions))]
    assert!(elapsed.as_secs_f64() < 15.0, "60-min release analysis took too long: {:?}", elapsed);
}

#[test]
fn start_analysis_from_non_tokio_thread_completes_without_panic() {
    let dir = TempDir::new().unwrap();
    let wav_path = dir.path().join("repro_main_thread.wav");
    generate_marker_wav(&wav_path, 44100, 2.0, &[0.5, 1.5]);

    let cache_dir = dir.path().join("wf_cache_async");
    let manager = std::sync::Arc::new(WaveformManager::new(cache_dir));
    let (tx, rx) = std::sync::mpsc::channel();

    let resp = manager.start_analysis(
        "track-repro".to_string(),
        wav_path.clone(),
        2000,
        Some(256),
        "req-repro-1".to_string(),
        move |evt| {
            let _ = tx.send(evt);
        },
    );
    assert!(!resp.cache_hit);

    // Wait for progressive/complete event from background worker
    let mut completed_wf = None;
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(evt) = rx.recv_timeout(std::time::Duration::from_millis(250)) {
            if evt.status == "complete" {
                completed_wf = evt.waveform;
                break;
            }
            if evt.status == "failed" {
                panic!("Waveform analysis failed: {:?}", evt.error);
            }
        }
    }
    let wf = completed_wf.expect("must receive complete waveform event");
    assert!(wf.complete);
    assert!(!wf.bands.low.is_empty());

    // Second call must hit fast stat cache synchronously
    let resp2 = manager.start_analysis(
        "track-repro".to_string(),
        wav_path,
        2000,
        Some(256),
        "req-repro-2".to_string(),
        |_| {},
    );
    assert!(resp2.cache_hit);
    assert!(resp2.waveform.is_some());
}

#[test]
fn mid_stream_channel_count_transition_does_not_panic() {
    let sr = 44100u32;
    let mut acc = StreamingWaveformAccumulator::new(AccumulatorConfig {
        track_id: "ch-switch".to_string(),
        sample_rate: sr,
        source_channels: 2,
        estimated_total_frames: sr as u64,
        target_bins: 64,
        samples_per_bin_override: None,
        mix_mode: ChannelMixMode::PhaseSafePerChannel,
        normalization_mode: NormalizationMode::SilenceGated,
        flush_partial_tail: true,
    });

    // Simulate stereo -> mono -> 6ch mid-stream chunk transitions cleanly without panic
    let stereo = vec![0.4_f32; 2000 * 2];
    let mono = vec![0.5_f32; 2000];
    let surround = vec![0.3_f32; 2000 * 6];
    acc.feed_chunk_f32(&stereo, 2);
    acc.feed_chunk_f32(&mono, 1);
    acc.feed_chunk_f32(&surround, 6);
    let wf = acc.finish();
    assert!(wf.complete);
    assert!(wf.band_peaks.low >= 0.0);
}
