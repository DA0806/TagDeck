use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use opus_decoder::{OpusDecoder, OpusMultistreamDecoder};
use parking_lot::Mutex;
use symphonia::core::audio::{
    AsAudioBufferRef, AudioBuffer, AudioBufferRef, Channels, SampleBuffer, Signal, SignalSpec,
};
use symphonia::core::codecs::{
    CodecDescriptor, CodecParameters, CodecRegistry, CodecType, Decoder as SymphoniaDecoder,
    DecoderOptions, CODEC_TYPE_AAC, CODEC_TYPE_MP3, CODEC_TYPE_NULL, CODEC_TYPE_OPUS,
    CODEC_TYPE_VORBIS,
};
use symphonia::core::conv::FromSample;
use symphonia::core::errors::{decode_error, unsupported_error, Error as SymphoniaError, Result as SymphoniaResult};
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::{Hint, Probe};
use symphonia::core::units::{Time, TimeBase};
use symphonia::core::support_codec;

use crate::audio::timeline::{
    duration_to_time, frames_to_duration, frames_to_ms, packet_ts_to_frame, time_to_duration,
};
use crate::errors::{AppResult, TagDeckError};

const MAX_CONSECUTIVE_DECODE_ERRORS: usize = 6;
const OPUS_SAMPLE_RATE: u32 = 48_000;
const OPUS_MAX_FRAME_SAMPLES: usize = OpusDecoder::MAX_FRAME_SIZE_48K; // 5760 samples/ch

enum OpusBackend {
    Single(Box<OpusDecoder>),
    Multistream(Box<OpusMultistreamDecoder>),
}

/// Pure-Rust Symphonia codec adapter backed by `opus-decoder` (MIT/Apache-2.0).
pub struct OpusSymphoniaDecoder {
    params: CodecParameters,
    backend: Mutex<OpusBackend>,
    channels: usize,
    output_gain_linear: f32,
    scratch: Vec<f32>,
    buf: AudioBuffer<f32>,
}

impl OpusSymphoniaDecoder {
    fn parse_opus_head(
        params: &CodecParameters,
    ) -> SymphoniaResult<(usize, f32, OpusBackend, Channels)> {
        let extra = params.extra_data.as_deref();

        if let Some(head) = extra {
            if head.len() >= 19 && &head[0..8] == b"OpusHead" {
                let channel_count = head[9] as usize;
                if channel_count == 0 {
                    return decode_error("opus: invalid channel count 0");
                }
                let output_gain_q78 = i16::from_le_bytes([head[16], head[17]]);
                let output_gain_linear = if output_gain_q78 == 0 {
                    1.0
                } else {
                    10.0_f32.powf(output_gain_q78 as f32 / (20.0 * 256.0))
                };
                let mapping_family = head[18];

                let channels_mask = params.channels.unwrap_or_else(|| match channel_count {
                    1 => Channels::FRONT_LEFT,
                    2 => Channels::FRONT_LEFT | Channels::FRONT_RIGHT,
                    _ => Channels::FRONT_LEFT | Channels::FRONT_RIGHT,
                });

                if mapping_family == 0 {
                    if channel_count > 2 {
                        return unsupported_error("opus: mapping family 0 requires 1 or 2 channels");
                    }
                    let dec = OpusDecoder::new(OPUS_SAMPLE_RATE, channel_count)
                        .map_err(|_| SymphoniaError::Unsupported("opus: init failed"))?;
                    return Ok((
                        channel_count,
                        output_gain_linear,
                        OpusBackend::Single(Box::new(dec)),
                        channels_mask,
                    ));
                }

                // Mapping family 1 or 255 multistream layout per RFC 7845 §5.1.1
                if head.len() < 21 + channel_count {
                    return decode_error("opus: truncated multistream OpusHead");
                }
                let stream_count = head[19] as usize;
                let coupled_count = head[20] as usize;
                let mapping = &head[21..21 + channel_count];
                let dec = OpusMultistreamDecoder::new(
                    OPUS_SAMPLE_RATE,
                    channel_count,
                    stream_count,
                    coupled_count,
                    mapping,
                )
                .map_err(|_| SymphoniaError::DecodeError("opus: invalid multistream header"))?;

                return Ok((
                    channel_count,
                    output_gain_linear,
                    OpusBackend::Multistream(Box::new(dec)),
                    channels_mask,
                ));
            }
        }

        // Fallback if extra_data is absent: infer channel count from CodecParameters
        let channel_count = params
            .channels
            .map(|c| c.count())
            .unwrap_or(2)
            .clamp(1, 2);
        let channels_mask = if channel_count == 1 {
            Channels::FRONT_LEFT
        } else {
            Channels::FRONT_LEFT | Channels::FRONT_RIGHT
        };
        let dec = OpusDecoder::new(OPUS_SAMPLE_RATE, channel_count)
            .map_err(|_| SymphoniaError::Unsupported("opus: init failed"))?;
        Ok((
            channel_count,
            1.0,
            OpusBackend::Single(Box::new(dec)),
            channels_mask,
        ))
    }
}

