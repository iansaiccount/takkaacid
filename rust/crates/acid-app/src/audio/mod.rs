//! Opening the sound card.
//!
//! Two phases: [`open_default`] picks the device and configuration, then [`Opened::spawn`] builds the
//! stream once the caller knows the sample rate and can create its renderer at that rate. The callback
//! owns its scratch buffer (sized once at open), never allocates and never locks. The mixer hands it two mono
//! frames — left and right — and [`fold_frame`] writes each frame to the device: the two sides on a stereo
//! device, their average on a one-channel one, silence past the second.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig, SupportedStreamConfig};

pub mod mixer;
pub mod renderer;
pub mod status;
pub mod supervisor;

pub use supervisor::{Action, Supervisor};

/// Preferred sample rates, best first. 48 kHz matches most interfaces; 44.1 kHz matches most files.
pub const PREFERRED_RATES: [u32; 3] = [48_000, 44_100, 96_000];

/// Every output device the host reports, by name. Never opens a stream.
pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices()
        .map(|devices| {
            devices
                .filter_map(|device| device.description().ok().map(|d| d.name().to_string()))
                .collect()
        })
        .unwrap_or_default()
}
/// Largest block the callback is prepared for; bigger device buffers are rendered in chunks.
pub const MAX_BLOCK: usize = 8_192;

/// A stereo render closure the callback can own: one block for each side of the bus, the same length.
pub type RenderFn = Box<dyn FnMut(&mut [f32], &mut [f32]) + Send>;

/// Write one frame of `channels` samples: `L` and `R` for a stereo device, and for a **mono** one the fold-down,
/// `(L + R) / 2`.
///
/// The fold-down is `(L + R) / 2` and not `L + R`, because a centred strip has `L == R`: a default session on a one-channel
/// device then sounds exactly as it did when the bus was mono. A hard-panned strip lands 6 dB lower there than it does in
/// stereo, which is what a fold-down costs and what any console does.
///
/// Channels past the second are silent rather than copies: a surround device made to repeat the left channel from every
/// speaker would be a fault, not a feature.
pub fn fold_frame(channels: u16, left: f32, right: f32, frame: &mut [f32]) {
    if channels == 1 {
        frame[0] = (left + right) * 0.5;
    } else {
        frame[0] = left;
        frame[1] = right;
        frame[2..].fill(0.0);
    }
}
/// Pick the best rate available: 48k, then 44.1k, then 96k, then whatever exists.
pub fn pick_rate(rates: &[u32]) -> Option<u32> {
    for preferred in PREFERRED_RATES {
        if rates.contains(&preferred) {
            return Some(preferred);
        }
    }
    rates.first().copied()
}

/// Pick a usable stream config: the preferred rate where possible, stereo before mono.
pub fn pick_config(configs: &[SupportedStreamConfig]) -> Option<SupportedStreamConfig> {
    let usable: Vec<&SupportedStreamConfig> =
        configs.iter().filter(|c| c.channels() >= 1).collect();
    if usable.is_empty() {
        return None;
    }
    let rates: Vec<u32> = usable.iter().map(|c| c.sample_rate()).collect();
    if let Some(rate) = pick_rate(&rates) {
        if let Some(stereo) = usable
            .iter()
            .find(|c| c.sample_rate() == rate && c.channels() >= 2)
        {
            return Some(**stereo);
        }
        if let Some(any) = usable.iter().find(|c| c.sample_rate() == rate) {
            return Some(**any);
        }
    }
    Some(*usable[0])
}

/// One-line description used in the startup log and the panel's status strip.
pub fn describe(cfg: &SupportedStreamConfig) -> String {
    format!(
        "{} Hz, {} channel(s), {:?}",
        cfg.sample_rate(),
        cfg.channels(),
        cfg.sample_format()
    )
}

/// A device and configuration, resolved but not yet playing.
pub struct Opened {
    device: cpal::Device,
    name: String,
    config: SupportedStreamConfig,
}

impl Opened {
    pub fn sample_rate(&self) -> u32 {
        self.config.sample_rate()
    }

    pub fn sample_rate_f32(&self) -> f32 {
        self.config.sample_rate() as f32
    }

    pub fn channels(&self) -> u16 {
        self.config.channels()
    }

    pub fn device_name(&self) -> &str {
        &self.name
    }

