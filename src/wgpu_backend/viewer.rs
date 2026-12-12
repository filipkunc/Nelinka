use crate::wgpu_backend::{Artwork, Renderer};
use glam::{Vec2, vec2};
use nelinka::{
    document::Level,
    drawing::{
        DrawList, Texture, View,
        playback::Playback,
        sprites::Sprites,
        terrain::{self, Atlas},
    },
};
use std::{
    collections::HashSet,
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[derive(Default)]
struct Options {
    level: Option<PathBuf>,
    chapter: Option<usize>,
    capture: Option<PathBuf>,
    frames: Option<u32>,
    uncapped: bool,
    play: bool,
    replay: Option<PathBuf>,
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let mut options = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--level" => {
                options.level = Some(args.next().ok_or("--level needs a JSON path")?.into())
            }
            "--chapter" => {
                let chapter: usize = args.next().ok_or("--chapter needs 1..5")?.parse()?;
                if !(1..=nelinka::campaign::COUNT).contains(&chapter) {
                    return Err("--chapter needs 1..5".into());
                }
                options.chapter = Some(chapter - 1);
            }
            "--headless" => {
                options.capture = Some(
                    args.next()
                        .ok_or("--headless needs an output PNG path")?
                        .into(),
                )
            }
            "--frames" => {
                let frames: u32 = args
                    .next()
                    .ok_or("--frames needs a positive count")?
                    .parse()?;
                if frames == 0 {
                    return Err("--frames must be positive".into());
                }
                options.frames = Some(frames);
            }
            "--uncapped" => options.uncapped = true,
            "--play" => options.play = true,
            "--replay" => {
                options.replay = Some(args.next().ok_or("--replay needs a JSON path")?.into());
                options.play = true;
            }
            "--help" => {
                println!(
                    "Nelinka wgpu sprite/playtest preview\n\
                    --level FILE | --chapter 1..5  (default: demo)\n\
                    --headless OUTPUT.png          Render offscreen at 1280 x 720\n\
                    --frames N                     Exit after N frames (headless default: 1)\n\
                    --uncapped                     Request presentation without vsync\n\
                    --play                         Play a level without objects (the demo works)\n\
                    --replay FILE.json             Headless deterministic inputs, one per 1/60 s frame\n\
                    View: arrows/WASD pan; wheel zooms; Home resets; Tab starts play\n\
                    Play: arrows/AD move; Space/W/Up jump; Down drops; P pauses; R restarts\n\
                    Tab returns to view; Escape returns to view or closes the viewer\n\
                    Objects, water, editor UI, audio and branch ornamentation are not ported yet."
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown argument {arg}; use --help").into()),
        }
    }
    if options.level.is_some() && options.chapter.is_some() {
        return Err("Choose either --level or --chapter".into());
    }
    let level = if let Some(path) = &options.level {
        if std::fs::metadata(path)?.len() > 4_000_000 {
            return Err("Level exceeds 4 MB".into());
        }
        Level::from_json(&std::fs::read_to_string(path)?)?
    } else if let Some(chapter) = options.chapter {
        nelinka::campaign::level(chapter).ok_or("Missing campaign chapter")?
    } else {
        Level::demo()
    };
    let artwork = Artwork::load()?;
    let sizes = artwork.sizes();
    let list = terrain::compile(
        &level,
        &Atlas::embedded(),
        sizes[Texture::Terrain as usize],
        sizes[Texture::Plants as usize],
    )?;
    let sprites = Sprites::new(&level, sizes);
    let playback = if options.play {
        Some(Playback::new(&level, 720.)?)
    } else {
        None
    };
    let replay: Vec<ReplayInput> = if let Some(path) = &options.replay {
        if options.capture.is_none() {
            return Err("--replay requires --headless for deterministic stepping".into());
        }
        if std::fs::metadata(path)?.len() > 4_000_000 {
            return Err("Replay exceeds 4 MB".into());
        }
        let frames: Vec<ReplayInput> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        if frames.is_empty() || frames.iter().any(|f| !(-1..=1).contains(&f.direction)) {
            return Err("Replay needs at least one frame; direction must be -1, 0 or 1".into());
        }
        frames
    } else {
        Vec::new()
    };
    let center = level.spawn + vec2(350., -100.);
    eprintln!(
        "Sprite/playtest preview: {} (objects, water, editor UI and audio not yet ported)",
        level.name
    );
    if let Some(path) = &options.capture {
        return pollster::block_on(capture(
            &list,
            &artwork,
            &sprites,
            playback,
            &replay,
            center,
            path,
            options.frames.unwrap_or(replay.len().max(1) as u32),
        ));
    }
    let event_loop = EventLoop::new()?;
    let mut app = Viewer {
        options,
        list,
        artwork,
        level,
        sprites,
        playback,
        dynamic: DrawList::default(),
        title_state: None,
        initial_center: center,
        center,
        zoom: 1.,
        keys: HashSet::new(),
        state: None,
        previous: Instant::now(),
        started: Instant::now(),
        frame: 0,
        failure: None,
    };
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.failure {
        return Err(error.into());
    }
    Ok(())
}

