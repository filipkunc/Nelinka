//! One voice per cue; decoding is done once, never on the simulation path.
#[cfg(not(target_arch = "wasm32"))]
mod backend {
    use rodio::Source;
    use std::{cell::RefCell, io::Cursor, sync::Arc};
    thread_local! {static STREAM:RefCell<Option<rodio::OutputStream>>=RefCell::new(rodio::OutputStreamBuilder::open_default_stream().ok());}
    pub struct Sound {
        samples: Arc<[f32]>,
        channels: u16,
        rate: u32,
        voice: RefCell<Option<rodio::Sink>>,
    }
    pub async fn load_sound_from_bytes(data: &[u8]) -> Result<Sound, String> {
        let decoder = rodio::Decoder::new(Cursor::new(data.to_vec())).map_err(|e| e.to_string())?;
        let channels = decoder.channels();
        let rate = decoder.sample_rate();
        Ok(Sound {
            samples: decoder.collect(),
            channels,
            rate,
            voice: RefCell::new(None),
        })
    }
    pub fn stop_sound(s: &Sound) {
        if let Some(v) = s.voice.borrow_mut().take() {
            v.stop();
        }
    }
    pub fn set_sound_volume(s: &Sound, volume: f32) {
        if let Some(voice) = s.voice.borrow().as_ref() {
            voice.set_volume(volume);
        }
    }
    pub fn play_sound(s: &Sound, p: super::PlaySoundParams) {
        STREAM.with(|stream| {
            if let Some(stream) = stream.borrow().as_ref() {
                let sink = rodio::Sink::connect_new(stream.mixer());
                sink.set_volume(p.volume);
                let source =
                    rodio::buffer::SamplesBuffer::new(s.channels, s.rate, s.samples.to_vec());
                if p.looped {
                    sink.append(source.repeat_infinite());
                } else {
                    sink.append(source);
                }
                *s.voice.borrow_mut() = Some(sink);
            }
        });
    }
}
#[cfg(target_arch = "wasm32")]
mod backend {
    use std::cell::RefCell;
    use wasm_bindgen::JsCast;
    #[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function unlock_audio(context) {
  const unlock = () => { if (context.state === 'suspended') context.resume().catch(() => {}); };
  window.addEventListener('pointerdown', unlock, {capture: true});
  window.addEventListener('keydown', unlock, {capture: true});
}
"#)]
    extern "C" {
        fn unlock_audio(context: &web_sys::AudioContext);
    }
    thread_local! {static CONTEXT:Option<web_sys::AudioContext>=web_sys::AudioContext::new().ok().inspect(unlock_audio);}
    pub struct Sound {
        buffer: web_sys::AudioBuffer,
        voice: RefCell<Option<(web_sys::AudioBufferSourceNode, web_sys::GainNode)>>,
    }
    pub async fn load_sound_from_bytes(data: &[u8]) -> Result<Sound, String> {
        let context = CONTEXT.with(Clone::clone).ok_or("WebAudio unavailable")?;
        let bytes = js_sys::Uint8Array::from(data);
        let promise = context
            .decode_audio_data(&bytes.buffer())
            .map_err(|e| format!("{e:?}"))?;
        let buffer = wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .map_err(|e| format!("{e:?}"))?
            .dyn_into()
            .map_err(|_| "Invalid audio buffer")?;
        Ok(Sound {
            buffer,
            voice: RefCell::new(None),
        })
    }
    pub fn stop_sound(s: &Sound) {
        if let Some((v, gain)) = s.voice.borrow_mut().take() {
            let _ = gain.disconnect();
            let _ = v
                .unchecked_ref::<web_sys::AudioScheduledSourceNode>()
                .stop();
            let _ = v.disconnect();
        }
    }
    pub fn set_sound_volume(s: &Sound, volume: f32) {
        if let Some((_, gain)) = s.voice.borrow().as_ref() {
            gain.gain().set_value(volume);
        }
    }
    pub fn play_sound(s: &Sound, p: super::PlaySoundParams) {
        CONTEXT.with(|c| {
            if let Some(c) = c {
                let _ = c.resume();
                if let (Ok(voice), Ok(gain)) = (c.create_buffer_source(), c.create_gain()) {
                    voice.set_buffer(Some(&s.buffer));
                    voice.set_loop(p.looped);
                    gain.gain().set_value(p.volume);
                    let _ = voice.connect_with_audio_node(&gain);
                    let _ = gain.connect_with_audio_node(&c.destination());
                    let _ = voice.start();
                    *s.voice.borrow_mut() = Some((voice, gain));
                }
            }
        });
    }
}
pub use backend::*;
pub struct PlaySoundParams {
    pub volume: f32,
    pub looped: bool,
}
