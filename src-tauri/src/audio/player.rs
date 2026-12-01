use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use rodio::{source::SeekError, OutputStream, Sink, Source};
use serde::Serialize;

use crate::audio::decoder::{DecodedPcmChunk, OpenedAudioStream};
use crate::audio::timeline::{
    duration_to_frames, frames_to_duration, frames_to_ms, ms_to_frames, reconcile_duration_ms,
};
use crate::errors::{AppResult, TagDeckError};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackStatus {
    pub track_id: Option<String>,
    pub path: Option<String>,
    pub is_playing: bool,
    pub is_paused: bool,
    pub ended: bool,
    pub can_seek: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
    pub volume: f32,
    pub muted: bool,
    pub mode: String,
    pub playback_generation: u64,
    pub seek_generation: u64,
    pub error: Option<String>,
}

/// Shared sample-accurate clock updated directly by `SymphoniaAudioSource` on the audio callback thread.
pub struct SharedPlaybackClock {
    position_frames: AtomicU64,
    total_frames: AtomicU64,
    ended: AtomicBool,
    sample_rate: u32,
}

impl SharedPlaybackClock {
    pub fn new(sample_rate: u32, estimated_frames: u64) -> Self {
        Self {
            position_frames: AtomicU64::new(0),
            total_frames: AtomicU64::new(estimated_frames),
            ended: AtomicBool::new(false),
            sample_rate,
        }
    }

    pub fn position_ms(&self) -> u64 {
        frames_to_ms(self.position_frames.load(Ordering::Acquire), self.sample_rate)
    }

    pub fn duration_ms(&self) -> u64 {
        let total = self.total_frames.load(Ordering::Acquire);
        frames_to_ms(total, self.sample_rate)
    }

    pub fn is_ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    pub fn set_position_frame(&self, frame: u64) {
        self.position_frames.store(frame, Ordering::Release);
    }

    pub fn set_ended(&self, ended: bool) {
        self.ended.store(ended, Ordering::Release);
    }
}

/// Rodio `Source` backed by `OpenedAudioStream` (Symphonia + pure-Rust Opus) with:
/// - True `byte_len()` seek support on `std::fs::File`
/// - Explicit `decoder.reset()` + preroll packet decoding on seek
/// - Sample-accurate frame position reporting via `SharedPlaybackClock`
pub struct SymphoniaAudioSource {
    stream: OpenedAudioStream,
    clock: Arc<SharedPlaybackClock>,
    current_chunk: Option<DecodedPcmChunk>,
    sample_idx: usize,
    current_frame: u64,
}

impl SymphoniaAudioSource {
    pub fn open(path: &Path, metadata_duration_ms: u64) -> AppResult<(Self, Arc<SharedPlaybackClock>)> {
        let mut stream = OpenedAudioStream::open(path)?;
        let first_chunk = stream.decode_next_chunk()?;
        let sr = stream.info.sample_rate;
        let ch = stream.info.channels;
        if sr == 0 || ch == 0 {
            return Err(TagDeckError::PlaybackError(format!(
                "Invalid stream specification (sr={}, ch={}) for '{}'",
                sr,
                ch,
                path.display()
            )));
        }

        let codec_frames = stream.estimated_total_frames().unwrap_or(0);
        let initial_frames = if codec_frames > 0 {
            codec_frames
        } else {
            ms_to_frames(metadata_duration_ms, sr)
        };
        let clock = Arc::new(SharedPlaybackClock::new(sr, initial_frames));

        let src = Self {
            stream,
            clock: Arc::clone(&clock),
            current_chunk: first_chunk,
            sample_idx: 0,
            current_frame: 0,
        };
        Ok((src, clock))
    }

    pub fn seek_to_ms(&mut self, position_ms: u64) -> AppResult<u64> {
        let sr = self.stream.info.sample_rate;
        let target_frame = ms_to_frames(position_ms, sr);
        let (actual_frame, chunk) = self.stream.seek_to_frame(target_frame)?;
        self.current_chunk = chunk;
        self.sample_idx = 0;
        self.current_frame = actual_frame;
        self.clock.set_position_frame(actual_frame);
        self.clock
            .set_ended(self.current_chunk.is_none());
        Ok(frames_to_ms(actual_frame, sr))
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.stream.info.sample_rate
    }

