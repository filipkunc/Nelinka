//! Export seven Blender clips, shared cutouts and offline review sheets.
use nelinka::animation::{CELL_WIDTH, POSES, Pose, paint};
use tiny_skia::*;
const WIDTH: usize = CELL_WIDTH as usize;
#[path = "walk_cycle/bound.rs"]
mod bound;
#[path = "walk_cycle/creatures.rs"]
mod creatures;
#[path = "walk_cycle/shadows.rs"]
mod shadows;
fn ink(dst: &mut Pixmap, path: &Path, width: f32) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(25, 11, 6, 255);
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    dst.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

fn blend(a: PremultipliedColorU8, b: PremultipliedColorU8, t: f32) -> PremultipliedColorU8 {
    let mix = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t) as u8;
    ColorU8::from_rgba(
        mix(a.red(), b.red()),
        mix(a.green(), b.green()),
        mix(a.blue(), b.blue()),
        255,
    )
    .premultiply()
}

fn sample_blender(folder: &str, name: &str, script: &str) -> Vec<serde_json::Value> {
    let output = std::process::Command::new("blender")
        .args([
            "--background",
            &format!("art/{folder}/{name}.blend"),
            "--python-exit-code",
            "1",
            "--python",
            &format!("tools/animation/{script}.py"),
        ])
        .output()
        .expect("Install Blender 5 to export animation");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = stdout
        .lines()
        .find_map(|s| s.strip_prefix("NELINKA_CLIP="))
        .expect("Missing armature samples");
    serde_json::from_str(json).expect("Invalid armature samples")
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--shadows-only") {
        let (ground, air) = paint::textures();
        return shadows::bake(&ground, &air);
    }
    creatures::cutouts();
    for (animal, script, count) in [
        ("Hedgehog", "creatures", 8),
        ("Duckling", "creatures", 8),
        ("Bee", "bent", 4),
        ("Frog", "bent", 6),
    ] {
        let clip = sample_blender("creatures", animal, script);
        assert_eq!(clip.len(), count);
        std::fs::write(
            format!("src/animation/{}.json", animal.to_lowercase()),
            serde_json::to_string(&clip).unwrap(),
        )
        .unwrap();
    }
    let mut frames = Vec::new();
    for (name, count) in [("Walk", 8), ("Bound", 24), ("Air", 2)] {
        let clip = sample_blender("nelinka", name, "export");
        assert_eq!(clip.len(), count);
        frames.extend(clip);
    }
    let json = serde_json::to_string(&frames).unwrap();
    let poses: [Pose; POSES] = serde_json::from_str::<Vec<Pose>>(&json)
        .unwrap()
        .try_into()
        .ok()
        .unwrap();
    let parts = bound::parts();
    let (ground, air) = paint::assemble(&parts, &poses);
    std::fs::write("src/animation/poses.json", json).unwrap();
    parts.save("assets/nelinka-parts.png").unwrap();
    ground.save("assets/nelinka-walk-v4.png").unwrap();
    shadows::bake(&ground, &air);
    image::open("assets/nelinka-actions.png")
        .unwrap()
        .crop_imm(661, 168, 553, 372)
        .thumbnail(192, 128)
        .save("assets/nelinka-menu.png")
        .unwrap();
    std::fs::create_dir_all("target").unwrap();
    air.save("target/air-review.png").unwrap();
}
