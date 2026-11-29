//! The desktop microphone through cpal. A cpal stream can't move between threads, so a thread
//! of its own opens and holds it until the input is dropped; samples come back through a shared
//! buffer. Opening can be slow (a Bluetooth headset switching profile), so it never blocks a frame.

use super::{
    analysis::{Spectrum, FFT_SIZE},
    Frame, Status,
};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat, StreamError,
};
use std::{
    collections::VecDeque,
    sync::{
        mpsc::{self, TryRecvError},
        Arc, Mutex,
    },
    thread,
};

pub struct Input {
    shared: Arc<Mutex<Shared>>,
    // the opening thread's answer: the sample rate, or why it couldn't open
    opened: Mutex<mpsc::Receiver<Result<f32, String>>>,
    state: Opening,
    spectrum: Spectrum,
    // dropping it ends the thread, which drops the stream and releases the microphone
    _stop: mpsc::Sender<()>,
}

enum Opening {
    Waiting,
    Open(f32),
    Failed(String),
}

#[derive(Default)]
struct Shared {
    samples: VecDeque<f32>,
    // samples that arrived since the last frame was read
    fresh: usize,
    error: Option<String>,
}

impl Input {
    pub fn start() -> Result<Self, String> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, opened) = mpsc::channel::<Result<f32, String>>();

        let for_stream = shared.clone();
        thread::Builder::new()
            .name("microphone".to_string())
            .spawn(move || match open(for_stream) {
                Ok((stream, sample_rate)) => {
                    let _ = ready.send(Ok(sample_rate));
                    // hold the stream until the input is dropped
                    let _ = stopped.recv();
                    drop(stream);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            })
            .map_err(|error| format!("couldn't start listening: {error}"))?;

        Ok(Self {
            shared,
            opened: Mutex::new(opened),
            state: Opening::Waiting,
            spectrum: Spectrum::default(),
            _stop: stop,
        })
    }

    pub fn status(&mut self) -> Status {
        if let Opening::Waiting = self.state {
            self.state = match self.opened.lock().unwrap().try_recv() {
                Ok(Ok(sample_rate)) => Opening::Open(sample_rate),
                Ok(Err(error)) => Opening::Failed(error),
                Err(TryRecvError::Empty) => Opening::Waiting,
                Err(TryRecvError::Disconnected) => {
                    Opening::Failed("couldn't start listening".to_string())
                }
            };
        }
        match &self.state {
            Opening::Waiting => Status::Starting,
            Opening::Failed(error) => Status::Failed(error.clone()),
            Opening::Open(_) => match &self.shared.lock().unwrap().error {
                Some(error) => Status::Failed(error.clone()),
                None => Status::Listening,
            },
        }
    }

    /// The latest FFT_SIZE samples, once that many have arrived and only when new ones came
    /// since the last frame.
    pub fn read(&mut self) -> Option<Frame> {
        let Opening::Open(sample_rate) = self.state else {
            return None;
        };
        let samples: Vec<f32> = {
            let mut shared = self.shared.lock().unwrap();
            if shared.samples.len() < FFT_SIZE || shared.fresh == 0 {
                return None;
            }
            shared.fresh = 0;
            shared.samples.range(shared.samples.len() - FFT_SIZE..).copied().collect()
        };
        Some(Frame {
            spectrum_db: self.spectrum.db(&samples),
            samples,
            sample_rate,
        })
    }
}

fn open(shared: Arc<Mutex<Shared>>) -> Result<(cpal::Stream, f32), String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("no microphone found")?;
    let config = device
        .default_input_config()
        .map_err(|error| format!("couldn't read the microphone: {error}"))?;
    let sample_rate = config.sample_rate().0 as f32;
    let channels = config.channels() as usize;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();

    let on_error = {
        let shared = shared.clone();
        move |error: StreamError| {
            // a lost device ends listening; a passing glitch (an overrun) doesn't
            if let StreamError::DeviceNotAvailable = error {
                shared.lock().unwrap().error = Some(format!("the microphone stopped: {error}"));
            }
        }
    };

    macro_rules! stream_of {
        ($sample:ty, $to_f32:expr) => {{
            let shared = shared.clone();
            // reused by every callback, so the audio thread never allocates
            let mut converted: Vec<f32> = Vec::new();
            device.build_input_stream(
                &config,
                move |data: &[$sample], _: &_| {
                    converted.clear();
                    converted.extend(data.iter().map($to_f32));
                    push(&shared, &converted, channels);
                },
                on_error,
                None,
            )
        }};
    }

    let stream = match format {
        SampleFormat::F32 => stream_of!(f32, |s: &f32| *s),
        SampleFormat::F64 => stream_of!(f64, |s: &f64| *s as f32),
        SampleFormat::I16 => stream_of!(i16, |s: &i16| *s as f32 / 32_768.0),
        SampleFormat::I32 => stream_of!(i32, |s: &i32| *s as f32 / 2_147_483_648.0),
        SampleFormat::U16 => stream_of!(u16, |s: &u16| (*s as f32 - 32_768.0) / 32_768.0),
        other => return Err(format!("the microphone's sample format {other} isn't supported")),
    }
    .map_err(|error| format!("couldn't open the microphone: {error}"))?;

    stream
        .play()
        .map_err(|error| format!("couldn't start the microphone: {error}"))?;
    Ok((stream, sample_rate))
}

/// Keeps the loudest channel of this block: on an interface with many inputs the microphone is
/// on one of them, and averaging them all would bury it. Holds the latest two frames' worth.
fn push(shared: &Mutex<Shared>, data: &[f32], channels: usize) {
    let channels = channels.max(1);
    let loudest = (0..channels)
        .max_by(|a, b| {
            let energy = |c: usize| data.iter().skip(c).step_by(channels).map(|s| s * s).sum::<f32>();
            energy(*a).total_cmp(&energy(*b))
        })
        .unwrap_or(0);

    let mut shared = shared.lock().unwrap();
    let before = shared.samples.len();
    shared
        .samples
        .extend(data.iter().skip(loudest).step_by(channels).copied());
    let added = shared.samples.len() - before;
    shared.fresh += added;
    let excess = shared.samples.len().saturating_sub(2 * FFT_SIZE);
    shared.samples.drain(..excess);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_microphone_on_one_input_of_many_reads_at_full_level() {
        let shared = Mutex::new(Shared::default());
        // eight interleaved inputs, the microphone on the third
        let channels = 8;
        let data: Vec<f32> = (0..256 * channels)
            .map(|i| if i % channels == 2 { 0.5 } else { 0.0 })
            .collect();
        push(&shared, &data, channels);
        let shared = shared.lock().unwrap();
        assert_eq!(shared.samples.len(), 256);
        assert!(shared.samples.iter().all(|s| *s == 0.5), "averaging would give 0.0625");
        assert_eq!(shared.fresh, 256);
    }
}
