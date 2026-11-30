#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::rc::Rc;

use automata::{AutomataResult, Match, Pattern, Region, VisionPattern};

use fakes::{Event, FakeApi, World};
use scripts::entrypoints::auto_battle::{ExitReason, UnsupportedSetting};
use scripts::enums::game_server_enum::{GameServer, GameServers};
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::i_image_loader::IImageLoader;
use scripts::images::Images;
use scripts::modules::unsupported_settings::SupportedConfig;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::script_error::ScriptError;
use scripts::support_image_kind::SupportImageKind;
use scripts::support_selection::preferred_support_selection::PreferredSupportSelection;
use scripts::support_selection::support_selection_provider::SupportSelectionProvider;
use scripts::support_selection::support_selection_result::SupportSelectionResult;

struct Named;

impl IImageLoader for Named {
    type Pattern = VisionPattern;

    fn get(
        &self,
        img: Images,
        _game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<VisionPattern>> {
        let mut pattern = VisionPattern::blank()?;
        pattern.set_tag(&format!("{img:?}"));
        Ok(Rc::new(pattern))
    }

    fn load_support_pattern(
        &self,
        _kind: SupportImageKind,
        name: &str,
    ) -> AutomataResult<Vec<Rc<VisionPattern>>> {
        let image = vision::GrayImage::new(125, 44, vec![0; 125 * 44]).unwrap();
        Ok(vec![Rc::new(VisionPattern::new(
            vision::CvPattern::new(image),
            &format!("{name}:0"),
        ))])
    }

    fn clear_image_cache(&self) {}

    fn clear_support_cache(&self) {}
}

const FIRST: (i32, i32, i32, i32) = (76, 408, 2356, 428);

fn region(r: (i32, i32, i32, i32)) -> Region {
    Region::new(r.0, r.1, r.2, r.3).unwrap()
}

struct Fixture {
    world: World,
    config: BattleConfig,
    images: Named,
}

fn fixture(enabled: bool, characters: &[&str], ce_names: &[&str]) -> Fixture {
    let list = |names: &[&str]| {
        names
            .iter()
            .map(|n| format!("\"{n}\""))
            .collect::<Vec<_>>()
            .join(",")
    };
    let json = format!(
        r#"{{"support_append_skill_check": {enabled}, "support_append_skill_max_1": true, "support_append_skill_max_2": true, "support_append_skill_max_3": true, "support_append_skill_max_4": true, "support_append_skill_max_5": true, "support_pref_servant_list": [{}], "support_pref_ce_list": [{}]}}"#,
        list(characters),
        list(ce_names)
    );
    let config = BattleConfig::from_store("", &BattleConfigFile::decode(&json).unwrap());
    let api = FakeApi {
        find_all: Box::new(|region, tag| {
            let (width, height, places) = match tag {
                "SupportConfirmSetupButton" => (178, 86, vec![(2100, 478), (2100, 878)]),
                "test:0" => (220, 88, vec![(region.x() + 10, region.y() + 10)]),
                "CE:0" => (250, 88, vec![(region.x() + 10, region.y() + 10)]),
                other => panic!("find_all {other}"),
            };
            places
                .into_iter()
                .map(|(x, y)| Region::new(x, y, width, height).unwrap())
                .filter(|found| region.contains(found))
                .map(|found| Match::new(found, 0.9))
                .collect()
        }),
        exists: Box::new(|_, tag, _| {
            assert!(
                matches!(
                    tag,
                    "SupportBlankCE"
                        | "GrandCeLabel"
                        | "SupportScrollBarTop"
                        | "SupportScrollBarMoved"
                        | "SupportScrollBarBottom"
                ),
                "{tag}"
            );
            false
        }),
        ..FakeApi::default()
    };
    Fixture {
        world: World::new(2560, api, fakes::prefs(|_| {})),
        config,
        images: Named,
    }
}

impl Fixture {
    fn select(&self) -> Result<SupportSelectionResult, ScriptError> {
        let supported = SupportedConfig::check(&self.config, GameServers::DEFAULT)
            .map_err(ScriptError::from)?;
        let fgo = FgoAutomataApi::new(
            &self.world.api,
            &self.world.prefs,
            &self.images,
            &self.world.locations,
            &self.world.messages,
        );
        PreferredSupportSelection::new(&fgo, supported).select()
    }

    fn taps(&self) -> usize {
        let switch = self.world.locations.support.skill_display_switch_click;
        self.world
            .api
            .clicks()
            .iter()
            .filter(|at| **at == switch)
            .count()
    }

    fn skill_reads(&self) -> usize {
        self.world
            .api
            .events
            .borrow()
            .iter()
            .filter(|e| matches!(e, Event::Exists(_, tag, _) if tag == "SkillTen"))
            .count()
    }
}

#[test]
fn disabled_append_check_preserves_legacy_selection_without_display_changes() {
    let f = fixture(false, &["test"], &[]);
    assert_eq!(f.select().unwrap(), SupportSelectionResult::Done);
    assert_eq!(f.taps(), 0);
    assert_eq!(f.skill_reads(), 0);
    assert_eq!(f.world.api.clicks(), vec![region(FIRST).center()]);
}

#[test]
fn clearing_preferred_servants_ignores_retained_append_settings_like_normal_skill_settings() {
    let f = fixture(true, &[], &["CE"]);
    assert_eq!(f.select().unwrap(), SupportSelectionResult::Done);
    assert_eq!(f.taps(), 0);
    assert_eq!(f.skill_reads(), 0);
}

#[test]
fn empty_selection_with_score_disabled_still_rejects_missing_preferences() {
    let f = fixture(false, &[], &[]);
    assert_eq!(
        f.select(),
        Err(ScriptError::BattleExit(
            ExitReason::SupportSelectionPreferredNotSet
        ))
    );
}

#[test]
fn the_preferred_provider_refuses_a_feature_it_cannot_check_when_the_mode_let_it_through() {
    let mut f = fixture(false, &["test"], &[]);
    f.config.support.selection_mode =
        scripts::enums::support_selection_mode_enum::SupportSelectionModeEnum::First;
    f.config.support.fallback_to =
        scripts::enums::support_selection_mode_enum::SupportSelectionModeEnum::Manual;
    f.config.support.score62_check = true;
    assert!(SupportedConfig::check(&f.config, GameServers::DEFAULT).is_ok());
    assert_eq!(
        f.select(),
        Err(ScriptError::BattleExit(ExitReason::UnsupportedSetting(
            UnsupportedSetting::SupportScore62
        )))
    );
    assert!(f.world.api.events.borrow().is_empty());
}
