use glam::{Vec2, vec2};
use nelinka::{
    document::{Level, Material},
    editor::{Editor, Tool, make_surface},
    simulation::{Game, Input},
};

#[test]
fn branch_drag_sets_top_endpoints_independent_of_thickness() {
    let tool = Tool::Shape(Material::Wood);
    for (a, b) in [
        (vec2(40., 245.), vec2(220., 220.)),
        (vec2(40., 220.), vec2(220., 245.)),
    ] {
        let branch = make_surface(tool, 7, a, b).unwrap();
        assert_eq!(branch, make_surface(tool, 7, b, a).unwrap());
        assert_eq!((branch.a, branch.b, branch.depth), (a, b, 24.));
        assert!(branch.one_way);
    }
    let steep = make_surface(tool, 7, Vec2::ZERO, vec2(40., -400.)).unwrap();
    let mut level = Level::demo();
    level.surfaces = vec![steep];
    level.treats.clear();
    level.objects.clear();
    level.validate().unwrap();
}

#[test]
fn branch_connections_prefer_endpoints_then_edges_and_can_disable_snap() {
    let mut level = Level::demo();
    level.surfaces = vec![
        make_surface(
            Tool::Shape(Material::Wood),
            1000,
            vec2(43., 245.),
            vec2(223., 221.),
        )
        .unwrap(),
    ];
    let mut editor = Editor::new(level);
    assert_eq!(editor.branch_anchor(vec2(46., 243.), 8.), vec2(43., 245.));
    let middle = vec2(133., 233.);
    let normal = vec2(24., 180.).normalize();
    assert!(
        editor
            .branch_anchor(middle + normal * 4., 8.)
            .distance(middle)
            < 0.001
    );
    assert_eq!(editor.branch_anchor(vec2(501., 401.), 8.), vec2(496., 400.));
    editor.snap = false;
    assert_eq!(editor.branch_anchor(vec2(46., 243.), 8.), vec2(46., 243.));
}

#[test]
fn drawn_branch_is_jumpable_and_creation_undo_is_isolated_from_play() {
    let mut level = Level::demo();
    level.surfaces = vec![
        make_surface(
            Tool::Shape(Material::Grass),
            1000,
            vec2(-200., 320.),
            vec2(600., 500.),
        )
        .unwrap(),
    ];
    level.treats.clear();
    level.objects.clear();
    level.spawn = vec2(100., 320.);
    level.exit = vec2(500., 320.);
    let original = level.clone();
    let mut editor = Editor::new(level);
    editor.begin();
    editor.level.surfaces.push(
        make_surface(
            Tool::Shape(Material::Wood),
            1001,
            vec2(40., 245.),
            vec2(220., 220.),
        )
        .unwrap(),
    );
    editor.commit().unwrap();
    let authored = editor.level.clone();
    let mut game = Game::new(&editor.level, None);
    for _ in 0..10 {
        game.step(Input::default());
    }
    let mut top = game.feet().y;
    for _ in 0..120 {
        game.step(Input {
            jump: true,
            ..Input::default()
        });
        top = top.min(game.feet().y);
    }
    assert!(top < 220., "must jump up through the branch");
    assert!(game.grounded);
    assert!((game.feet().y - (245. - 60. / 180. * 25.)).abs() < 0.1);
    assert_eq!(editor.level, authored);
    editor.undo();
    assert_eq!(editor.level, original);
    assert_eq!(game.level, authored);
}

#[test]
fn upright_trunks_support_connections_on_both_sides_and_keep_free_drawing() {
    let mut level = Level::demo();
    let trunk = make_surface(Tool::Trunk, 1000, vec2(203., 448.), vec2(203., 448.)).unwrap();
    assert_eq!(trunk.a, vec2(171., 128.));
    assert_eq!(trunk.b, vec2(235., 128.));
    assert_eq!(trunk.depth, 320.);
    assert!(trunk.one_way);
    level.surfaces = vec![trunk];
    level.validate().unwrap();
    let mut editor = Editor::new(level);
    assert_eq!(editor.branch_anchor(vec2(168., 303.), 8.), vec2(171., 303.));
    assert_eq!(editor.branch_anchor(vec2(239., 207.), 8.), vec2(235., 207.));
    assert_eq!(editor.branch_anchor(vec2(170., 446.), 8.), vec2(171., 448.));
    editor.snap = false;
    assert_eq!(editor.branch_anchor(vec2(168., 303.), 8.), vec2(168., 303.));
    let a = vec2(320., 64.);
    let b = vec2(400., 448.);
    let drawn = make_surface(Tool::Trunk, 1000, a, b).unwrap();
    assert_eq!(drawn, make_surface(Tool::Trunk, 1000, b, a).unwrap());
    assert_eq!((drawn.a, drawn.b, drawn.depth), (a, vec2(400., 64.), 384.));
}

#[test]
fn tree_placement_roundtrips_and_undoes_as_one_snapshot_with_unique_ids() {
    use nelinka::editor::{Selection, place_default};
    let mut editor = Editor::new(Level::demo());
    let before = editor.level.clone();
    editor.begin();
    editor.selection = place_default(&mut editor.level, Tool::Tree, vec2(400., 448.));
    editor.commit().unwrap();
    let first = editor.level.clone();
    assert_eq!(first.surfaces.len(), before.surfaces.len() + 5);
    assert_eq!(first.surfaces[..before.surfaces.len()], before.surfaces);
    assert!(matches!(editor.selection, Some(Selection::Surface(_))));
    assert_eq!(Level::from_json(&first.to_json().unwrap()).unwrap(), first);
    let mut game = Game::new(&first, None);
    editor.begin();
    place_default(&mut editor.level, Tool::Tree, vec2(900., 448.));
    editor.commit().unwrap(); // validation also checks IDs across every object type
    editor.undo();
    assert_eq!(editor.level, first);
    editor.undo();
    assert_eq!(editor.level, before);
    for _ in 0..120 {
        game.step(Input::default());
    }
    assert_eq!(game.level, first);
    editor.redo();
    assert_eq!(editor.level, first);
}
