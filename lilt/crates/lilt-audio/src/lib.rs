//! A small local-first playback engine.
//!
//! The cpal callback only consumes an SPSC ring and applies an atomic volume
//! ramp. Decoding, resampling and command handling live on a worker thread.
//! The worker is intentionally local-first in this cut; seeking re-opens the
//! file and discards decoded frames up to the requested position.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::Decoder;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use thiserror::Error;

const CHUNK_FRAMES: usize = 1024;
const RING_SAMPLES: usize = 1 << 19;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("no audio output device: {0}")]
    Device(String),
    #[error("audio worker stopped")]
    WorkerStopped,
    #[error("unsupported audio: {0}")]
    Unsupported(String),
    #[error("decode failed: {0}")]
    Decode(String),
    #[error("playback interrupted")]
    Interrupted,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AudioEvent {
    Ended,
    Error(String),
    /// The worker dropped the previous file/stream handle. Backends use this
    /// to release cache leases only after the OS has released the file.
    SourceReleased(PathBuf),
}

#[derive(Clone, Copy, Debug)]
pub struct PlaybackSnapshot {
    pub position_ms: u64,
    pub paused: bool,
    pub volume: f32,
}

/// Shared progress state for a file that is still being downloaded. The
/// downloader publishes bytes as they are written; the audio worker reads the
/// same file through [`AudioHandle::load_stream`] and waits at the current
/// end instead of treating a partial file as end-of-stream.
#[derive(Clone)]
pub struct StreamGate {
    inner: Arc<StreamGateInner>,
}

struct StreamGateInner {
    state: Mutex<StreamGateState>,
    changed: Condvar,
}

#[derive(Clone, Debug, Default)]
struct StreamGateState {
    downloaded: u64,
    total_bytes: u64,
    complete: bool,
    cancelled: bool,
    failed: Option<String>,
}

#[derive(Clone, Debug)]
pub struct StreamStatus {
    pub downloaded: u64,
    /// Total bytes expected for the stream, or zero when unknown.
    pub total_bytes: u64,
    pub complete: bool,
    pub cancelled: bool,
    pub failed: Option<String>,
}

impl StreamGate {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(StreamGateInner {
                state: Mutex::new(StreamGateState::default()),
                changed: Condvar::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, StreamGateState> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    fn status_from(state: &StreamGateState) -> StreamStatus {
        StreamStatus {
            downloaded: state.downloaded,
            total_bytes: state.total_bytes,
            complete: state.complete,
            cancelled: state.cancelled,
            failed: state.failed.clone(),
        }
    }

    pub fn snapshot(&self) -> StreamStatus {
        Self::status_from(&self.lock())
    }

    pub fn set_downloaded(&self, bytes: u64) {
        let mut state = self.lock();
        if bytes > state.downloaded {
            state.downloaded = bytes;
            self.inner.changed.notify_all();
        }
    }

    pub fn set_total_bytes(&self, bytes: u64) {
        let mut state = self.lock();
        if bytes > 0 {
            state.total_bytes = bytes;
        }
    }

    pub fn finish(&self) {
        let mut state = self.lock();
        state.complete = true;
        self.inner.changed.notify_all();
    }

    /// Stop a streaming source without reporting a playback error.
    pub fn cancel(&self) {
        let mut state = self.lock();
        state.cancelled = true;
        self.inner.changed.notify_all();
    }

    pub fn fail(&self, message: impl Into<String>) {
        let mut state = self.lock();
        if state.failed.is_none() {
            state.failed = Some(message.into());
        }
        self.inner.changed.notify_all();
    }

    pub fn wait_update(&self, timeout: Duration) -> StreamStatus {
        let state = self.lock();
        if state.complete || state.cancelled || state.failed.is_some() {
            return Self::status_from(&state);
        }
        let (state, _) = self
            .inner
            .changed
            .wait_timeout(state, timeout)
            .unwrap_or_else(|error| error.into_inner());
        Self::status_from(&state)
    }
}

impl Default for StreamGate {
    fn default() -> Self {
        Self::new()
    }
}

struct GrowingSource {
    file: File,
    gate: StreamGate,
    interrupt: Arc<AtomicBool>,
    pos: u64,
}

impl Read for GrowingSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.interrupt.load(Ordering::Acquire) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "playback interrupted",
                ));
            }
            let status = self.gate.snapshot();
            if status.cancelled {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "playback cancelled",
                ));
            }
            if self.pos < status.downloaded {
                let available = (status.downloaded - self.pos).min(buf.len() as u64) as usize;
                let read = self.file.read(&mut buf[..available])?;
                if read > 0 {
                    self.pos = self.pos.saturating_add(read as u64);
                    return Ok(read);
                }
            } else if let Some(message) = status.failed {
                return Err(io::Error::other(message));
            } else if status.complete {
                return Ok(0);
            }
            let _ = self.gate.wait_update(Duration::from_millis(50));
        }
    }
}

