use nelinka::{
    campaign::Progress,
    custom_campaign::{CustomCampaign, SessionProgress},
    document::Level,
    simulation::Game,
};
fn bundle() -> serde_json::Value {
    serde_json::json!({"format":"nelinka-campaign", "version":1, "name":"My adventure", "levels":[Level::demo(), Level::demo()]})
}
#[test]
fn campaign_validates_every_chapter_and_preserves_ids() {
    for malformed in ["null", "[]", "42", "\"text\""] {
        assert!(CustomCampaign::from_json(malformed).is_err());
    }
    let value = bundle();
    let campaign = CustomCampaign::from_json(&value.to_string()).unwrap();
    assert_eq!(campaign.levels[0], Level::demo());
    assert_eq!(
        CustomCampaign::from_json(&serde_json::to_string(&campaign).unwrap())
            .unwrap()
            .levels,
        campaign.levels
    );
    let mut invalid = value.clone();
    invalid["levels"][1]["version"] = 999.into();
    assert!(CustomCampaign::from_json(&invalid.to_string()).is_err());
    let mut invalid = value.clone();
    invalid["version"] = 2.into();
    assert!(CustomCampaign::from_json(&invalid.to_string()).is_err());
    let mut invalid = value.clone();
    invalid["levels"] = serde_json::json!([]);
    assert!(CustomCampaign::from_json(&invalid.to_string()).is_err());
    let mut invalid = value;
    invalid["name"] = " ".into();
    assert!(CustomCampaign::from_json(&invalid.to_string()).is_err());
}
#[test]
fn progress_is_sized_and_validated_against_custom_documents() {
    let levels = vec![Level::demo(); 7];
    let mut p = SessionProgress::new(7);
    let game = Game::new(&levels[6], None);
    p.update(6, &game);
    assert!(p.validate(&levels));
    assert_eq!(p.current, 6);
    p.runs[6].checkpoint = Some(u32::MAX);
    assert!(!p.validate(&levels));
    p.runs.pop();
    assert!(!p.validate(&levels));
    let built = Progress::default();
    assert_eq!(SessionProgress::from(built.clone()).builtin(), built);
}
