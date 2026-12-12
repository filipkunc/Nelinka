mod app;
mod effects;
mod object_render;
mod performance;
mod platform;
mod player;
mod pose_gpu;
mod render;
mod scenery;
mod sound;
mod storage;
mod water;
#[cfg(target_arch = "wasm32")]
mod web;
use eframe::egui;
#[derive(Default)]
struct RunOptions {
    play: bool,
    campaign: bool,
    #[cfg(not(target_arch = "wasm32"))]
    screenshot: Option<String>,
    frame_limit: Option<u64>,
    uncapped: bool,
    #[cfg(not(target_arch = "wasm32"))]
    frame_csv: Option<String>,
}
struct Application {
    editor: Option<app::App>,
    player: Option<player::Player>,
    target: platform::Texture2D,
    frames: u64,
    scale: f32,
    options: RunOptions,
    performance: performance::Performance,
}
impl Application {
    fn new(cc: &eframe::CreationContext<'_>, sounds: sound::Sounds, options: RunOptions) -> Self {
        platform::initialize(
            cc.egui_ctx.clone(),
            platform::gpu::Gpu::new(cc.wgpu_render_state.clone().expect("wgpu renderer")),
        );
        let target = platform::render_target(1440, 900).texture;
        let (editor, player) = if options.campaign {
            (None, Some(player::Player::new(sounds)))
        } else {
            (Some(app::App::new(options.play, sounds)), None)
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            eprintln!(
                "Renderer: {:?}",
                cc.wgpu_render_state.as_ref().unwrap().adapter.get_info()
            );
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
            cc.egui_ctx.request_repaint();
        }
        storage::ready();
        let presentation = if cfg!(target_arch = "wasm32") {
            "browser controlled"
        } else if options.uncapped {
            "uncapped"
        } else {
            "vsync"
        };
        let performance = performance::Performance::new(
            presentation,
            cc.wgpu_render_state.as_ref().unwrap().adapter.get_info(),
        );
        Self {
            editor,
            player,
            target,
            frames: 0,
            scale: 1.,
            options,
            performance,
        }
    }
}
impl eframe::App for Application {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // The host may report the initial hidden X11 window as invisible before
        // its first paint. Explicitly reveal it so startup cannot wait for input.
        #[cfg(not(target_arch = "wasm32"))]
        if self.frames == 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.request_repaint();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        let ctx = &context;
        self.performance.record(
            ctx.input(|i| i.time),
            frame.info().cpu_usage,
            platform::with(|s| s.gpu.as_ref().unwrap().stats),
        );
        self.performance.ui(ctx);
        platform::begin(ctx);
        self.frames += 1;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = &self.options.screenshot {
            if self.frames == 5 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let screenshot = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(pixels) = screenshot {
                let bytes: Vec<u8> = pixels.pixels.iter().flat_map(|c| c.to_array()).collect();
                image::save_buffer(
                    path,
                    &bytes,
                    pixels.size[0] as u32,
                    pixels.size[1] as u32,
                    image::ColorType::Rgba8,
                )
                .expect("save screenshot");
                platform::with(|s| s.quit = true);
            }
        }

        let size = platform::vec2(
            platform::screen_width().ceil().max(1.),
            platform::screen_height().ceil().max(1.),
        );
        let scale = ctx.pixels_per_point();
        if self.target.size != size || self.scale != scale {
            let old = self.target.clone();
            self.target = platform::scene_target(size, scale);
            self.scale = scale;
            platform::with(|s| {
                s.gpu.as_mut().unwrap().release(old);
            });
        }
        ctx.layer_painter(egui::LayerId::background()).image(
            self.target.egui_id(),
            ctx.content_rect(),
            egui::Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
        if let Some(editor) = &mut self.editor {
            editor.frame(ui, self.performance.bones);
            #[cfg(not(target_arch = "wasm32"))]
            if editor.should_quit() {
                platform::with(|s| s.quit = true);
            }
        }
        if let Some(player) = &mut self.player {
            player.frame(&mut self.performance);
        }
        platform::finish(&self.target);
        if self
            .options
            .frame_limit
            .is_some_and(|limit| self.frames >= limit)
            || (self.player.is_some() && ctx.input(|i| i.viewport().close_requested()))
        {
            platform::with(|s| s.quit = true);
        }
        if platform::with(|s| s.quit) {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(path) = self.options.frame_csv.take()
                && let Err(error) = self.performance.export(&path)
            {
                eprintln!("Frame CSV export failed: {error}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        storage::frame();
        ctx.request_repaint();
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<_> = std::env::args().collect();
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let options = RunOptions {
        play: args.iter().any(|a| a == "--play"),
        campaign: args.iter().any(|a| a == "--campaign"),
        screenshot: value("--screenshot"),
        frame_csv: value("--frame-csv"),
        uncapped: args.iter().any(|a| a == "--uncapped"),
        frame_limit: value("--frames").map(|s| {
            s.parse::<u64>()
                .expect("--frames requires a positive integer")
                .max(1)
        }),
    };
    let uncapped = options.uncapped;
    let sounds = pollster::block_on(sound::Sounds::new());
    eframe::run_native(
        "Nelinka — World Workshop",
        eframe::NativeOptions {
            renderer: eframe::Renderer::Wgpu,
            viewport: egui::ViewportBuilder::default().with_inner_size([1440., 900.]),
            wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
                present_mode: if uncapped {
                    wgpu::PresentMode::AutoNoVsync
                } else {
                    wgpu::PresentMode::AutoVsync
                },
                ..Default::default()
            },
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(Application::new(cc, sounds, options)))),
    )
}
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let sounds = sound::Sounds::new().await;
        let canvas = web_sys::window()
            .unwrap()
            .document()
            .unwrap()
            .get_element_by_id("glcanvas")
            .unwrap()
            .dyn_into()
            .unwrap();
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    Ok(Box::new(Application::new(
                        cc,
                        sounds,
                        RunOptions {
                            campaign: player::enabled(),
                            ..Default::default()
                        },
                    )))
                }),
            )
            .await
            .expect("Start wgpu application");
    });
}