impl Seek for GrowingSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let target = match pos {
            SeekFrom::Start(offset) => offset,
            SeekFrom::Current(offset) => self.pos.saturating_add_signed(offset),
            SeekFrom::End(offset) => self
                .gate
                .snapshot()
                .downloaded
                .saturating_add_signed(offset),
        };
        let target = self.file.seek(SeekFrom::Start(target))?;
        self.pos = target;
        Ok(target)
    }
}

impl MediaSource for GrowingSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

enum AudioCommand {
    Load {
        path: PathBuf,
        start_ms: u64,
        gate: Option<StreamGate>,
    },
    SetPaused(bool),
    Seek(u64),
    Stop,
    Shutdown,
}

struct Shared {
    paused: AtomicBool,
    volume_bits: AtomicU32,
    rendered_frames: AtomicU64,
    generation: AtomicU64,
    ack_generation: AtomicU64,
    eof: AtomicBool,
    drained: AtomicBool,
    output_rate: AtomicU32,
    interrupt: Arc<AtomicBool>,
}

impl Shared {
    fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }
}

pub struct AudioHandle {
    commands: Sender<AudioCommand>,
    shared: Arc<Shared>,
    worker: Option<thread::JoinHandle<()>>,
}

impl AudioHandle {
    pub fn start(
        events: Sender<AudioEvent>,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, AudioError> {
        let (command_tx, command_rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            paused: AtomicBool::new(true),
            volume_bits: AtomicU32::new(0.8f32.to_bits()),
            rendered_frames: AtomicU64::new(0),
            generation: AtomicU64::new(1),
            ack_generation: AtomicU64::new(0),
            eof: AtomicBool::new(false),
            drained: AtomicBool::new(false),
            output_rate: AtomicU32::new(48_000),
            interrupt: Arc::new(AtomicBool::new(false)),
        });
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("lilt-audio".into())
            .spawn(move || audio_thread(command_rx, events, worker_shared, wake, ready_tx))
            .map_err(|e| AudioError::Device(e.to_string()))?;
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Self {
                commands: command_tx,
                shared,
                worker: Some(worker),
            }),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(AudioError::Device(error))
            }
            Err(_) => Err(AudioError::Device(
                "output device did not become ready".into(),
            )),
        }
    }

    pub fn load(&self, path: impl AsRef<Path>, start_ms: u64) -> Result<(), AudioError> {
        self.shared.interrupt.store(true, Ordering::Release);
        self.send(AudioCommand::Load {
            path: path.as_ref().to_path_buf(),
            start_ms,
            gate: None,
        })
    }

    pub fn load_stream(
        &self,
        path: impl AsRef<Path>,
        start_ms: u64,
        gate: StreamGate,
    ) -> Result<(), AudioError> {
        self.shared.interrupt.store(true, Ordering::Release);
        self.send(AudioCommand::Load {
            path: path.as_ref().to_path_buf(),
            start_ms,
            gate: Some(gate),
        })
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), AudioError> {
        self.shared.paused.store(paused, Ordering::Release);
        self.send(AudioCommand::SetPaused(paused))
    }

    pub fn seek(&self, position_ms: u64) -> Result<(), AudioError> {
        self.shared.interrupt.store(true, Ordering::Release);
        self.send(AudioCommand::Seek(position_ms))
    }

    pub fn set_volume(&self, volume: f32) -> Result<(), AudioError> {
        let volume = volume.clamp(0.0, 1.5);
        self.shared
            .volume_bits
            .store(volume.to_bits(), Ordering::Relaxed);
        Ok(())
    }

    pub fn stop(&self) -> Result<(), AudioError> {
        self.shared.paused.store(true, Ordering::Release);
        self.shared.interrupt.store(true, Ordering::Release);
        self.send(AudioCommand::Stop)
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        let rate = self.shared.output_rate.load(Ordering::Relaxed).max(1) as u64;
        let frames = self.shared.rendered_frames.load(Ordering::Relaxed);
        // The base position is added by the engine; this is the delta since load/seek.
        let _ = frames;
        PlaybackSnapshot {
            position_ms: frames * 1000 / rate,
            paused: self.shared.paused.load(Ordering::Relaxed),
            volume: self.shared.volume(),
        }
    }

    fn send(&self, command: AudioCommand) -> Result<(), AudioError> {
        self.commands
            .send(command)
            .map_err(|_| AudioError::WorkerStopped)
    }
}

