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
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::Decoder;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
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
}

#[derive(Clone, Debug, PartialEq)]
pub enum AudioEvent {
    Ended,
    Error(String),
}

#[derive(Clone, Copy, Debug)]
pub struct PlaybackSnapshot {
    pub position_ms: u64,
    pub paused: bool,
    pub volume: f32,
}

enum AudioCommand {
    Load { path: PathBuf, start_ms: u64 },
    SetPaused(bool),
    Seek(u64),
    SetVolume(f32),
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
        self.send(AudioCommand::Load {
            path: path.as_ref().to_path_buf(),
            start_ms,
        })
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), AudioError> {
        self.shared.paused.store(paused, Ordering::Release);
        self.send(AudioCommand::SetPaused(paused))
    }

    pub fn seek(&self, position_ms: u64) -> Result<(), AudioError> {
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
    input_rate: u32,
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

impl Playback {
    fn open(path: &Path, start_ms: u64, ring_rate: u32) -> Result<Self, AudioError> {
        let file = File::open(path)
            .map_err(|e| AudioError::Unsupported(format!("{}: {e}", path.display())))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| AudioError::Decode(e.to_string()))?;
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
        let channels = codec_params.channels.map(|c| c.count()).unwrap_or(0);
        if channels != 1 && channels != 2 {
            return Err(AudioError::Unsupported(format!(
                "{channels}-channel audio is not supported (mono/stereo only)"
            )));
        }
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
            input_rate,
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
        if self.resampler.is_none() {
            let frames = available.min(CHUNK_FRAMES);
            for sample in self.pending.drain(..frames * 2) {
                producer
                    .push(sample)
                    .map_err(|_| AudioError::Decode("ring refused a sample".into()))?;
            }
        } else {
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
            let output = self
                .resampler
                .as_mut()
                .expect("resampler")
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
        }
        Ok(Pump::Progress)
    }

    fn rate(&self) -> u32 {
        self.ring_rate
    }
}