    pub fn channel_count(&self) -> u16 {
        self.stream.info.channels as u16
    }

    pub fn is_seekable(&self) -> bool {
        self.stream.info.is_seekable
    }

    pub fn reconciled_duration_ms(&self, metadata_ms: u64) -> u64 {
        reconcile_duration_ms(metadata_ms, self.stream.stream_duration_ms(), None)
    }
}

impl Iterator for SymphoniaAudioSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        loop {
            if let Some(ref chunk) = self.current_chunk {
                if self.sample_idx < chunk.interleaved.len() {
                    let s = chunk.interleaved[self.sample_idx];
                    self.sample_idx += 1;
                    let ch = chunk.channels.max(1);
                    if self.sample_idx.is_multiple_of(ch) {
                        self.current_frame = chunk
                            .start_frame
                            .saturating_add((self.sample_idx / ch) as u64);
                        self.clock.set_position_frame(self.current_frame);
                    }
                    return Some(s);
                }
            }

            match self.stream.decode_next_chunk() {
                Ok(Some(next_chunk)) => {
                    self.current_frame = next_chunk.start_frame;
                    self.sample_idx = 0;
                    self.current_chunk = Some(next_chunk);
                }
                Ok(None) | Err(_) => {
                    self.current_chunk = None;
                    self.clock
                        .total_frames
                        .store(self.current_frame, Ordering::Release);
                    self.clock.set_position_frame(self.current_frame);
                    self.clock.set_ended(true);
                    return None;
                }
            }
        }
    }
}

impl Source for SymphoniaAudioSource {
    #[inline]
    fn current_frame_len(&self) -> Option<usize> {
        self.current_chunk
            .as_ref()
            .map(|c| c.interleaved.len().saturating_sub(self.sample_idx))
            .filter(|&len| len > 0)
            .or(Some(1024))
    }

    #[inline]
    fn channels(&self) -> u16 {
        self.stream.info.channels as u16
    }

    #[inline]
    fn sample_rate(&self) -> u32 {
        self.stream.info.sample_rate
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        let total_frames = self.clock.total_frames.load(Ordering::Acquire);
        if total_frames > 0 {
            Some(frames_to_duration(
                total_frames,
                self.stream.info.sample_rate,
            ))
        } else {
            None
        }
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let sr = self.stream.info.sample_rate;
        let total = self.clock.total_frames.load(Ordering::Acquire);
        let mut target_frame = duration_to_frames(pos, sr);
        if total > 0 && target_frame >= total {
            target_frame = total.saturating_sub(1);
        }

        let (actual_frame, chunk) = self
            .stream
            .seek_to_frame(target_frame)
            .map_err(|e| SeekError::Other(Box::new(std::io::Error::other(e.to_string()))))?;

        self.current_chunk = chunk;
        self.sample_idx = 0;
        self.current_frame = actual_frame;
        self.clock.set_position_frame(actual_frame);
        self.clock.set_ended(self.current_chunk.is_none());
        Ok(())
    }
}

enum PlayerCmd {
    LoadAndPlay {
        track_id: String,
        path: String,
        duration_ms: u64,
        volume: f32,
        muted: bool,
        start_paused: bool,
        initial_seek_ms: Option<u64>,
        reply: Sender<AppResult<PlaybackStatus>>,
    },
    TogglePlayPause(Sender<PlaybackStatus>),
    Stop(Sender<PlaybackStatus>),
    Seek {
        position_ms: u64,
        expected_track_id: Option<String>,
        reply: Sender<AppResult<PlaybackStatus>>,
    },
    SetVolume {
        volume: f32,
        muted: bool,
        reply: Sender<PlaybackStatus>,
    },
    GetStatus(Sender<PlaybackStatus>),
    ReleaseIfOpen {
        path: String,
        reply: Sender<Option<(String, u64, bool)>>,
    },
}