impl Drop for AudioHandle {
    fn drop(&mut self) {
        self.shared.interrupt.store(true, Ordering::Release);
        let _ = self.commands.send(AudioCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Playback {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    #[cfg(test)]
    ring_rate: u32,
    pending: Vec<f32>,
    skip_frames: u64,
    eof: bool,
    resampler: Option<SincFixedIn<f32>>,
}

enum Pump {
    Progress,
    Waiting,
    Finished,
}

fn wait_stream_complete(gate: &StreamGate, interrupt: &Arc<AtomicBool>) -> Result<(), AudioError> {
    loop {
        if interrupt.load(Ordering::Acquire) {
            return Err(AudioError::Interrupted);
        }
        let status = gate.wait_update(Duration::from_millis(50));
        if status.cancelled {
            return Err(AudioError::Interrupted);
        }
        if let Some(message) = status.failed {
            return Err(AudioError::Decode(message));
        }
        if status.complete {
            return Ok(());
        }
    }
}

fn validate_channel_count(channels: Option<usize>) -> Result<(), AudioError> {
    match channels {
        Some(count) if count != 1 && count != 2 => Err(AudioError::Unsupported(format!(
            "{count}-channel audio is not supported (mono/stereo only)"
        ))),
        _ => Ok(()),
    }
}

impl Playback {
    fn open(path: &Path, start_ms: u64, ring_rate: u32) -> Result<Self, AudioError> {
        Self::open_inner(path, start_ms, ring_rate, None)
    }

    fn open_stream(
        path: &Path,
        start_ms: u64,
        ring_rate: u32,
        gate: StreamGate,
        interrupt: Arc<AtomicBool>,
    ) -> Result<Self, AudioError> {
        Self::open_inner(path, start_ms, ring_rate, Some((gate, interrupt)))
    }

    fn open_inner(
        path: &Path,
        start_ms: u64,
        ring_rate: u32,
        stream: Option<(StreamGate, Arc<AtomicBool>)>,
    ) -> Result<Self, AudioError> {
        let file = File::open(path)
            .map_err(|e| AudioError::Unsupported(format!("{}: {e}", path.display())))?;
        let fallback = stream
            .as_ref()
            .map(|(gate, interrupt)| (gate.clone(), Arc::clone(interrupt)));
        let source: Box<dyn MediaSource> = match stream {
            Some((gate, interrupt)) => Box::new(GrowingSource {
                file,
                gate,
                interrupt,
                pos: 0,
            }),
            None => Box::new(file),
        };
        let mss = MediaSourceStream::new(source, Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }
        let probed = match symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions {
                enable_gapless: true,
                ..Default::default()
            },
            &MetadataOptions::default(),
        ) {
            Ok(probed) => probed,
            Err(error) => {
                let message = error.to_string();
                if let Some((gate, interrupt)) = fallback
                    && message.to_ascii_lowercase().contains("moov")
                {
                    // Some M4A files keep their moov atom after mdat; Symphonia
                    // cannot probe those from an unseekable growing file, so
                    // wait for the complete cache before retrying as a file.
                    wait_stream_complete(&gate, &interrupt)?;
                    return Self::open(path, start_ms, ring_rate);
                }
                return Err(match error {
                    SymphoniaError::IoError(error)
                        if error.kind() == io::ErrorKind::Interrupted =>
                    {
                        AudioError::Interrupted
                    }
                    other => AudioError::Decode(other.to_string()),
                });
            }
        };
        let format = probed.format;
        let track = format
            .default_track()
            .or_else(|| format.tracks().first())
            .ok_or_else(|| AudioError::Unsupported("no audio track".into()))?;
        let track_id = track.id;
        let codec_params = track.codec_params.clone();
        let input_rate = codec_params
            .sample_rate
            .ok_or_else(|| AudioError::Unsupported("sample rate is unknown".into()))?;
        // Some containers do not expose a channel layout in their codec
        // parameters even though the decoder can produce mono/stereo audio.
        // Reject explicit unsupported counts here; validate None after decode.
        validate_channel_count(codec_params.channels.map(|channels| channels.count()))?;
        let decoder = symphonia::default::get_codecs()
            .make(&codec_params, &Default::default())
            .map_err(|e| AudioError::Unsupported(e.to_string()))?;
        let resampler = if input_rate != ring_rate {
            let params = SincInterpolationParameters {
                sinc_len: 128,
                f_cutoff: 0.95,
                interpolation: SincInterpolationType::Linear,
                oversampling_factor: 256,
                window: WindowFunction::BlackmanHarris2,
            };
            Some(
                SincFixedIn::<f32>::new(
                    ring_rate as f64 / input_rate as f64,
                    2.0,
                    params,
                    CHUNK_FRAMES,
                    2,
                )
                .map_err(|e| AudioError::Decode(e.to_string()))?,
            )
        } else {
            None
        };
        Ok(Self {
            format,
            decoder,
            track_id,
            #[cfg(test)]
            ring_rate,
            pending: Vec::with_capacity(CHUNK_FRAMES * 4),
            skip_frames: start_ms.saturating_mul(input_rate as u64) / 1000,
            eof: false,
            resampler,
        })
    }

    fn decode_until_chunk(&mut self) -> Result<(), AudioError> {
        while self.pending.len() < CHUNK_FRAMES * 2 {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(SymphoniaError::IoError(error))
                    if error.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.eof = true;
                    return Ok(());
                }
                Err(SymphoniaError::IoError(error))
                    if error.kind() == std::io::ErrorKind::Interrupted =>
                {
                    return Err(AudioError::Interrupted);
                }
                Err(error) => return Err(AudioError::Decode(error.to_string())),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoded = self
                .decoder
                .decode(&packet)
                .map_err(|e| AudioError::Decode(e.to_string()))?;
            let spec = *decoded.spec();
            let channels = spec.channels.count();
            validate_channel_count(Some(channels))?;
            let frames = decoded.frames() as u64;
            let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            buffer.copy_interleaved_ref(decoded);
            let samples = buffer.samples();
            let skip = self.skip_frames.min(frames) as usize;
            self.skip_frames -= skip as u64;
            for frame in samples.chunks_exact(channels).skip(skip) {
                if channels == 1 {
                    self.pending.push(frame[0]);
                    self.pending.push(frame[0]);
                } else {
                    self.pending.push(frame[0]);
                    self.pending.push(frame[1]);
                }
            }
        }
        Ok(())
    }

    /// Produce at most one chunk worth of output samples.
    fn pump(&mut self, producer: &mut rtrb::Producer<f32>) -> Result<Pump, AudioError> {
        if self.eof && self.pending.is_empty() {
            return Ok(Pump::Finished);
        }
        if producer.slots() < 16_384 {
            return Ok(Pump::Waiting);
        }
        if self.pending.len() < CHUNK_FRAMES * 2 && !self.eof {
            self.decode_until_chunk()?;
        }
        let available = self.pending.len() / 2;
        if available == 0 {
            return Ok(if self.eof {
                Pump::Finished
            } else {
                Pump::Waiting
            });
        }
        if let Some(resampler) = self.resampler.as_mut() {
            let mut left = vec![0.0f32; CHUNK_FRAMES];
            let mut right = vec![0.0f32; CHUNK_FRAMES];
            let take = available.min(CHUNK_FRAMES);
            for i in 0..take {
                left[i] = self.pending[i * 2];
                right[i] = self.pending[i * 2 + 1];
            }
            self.pending.drain(..take * 2);
            // Zero-pad the final partial chunk. The tail is silence, not audio data.
            let input = [left, right];
            let output = resampler
                .process(&input, None)
                .map_err(|e| AudioError::Decode(e.to_string()))?;
            let out_frames = output[0].len().min(output[1].len());
            for i in 0..out_frames {
                producer
                    .push(output[0][i])
                    .map_err(|_| AudioError::Decode("ring refused a sample".into()))?;
                producer
                    .push(output[1][i])
                    .map_err(|_| AudioError::Decode("ring refused a sample".into()))?;
            }
        } else {
            let frames = available.min(CHUNK_FRAMES);
            for sample in self.pending.drain(..frames * 2) {
                producer
                    .push(sample)
                    .map_err(|_| AudioError::Decode("ring refused a sample".into()))?;
            }
        }
        Ok(Pump::Progress)
    }

    #[cfg(test)]
    fn rate(&self) -> u32 {
        self.ring_rate
    }
}

struct ActivePlayback {
    playback: Option<Playback>,
    current_path: Option<PathBuf>,
    open_source_path: Option<PathBuf>,
    current_gate: Option<StreamGate>,
    base_ms: u64,
    last_ended: bool,
}

impl ActivePlayback {
    fn new() -> Self {
        Self {
            playback: None,
            current_path: None,
            open_source_path: None,
            current_gate: None,
            base_ms: 0,
            last_ended: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn open_current(
        &mut self,
        path: &Path,
        start_ms: u64,
        output_rate: u32,
        shared: &Arc<Shared>,
        events: &Sender<AudioEvent>,
        wake: &Option<Arc<dyn Fn() + Send + Sync>>,
        notify_wake: bool,
    ) {
        let previous_source = self.open_source_path.clone();
        let opened = match self.current_gate.as_ref() {
            Some(gate) => Playback::open_stream(
                path,
                start_ms,
                output_rate,
                gate.clone(),
                Arc::clone(&shared.interrupt),
            ),
            None => Playback::open(path, start_ms, output_rate),
        };
        match opened {
            Ok(playback) => {
                self.playback = Some(playback);
                self.open_source_path = Some(path.to_path_buf());
                if let Some(previous) = previous_source
                    && previous != path
                {
                    let _ = events.send(AudioEvent::SourceReleased(previous));
                }
                self.last_ended = false;
            }
            Err(AudioError::Interrupted) => {
                self.playback = None;
                if let Some(previous) = self.open_source_path.take() {
                    let _ = events.send(AudioEvent::SourceReleased(previous));
                }
            }
            Err(error) => {
                self.playback = None;
                if let Some(previous) = self.open_source_path.take() {
                    let _ = events.send(AudioEvent::SourceReleased(previous));
                }
                let _ = events.send(AudioEvent::Error(error.to_string()));
                if notify_wake {
                    let _ = wake.as_ref().map(|wake| wake());
                }
            }
        }
    }

    fn handle(
        &mut self,
        command: AudioCommand,
        shared: &Arc<Shared>,
        events: &Sender<AudioEvent>,
        wake: &Option<Arc<dyn Fn() + Send + Sync>>,
        output_rate: u32,
        has_output: bool,
    ) -> bool {
        match command {
            AudioCommand::Shutdown => return true,
            AudioCommand::Load {
                path,
                start_ms,
                gate,
            } => {
                shared.interrupt.store(false, Ordering::Release);
                self.current_path = Some(path.clone());
                self.current_gate = gate;
                self.base_ms = start_ms;
                let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                shared.eof.store(false, Ordering::Release);
                shared.drained.store(false, Ordering::Release);
                shared.rendered_frames.store(0, Ordering::Release);
                shared.paused.store(false, Ordering::Release);
                if has_output {
                    wait_for_callback(shared, generation);
                }
                self.open_current(&path, start_ms, output_rate, shared, events, wake, true);
            }
            AudioCommand::SetPaused(paused) => {
                shared.paused.store(paused, Ordering::Release);
                let _ = wake.as_ref().map(|wake| wake());
            }
            AudioCommand::Seek(position_ms) => {
                let Some(path) = self.current_path.clone() else {
                    return false;
                };
                shared.interrupt.store(false, Ordering::Release);
                self.base_ms = position_ms;
                let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                shared.eof.store(false, Ordering::Release);
                shared.drained.store(false, Ordering::Release);
                shared.rendered_frames.store(0, Ordering::Release);
                if has_output {
                    wait_for_callback(shared, generation);
                }
                self.open_current(&path, position_ms, output_rate, shared, events, wake, false);
                let _ = wake.as_ref().map(|wake| wake());
            }
            AudioCommand::Stop => {
                self.playback = None;
                self.current_path = None;
                self.current_gate = None;
                if let Some(previous) = self.open_source_path.take() {
                    let _ = events.send(AudioEvent::SourceReleased(previous));
                }
                let _ = shared.generation.fetch_add(1, Ordering::AcqRel);
                shared.paused.store(true, Ordering::Release);
                shared.eof.store(false, Ordering::Release);
                shared.drained.store(false, Ordering::Release);
                shared.rendered_frames.store(0, Ordering::Release);
            }
        }
        false
    }
}

struct Output {
    stream: Stream,
    producer: rtrb::Producer<f32>,
    rate: u32,
}

fn stream_error_is_recoverable(error: &cpal::StreamError) -> bool {
    matches!(error, cpal::StreamError::DeviceNotAvailable)
}

fn open_output(shared: &Arc<Shared>, errors: &Sender<cpal::StreamError>) -> Result<Output, String> {
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return Err("no default output device".into());
    };
    let supported = device
        .default_output_config()
        .map_err(|error| error.to_string())?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let rate = config.sample_rate.0;
    let (producer, consumer) = rtrb::RingBuffer::<f32>::new(RING_SAMPLES);
    let error_events = errors.clone();
    let stream = build_stream(
        &device,
        &config,
        sample_format,
        Arc::clone(shared),
        consumer,
        config.channels as usize,
        move |error| {
            let _ = error_events.send(error);
        },
    )?;
    stream.play().map_err(|error| error.to_string())?;
    Ok(Output {
        stream,
        producer,
        rate,
    })
}

fn audio_thread(
    commands: Receiver<AudioCommand>,
    events: Sender<AudioEvent>,
    shared: Arc<Shared>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ready: Sender<Result<(), String>>,
) {
    let (error_tx, error_rx) = mpsc::channel::<cpal::StreamError>();
    let mut output = match open_output(&shared, &error_tx) {
        Ok(output) => {
            shared.output_rate.store(output.rate, Ordering::Relaxed);
            let _ = ready.send(Ok(()));
            Some(output)
        }
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    let mut active = ActivePlayback::new();
    let mut last_wake = Instant::now();
    let mut output_retry_at: Option<Instant> = None;

    loop {
        // AAudio on Android disconnects the output stream when the app moves
        // to the background, the audio route changes or the device is
        // unplugged. Rebuild the stream and resume from the played position
        // instead of treating that transient state as a fatal failure.
        let mut lost_output = false;
        while let Ok(error) = error_rx.try_recv() {
            if stream_error_is_recoverable(&error) {
                lost_output = true;
            } else {
                let _ = events.send(AudioEvent::Error(error.to_string()));
                let _ = wake.as_ref().map(|wake| wake());
            }
        }
        if lost_output {
            output = None;
            output_retry_at = Some(Instant::now());
        }

        let mut shutdown = false;
        let output_rate = shared.output_rate.load(Ordering::Relaxed).max(1);
        if active.playback.is_none() && output.is_some() {
            match commands.recv_timeout(Duration::from_millis(40)) {
                Ok(command) => {
                    if active.handle(
                        command,
                        &shared,
                        &events,
                        &wake,
                        output_rate,
                        output.is_some(),
                    ) {
                        shutdown = true;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            while let Ok(command) = commands.try_recv() {
                if active.handle(
                    command,
                    &shared,
                    &events,
                    &wake,
                    output_rate,
                    output.is_some(),
                ) {
                    shutdown = true;
                    break;
                }
            }
        }
        if shutdown {
            break;
        }

        if output.is_none() && output_retry_at.is_some_and(|at| Instant::now() >= at) {
            let now = Instant::now();
            let active_playback = active.playback.is_some();
            let resume_ms = if active_playback {
                let frames = shared.rendered_frames.load(Ordering::Relaxed);
                active
                    .base_ms
                    .saturating_add(frames.saturating_mul(1000) / output_rate as u64)
            } else {
                0
            };
            match open_output(&shared, &error_tx) {
                Ok(next) => {
                    let next_rate = next.rate;
                    if next_rate != output_rate {
                        // Keep the published progress continuous when the
                        // rebuilt device runs at a different sample rate.
                        let frames = shared.rendered_frames.load(Ordering::Relaxed);
                        shared.rendered_frames.store(
                            frames.saturating_mul(next_rate as u64) / output_rate as u64,
                            Ordering::Release,
                        );
                    }
                    shared.output_rate.store(next_rate, Ordering::Relaxed);
                    let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                    shared.eof.store(false, Ordering::Release);
                    shared.drained.store(false, Ordering::Release);
                    wait_for_callback(&shared, generation);
                    if active_playback && let Some(path) = active.current_path.clone() {
                        active.open_current(
                            &path, resume_ms, next_rate, &shared, &events, &wake, true,
                        );
                    }
                    output = Some(next);
                    output_retry_at = None;
                }
                Err(_) => {
                    output_retry_at = Some(now + Duration::from_millis(250));
                }
            }
        }

        let mut ended_event = false;
        let mut error_event: Option<String> = None;
        if let (Some(out), Some(current)) = (output.as_mut(), active.playback.as_mut()) {
            // Keep base_ms in the worker; only the delta is published through shared atomics.
            let _ = active.base_ms;
            match current.pump(&mut out.producer) {
                Ok(Pump::Progress) => {
                    if current.eof && !shared.eof.load(Ordering::Relaxed) {
                        shared.eof.store(true, Ordering::Release);
                    }
                }
                Ok(Pump::Waiting) => {}
                Ok(Pump::Finished) => {
                    if !shared.eof.load(Ordering::Acquire) {
                        shared.eof.store(true, Ordering::Release);
                    }
                    if shared.drained.load(Ordering::Acquire) && !active.last_ended {
                        active.last_ended = true;
                        ended_event = true;
                    }
                }
                Err(AudioError::Interrupted) => {
                    active.playback = None;
                    if let Some(previous) = active.open_source_path.take() {
                        let _ = events.send(AudioEvent::SourceReleased(previous));
                    }
                }
                Err(error) => {
                    error_event = Some(error.to_string());
                }
            }
        }
        if ended_event || error_event.is_some() {
            active.playback = None;
            if let Some(previous) = active.open_source_path.take() {
                let _ = events.send(AudioEvent::SourceReleased(previous));
            }
            if ended_event {
                let _ = events.send(AudioEvent::Ended);
            } else if let Some(error) = error_event {
                shared.paused.store(true, Ordering::Release);
                let _ = events.send(AudioEvent::Error(error));
            }
            let _ = wake.as_ref().map(|wake| wake());
        }

        if active.playback.is_some() && last_wake.elapsed() >= Duration::from_millis(180) {
            last_wake = Instant::now();
            let _ = wake.as_ref().map(|wake| wake());
        }

        if active.playback.is_none() && output.is_some() {
            // The idle recv_timeout above already paced this iteration.
        } else if output.is_none() {
            thread::sleep(Duration::from_millis(10));
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
    if let Some(out) = &output {
        let _ = out.stream.pause();
    }
}

/// Wait until the callback has noticed the generation and discarded old samples.
fn wait_for_callback(shared: &Shared, generation: u64) {
    let started = Instant::now();
    while shared.ack_generation.load(Ordering::Acquire) != generation
        && started.elapsed() < Duration::from_millis(300)
    {
        thread::sleep(Duration::from_millis(1));
    }
}

fn build_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    format: SampleFormat,
    shared: Arc<Shared>,
    consumer: rtrb::Consumer<f32>,
    channels: usize,
    on_error: impl Fn(cpal::StreamError) + Send + 'static,
) -> Result<Stream, String> {
    macro_rules! build {
        ($sample:ty) => {
            build_typed::<$sample>(device, config, shared, consumer, channels, on_error)
        };
    }
    match format {
        SampleFormat::F32 => build!(f32),
        SampleFormat::F64 => build!(f64),
        SampleFormat::I16 => build!(i16),
        SampleFormat::U16 => build!(u16),
        SampleFormat::I32 => build!(i32),
        SampleFormat::U32 => build!(u32),
        SampleFormat::I8 => build!(i8),
        SampleFormat::U8 => build!(u8),
        SampleFormat::I64 => build!(i64),
        SampleFormat::U64 => build!(u64),
        other => Err(format!("unsupported device sample format: {other:?}")),
    }
}

fn build_typed<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    shared: Arc<Shared>,
    mut consumer: rtrb::Consumer<f32>,
    channels: usize,
    on_error: impl Fn(cpal::StreamError) + Send + 'static,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32> + Send + 'static,
{
    let mut generation = 0u64;
    let mut gain = 0.0f32;
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let wanted = shared.generation.load(Ordering::Acquire);
                if wanted != generation {
                    while consumer.pop().is_ok() {}
                    generation = wanted;
                    shared.ack_generation.store(wanted, Ordering::Release);
                }
                let target = if shared.paused.load(Ordering::Acquire) {
                    0.0
                } else {
                    shared.volume()
                };
                for frame in data.chunks_mut(channels) {
                    gain += (target - gain) * 0.015;
                    if (target - gain).abs() < 0.0005 {
                        gain = target;
                    }
                    let mut left = 0.0;
                    let mut right = 0.0;
                    if gain > 0.0001
                        && consumer.slots() >= 2
                        && let (Ok(l), Ok(r)) = (consumer.pop(), consumer.pop())
                    {
                        left = l;
                        right = r;
                        shared.rendered_frames.fetch_add(1, Ordering::Relaxed);
                    }
                    for (index, sample) in frame.iter_mut().enumerate() {
                        let value = match index {
                            0 => left * gain,
                            1 => right * gain,
                            _ => 0.0,
                        };
                        *sample = T::from_sample(value);
                    }
                }
                if shared.eof.load(Ordering::Acquire)
                    && consumer.slots() == 0
                    && shared.ack_generation.load(Ordering::Acquire) == generation
                {
                    shared.drained.store(true, Ordering::Release);
                }
            },
            on_error,
            None,
        )
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/music")
            .join(name)
    }

    /// Decode a fixture fully through the ring without an output device and
    /// return (interleaved sample count, saw a non-zero sample, eof flag).
    fn drain(path: &Path, start_ms: u64, ring_rate: u32) -> (usize, bool, bool) {
        let mut playback = Playback::open(path, start_ms, ring_rate).expect("open fixture");
        let (mut producer, mut consumer) = rtrb::RingBuffer::<f32>::new(RING_SAMPLES);
        let mut samples = 0usize;
        let mut nonzero = false;
        let mut guard = 0u32;
        loop {
            guard += 1;
            assert!(guard < 200_000, "decode loop did not terminate");
            let pumped = playback.pump(&mut producer).expect("pump");
            while let Ok(sample) = consumer.pop() {
                samples += 1;
                if sample.abs() > 1e-6 {
                    nonzero = true;
                }
            }
            if matches!(pumped, Pump::Finished) {
                break;
            }
        }
        (samples, nonzero, playback.eof)
    }

    #[test]
    fn decodes_stereo_wav_from_start_without_resampling() {
        let path = fixture("01 夜曲 - 周杰伦.wav");
        assert!(path.exists(), "missing fixture {}", path.display());
        let playback = Playback::open(&path, 0, 44_100).expect("open fixture");
        assert!(
            playback.resampler.is_none(),
            "44.1 kHz input needs no resampler"
        );
        // 4 s of 44.1 kHz stereo 16-bit PCM ≈ 352,800 interleaved samples.
        let (samples, nonzero, eof) = drain(&path, 0, 44_100);
        assert!(eof, "eof flag should be set after a full decode");
        assert!(nonzero, "decoded audio should not be silent");
        assert!(
            (330_000..=375_000).contains(&samples),
            "expected ~352,800 samples, got {samples}"
        );
    }

    #[test]
    fn resamples_when_ring_rate_differs_from_input() {
        let path = fixture("02 晴天 - 周杰伦.wav");
        assert!(path.exists(), "missing fixture {}", path.display());
        let playback = Playback::open(&path, 0, 48_000).expect("open fixture");
        assert!(
            playback.resampler.is_some(),
            "44.1→48 kHz needs a resampler"
        );
        assert_eq!(playback.rate(), 48_000);
        let (samples, nonzero, eof) = drain(&path, 0, 48_000);
        assert!(eof, "resampled decode should reach eof");
        assert!(nonzero, "resampled audio should not be silent");
        assert!(samples > 0, "resampled decode produced samples");
    }

    #[test]
    fn decodes_aac_m4a_when_container_omits_channel_count() {
        let path = fixture("04 aac sample.m4a");
        assert!(path.exists(), "missing fixture {}", path.display());
        let playback = Playback::open(&path, 0, 44_100)
            .expect("AAC M4A without container channels should open");
        assert!(playback.resampler.is_none());
        let (samples, nonzero, eof) = drain(&path, 0, 44_100);
        assert!(eof, "AAC M4A decode should reach eof");
        assert!(nonzero, "AAC M4A decoded audio should not be silent");
        assert!(samples > 0, "AAC M4A decode produced samples");
    }

    #[test]
    fn explicit_non_mono_stereo_channel_counts_are_rejected() {
        assert!(validate_channel_count(None).is_ok());
        assert!(validate_channel_count(Some(1)).is_ok());
        assert!(validate_channel_count(Some(2)).is_ok());
        for count in [0, 3, 6] {
            let error = validate_channel_count(Some(count))
                .expect_err("unsupported channel count must be rejected");
            assert!(error.to_string().contains(&format!("{count}-channel")));
        }
    }

    #[test]
    fn seek_start_position_skips_leading_frames() {
        let path = fixture("03 海阔天空 - Beyond.wav");
        assert!(path.exists(), "missing fixture {}", path.display());
        // 5 s file; starting at 3 s should leave roughly 40% of the samples.
        let (full, _, full_eof) = drain(&path, 0, 44_100);
        let (tail, nonzero, eof) = drain(&path, 3_000, 44_100);
        assert!(full_eof && eof, "both decodes reach eof");
        assert!(nonzero, "seeked decode should not be silent");
        assert!(
            tail < full,
            "seeking forward decodes fewer samples ({tail} < {full})"
        );
        assert!(
            tail > full / 4 && tail < full * 3 / 4,
            "3 s into a 5 s file should leave ~40% of samples, got {tail} of {full}"
        );
    }

    #[test]
    fn growing_source_waits_for_more_bytes_then_reports_eof_or_failure() {
        use std::io::{Read, Write};

        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("lilt-growing-{}-{unique}.bin", std::process::id()));
        let mut writer = File::create(&path).expect("create fixture");
        writer.write_all(b"abc").expect("write head");
        drop(writer);
        let gate = StreamGate::new();
        gate.set_downloaded(3);
        let mut source = GrowingSource {
            file: File::open(&path).expect("open growing fixture"),
            gate: gate.clone(),
            interrupt: Arc::new(AtomicBool::new(false)),
            pos: 0,
        };
        assert!(!source.is_seekable());
        assert_eq!(source.byte_len(), None);

        let mut head = [0u8; 3];
        source.read_exact(&mut head).expect("read head");
        assert_eq!(&head, b"abc");

        let tail_gate = gate.clone();
        let tail_path = path.clone();
        let writer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            let mut writer = std::fs::OpenOptions::new()
                .append(true)
                .open(&tail_path)
                .expect("reopen growing fixture");
            writer.write_all(b"def").expect("write tail");
            tail_gate.set_downloaded(6);
            tail_gate.finish();
        });
        let mut tail = Vec::new();
        source.read_to_end(&mut tail).expect("read tail");
        writer.join().expect("writer thread");
        assert_eq!(tail, b"def");
        let _ = std::fs::remove_file(&path);

        let failed_gate = StreamGate::new();
        failed_gate.fail("download failed");
        let mut failed_source = GrowingSource {
            file: File::open(fixture("01 夜曲 - 周杰伦.wav")).expect("open fixture"),
            gate: failed_gate,
            interrupt: Arc::new(AtomicBool::new(false)),
            pos: 0,
        };
        let mut buffer = [0u8; 4];
        let error = failed_source
            .read(&mut buffer)
            .expect_err("failed gate must stop reads");
        assert!(error.to_string().contains("download failed"));

        let cancelled_gate = StreamGate::new();
        cancelled_gate.cancel();
        let mut cancelled_source = GrowingSource {
            file: File::open(fixture("01 夜曲 - 周杰伦.wav")).expect("open fixture"),
            gate: cancelled_gate,
            interrupt: Arc::new(AtomicBool::new(false)),
            pos: 0,
        };
        let error = cancelled_source
            .read(&mut buffer)
            .expect_err("cancelled gate must stop reads");
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn device_loss_errors_are_recoverable_and_other_errors_are_not() {
        assert!(stream_error_is_recoverable(
            &cpal::StreamError::DeviceNotAvailable
        ));
        assert!(!stream_error_is_recoverable(
            &cpal::StreamError::BackendSpecific {
                err: cpal::BackendSpecificError {
                    description: "boom".into(),
                },
            }
        ));
    }
}
