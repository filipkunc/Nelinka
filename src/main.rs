mod app;
mod effects;
mod object_render;
mod player;
mod render;
mod scenery;
mod storage;
mod water;
use macroquad::prelude::*;

fn window() -> Conf {
    Conf {
        window_title: "Nelinka — World Workshop".into(),
        window_width: 1440,
        window_height: 900,
        high_dpi: true,
        sample_count: 4,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let args: Vec<String> = std::env::args().collect();
    #[cfg(target_arch = "wasm32")]
    let args: Vec<String> = vec![];
    if player::enabled() || args.iter().any(|a| a == "--campaign") {
        let mut player = player::Player::new();
        storage::ready();
        loop {
            player.frame();
            storage::frame();
            next_frame().await;
        }
    }
    let mut app = app::App::new(args.iter().any(|a| a == "--play"));
    storage::ready();
    let screenshot = args
        .iter()
        .position(|s| s == "--screenshot")
        .and_then(|i| args.get(i + 1));
    let mut frame = 0;
    loop {
        app.frame();
        storage::frame();
        if frame == 5
            && let Some(_path) = screenshot
        {
            eprintln!("viewport {} x {}", screen_width(), screen_height());
            #[cfg(not(target_arch = "wasm32"))]
            get_screen_data().export_png(_path);
            return;
        }
        frame += 1;
        next_frame().await;
    }
}