impl SymphoniaDecoder for OpusSymphoniaDecoder {
    fn try_new(params: &CodecParameters, _options: &DecoderOptions) -> SymphoniaResult<Self> {
        if params.codec != CODEC_TYPE_OPUS {
            return unsupported_error("opus: unsupported codec type");
        }
        let (channels, output_gain_linear, backend, channels_mask) =
            Self::parse_opus_head(params)?;

        let mut updated_params = params.clone();
        updated_params
            .with_sample_rate(OPUS_SAMPLE_RATE)
            .with_channels(channels_mask);

        let spec = SignalSpec::new(OPUS_SAMPLE_RATE, channels_mask);
        let buf = AudioBuffer::new(OPUS_MAX_FRAME_SAMPLES as u64, spec);
        let scratch = vec![0.0_f32; OPUS_MAX_FRAME_SAMPLES * channels];

        Ok(Self {
            params: updated_params,
            backend: Mutex::new(backend),
            channels,
            output_gain_linear,
            scratch,
            buf,
        })
    }

    fn supported_codecs() -> &'static [CodecDescriptor] {
        &[support_codec!(
            CODEC_TYPE_OPUS,
            "opus",
            "Opus (Pure Rust RFC 6716/8251)"
        )]
    }

    fn reset(&mut self) {
        let mut backend = self.backend.lock();
        match &mut *backend {
            OpusBackend::Single(d) => d.reset(),
            OpusBackend::Multistream(d) => d.reset(),
        }
        self.buf.clear();
    }

    fn codec_params(&self) -> &CodecParameters {
        &self.params
    }

    fn decode(&mut self, packet: &symphonia::core::formats::Packet) -> SymphoniaResult<AudioBufferRef<'_>> {
        self.buf.clear();
        let needed = OPUS_MAX_FRAME_SAMPLES * self.channels;
        if self.scratch.len() < needed {
            self.scratch.resize(needed, 0.0);
        }

        let decoded_frames = {
            let mut backend = self.backend.lock();
            match &mut *backend {
                OpusBackend::Single(d) => d.decode_float(packet.buf(), &mut self.scratch, false),
                OpusBackend::Multistream(d) => {
                    d.decode_float(packet.buf(), &mut self.scratch, false)
                }
            }
        };

        let frames = match decoded_frames {
            Ok(n) => n,
            Err(_) => {
                self.buf.clear();
                return decode_error("opus: failed to decode packet");
            }
        };

        if frames == 0 {
            return Ok(self.buf.as_audio_buffer_ref());
        }

        self.buf.render_reserved(Some(frames));
        let gain = self.output_gain_linear;
        let ch_count = self.channels;
        for ch in 0..ch_count {
            let plane = self.buf.chan_mut(ch);
            for (i, dst) in plane.iter_mut().take(frames).enumerate() {
                let s = self.scratch[i * ch_count + ch] * gain;
                *dst = s.clamp(-1.0, 1.0);
            }
        }

        self.buf
            .trim(packet.trim_start() as usize, packet.trim_end() as usize);

        Ok(self.buf.as_audio_buffer_ref())
    }

    fn finalize(&mut self) -> symphonia::core::codecs::FinalizeResult {
        Default::default()
    }

    fn last_decoded(&self) -> AudioBufferRef<'_> {
        self.buf.as_audio_buffer_ref()
    }
}

