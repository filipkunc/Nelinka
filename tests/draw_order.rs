use glam::vec2;
use nelinka::{
    document::{Level, Material, Surface, Treat, VERSION},
    draw_order::{DrawItem, draw_order},
    editor::{Editor, Selection},
    geometry::{Polygon, exposed_top_by},
    objects::{Object, ObjectKind},
    simulation::{Game, Input},
};
fn fixture() -> Level {
    let mut level = Level::demo();
    level.surfaces = vec![Surface {
        id: 1,
        a: vec2(200., 400.),
        b: vec2(500., 400.),
        depth: 90.,
        material: Material::Grass,
        one_way: false,
    }];
    level.objects = vec![Object::new(2, ObjectKind::Sign, vec2(300., 450.))];
    level.treats = vec![Treat {
        id: 3,
        position: vec2(300., 425.),
    }];
    level
}
#[test]
fn cross_category_order_picking_undo_save_and_physics_are_consistent() {
    let level = fixture();
    let mut editor = Editor::new(level.clone());
    let p = vec2(300., 425.);
    assert_eq!(editor.pick(p, 0.), Some(Selection::Treat(3)));
    editor.selection = Some(Selection::Surface(1));
    editor.reorder_selection(true);
    let front = editor.level.clone();
    assert_eq!(draw_order(&front).last(), Some(&DrawItem::Grass(0)));
    editor.selection = None;
    assert_eq!(editor.pick(p, 0.), Some(Selection::Surface(1)));
    assert_eq!(Level::from_json(&front.to_json().unwrap()).unwrap(), front);
    assert_eq!(front.surfaces, level.surfaces);
    assert_eq!(front.objects, level.objects);
    assert_eq!(front.treats, level.treats);
    let mut before = Game::new(&level, Some(vec2(230., 400.)));
    let mut after = Game::new(&front, Some(vec2(230., 400.)));
    for _ in 0..240 {
        let input = Input {
            direction: 1.,
            ..Default::default()
        };
        before.step(input);
        after.step(input);
        assert_eq!(before.position, after.position);
    }
    editor.undo();
    assert_eq!(editor.level, level);
    editor.redo();
    assert_eq!(editor.level, front);
    editor.selection = Some(Selection::Treat(3));
    editor.reorder_selection(false);
    assert_eq!(draw_order(&editor.level).first(), Some(&DrawItem::Treat(0)));
    editor.selection = None;
    assert_eq!(editor.pick(p, 0.), Some(Selection::Surface(1)));
}
#[test]
fn duplication_deletion_erase_and_extreme_imported_layers_remain_valid() {
    let mut editor = Editor::new(fixture());
    editor.level.layers.insert(1, i32::MAX);
    editor.level.layers.insert(2, i32::MIN);
    editor.selection = Some(Selection::Treat(3));
    editor.reorder_selection(true);
    assert_eq!(draw_order(&editor.level).last(), Some(&DrawItem::Treat(0)));
    editor.duplicate_selection();
    let copy = editor.level.treats.last().unwrap().id;
    assert_eq!(editor.level.layer(copy), editor.level.layer(3));
    editor.delete_selection();
    assert!(!editor.level.layers.contains_key(&copy));
    editor.undo();
    assert!(editor.level.layers.contains_key(&copy));
    editor.selection = None;
    editor.begin();
    editor.erase_at(vec2(332., 457.), 0.);
    editor.commit().unwrap();
    assert!(!editor.level.layers.contains_key(&copy));
    editor.level.validate().unwrap();
    editor.undo();
    editor.level.validate().unwrap();
}
#[test]
fn migration_preserves_default_visual_order_and_rejects_unknown_layer_ids() {
    let level = fixture();
    let mut json = serde_json::to_value(&level).unwrap();
    json["version"] = 4.into();
    let migrated = Level::from_json(&json.to_string()).unwrap();
    assert_eq!(migrated.version, VERSION);
    assert_eq!(migrated, level);
    assert_eq!(
        draw_order(&migrated),
        vec![
            DrawItem::Surface(0),
            DrawItem::Grass(0),
            DrawItem::Object(0),
            DrawItem::Treat(0)
        ]
    );
    json["layers"] = serde_json::json!({"1": 4});
    assert!(Level::from_json(&json.to_string()).is_err());
    json["version"] = VERSION.into();
    json["layers"] = serde_json::json!({"9999": 4});
    assert!(Level::from_json(&json.to_string()).is_err());
}
#[test]
fn a_foreground_grass_edge_is_not_cut_by_a_bank_sent_behind_it() {
    let mut level = fixture();
    let mut bank = level.surfaces[0].clone();
    bank.id = 4;
    bank.a.y -= 40.;
    bank.b.y -= 40.;
    level.surfaces.push(bank);
    let polygons: Vec<_> = level.surfaces.iter().map(Polygon::from_surface).collect();
    assert!(exposed_top_by(0, &polygons, |_| true).is_empty());
    level.layers.insert(1, 1);
    assert_eq!(
        exposed_top_by(0, &polygons, |i| level.layer(level.surfaces[i].id)
            >= level.layer(1)),
        vec![(level.surfaces[0].a, level.surfaces[0].b)]
    );
}