struct InnerState {
    track_id: Option<String>,
    path: Option<PathBuf>,
    is_playing: bool,
    is_paused: bool,
    ended: bool,
    can_seek: bool,
    last_position_ms: u64,
    duration_ms: u64,
    sample_rate_hz: Option<u32>,
    channels: Option<u16>,
    volume: f32,
    muted: bool,
    mode: String,
    playback_generation: u64,
    seek_generation: u64,
    error: Option<String>,
}

impl InnerState {
    fn sync_from_clock_and_sink(
        &mut self,
        sink: Option<&Sink>,
        clock: Option<&Arc<SharedPlaybackClock>>,
    ) {
        if let Some(clk) = clock {
            let clk_pos = clk.position_ms();
            let clk_dur = clk.duration_ms();
            if clk_dur > 0 {
                self.duration_ms = clk_dur;
            }
            let sink_empty = sink.is_some_and(|s| s.empty());
            if clk.is_ended() || (sink_empty && self.is_playing) {
                self.is_playing = false;
                self.is_paused = false;
                self.ended = true;
                self.last_position_ms = if self.duration_ms > 0 {
                    self.duration_ms
                } else {
                    clk_pos
                };
            } else {
                self.last_position_ms = if self.duration_ms > 0 {
                    clk_pos.min(self.duration_ms)
                } else {
                    clk_pos
                };
            }
        } else if let Some(s) = sink {
            if s.empty() && self.is_playing {
                self.is_playing = false;
                self.is_paused = false;
                self.ended = true;
                self.last_position_ms = self.duration_ms;
            }
        }
    }

    fn snapshot(&self) -> PlaybackStatus {
        PlaybackStatus {
            track_id: self.track_id.clone(),
            path: self.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            is_playing: self.is_playing,
            is_paused: self.is_paused,
            ended: self.ended,
            can_seek: self.can_seek,
            position_ms: self.last_position_ms,
            duration_ms: self.duration_ms,
            sample_rate_hz: self.sample_rate_hz,
            channels: self.channels,
            volume: self.volume,
            muted: self.muted,
            mode: self.mode.clone(),
            playback_generation: self.playback_generation,
            seek_generation: self.seek_generation,
            error: self.error.clone(),
        }
    }
}

pub struct AudioPlayerHandle {
    tx: Mutex<Sender<PlayerCmd>>,
}