static CODEC_REGISTRY: OnceLock<CodecRegistry> = OnceLock::new();

pub fn get_codec_registry() -> &'static CodecRegistry {
    CODEC_REGISTRY.get_or_init(|| {
        let mut reg = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut reg);
        reg.register_all::<OpusSymphoniaDecoder>();
        reg
    })
}

pub fn get_probe() -> &'static Probe {
    symphonia::default::get_probe()
}

/// Decoded PCM chunk in normalized interleaved `f32` (`[-1.0, 1.0]`).
#[derive(Debug, Clone)]
pub struct DecodedPcmChunk {
    pub start_frame: u64,
    pub frames: usize,
    pub channels: usize,
    pub sample_rate: u32,
    pub interleaved: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub channel_mask: Channels,
    pub time_base: Option<TimeBase>,
    pub start_ts: u64,
    pub n_frames: Option<u64>,
    pub n_frames_is_exact: bool,
    pub codec_duration_ms: Option<u64>,
    pub delay: u32,
    pub padding: u32,
    pub is_seekable: bool,
    pub codec_id: CodecType,
    pub codec_name: String,
}

/// Unified gapless, seek-capable Symphonia audio stream opening `std::fs::File` directly
/// so `MediaSource::byte_len()` is always available.
pub struct OpenedAudioStream {
    path: PathBuf,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn SymphoniaDecoder>,
    track_id: u32,
    pub info: StreamInfo,
    sample_buf: Option<(SampleBuffer<f32>, SignalSpec, usize)>,
    cumulative_decoded_frames: u64,
    eof: bool,
}

