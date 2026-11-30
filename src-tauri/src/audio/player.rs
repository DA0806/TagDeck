use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use rodio::{Decoder, OutputStream, Sink};
use serde::Serialize;

use crate::errors::{AppResult, TagDeckError};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackStatus {
    pub track_id: Option<String>,
    pub path: Option<String>,
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub mode: String,
    pub error: Option<String>,
}

enum PlayerCmd {
    LoadAndPlay {
        track_id: String,
        path: String,
        duration_ms: u64,
        volume: f32,
        muted: bool,
        reply: Sender<AppResult<PlaybackStatus>>,
    },
    TogglePlayPause(Sender<PlaybackStatus>),
    Stop(Sender<PlaybackStatus>),
    Seek {
        position_ms: u64,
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
    path: Option<String>,
    is_playing: bool,
    base_position_ms: u64,
    play_started_at: Option<Instant>,
    duration_ms: u64,
    volume: f32,
    muted: bool,
    mode: String,
    error: Option<String>,
}

impl InnerState {
    fn snapshot(&mut self) -> PlaybackStatus {
        let pos = if self.is_playing {
            let elapsed = self
                .play_started_at
                .map(|t| t.elapsed().as_millis() as u64)
                .unwrap_or(0);
            let computed = self.base_position_ms.saturating_add(elapsed);
            if self.duration_ms > 0 && computed >= self.duration_ms {
                self.is_playing = false;
                self.base_position_ms = self.duration_ms;
                self.play_started_at = None;
                self.duration_ms
            } else {
                computed
            }
        } else {
            self.base_position_ms
        };

        PlaybackStatus {
            track_id: self.track_id.clone(),
            path: self.path.clone(),
            is_playing: self.is_playing,
            position_ms: pos,
            duration_ms: self.duration_ms,
            volume: self.volume,
            muted: self.muted,
            mode: self.mode.clone(),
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

                let mut state = InnerState {
                    track_id: None,
                    path: None,
                    is_playing: false,
                    base_position_ms: 0,
                    play_started_at: None,
                    duration_ms: 0,
                    volume: 0.85,
                    muted: false,
                    mode: "none".to_string(),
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
                            reply,
                        } => {
                            if let Some(s) = sink.take() {
                                s.stop();
                            }
                            state.volume = volume.clamp(0.0, 1.0);
                            state.muted = muted;
                            state.track_id = Some(track_id);
                            state.path = Some(path.clone());
                            state.duration_ms = duration_ms;
                            state.base_position_ms = 0;
                            state.play_started_at = None;
                            state.error = None;

                            if stream_bundle.is_none() {
                                match OutputStream::try_default() {
                                    Ok(pair) => stream_bundle = Some(pair),
                                    Err(e) => {
                                        state.is_playing = false;
                                        state.mode = "none".to_string();
                                        state.error = Some(format!("Audio device error: {}", e));
                                        let _ = reply.send(Err(TagDeckError::PlaybackError(e.to_string())));
                                        continue;
                                    }
                                }
                            }

                            let handle = &stream_bundle.as_ref().unwrap().1;
                            let new_sink = match Sink::try_new(handle) {
                                Ok(s) => s,
                                Err(e) => {
                                    state.is_playing = false;
                                    state.error = Some(e.to_string());
                                    let _ = reply.send(Err(TagDeckError::PlaybackError(e.to_string())));
                                    continue;
                                }
                            };

                            let file = match File::open(&path) {
                                Ok(f) => f,
                                Err(e) => {
                                    state.is_playing = false;
                                    state.error = Some(e.to_string());
                                    let _ = reply.send(Err(TagDeckError::Io(e.to_string())));
                                    continue;
                                }
                            };

                            match Decoder::new(BufReader::new(file)) {
                                Ok(source) => {
                                    new_sink.set_volume(if muted { 0.0 } else { state.volume });
                                    new_sink.append(source);
                                    new_sink.play();
                                    sink = Some(new_sink);
                                    state.is_playing = true;
                                    state.play_started_at = Some(Instant::now());
                                    state.mode = "native".to_string();
                                    let _ = reply.send(Ok(state.snapshot()));
                                }
                                Err(e) => {
                                    state.is_playing = false;
                                    state.mode = "none".to_string();
                                    state.error = Some(format!("Decoder unsupported: {}", e));
                                    let _ = reply.send(Err(TagDeckError::PlaybackError(e.to_string())));
                                }
                            }
                        }
                        PlayerCmd::TogglePlayPause(reply) => {
                            if let Some(ref s) = sink {
                                if state.is_playing {
                                    let _ = state.snapshot();
                                    s.pause();
                                    state.is_playing = false;
                                    state.play_started_at = None;
                                } else {
                                    if state.base_position_ms >= state.duration_ms && state.duration_ms > 0 {
                                        let _ = s.try_seek(Duration::from_millis(0));
                                        state.base_position_ms = 0;
                                    }
                                    s.play();
                                    state.is_playing = true;
                                    state.play_started_at = Some(Instant::now());
                                }
                            }
                            let _ = reply.send(state.snapshot());
                        }
                        PlayerCmd::Stop(reply) => {
                            if let Some(s) = sink.take() {
                                s.stop();
                            }
                            state.is_playing = false;
                            state.base_position_ms = 0;
                            state.play_started_at = None;
                            state.track_id = None;
                            state.path = None;
                            state.mode = "none".to_string();
                            let _ = reply.send(state.snapshot());
                        }
                        PlayerCmd::Seek { position_ms, reply } => {
                            let clamped = if state.duration_ms > 0 {
                                position_ms.min(state.duration_ms)
                            } else {
                                position_ms
                            };
                            if let Some(ref s) = sink {
                                match s.try_seek(Duration::from_millis(clamped)) {
                                    Ok(()) => {
                                        state.base_position_ms = clamped;
                                        if state.is_playing {
                                            state.play_started_at = Some(Instant::now());
                                        }
                                        let _ = reply.send(Ok(state.snapshot()));
                                    }
                                    Err(e) => {
                                        let _ = reply.send(Err(TagDeckError::PlaybackError(e.to_string())));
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
                            let _ = reply.send(state.snapshot());
                        }
                        PlayerCmd::GetStatus(reply) => {
                            if let Some(ref s) = sink {
                                if s.empty() && state.is_playing {
                                    state.is_playing = false;
                                    state.base_position_ms = state.duration_ms;
                                    state.play_started_at = None;
                                }
                            }
                            let _ = reply.send(state.snapshot());
                        }
                        PlayerCmd::ReleaseIfOpen { path, reply } => {
                            let matches = state
                                .path
                                .as_deref()
                                .is_some_and(|p| p.eq_ignore_ascii_case(&path));
                            if matches {
                                let snap = state.snapshot();
                                if let Some(s) = sink.take() {
                                    s.stop();
                                }
                                state.is_playing = false;
                                state.play_started_at = None;
                                state.track_id = None;
                                state.path = None;
                                state.mode = "none".to_string();
                                let _ = reply.send(snap.track_id.map(|id| (id, snap.position_ms, snap.is_playing)));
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

    pub fn load_and_play(
        &self,
        track_id: String,
        path: String,
        duration_ms: u64,
        volume: f32,
        muted: bool,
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

    pub fn seek(&self, position_ms: u64) -> AppResult<PlaybackStatus> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .lock()
            .send(PlayerCmd::Seek { position_ms, reply })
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