fn instance() -> wgpu::Instance {
    // Vulkan is the initial native profiling target; WGPU_BACKEND can override it.
    wgpu::Instance::new(
        wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        }
        .with_env(),
    )
}

async fn adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, Box<dyn Error>> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
        })
        .await?;
    eprintln!("GPU: {:?}", adapter.get_info());
    Ok(adapter)
}

fn stats(renderer: &Renderer) {
    eprintln!(
        "{} instances, {} ordered draws; {} bytes of geometry uploaded once; 32 camera/time bytes plus changing sprite instances per frame",
        renderer.instances, renderer.draws, renderer.geometry_bytes
    );
}

struct WindowState {
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

struct Viewer {
    level: Level,
    sprites: Sprites,
    playback: Option<Playback>,
    dynamic: DrawList,
    title_state: Option<(bool, bool, bool, usize)>,
    options: Options,
    list: DrawList,
    artwork: Artwork,
    initial_center: Vec2,
    center: Vec2,
    zoom: f32,
    keys: HashSet<KeyCode>,
    state: Option<WindowState>,
    previous: Instant,
    started: Instant,
    frame: u32,
    failure: Option<String>,
}

impl Viewer {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("Nelinka — wgpu preview | arrows pan, wheel zooms, Tab plays")
                    .with_inner_size(winit::dpi::PhysicalSize::new(1280, 720)),
            )?,
        );
        let instance = instance();
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(adapter(&instance, Some(&surface)))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("No compatible surface")?;
        let caps = surface.get_capabilities(&adapter);
        config.format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(config.format);
        config.present_mode = if self.options.uncapped {
            wgpu::PresentMode::AutoNoVsync
        } else {
            wgpu::PresentMode::AutoVsync
        };
        let renderer = pollster::block_on(Renderer::new(
            &adapter,
            config.format,
            &self.list,
            &self.artwork,
        ))?;
        surface.configure(&renderer.device, &config);
        stats(&renderer);
        self.state = Some(WindowState {
            instance,
            window,
            surface,
            config,
            renderer,
        });
        self.previous = Instant::now();
        self.started = self.previous;
        Ok(())
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(state) = &mut self.state else {
            return;
        };
        let size = state.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let now = Instant::now();
        let elapsed = (now - self.previous).as_secs_f32().min(0.1);
        self.previous = now;
        let held = |a, b| u8::from(self.keys.contains(&a) || self.keys.contains(&b)) as f32;
        let direction =
            held(KeyCode::ArrowRight, KeyCode::KeyD) - held(KeyCode::ArrowLeft, KeyCode::KeyA);
        if let Some(play) = &mut self.playback {
            play.advance(
                elapsed,
                nelinka::simulation::Input {
                    direction: direction
                        * if held(KeyCode::ShiftLeft, KeyCode::ShiftRight) > 0. {
                            nelinka::animation::WALK_PACE
                        } else {
                            1.
                        },
                    jump: self.keys.contains(&KeyCode::Space)
                        || held(KeyCode::ArrowUp, KeyCode::KeyW) > 0.,
                    bark: false,
                },
                self.keys.contains(&KeyCode::ArrowDown),
                size.height as f32 / self.zoom,
            );
            self.center = play.camera.center;
        } else {
            self.center += vec2(
                direction,
                held(KeyCode::ArrowDown, KeyCode::KeyS) - held(KeyCode::ArrowUp, KeyCode::KeyW),
            ) * elapsed
                * 500.
                / self.zoom;
        }
        let title_state = self
            .playback
            .as_ref()
            .map_or((false, false, false, 0), |p| {
                (
                    true,
                    p.paused,
                    p.game.won,
                    p.game.collected.iter().filter(|v| **v).count(),
                )
            });
        if self.title_state != Some(title_state) {
            let title = if title_state.0 {
                format!(
                    "Nelinka — {} | Treats {}/{} | P pause, R restart, Tab view",
                    if title_state.2 {
                        "Home reached!"
                    } else if title_state.1 {
                        "Paused"
                    } else {
                        "Playing"
                    },
                    title_state.3,
                    self.level.treats.len()
                )
            } else {
                "Nelinka — wgpu preview | arrows pan, wheel zooms, Tab plays".into()
            };
            state.window.set_title(&title);
            self.title_state = Some(title_state);
        }
        let frame = match state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                drop(frame);
                state
                    .surface
                    .configure(&state.renderer.device, &state.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                state
                    .surface
                    .configure(&state.renderer.device, &state.config);
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Lost => {
                match state.instance.create_surface(state.window.clone()) {
                    Ok(surface) => {
                        state.surface = surface;
                        state
                            .surface
                            .configure(&state.renderer.device, &state.config);
                    }
                    Err(error) => {
                        self.failure = Some(error.to_string());
                        event_loop.exit();
                    }
                }
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                self.failure = Some("Surface validation failed".into());
                event_loop.exit();
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let game = self.playback.as_ref().map(|p| (&p.game, p.pose()));
        let frame_view = View {
            center: self.center,
            size: vec2(size.width as f32, size.height as f32),
            zoom: self.zoom,
            time: game.map_or(self.started.elapsed().as_secs_f32(), |(_, p)| p.time),
        };
        self.sprites.record(&mut self.dynamic, frame_view, game);
        if let Err(error) = state.renderer.render(&view, frame_view, &self.dynamic) {
            self.failure = Some(error.to_string());
            event_loop.exit();
            return;
        }
        state.window.pre_present_notify();
        frame.present();
        self.frame += 1;
        if self.options.frames.is_some_and(|limit| self.frame >= limit) {
            event_loop.exit();
        }
    }
}