impl OpenedAudioStream {
    fn probe_path(
        path: &Path,
        ext: &str,
        enable_gapless: bool,
    ) -> AppResult<(Box<dyn FormatReader>, u32, CodecParameters)> {
        let file = File::open(path)?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if !ext.is_empty() {
            hint.with_extension(ext);
        }

        let format_opts = FormatOptions {
            enable_gapless,
            prebuild_seek_index: false,
            seek_index_fill_rate: 5,
        };

        let probed = get_probe()
            .format(&hint, mss, &format_opts, &MetadataOptions::default())
            .map_err(|e| match e {
                SymphoniaError::Unsupported(msg) => {
                    TagDeckError::UnsupportedFormat(format!("{}: {}", path.display(), msg))
                }
                other => TagDeckError::PlaybackError(format!(
                    "Cannot open '{}': {}",
                    path.display(),
                    other
                )),
            })?;

        let format = probed.format;
        let track = format
            .default_track()
            .filter(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            })
            .ok_or_else(|| {
                TagDeckError::UnsupportedFormat(format!(
                    "No supported audio track in '{}'",
                    path.display()
                ))
            })?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        Ok((format, track_id, codec_params))
    }

    pub fn open(path: &Path) -> AppResult<Self> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let (mut format, mut track_id, mut codec_params) = Self::probe_path(path, &ext, true)?;

        // Headerless MP3s (CBR or VBR without Xing/LAME tags) only estimate `n_frames` from the
        // first frame's bitrate. With `enable_gapless: true`, Symphonia's `MpaReader::next_packet`
        // trims packets past that guess to 0 frames! Re-open without gapless trimming so full
        // playback and waveforms never truncate early.
        let is_headerless_mp3 = codec_params.codec == CODEC_TYPE_MP3
            && codec_params.delay.is_none()
            && codec_params.padding.is_none();
        let n_frames_is_exact = !is_headerless_mp3;

        if is_headerless_mp3 {
            let (f, tid, cp) = Self::probe_path(path, &ext, false)?;
            format = f;
            track_id = tid;
            codec_params = cp;
        }

        let decoder = get_codec_registry()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| match e {
                SymphoniaError::Unsupported(msg) => {
                    TagDeckError::UnsupportedFormat(format!("{}: {}", path.display(), msg))
                }
                other => TagDeckError::PlaybackError(format!(
                    "Codec init failed for '{}': {}",
                    path.display(),
                    other
                )),
            })?;

        let resolved_params = decoder.codec_params().clone();
        let sample_rate = resolved_params
            .sample_rate
            .or(codec_params.sample_rate)
            .unwrap_or(0);
        let channel_mask = resolved_params
            .channels
            .or(codec_params.channels)
            .unwrap_or(Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
        let channels = channel_mask.count().max(1);
        let time_base = resolved_params.time_base.or(codec_params.time_base);
        let n_frames = resolved_params.n_frames.or(codec_params.n_frames);
        let start_ts = resolved_params.start_ts;
        let delay = resolved_params.delay.unwrap_or(0);
        let padding = resolved_params.padding.unwrap_or(0);

        let codec_duration_ms = time_base.zip(n_frames).map(|(tb, frames)| {
            let dur = time_to_duration(tb.calc_time(frames));
            dur.as_millis() as u64
        });

        let codec_name = get_codec_registry()
            .get_codec(codec_params.codec)
            .map(|d| d.short_name.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let is_seekable = true;

        Ok(Self {
            path: path.to_path_buf(),
            format,
            decoder,
            track_id,
            info: StreamInfo {
                sample_rate,
                channels,
                channel_mask,
                time_base,
                start_ts,
                n_frames,
                n_frames_is_exact,
                codec_duration_ms,
                delay,
                padding,
                is_seekable,
                codec_id: codec_params.codec,
                codec_name,
            },
            sample_buf: None,
            cumulative_decoded_frames: 0,
            eof: false,
        })
    }

    /// Decodes the next non-empty packet of PCM audio.
    /// Returns `Ok(None)` at clean EOF.
    pub fn decode_next_chunk(&mut self) -> AppResult<Option<DecodedPcmChunk>> {
        if self.eof {
            return Ok(None);
        }
        let mut consecutive_decode_errors = 0usize;

        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.eof = true;
                    return Ok(None);
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(TagDeckError::PlaybackError(format!(
                        "Demux error: {}",
                        err
                    )));
                }
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            let pkt_ts = packet.ts;
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    consecutive_decode_errors = 0;
                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }
                    let spec = *decoded.spec();
                    if self.info.sample_rate == 0 {
                        self.info.sample_rate = spec.rate;
                    }
                    self.info.channel_mask = spec.channels;
                    self.info.channels = spec.channels.count().max(1);

                    let start_frame = if pkt_ts > 0 || self.cumulative_decoded_frames == 0 {
                        packet_ts_to_frame(
                            pkt_ts,
                            self.info.start_ts,
                            self.info.time_base,
                            self.info.sample_rate,
                        )
                    } else {
                        self.cumulative_decoded_frames
                    };
                    self.cumulative_decoded_frames = start_frame.saturating_add(frames as u64);

                    let cap = decoded.capacity();
                    let (buf, _, _) = match &mut self.sample_buf {
                        Some(tuple) if tuple.1 == spec && tuple.2 >= cap => tuple,
                        slot => {
                            let new_buf = SampleBuffer::<f32>::new(cap as u64, spec);
                            slot.insert((new_buf, spec, cap))
                        }
                    };
                    buf.copy_interleaved_ref(decoded);
                    let expected_len = frames * self.info.channels;
                    let raw_samples = buf.samples();
                    let interleaved = if raw_samples.len() >= expected_len {
                        raw_samples[..expected_len].to_vec()
                    } else {
                        raw_samples.to_vec()
                    };

                    return Ok(Some(DecodedPcmChunk {
                        start_frame,
                        frames,
                        channels: self.info.channels,
                        sample_rate: self.info.sample_rate,
                        interleaved,
                    }));
                }
                Err(SymphoniaError::DecodeError(msg)) => {
                    consecutive_decode_errors += 1;
                    if consecutive_decode_errors > MAX_CONSECUTIVE_DECODE_ERRORS {
                        return Err(TagDeckError::PlaybackError(format!(
                            "Too many decode errors: {}",
                            msg
                        )));
                    }
                    continue;
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(err) => {
                    return Err(TagDeckError::PlaybackError(format!(
                        "Decode error: {}",
                        err
                    )));
                }
            }
        }
    }

    fn preroll_frames(&self) -> u64 {
        match self.info.codec_id {
            CODEC_TYPE_OPUS => 3840, // 80ms @ 48 kHz to converge CELT/SILK state
            CODEC_TYPE_MP3 => 3456,  // 3 MP3 frames (~78ms @ 44.1kHz) to warm bit reservoir & filterbank
            CODEC_TYPE_AAC | CODEC_TYPE_VORBIS => 2048,
            _ => 0,
        }
    }

    /// Reopens the underlying file at frame 0 (fallback for streams where backwards seek is unsupported).
    fn reopen_from_start(&mut self) -> AppResult<()> {
        let reopened = Self::open(&self.path)?;
        self.format = reopened.format;
        self.decoder = reopened.decoder;
        self.track_id = reopened.track_id;
        self.sample_buf = None;
        self.cumulative_decoded_frames = 0;
        self.eof = false;
        Ok(())
    }

    /// Seeks cleanly to `target_frame`, warming up the decoder through preroll frames,
    /// correcting VBR TOC / keyframe overshoot using `SeekedTo.actual_ts`,
    /// and returns `(actual_frame, first_chunk_trimmed_to_target)`.
    pub fn seek_to_frame(
        &mut self,
        target_frame: u64,
    ) -> AppResult<(u64, Option<DecodedPcmChunk>)> {
        let sr = self.info.sample_rate;
        if sr == 0 {
            return Err(TagDeckError::PlaybackError(
                "Cannot seek stream with unknown sample rate".to_string(),
            ));
        }

        let clamped_target = match self.info.n_frames.filter(|_| self.info.n_frames_is_exact) {
            Some(n) => target_frame.min(n.saturating_sub(1)),
            None => target_frame,
        };

        let preroll = self.preroll_frames();
        let preroll_frame = clamped_target.saturating_sub(preroll);
        let seek_time = duration_to_time(frames_to_duration(preroll_frame, sr));

        let seek_attempt = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: seek_time,
                track_id: Some(self.track_id),
            },
        );

        let mut used_reopen = false;
        let mut landed_frame = preroll_frame;

        match seek_attempt {
            Ok(seeked) => {
                landed_frame = packet_ts_to_frame(
                    seeked.actual_ts,
                    self.info.start_ts,
                    self.info.time_base,
                    sr,
                );

                // Coarse VBR TOC seeks (e.g. Xing MP3 near track tail) can overshoot past `clamped_target`.
                // Walk backwards progressively until `actual_ts <= clamped_target`.
                if landed_frame > clamped_target {
                    let backoffs = [sr as u64 / 2, sr as u64 * 2, sr as u64 * 6, sr as u64 * 15];
                    for &step in &backoffs {
                        let retry_frame = preroll_frame.saturating_sub(step);
                        let retry_time = duration_to_time(frames_to_duration(retry_frame, sr));
                        if let Ok(retry_seeked) = self.format.seek(
                            SeekMode::Accurate,
                            SeekTo::Time {
                                time: retry_time,
                                track_id: Some(self.track_id),
                            },
                        ) {
                            landed_frame = packet_ts_to_frame(
                                retry_seeked.actual_ts,
                                self.info.start_ts,
                                self.info.time_base,
                                sr,
                            );
                            if landed_frame <= clamped_target {
                                break;
                            }
                        }
                        if retry_frame == 0 {
                            break;
                        }
                    }
                }

                if landed_frame > clamped_target {
                    self.reopen_from_start()?;
                    used_reopen = true;
                } else {
                    self.decoder.reset();
                    self.eof = false;
                }
            }
            Err(SymphoniaError::SeekError(symphonia::core::errors::SeekErrorKind::OutOfRange))
            | Err(SymphoniaError::IoError(_)) => {
                // Retry slightly before end if target landed right on container boundary or hit EOF during seek
                let fallback_frame = clamped_target.saturating_sub((sr as u64 / 10).max(1152));
                let fallback_time = duration_to_time(frames_to_duration(fallback_frame, sr));
                if let Ok(retry_seeked) = self.format.seek(
                    SeekMode::Accurate,
                    SeekTo::Time {
                        time: fallback_time,
                        track_id: Some(self.track_id),
                    },
                ) {
                    landed_frame = packet_ts_to_frame(
                        retry_seeked.actual_ts,
                        self.info.start_ts,
                        self.info.time_base,
                        sr,
                    );
                    if landed_frame > clamped_target {
                        self.reopen_from_start()?;
                        used_reopen = true;
                    } else {
                        self.decoder.reset();
                        self.eof = false;
                    }
                } else {
                    self.reopen_from_start()?;
                    used_reopen = true;
                }
            }
            Err(_) => {
                // Forward-only or unseekable container (e.g. raw ADTS .aac): reopen & scan forward
                self.reopen_from_start()?;
                used_reopen = true;
            }
        }

        if used_reopen {
            self.cumulative_decoded_frames = 0;
        } else {
            self.cumulative_decoded_frames = landed_frame;
        }

        // Decode packets sequentially until we reach or cross `clamped_target`.
        while let Some(mut chunk) = self.decode_next_chunk()? {
            let chunk_end = chunk.start_frame.saturating_add(chunk.frames as u64);
            if chunk_end <= clamped_target {
                continue;
            }

            if chunk.start_frame < clamped_target {
                let drop_frames = (clamped_target - chunk.start_frame) as usize;
                if drop_frames < chunk.frames {
                    let drop_samples = drop_frames * chunk.channels;
                    chunk.interleaved.drain(0..drop_samples);
                    chunk.frames -= drop_frames;
                    chunk.start_frame = clamped_target;
                }
            }

            let actual = chunk.start_frame;
            return Ok((actual, Some(chunk)));
        }

        // Reached EOF while seeking near end
        if !self.info.n_frames_is_exact && self.cumulative_decoded_frames > 0 {
            Ok((self.cumulative_decoded_frames, None))
        } else {
            Ok((clamped_target, None))
        }
    }

    pub fn estimated_total_frames(&self) -> Option<u64> {
        self.info.n_frames
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn stream_duration_ms(&self) -> Option<u64> {
        if !self.info.n_frames_is_exact {
            return None;
        }
        if let Some(ms) = self.info.codec_duration_ms {
            if ms > 0 {
                return Some(ms);
            }
        }
        self.info
            .n_frames
            .map(|f| frames_to_ms(f, self.info.sample_rate))
    }
}

/// Helper converting `f32` PCM sample to signed 16-bit integer float scale `[-32768.0, 32767.0]`.
#[inline]
pub fn f32_to_s16_scale(sample: f32) -> f64 {
    let clamped = sample.clamp(-1.0, 1.0);
    let s16 = i16::from_sample(clamped);
    f64::from(s16)
}

#[allow(dead_code)]
fn _unused_time_check(_t: Time) {}