    /// Build and start the stream, pulling a stereo block from `render` and writing it to whatever the device takes.
    ///
    /// The **fold-down lives here** and not in the mixer: the mixer never learns how many channels the device has, and the
    /// one place that knows is the one place that writes a frame.
    ///
    /// Stream errors are reported on `errors` — the app's supervisor decides what to do next.
    pub fn spawn<F>(self, mut render: F, errors: Sender<()>) -> Result<AudioHandle>
    where
        F: FnMut(&mut [f32], &mut [f32]) + Send + 'static,
    {
        let Opened {
            device,
            name,
            config: chosen,
        } = self;
        let sample_rate = chosen.sample_rate();
        let channels = chosen.channels();
        let format = chosen.sample_format();
        eprintln!("takka-acid: output '{}' — {}", name, describe(&chosen));

        let stream_config = StreamConfig {
            channels,
            sample_rate,
            buffer_size: cpal::BufferSize::Default,
        };

        let mut left = vec![0.0f32; MAX_BLOCK];
        let mut right = vec![0.0f32; MAX_BLOCK];
        let ch = channels as usize;
        let on_error = move |err: cpal::Error| {
            eprintln!("takka-acid: audio stream error: {err}");
            let _ = errors.send(());
        };

        let stream = match format {
            SampleFormat::F32 => device.build_output_stream(
                stream_config,
                move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
                    let frames = data.len() / ch;
                    let mut done = 0;
                    while done < frames {
                        let n = (frames - done).min(left.len());
                        render(&mut left[..n], &mut right[..n]);
                        let range = done * ch..(done + n) * ch;
                        for (frame, out) in data[range].chunks_mut(ch).enumerate() {
                            fold_frame(channels, left[frame], right[frame], out);
                        }
                        done += n;
                    }
                },
                on_error,
                None,
            )?,
            other => return Err(anyhow!("unsupported sample format {other:?}")),
        };
        stream.play().context("start audio stream")?;

        Ok(AudioHandle {
            _stream: stream,
            sample_rate,
            channels,
            device: name,
        })
    }
}

/// Resolve the default output device and a usable configuration.
pub fn open_default() -> Result<Opened> {
    open_device(None)
}

/// Resolve a named output device (or the default one) and a usable configuration.
pub fn open_device(preferred: Option<&str>) -> Result<Opened> {
    let host = cpal::default_host();
    let device = match preferred {
        Some(wanted) => host
            .output_devices()
            .map(|devices| {
                devices.into_iter().find(|device| {
                    device
                        .description()
                        .map(|d| d.name() == wanted)
                        .unwrap_or(false)
                })
            })
            .unwrap_or(None)
            .or_else(|| host.default_output_device()),
        None => host.default_output_device(),
    };
    let device = device.ok_or_else(|| anyhow!("no usable output device"))?;
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "unknown device".to_string());

    let default_cfg = device.default_output_config().ok();
    let chosen = match default_cfg {
        Some(cfg) if PREFERRED_RATES.contains(&cfg.sample_rate()) => cfg,
        other => {
            let cfgs: Vec<SupportedStreamConfig> = device
                .supported_output_configs()
                .map(|ranges| ranges.map(|r| r.with_max_sample_rate()).collect())
                .unwrap_or_default();
            pick_config(&cfgs)
                .or(other)
                .ok_or_else(|| anyhow!("no usable output configuration"))?
        }
    };

    Ok(Opened {
        device,
        name,
        config: chosen,
    })
}

/// Open the default device and play whatever `render` produces.
pub fn start<F>(render: F, errors: Sender<()>) -> Result<AudioHandle>
where
    F: FnMut(&mut [f32], &mut [f32]) + Send + 'static,
{
    open_default()?.spawn(render, errors)
}

/// A live output stream. Dropping it stops audio.
pub struct AudioHandle {
    _stream: cpal::Stream,
    sample_rate: u32,
    channels: u16,
    device: String,
}

// Read by the status strip in Phase 11 Task 55; until then the handle is only kept alive.
#[allow(dead_code)]
impl AudioHandle {
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn sample_rate_f32(&self) -> f32 {
        self.sample_rate as f32
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn device(&self) -> &str {
        &self.device
    }
}

/// Owns the stream, rebuilds the renderer at the device's rate, reopens after a failure, and exposes
/// a one-line status for the UI.
pub struct Rig {
    /// Called with the device's sample rate after every successful open, to build a fresh renderer.
    open: Box<dyn Fn(f32) -> RenderFn>,
    handle: Option<AudioHandle>,
    errors: Option<Receiver<()>>,
    supervisor: Supervisor,
    retry_at: Option<Instant>,
    status: String,
    /// The device the user picked, or `None` for the system default.
    wanted: Option<String>,
}

impl Rig {
    pub fn new(open: impl Fn(f32) -> RenderFn + 'static) -> Self {
        let mut rig = Self {
            open: Box::new(open),
            handle: None,
            errors: None,
            supervisor: Supervisor::new(),
            retry_at: None,
            wanted: None,
            status: "starting".to_string(),
        };
        rig.attempt();
        rig
    }

