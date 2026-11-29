//! The browser microphone through getUserMedia and an AnalyserNode. Browser objects can't sit in
//! the app's shared state, so they live in thread-local storage (the web build has one thread).

use super::{analysis::FFT_SIZE, Frame, Status};
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{AnalyserNode, AudioContext, MediaStream, MediaStreamConstraints, MediaStreamTrack};

enum State {
    Starting,
    Running {
        context: AudioContext,
        analyser: AnalyserNode,
        stream: MediaStream,
    },
    Failed(String),
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State::Starting) };
    // bumped by every start and stop, so an answer that arrives after a stop is let go
    static ATTEMPT: Cell<u32> = const { Cell::new(0) };
}

pub struct Input {
    spectrum: Vec<f32>,
    samples: Vec<f32>,
}

impl Input {
    pub fn start() -> Result<Self, String> {
        let attempt = ATTEMPT.with(|a| {
            a.set(a.get() + 1);
            a.get()
        });
        STATE.with(|state| *state.borrow_mut() = State::Starting);

        spawn_local(async move {
            let result = open().await;
            let current = ATTEMPT.with(|a| a.get()) == attempt;
            match (result, current) {
                (Ok((context, analyser, stream)), true) => STATE.with(|state| {
                    *state.borrow_mut() = State::Running {
                        context,
                        analyser,
                        stream,
                    }
                }),
                // stopped while the browser was still asking
                (Ok((context, _, stream)), false) => release(&context, &stream),
                (Err(error), true) => {
                    STATE.with(|state| *state.borrow_mut() = State::Failed(error))
                }
                (Err(_), false) => {}
            }
        });

        Ok(Self {
            spectrum: vec![0.0; FFT_SIZE / 2],
            samples: vec![0.0; FFT_SIZE],
        })
    }

    pub fn status(&mut self) -> Status {
        STATE.with(|state| match &*state.borrow() {
            State::Starting => Status::Starting,
            State::Running { .. } => Status::Listening,
            State::Failed(error) => Status::Failed(error.clone()),
        })
    }

    pub fn read(&mut self) -> Option<Frame> {
        STATE.with(|state| match &*state.borrow() {
            State::Running {
                context, analyser, ..
            } => {
                analyser.get_float_frequency_data(&mut self.spectrum);
                analyser.get_float_time_domain_data(&mut self.samples);
                Some(Frame {
                    spectrum_db: self.spectrum.clone(),
                    samples: self.samples.clone(),
                    sample_rate: context.sample_rate(),
                })
            }
            _ => None,
        })
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        ATTEMPT.with(|a| a.set(a.get() + 1));
        STATE.with(|state| {
            let old = std::mem::replace(&mut *state.borrow_mut(), State::Starting);
            if let State::Running {
                context, stream, ..
            } = old
            {
                release(&context, &stream);
            }
        });
    }
}

async fn open() -> Result<(AudioContext, AnalyserNode, MediaStream), String> {
    let window = web_sys::window().ok_or("no browser window")?;
    // on plain http the browser leaves mediaDevices out altogether
    let devices = js_sys::Reflect::get(&window.navigator(), &JsValue::from_str("mediaDevices"))
        .ok()
        .filter(|devices| !devices.is_undefined())
        .and_then(|devices| devices.dyn_into::<web_sys::MediaDevices>().ok())
        .ok_or("this page can't use a microphone (it needs https)")?;

    // the raw sound, as illude asks for it
    let audio = js_sys::Object::new();
    for key in ["echoCancellation", "noiseSuppression", "autoGainControl"] {
        js_sys::Reflect::set(&audio, &JsValue::from_str(key), &JsValue::FALSE)
            .map_err(describe)?;
    }
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&audio);

    let request = devices
        .get_user_media_with_constraints(&constraints)
        .map_err(describe)?;
    let stream: MediaStream = JsFuture::from(request)
        .await
        .map_err(|error| format!("no microphone: {}", describe(error)))?
        .dyn_into()
        .map_err(describe)?;

    // from here on the microphone is on: any failure must turn it off again
    let context = match AudioContext::new() {
        Ok(context) => context,
        Err(error) => {
            stop_tracks(&stream);
            return Err(describe(error));
        }
    };
    match analyse(&context, &stream) {
        Ok(analyser) => {
            // a context made away from a click can start suspended
            let _ = context.resume();
            Ok((context, analyser, stream))
        }
        Err(error) => {
            release(&context, &stream);
            Err(describe(error))
        }
    }
}

fn analyse(context: &AudioContext, stream: &MediaStream) -> Result<AnalyserNode, JsValue> {
    let source = context.create_media_stream_source(stream)?;
    let analyser = context.create_analyser()?;
    analyser.set_fft_size(FFT_SIZE as u32);
    analyser.set_smoothing_time_constant(0.3);
    source.connect_with_audio_node(&analyser)?;
    Ok(analyser)
}

fn stop_tracks(stream: &MediaStream) {
    for track in stream.get_tracks().iter() {
        if let Ok(track) = track.dyn_into::<MediaStreamTrack>() {
            track.stop();
        }
    }
}

fn release(context: &AudioContext, stream: &MediaStream) {
    stop_tracks(stream);
    let _ = context.close();
}

fn describe(error: JsValue) -> String {
    error
        .dyn_ref::<js_sys::Error>()
        .map(|e| String::from(e.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}
