//! Bounded frame telemetry. CPU host timings are never presented as GPU timings.
use crate::platform::gpu::FrameStats;
use eframe::egui;
use std::collections::VecDeque;

#[derive(Default)]
pub struct Performance {
    open: bool,
    pub bones: bool,
    presentation: String,
    backend: String,
    adapter: String,
    previous: Option<f64>,
    samples: VecDeque<Sample>,
    #[cfg(not(target_arch = "wasm32"))]
    pending: Option<std::path::PathBuf>,
    status: String,
}
struct Sample {
    interval_ms: f64,
    cpu_ms: Option<f32>,
    stats: FrameStats,
}
impl Performance {
    pub fn new(presentation: &str, adapter: wgpu::AdapterInfo) -> Self {
        Self {
            presentation: presentation.into(),
            backend: match adapter.backend {
                wgpu::Backend::BrowserWebGpu => "WebGPU".into(),
                wgpu::Backend::Gl if cfg!(target_arch = "wasm32") => "WebGL2".into(),
                backend => format!("{backend:?}"),
            },
            adapter: adapter.name,
            ..Default::default()
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }
    fn build_mode() -> &'static str {
        if cfg!(debug_assertions) {
            "debug (unoptimized)"
        } else {
            "release"
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn export(&self, path: &str) -> std::io::Result<()> {
        std::fs::write(path, self.csv())
    }
    pub fn record(&mut self, now: f64, cpu: Option<f32>, stats: FrameStats) {
        if let Some(previous) = self.previous.replace(now) {
            if self.samples.len() == 300 {
                self.samples.pop_front();
            }
            self.samples.push_back(Sample {
                interval_ms: (now - previous) * 1000.,
                cpu_ms: cpu.map(|s| s * 1000.),
                stats,
            });
        }
    }
    fn csv(&self) -> String {
        let mut csv = String::from(
            "frame_interval_ms,host_cpu_ms,scene_commands,scene_draws,water_passes,cached_meshes,instance_bytes,build_mode,presentation,backend,light_updates,light_texels\n",
        );
        for s in &self.samples {
            csv.push_str(&format!(
                "{:.4},{},{},{},{},{},{},{},{},{},{},{}\n",
                s.interval_ms,
                s.cpu_ms.map(|v| format!("{v:.4}")).unwrap_or_default(),
                s.stats.commands,
                s.stats.draws,
                s.stats.water_passes,
                s.stats.cached_meshes,
                s.stats.instance_bytes,
                Self::build_mode(),
                self.presentation,
                self.backend,
                s.stats.light_updates,
                s.stats.light_texels,
            ));
        }
        csv
    }
    pub fn ui(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F8)) {
            self.bones = !self.bones;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F10)) {
            self.toggle();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F9)) {
                self.capture(ctx);
            }
            let pixels = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(pixels) = pixels
                && let Some(path) = self.pending.take()
            {
                let bytes: Vec<_> = pixels.pixels.iter().flat_map(|c| c.to_array()).collect();
                self.status = match image::save_buffer(
                    &path,
                    &bytes,
                    pixels.size[0] as u32,
                    pixels.size[1] as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => format!("Saved {} and companion CSV", path.display()),
                    Err(e) => format!("Capture failed: {e}"),
                };
            }
        }
        if !self.open {
            return;
        }
        let mut open = self.open;
        let width = (ctx.content_rect().width() - 24.).clamp(180., 390.);
        egui::Window::new("Frame performance (F10)").open(&mut open)
            .default_pos(egui::pos2(12., 72.))
            .default_width(width).max_width(width).show(ctx, |ui| {
                ui.checkbox(&mut self.bones,"Show bones (F8)");
                ui.label(format!("{} | {}", Self::build_mode(), self.presentation));
                ui.label(if self.adapter.is_empty() {
                    format!("GPU: {}", self.backend)
                } else {
                    format!("GPU: {} | {}", self.backend, self.adapter)
                });
                if cfg!(debug_assertions) { ui.colored_label(egui::Color32::YELLOW, "For performance measurements: cargo run --release"); }
                if let Some(last) = self.samples.back() {
                    let mut times: Vec<_> = self.samples.iter().map(|s| s.interval_ms).collect();
                    times.sort_by(f64::total_cmp);
                    let mean = times.iter().sum::<f64>() / times.len() as f64;
                    ui.label(format!("{:.1} FPS • {:.2} ms mean • {:.2} ms p95", 1000. / mean.max(0.001), mean, times[((times.len() as f64 * 0.95).ceil() as usize - 1).min(times.len()-1)]));
                    ui.label(format!("Host CPU (previous frame): {}", last.cpu_ms.map(|v| format!("{v:.2} ms")).unwrap_or_else(|| "unavailable".into())));
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 70.), egui::Sense::hover());
                    let max = times.last().copied().unwrap_or(16.67).max(16.67);
                    let points = self.samples.iter().enumerate().map(|(i,s)| egui::pos2(rect.left() + rect.width() * i as f32 / (self.samples.len()-1).max(1) as f32, rect.bottom() - rect.height() * (s.interval_ms/max) as f32)).collect();
                    ui.painter().add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, egui::Color32::LIGHT_GREEN)));
                    ui.label(format!("Scene: {} commands, {} draws", last.stats.commands, last.stats.draws));
                    ui.label(format!("{} water passes • {} cached meshes • {:.1} KiB instance upload", last.stats.water_passes, last.stats.cached_meshes, last.stats.instance_bytes as f64 / 1024.));
                    ui.label(format!("{} light texture updates • {} shadow texels", last.stats.light_updates, last.stats.light_texels));
                }
                ui.small("Last 300 frames. Frame intervals include pacing. Host CPU includes UI/render submission. Draws include light updates; instance bytes count the scene stream. Counts exclude egui and thumbnails; the mesh cache is shared. GPU duration requires a profiler capture.");
                if ui.button("Copy frame CSV").clicked() { ctx.copy_text(self.csv()); }
                #[cfg(not(target_arch = "wasm32"))]
                if ui.button("Save screenshot + CSV (F9)").clicked() { self.capture(ctx); }
                ui.label(&self.status);
                ui.small("GPU trace: scripts/capture-frame.sh (Nsight Systems)");
            });
        self.open = open;
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn capture(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let base = std::path::PathBuf::from(format!("captures/frame-{stamp}"));
        let result = std::fs::create_dir_all("captures")
            .and_then(|()| std::fs::write(base.with_extension("csv"), self.csv()));
        match result {
            Ok(()) => {
                self.pending = Some(base.with_extension("png"));
                self.status = "Capturing…".into();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            Err(e) => self.status = format!("Capture failed: {e}"),
        }
    }
}