    /// Drain stream errors and reopen when the retry delay has elapsed. Never blocks the caller.
    pub fn poll(&mut self) {
        let mut failed = false;
        if let Some(rx) = &self.errors {
            while rx.try_recv().is_ok() {
                failed = true;
            }
        }

        if failed {
            self.handle = None;
            self.errors = None;
            match self.supervisor.on_error() {
                Action::GiveUp => {
                    self.status = "failed: audio device lost".to_string();
                    self.retry_at = None;
                }
                Action::Retry => {
                    self.status = format!(
                        "reconnecting (attempt {}/{})",
                        self.supervisor.attempts(),
                        supervisor::MAX_RETRIES
                    );
                    self.retry_at = Some(Instant::now() + supervisor::RETRY_DELAY);
                }
            }
        }
        if let Some(at) = self.retry_at
            && Instant::now() >= at
        {
            self.retry_at = None;
            self.attempt();
        }
    }
    /// Reopen on a named output device (`None` = the default). Called from the UI thread: the stream is
    /// dropped and rebuilt, so this never happens on the audio thread.
    pub fn request_device(&mut self, name: Option<String>) {
        self.wanted = name;
        self.reopen();
    }

    /// Reopen the stream on the device it is already on.
    ///
    /// What a change that alters how the mixer is *built* does: eco's shorter delay lines are laid out at open, and resizing a
    /// line inside the callback is the one allocation the audio path may not make. A moment of silence once, on a gesture.
    pub fn reopen(&mut self) {
        self.handle = None;
        self.errors = None;
        self.retry_at = None;
        self.supervisor.on_success();
        self.attempt();
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    /// The rate the open stream is running at, or `None` while there is no stream.
    ///
    /// The one authority for "what rate is a kit decoded at": the state's `AudioStatus` is a mirror of this, and a kit decision
    /// that read the mirror could be told `Starting` by a device that never hears the update.
    pub fn sample_rate(&self) -> Option<f32> {
        self.handle.as_ref().map(AudioHandle::sample_rate_f32)
    }

    /// The typed status every device's state mirrors: the stream's own device and rate, and the line the player reads.
    ///
    /// The mapping lives in [`status::mirror`] so it is testable without opening a device — the fields it used to fill from the
    /// display line (`device: "48 kHz - PipeWire"`) are what told the settings card to tick no row.
    pub fn audio_status(&self) -> crate::state::AudioStatus {
        let running = self
            .handle
            .as_ref()
            .map(|handle| (handle.device(), handle.sample_rate()));
        status::mirror(running, &self.status)
    }

    fn attempt(&mut self) {
        let opened = match open_device(self.wanted.as_deref()) {
            Ok(o) => o,
            Err(err) => {
                self.status = format!("failed: {err}");
                self.handle = None;
                self.errors = None;
                return;
            }
        };
        let (tx, rx) = channel();
        let render = (self.open)(opened.sample_rate_f32());
        match opened.spawn(render, tx) {
            Ok(handle) => {
                self.status = status::status_text(&crate::state::AudioStatus::Running {
                    device: handle.device().to_string(),
                    sample_rate: handle.sample_rate(),
                });
                self.supervisor.on_success();
                self.handle = Some(handle);
                self.errors = Some(rx);
            }
            Err(err) => {
                self.status = format!("failed: {err}");
                self.handle = None;
                self.errors = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_48k_then_44k1_then_the_rest() {
        let rates = [96_000u32, 44_100, 48_000];
        assert_eq!(pick_rate(&rates), Some(48_000));
        assert_eq!(pick_rate(&[96_000, 44_100]), Some(44_100));
        assert_eq!(pick_rate(&[192_000, 96_000]), Some(96_000));
        assert_eq!(pick_rate(&[]), None);
    }

    #[test]
    fn a_mono_device_hears_the_fold_down_and_never_double_the_mix() {
        // A centred strip: L == R == x. Mono must be x (not 2x), and stereo must be x on both sides.
        let mut one = [0.0f32; 1];
        fold_frame(1, 0.5, 0.5, &mut one);
        assert_eq!(one, [0.5]);
        let mut two = [0.0f32; 2];
        fold_frame(2, 0.5, 0.5, &mut two);
        assert_eq!(two, [0.5, 0.5]);
        // A hard-panned strip survives a mono device, at the 6 dB the fold-down costs.
        let mut left = [0.0f32; 1];
        fold_frame(1, 1.0, 0.0, &mut left);
        assert_eq!(left, [0.5]);
        // Channels past the second are silent, not copies.
        let mut six = [1.0f32; 6];
        fold_frame(6, 0.5, 0.25, &mut six);
        assert_eq!(six, [0.5, 0.25, 0.0, 0.0, 0.0, 0.0]);
    }
}