fn audio_thread(
    commands: Receiver<AudioCommand>,
    events: Sender<AudioEvent>,
    shared: Arc<Shared>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ready: Sender<Result<(), String>>,
) {
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        let _ = ready.send(Err("no default output device".into()));
        return;
    };
    let supported = match device.default_output_config() {
        Ok(config) => config,
        Err(error) => {
            let _ = ready.send(Err(error.to_string()));
            return;
        }
    };
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let output_rate = config.sample_rate.0;
    shared.output_rate.store(output_rate, Ordering::Relaxed);
    let (producer, consumer) = rtrb::RingBuffer::<f32>::new(RING_SAMPLES);
    let error_events = events.clone();
    let callback_shared = Arc::clone(&shared);
    let error_wake = wake.clone();
    let stream = build_stream(
        &device,
        &config,
        sample_format,
        callback_shared,
        consumer,
        config.channels as usize,
        move |error| {
            let _ = error_events.send(AudioEvent::Error(error));
            if let Some(wake) = &error_wake {
                wake();
            }
        },
    );
    let stream = match stream {
        Ok(stream) => stream,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    if let Err(error) = stream.play() {
        let _ = ready.send(Err(error.to_string()));
        return;
    }
    let _ = ready.send(Ok(()));

    let mut producer = producer;
    let mut playback: Option<Playback> = None;
    let mut current_path: Option<PathBuf> = None;
    let mut base_ms: u64 = 0;
    let mut last_wake = Instant::now();
    let mut last_ended = false;

    loop {
        let mut shutdown = false;
        while let Ok(command) = commands.try_recv() {
            match command {
                AudioCommand::Shutdown => {
                    shutdown = true;
                    break;
                }
                AudioCommand::Load { path, start_ms } => {
                    current_path = Some(path.clone());
                    base_ms = start_ms;
                    let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                    shared.eof.store(false, Ordering::Release);
                    shared.drained.store(false, Ordering::Release);
                    shared.rendered_frames.store(0, Ordering::Release);
                    shared.paused.store(false, Ordering::Release);
                    wait_for_callback(&shared, generation);
                    match Playback::open(&path, start_ms, output_rate) {
                        Ok(p) => {
                            playback = Some(p);
                            last_ended = false;
                        }
                        Err(error) => {
                            playback = None;
                            let _ = events.send(AudioEvent::Error(error.to_string()));
                            let _ = wake.as_ref().map(|wake| wake());
                        }
                    }
                }
                AudioCommand::SetPaused(paused) => {
                    shared.paused.store(paused, Ordering::Release);
                    let _ = wake.as_ref().map(|wake| wake());
                }
                AudioCommand::Seek(position_ms) => {
                    let Some(path) = current_path.clone() else {
                        continue;
                    };
                    base_ms = position_ms;
                    let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                    shared.eof.store(false, Ordering::Release);
                    shared.drained.store(false, Ordering::Release);
                    shared.rendered_frames.store(0, Ordering::Release);
                    wait_for_callback(&shared, generation);
                    match Playback::open(&path, position_ms, output_rate) {
                        Ok(p) => {
                            playback = Some(p);
                            last_ended = false;
                        }
                        Err(error) => {
                            playback = None;
                            let _ = events.send(AudioEvent::Error(error.to_string()));
                        }
                    }
                    let _ = wake.as_ref().map(|wake| wake());
                }
                AudioCommand::SetVolume(_) => {
                    let _ = wake.as_ref().map(|wake| wake());
                }
                AudioCommand::Stop => {
                    playback = None;
                    current_path = None;
                    let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                    let _ = generation;
                    shared.paused.store(true, Ordering::Release);
                    shared.eof.store(false, Ordering::Release);
                    shared.drained.store(false, Ordering::Release);
                    shared.rendered_frames.store(0, Ordering::Release);
                }
            }
        }
        if shutdown {
            break;
        }

        if let Some(current) = playback.as_mut() {
            // Keep base_ms in the worker; only the delta is published through shared atomics.
            let _ = base_ms;
            match current.pump(&mut producer) {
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
                    if shared.drained.load(Ordering::Acquire) && !last_ended {
                        last_ended = true;
                        playback = None;
                        let _ = events.send(AudioEvent::Ended);
                        let _ = wake.as_ref().map(|wake| wake());
                    }
                }
                Err(error) => {
                    playback = None;
                    shared.paused.store(true, Ordering::Release);
                    let _ = events.send(AudioEvent::Error(error.to_string()));
                    let _ = wake.as_ref().map(|wake| wake());
                }
            }
        }

        if playback.is_some() && last_wake.elapsed() >= Duration::from_millis(180) {
            last_wake = Instant::now();
            let _ = wake.as_ref().map(|wake| wake());
        }

        if playback.is_none() {
            match commands.recv_timeout(Duration::from_millis(40)) {
                Ok(command) => {
                    // Put it back through the common dispatcher without an extra channel:
                    // handle the two commands that can wake an idle worker here.
                    match command {
                        AudioCommand::Shutdown => break,
                        AudioCommand::Load { path, start_ms } => {
                            current_path = Some(path.clone());
                            base_ms = start_ms;
                            let generation = shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
                            shared.eof.store(false, Ordering::Release);
                            shared.drained.store(false, Ordering::Release);
                            shared.rendered_frames.store(0, Ordering::Release);
                            shared.paused.store(false, Ordering::Release);
                            wait_for_callback(&shared, generation);
                            match Playback::open(&path, start_ms, output_rate) {
                                Ok(p) => {
                                    playback = Some(p);
                                    last_ended = false;
                                }
                                Err(error) => {
                                    let _ = events.send(AudioEvent::Error(error.to_string()));
                                    let _ = wake.as_ref().map(|wake| wake());
                                }
                            }
                        }
                        AudioCommand::SetPaused(paused) => {
                            shared.paused.store(paused, Ordering::Release);
                        }
                        AudioCommand::SetVolume(_) => {}
                        AudioCommand::Seek(_) | AudioCommand::Stop => {}
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            thread::sleep(Duration::from_millis(2));
        }
    }
    let _ = stream.pause();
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
    on_error: impl Fn(String) + Send + 'static,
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
    on_error: impl Fn(String) + Send + 'static,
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
                    if gain > 0.0001 && consumer.slots() >= 2 {
                        if let (Ok(l), Ok(r)) = (consumer.pop(), consumer.pop()) {
                            left = l;
                            right = r;
                            shared.rendered_frames.fetch_add(1, Ordering::Relaxed);
                        }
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
            move |error| on_error(error.to_string()),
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
}