impl AudioPlayerHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<PlayerCmd>();

        std::thread::Builder::new()
            .name("tagdeck-audio-player".to_string())
            .spawn(move || {
                let mut stream_bundle: Option<(OutputStream, rodio::OutputStreamHandle)> = None;
                let mut sink: Option<Sink> = None;
                let mut clock: Option<Arc<SharedPlaybackClock>> = None;

                let mut state = InnerState {
                    track_id: None,
                    path: None,
                    is_playing: false,
                    is_paused: false,
                    ended: false,
                    can_seek: false,
                    last_position_ms: 0,
                    duration_ms: 0,
                    sample_rate_hz: None,
                    channels: None,
                    volume: 0.85,
                    muted: false,
                    mode: "none".to_string(),
                    playback_generation: 0,
                    seek_generation: 0,
                    error: None,
                };

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        PlayerCmd::LoadAndPlay {
                            track_id,
                            path,
                            duration_ms,
                            volume,
                            muted,
                            start_paused,
                            initial_seek_ms,
                            reply,
                        } => {
                            // Drop old sink & source synchronously so file handles close before re-open
                            if let Some(s) = sink.take() {
                                s.stop();
                                drop(s);
                            }
                            clock = None;

                            state.playback_generation = state.playback_generation.saturating_add(1);
                            state.seek_generation = 0;
                            state.volume = volume.clamp(0.0, 1.0);
                            state.muted = muted;
                            state.track_id = Some(track_id);
                            state.path = Some(PathBuf::from(&path));
                            state.duration_ms = duration_ms;
                            state.last_position_ms = 0;
                            state.ended = false;
                            state.is_playing = false;
                            state.is_paused = false;
                            state.can_seek = false;
                            state.sample_rate_hz = None;
                            state.channels = None;
                            state.error = None;

                            if stream_bundle.is_none() {
                                match OutputStream::try_default() {
                                    Ok(pair) => stream_bundle = Some(pair),
                                    Err(e) => {
                                        state.mode = "none".to_string();
                                        state.error = Some(format!("Audio device error: {}", e));
                                        let _ = reply
                                            .send(Err(TagDeckError::PlaybackError(e.to_string())));
                                        continue;
                                    }
                                }
                            }

                            let Some((_, ref handle)) = stream_bundle else {
                                state.mode = "none".to_string();
                                state.error = Some("Audio device handle unavailable".to_string());
                                let _ = reply.send(Err(TagDeckError::PlaybackError(
                                    "Audio device handle unavailable".to_string(),
                                )));
                                continue;
                            };
                            let new_sink = match Sink::try_new(handle) {
                                Ok(s) => s,
                                Err(e) => {
                                    state.error = Some(e.to_string());
                                    let _ =
                                        reply.send(Err(TagDeckError::PlaybackError(e.to_string())));
                                    continue;
                                }
                            };

                            let mut source =
                                match SymphoniaAudioSource::open(Path::new(&path), duration_ms) {
                                    Ok((src, clk)) => {
                                        clock = Some(clk);
                                        src
                                    }
                                    Err(err) => {
                                        state.mode = "none".to_string();
                                        state.error = Some(err.to_string());
                                        let _ = reply.send(Err(err));
                                        continue;
                                    }
                                };

                            let reconciled_dur = source.reconciled_duration_ms(duration_ms);
                            state.duration_ms = reconciled_dur;
                            state.sample_rate_hz = Some(source.sample_rate_hz());
                            state.channels = Some(source.channel_count());
                            state.can_seek = source.is_seekable();

                            if let Some(seek_ms) = initial_seek_ms {
                                let clamped = if reconciled_dur > 0 {
                                    seek_ms.min(reconciled_dur)
                                } else {
                                    seek_ms
                                };
                                match source.seek_to_ms(clamped) {
                                    Ok(actual_ms) => {
                                        state.last_position_ms = actual_ms;
                                    }
                                    Err(err) => {
                                        state.error = Some(err.to_string());
                                        let _ = reply.send(Err(err));
                                        continue;
                                    }
                                }
                            }

                            new_sink.set_volume(if muted { 0.0 } else { state.volume });
                            if start_paused {
                                new_sink.pause();
                            }
                            new_sink.append(source);
                            if !start_paused {
                                new_sink.play();
                            }

                            sink = Some(new_sink);
                            state.is_playing = !start_paused;
                            state.is_paused = start_paused;
                            state.mode = "native".to_string();
                            let _ = reply.send(Ok(state.snapshot()));
                        }

                        PlayerCmd::TogglePlayPause(reply) => {
                            state.sync_from_clock_and_sink(sink.as_ref(), clock.as_ref());

                            if state.is_playing {
                                if let Some(ref s) = sink {
                                    s.pause();
                                }
                                state.sync_from_clock_and_sink(sink.as_ref(), clock.as_ref());
                                state.is_playing = false;
                                state.is_paused = true;
                            } else if state.ended || sink.as_ref().is_none_or(|s| s.empty()) {
                                // Re-open stream cleanly when resuming from ended state
                                if let (Some(path), Some(bundle)) =
                                    (state.path.clone(), stream_bundle.as_ref())
                                {
                                    if let Some(old_s) = sink.take() {
                                        old_s.stop();
                                        drop(old_s);
                                    }
                                    clock = None;
                                    let resume_ms = if state.duration_ms > 0
                                        && state.last_position_ms >= state.duration_ms
                                    {
                                        0
                                    } else {
                                        state.last_position_ms
                                    };
                                    if let Ok(new_sink) = Sink::try_new(&bundle.1) {
                                        if let Ok((mut src, clk)) =
                                            SymphoniaAudioSource::open(&path, state.duration_ms)
                                        {
                                            if resume_ms > 0 {
                                                let _ = src.seek_to_ms(resume_ms);
                                            }
                                            new_sink.set_volume(if state.muted {
                                                0.0
                                            } else {
                                                state.volume
                                            });
                                            new_sink.append(src);
                                            new_sink.play();
                                            clock = Some(clk);
                                            sink = Some(new_sink);
                                            state.is_playing = true;
                                            state.is_paused = false;
                                            state.ended = false;
                                            state.last_position_ms = resume_ms;
                                            state.error = None;
                                        }
                                    }
                                }
                            } else if let Some(ref s) = sink {
                                s.play();
                                state.is_playing = true;
                                state.is_paused = false;
                                state.ended = false;
                            }

                            let _ = reply.send(state.snapshot());
                        }

                        PlayerCmd::Stop(reply) => {
                            if let Some(s) = sink.take() {
                                s.stop();
                                drop(s);
                            }
                            clock = None;
                            state.playback_generation = state.playback_generation.saturating_add(1);
                            state.is_playing = false;
                            state.is_paused = false;
                            state.ended = false;
                            state.can_seek = false;
                            state.last_position_ms = 0;
                            state.track_id = None;
                            state.path = None;
                            state.sample_rate_hz = None;
                            state.channels = None;
                            state.mode = "none".to_string();
                            state.error = None;
                            let _ = reply.send(state.snapshot());
                        }

                        PlayerCmd::Seek {
                            position_ms,
                            expected_track_id,
                            reply,
                        } => {
                            if let Some(ref expected) = expected_track_id {
                                if state.track_id.as_deref() != Some(expected.as_str()) {
                                    let _ = reply.send(Ok(state.snapshot()));
                                    continue;
                                }
                            }

                            let clamped = if state.duration_ms > 0 {
                                position_ms.min(state.duration_ms)
                            } else {
                                position_ms
                            };

                            state.seek_generation = state.seek_generation.saturating_add(1);

                            if let Some(s) = sink.as_ref().filter(|s| !s.empty()) {
                                match s.try_seek(Duration::from_millis(clamped)) {
                                    Ok(()) => {
                                        // Read true post-seek position from clock
                                        if let Some(ref clk) = clock {
                                            state.last_position_ms = clk.position_ms();
                                            state.ended = clk.is_ended();
                                        } else {
                                            state.last_position_ms = clamped;
                                        }
                                        state.error = None;
                                        let _ = reply.send(Ok(state.snapshot()));
                                    }
                                    Err(e) => {
                                        let msg = format!("Seek failed: {}", e);
                                        state.error = Some(msg.clone());
                                        let _ = reply.send(Err(TagDeckError::PlaybackError(msg)));
                                    }
                                }
                            } else if let (Some(path), Some(bundle)) =
                                (state.path.clone(), stream_bundle.as_ref())
                            {
                                // Sink already drained (track ended): rebuild source at requested timestamp
                                // while preserving paused vs playing state!
                                let keep_paused = !state.is_playing;
                                if let Some(old_s) = sink.take() {
                                    old_s.stop();
                                    drop(old_s);
                                }
                                clock = None;

                                match (
                                    Sink::try_new(&bundle.1),
                                    SymphoniaAudioSource::open(&path, state.duration_ms),
                                ) {
                                    (Ok(new_sink), Ok((mut src, clk))) => {
                                        match src.seek_to_ms(clamped) {
                                            Ok(actual_ms) => {
                                                new_sink.set_volume(if state.muted {
                                                    0.0
                                                } else {
                                                    state.volume
                                                });
                                                if keep_paused {
                                                    new_sink.pause();
                                                }
                                                new_sink.append(src);
                                                if !keep_paused {
                                                    new_sink.play();
                                                }
                                                clock = Some(clk);
                                                sink = Some(new_sink);
                                                state.last_position_ms = actual_ms;
                                                state.ended = false;
                                                state.is_playing = !keep_paused;
                                                state.is_paused = keep_paused;
                                                state.error = None;
                                                let _ = reply.send(Ok(state.snapshot()));
                                            }
                                            Err(err) => {
                                                state.error = Some(err.to_string());
                                                let _ = reply.send(Err(err));
                                            }
                                        }
                                    }
                                    (Err(e), _) => {
                                        let msg = e.to_string();
                                        state.error = Some(msg.clone());
                                        let _ = reply.send(Err(TagDeckError::PlaybackError(msg)));
                                    }
                                    (_, Err(err)) => {
                                        state.error = Some(err.to_string());
                                        let _ = reply.send(Err(err));
                                    }
                                }
                            } else {
                                let _ = reply.send(Ok(state.snapshot()));
                            }
                        }

                        PlayerCmd::SetVolume {
                            volume,
                            muted,
                            reply,
                        } => {
                            state.volume = volume.clamp(0.0, 1.0);
                            state.muted = muted;
                            if let Some(ref s) = sink {
                                s.set_volume(if muted { 0.0 } else { state.volume });
                            }
                            state.sync_from_clock_and_sink(sink.as_ref(), clock.as_ref());
                            let _ = reply.send(state.snapshot());
                        }

                        PlayerCmd::GetStatus(reply) => {
                            state.sync_from_clock_and_sink(sink.as_ref(), clock.as_ref());
                            let _ = reply.send(state.snapshot());
                        }

                        PlayerCmd::ReleaseIfOpen { path, reply } => {
                            let target_key =
                                crate::filesystem::scope::normalize_key(Path::new(&path));
                            let matches = state
                                .path
                                .as_deref()
                                .is_some_and(|p| crate::filesystem::scope::normalize_key(p) == target_key);
                            if matches {
                                state.sync_from_clock_and_sink(sink.as_ref(), clock.as_ref());
                                let snap = state.snapshot();
                                if let Some(s) = sink.take() {
                                    s.stop();
                                    drop(s);
                                }
                                clock = None;
                                state.is_playing = false;
                                state.is_paused = false;
                                state.ended = false;
                                state.track_id = None;
                                state.path = None;
                                state.mode = "none".to_string();
                                let _ = reply.send(
                                    snap.track_id
                                        .map(|id| (id, snap.position_ms, snap.is_playing)),
                                );
                            } else {
                                let _ = reply.send(None);
                            }
                        }
                    }
                }
            })
            .expect("failed to spawn audio thread");

        Self { tx: Mutex::new(tx) }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load_and_play(
        &self,
        track_id: String,
        path: String,
        duration_ms: u64,
        volume: f32,
        muted: bool,
        start_paused: bool,
        initial_seek_ms: Option<u64>,
    ) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::LoadAndPlay {
                track_id,
                path,
                duration_ms,
                volume,
                muted,
                start_paused,
                initial_seek_ms,
                reply,
            })
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;
        rx.recv()
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?
    }

    pub fn toggle_play_pause(&self) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::TogglePlayPause(reply))
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;
        rx.recv()
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))
    }

    pub fn stop(&self) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::Stop(reply))
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;
        rx.recv()
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))
    }

    pub fn seek(
        &self,
        position_ms: u64,
        expected_track_id: Option<String>,
    ) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::Seek {
                position_ms,
                expected_track_id,
                reply,
            })
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;
        rx.recv()
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?
    }

    pub fn set_volume(&self, volume: f32, muted: bool) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::SetVolume {
                volume,
                muted,
                reply,
            })
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;
        rx.recv()
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))
    }

    pub fn get_status(&self) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::GetStatus(reply))
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))?;
        rx.recv()
            .map_err(|e| TagDeckError::PlaybackError(e.to_string()))
    }

    pub fn release_if_open(&self, path: &Path) -> Option<(String, u64, bool)> {
        let (reply, rx) = mpsc::channel();
        let _ = self.tx.lock().send(PlayerCmd::ReleaseIfOpen {
            path: path.to_string_lossy().to_string(),
            reply,
        });
        rx.recv().ok().flatten()
    }
}