impl ApplicationHandler for Viewer {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none()
            && let Err(error) = self.open(event_loop)
        {
            self.failure = Some(error.to_string());
            event_loop.exit();
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => {
                self.keys.clear();
                if let Some(play) = &mut self.playback {
                    play.paused = true;
                }
                self.previous = Instant::now();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        self.keys.insert(code);
                        if !event.repeat {
                            let height = self
                                .state
                                .as_ref()
                                .map_or(720., |s| s.window.inner_size().height as f32)
                                / self.zoom;
                            match code {
                                KeyCode::Escape if self.playback.is_none() => event_loop.exit(),
                                KeyCode::Escape | KeyCode::Tab if self.playback.is_some() => {
                                    self.playback = None;
                                    self.keys.clear();
                                    self.center = self.initial_center;
                                }
                                KeyCode::Tab => match Playback::new(&self.level, height) {
                                    Ok(play) => {
                                        self.playback = Some(play);
                                        self.keys.clear();
                                        self.previous = Instant::now();
                                    }
                                    Err(error) => {
                                        eprintln!("{error}");
                                        if let Some(state) = &self.state {
                                            state.window.set_title(&error);
                                        }
                                    }
                                },
                                KeyCode::KeyP => {
                                    if let Some(play) = &mut self.playback {
                                        play.paused = !play.paused;
                                        self.keys.clear();
                                        self.previous = Instant::now();
                                    }
                                }
                                KeyCode::KeyR => {
                                    if let Some(play) = &mut self.playback {
                                        play.restart(height);
                                        self.keys.clear();
                                    }
                                }
                                KeyCode::Home => {
                                    self.center = self.initial_center;
                                    self.zoom = 1.;
                                    if let Some(play) = &mut self.playback {
                                        play.reset_camera(height);
                                    }
                                }
                                _ => {}
                            }
                        }
                    } else {
                        self.keys.remove(&code);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 100.,
                };
                self.zoom = (self.zoom * (amount * 0.1).exp()).clamp(0.1, 4.);
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if let Some(state) = &mut self.state {
                    state.config.width = size.width;
                    state.config.height = size.height;
                    state
                        .surface
                        .configure(&state.renderer.device, &state.config);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            let size = state.window.inner_size();
            if size.width > 0 && size.height > 0 {
                state.window.request_redraw();
            }
        }
    }
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ReplayInput {
    direction: i8,
    jump: bool,
    fall: bool,
}

#[allow(clippy::too_many_arguments)]
async fn capture(
    list: &DrawList,
    artwork: &Artwork,
    sprites: &Sprites,
    mut playback: Option<Playback>,
    replay: &[ReplayInput],
    mut center: Vec2,
    path: &std::path::Path,
    frames: u32,
) -> Result<(), Box<dyn Error>> {
    let instance = instance();
    let adapter = adapter(&instance, None).await?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = Renderer::new(&adapter, format, list, artwork).await?;
    stats(&renderer);
    let (width, height) = (1280, 720);
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Offscreen validation frame"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut dynamic = DrawList::default();
    for frame in 0..frames {
        if let Some(play) = &mut playback {
            let idle = ReplayInput::default();
            let input = replay.get(frame as usize).unwrap_or(&idle);
            play.advance(
                1. / 60.,
                nelinka::simulation::Input {
                    direction: input.direction as f32,
                    jump: input.jump,
                    bark: false,
                },
                input.fall,
                height as f32,
            );
            center = play.camera.center;
        }
        let game = playback.as_ref().map(|p| (&p.game, p.pose()));
        let frame_view = View {
            center,
            size: vec2(width as f32, height as f32),
            zoom: 1.,
            time: game.map_or(frame as f32 / 60., |(_, p)| p.time),
        };
        sprites.record(&mut dynamic, frame_view, game);
        let submission = renderer.render(&view, frame_view, &dynamic)?;
        // Offscreen validation has no presentation to bound frames in flight.
        if frame % 3 == 2 {
            renderer.device.poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })?;
        }
    }
    let row_bytes = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("PNG readback"),
        size: u64::from(row_bytes * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Capture readback"),
        });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    let submission = renderer.queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    renderer.device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(Duration::from_secs(30)),
    })?;
    receive.recv_timeout(Duration::from_secs(30))??;
    let mapped = buffer.slice(..).get_mapped_range();
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in mapped.chunks_exact(row_bytes as usize) {
        rgba.extend_from_slice(&row[..(width * 4) as usize]);
    }
    image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)?;
    drop(mapped);
    buffer.unmap();
    if let Some(play) = &playback {
        eprintln!(
            "Playtest result: {}",
            serde_json::json!({"position":play.game.position.to_array(),"time":play.game.time,
            "won":play.game.won,"treats":play.game.collected.iter().filter(|v|**v).count(),"respawns":play.game.respawn_count})
        );
    }
    eprintln!("Rendered {frames} frames; saved {}", path.display());
    Ok(())
}
