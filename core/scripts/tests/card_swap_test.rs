#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, AutomataResult, Location, Match, Region, VisionPattern,
};
use scripts::enums::card_affinity_enum::CardAffinityEnum;
use scripts::enums::card_priority_style::CardPriorityStyle;
use scripts::enums::card_type_enum::CardTypeEnum;
use scripts::enums::game_server_enum::{GameServer, Jp};
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::i_image_loader::IImageLoader;
use scripts::i_script_messages::{IScriptMessages, ScriptLog, ScriptNotify};
use scripts::images::Images;
use scripts::locations::attack_screen_locations::AttackScreenLocations;
use scripts::locations::battle_screen_locations::BattleScreenLocations;
use scripts::locations::bond_locations::BondLocations;
use scripts::locations::fp_locations::FPLocations;
use scripts::locations::locations::Locations;
use scripts::locations::lottery_locations::LotteryLocations;
use scripts::locations::master_locations::{BattleMenuFinder, MasterLocations};
use scripts::locations::quest_item_locations::QuestItemLocations;
use scripts::locations::script_area_transforms::{IScriptAreaTransforms, Transforms};
use scripts::locations::servant_level_locations::ServantLevelLocations;
use scripts::locations::support_screen_locations::SupportScreenLocations;
use scripts::models::card_priority::CardPriority;
use scripts::models::card_priority_per_wave::CardPriorityPerWave;
use scripts::models::card_score::CardScore;
use scripts::models::command_card::Face;
use scripts::models::field_slot::FieldSlot;
use scripts::models::parsed_card::ParsedCard;
use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
use scripts::models::team_slot::TeamSlot;
use scripts::modules::card_parser::swap_type;
use scripts::modules::card_swap_icon::{self, CardSwapIcon};
use scripts::modules::face_card_priority::FaceCardPriority;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::pref_maker::PrefStore;
use scripts::prefs::preferences::{Preferences, PrefsCore};

#[test]
fn swap_type_converts_buster_and_quick_only_when_enabled_not_stunned_and_icon_present() {
    let calls = Cell::new(0);
    let detector = |found: bool| {
        let calls = &calls;
        move || -> Result<bool, ()> {
            calls.set(calls.get() + 1);
            Ok(found)
        }
    };
    let convert =
        |t, stunned, enabled, found| swap_type(t, stunned, enabled, detector(found)).unwrap();

    assert_eq!(
        convert(CardTypeEnum::Buster, false, true, true),
        CardTypeEnum::Arts
    );
    assert_eq!(
        convert(CardTypeEnum::Quick, false, true, true),
        CardTypeEnum::Arts
    );
    assert_eq!(
        convert(CardTypeEnum::Buster, false, true, false),
        CardTypeEnum::Buster
    );
    assert_eq!(
        convert(CardTypeEnum::Quick, false, true, false),
        CardTypeEnum::Quick
    );
    assert_eq!(calls.get(), 4);

    assert_eq!(
        convert(CardTypeEnum::Arts, false, true, true),
        CardTypeEnum::Arts
    );
    assert_eq!(
        convert(CardTypeEnum::Unknown, false, true, true),
        CardTypeEnum::Unknown
    );
    assert_eq!(
        convert(CardTypeEnum::Buster, true, true, true),
        CardTypeEnum::Buster
    );
    assert_eq!(
        convert(CardTypeEnum::Buster, false, false, true),
        CardTypeEnum::Buster
    );
    assert_eq!(
        convert(CardTypeEnum::Quick, false, false, true),
        CardTypeEnum::Quick
    );
    assert_eq!(calls.get(), 4);
}

#[test]
fn converted_card_is_ranked_in_the_arts_group_by_existing_priority() {
    let swapped_weak_arts = ParsedCard {
        affinity: CardAffinityEnum::Weak,
        swapped_from: Some(CardTypeEnum::Buster),
        ..ParsedCard::new(Face::A, TeamSlot::A, Some(FieldSlot::A), CardTypeEnum::Arts)
    };
    let weak_buster = ParsedCard {
        affinity: CardAffinityEnum::Weak,
        ..ParsedCard::new(
            Face::B,
            TeamSlot::B,
            Some(FieldSlot::B),
            CardTypeEnum::Buster,
        )
    };
    let score = CardScore::new;
    let priority_order = CardPriorityPerWave::from(vec![CardPriority::from(vec![
        score(CardTypeEnum::Arts, CardAffinityEnum::Weak),
        score(CardTypeEnum::Buster, CardAffinityEnum::Weak),
        score(CardTypeEnum::Arts, CardAffinityEnum::Normal),
        score(CardTypeEnum::Buster, CardAffinityEnum::Normal),
        score(CardTypeEnum::Quick, CardAffinityEnum::Weak),
        score(CardTypeEnum::Quick, CardAffinityEnum::Normal),
        score(CardTypeEnum::Arts, CardAffinityEnum::Resist),
        score(CardTypeEnum::Buster, CardAffinityEnum::Resist),
        score(CardTypeEnum::Quick, CardAffinityEnum::Resist),
    ])]);
    let priority = FaceCardPriority::single(
        priority_order,
        None,
        CardPriorityStyle::Affinity,
        ServantCardPriorityPerWave::default(),
    );

    let sorted: Vec<Face> = priority
        .sort(&[weak_buster, swapped_weak_arts], 0)
        .unwrap()
        .iter()
        .map(|card| card.card)
        .collect();

    assert_eq!(sorted, vec![Face::A, Face::B]);
}

struct TestTransforms;

impl TestTransforms {
    fn area() -> Region {
        Region::new(0, 0, 2560, 1440).unwrap()
    }
}

impl IScriptAreaTransforms for TestTransforms {
    fn script_area(&self) -> Region {
        Self::area()
    }
    fn is_wide(&self) -> bool {
        false
    }
    fn game_server(&self) -> GameServer {
        GameServer::Jp(Jp::Original)
    }
    fn can_long_swipe(&self) -> bool {
        false
    }
    fn x_from_center_location(&self, location: Location) -> Location {
        location + Location::new(Self::area().center().x, 0)
    }
    fn x_from_center_region(&self, region: Region) -> Region {
        region + Location::new(Self::area().center().x, 0)
    }
    fn x_from_right_location(&self, location: Location) -> Location {
        location + Location::new(Self::area().right(), 0)
    }
    fn x_from_right_region(&self, region: Region) -> Region {
        region + Location::new(Self::area().right(), 0)
    }
    fn y_from_bottom_location(&self, location: Location) -> Location {
        location + Location::new(0, Self::area().bottom())
    }
    fn y_from_bottom_region(&self, region: Region) -> Region {
        region + Location::new(0, Self::area().bottom())
    }
}

struct Never;

impl BattleMenuFinder for Never {
    fn find_battle_menu(&self, _search: Region) -> Option<Match> {
        None
    }
}

struct ScriptedApi {
    answers: Vec<((Region, f64), Vec<Match>)>,
    calls: RefCell<Vec<(Region, Option<f64>)>>,
}

impl AutomataApi for ScriptedApi {
    type Pattern = VisionPattern;

    fn get_pattern(&self, _region: Region, _tag: &str) -> AutomataResult<VisionPattern> {
        Err(AutomataError::Unsupported("getPattern"))
    }
    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        block()
    }
    fn use_color<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        block()
    }
    fn wait(&self, _duration: Duration, _apply_multiplier: bool) -> AutomataResult<()> {
        Ok(())
    }
    fn click(&self, _location: Location, _times: i32) -> AutomataResult<()> {
        Ok(())
    }
    fn exists(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Ok(false)
    }
    fn wait_vanish(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Ok(false)
    }
    fn find_all(
        &self,
        region: Region,
        _pattern: &VisionPattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        self.calls.borrow_mut().push((region, similarity));
        Ok(self
            .answers
            .iter()
            .find(|((r, s), _)| *r == region && Some(*s) == similarity)
            .map(|(_, matches)| matches.clone())
            .unwrap_or_default())
    }
    fn is_white(&self, _region: Region) -> AutomataResult<bool> {
        Ok(false)
    }
    fn is_black(&self, _region: Region) -> AutomataResult<bool> {
        Ok(false)
    }
    fn detect_text(&self, _region: Region, _outlined_text: bool) -> AutomataResult<String> {
        Ok(String::new())
    }
    fn exists_map(
        &self,
        _items: &[(&VisionPattern, Region)],
        _timeout: Duration,
        _similarity: Option<f64>,
        _require_all: bool,
    ) -> AutomataResult<bool> {
        Ok(false)
    }
}

struct OnlyCardSwap(Rc<VisionPattern>);

impl IImageLoader for OnlyCardSwap {
    type Pattern = VisionPattern;

    fn get(
        &self,
        img: Images,
        _game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<VisionPattern>> {
        assert_eq!(img, Images::CardSwap);
        Ok(Rc::clone(&self.0))
    }

    fn clear_image_cache(&self) {}
}

struct Silent;

impl IScriptMessages for Silent {
    fn notify(&self, _action: ScriptNotify) {}
    fn log(&self, _item: ScriptLog) {}
}

fn locations(transforms: &Transforms) -> Locations<'static> {
    let master = MasterLocations::new(transforms.clone(), Box::new(Never)).unwrap();
    Locations::new(
        transforms.clone(),
        FPLocations::new(transforms.clone()).unwrap(),
        LotteryLocations::new(transforms.clone()).unwrap(),
        SupportScreenLocations::new(transforms.clone()).unwrap(),
        AttackScreenLocations::new(transforms.clone()),
        BattleScreenLocations::new(transforms.clone(), master).unwrap(),
        ServantLevelLocations::new(transforms.clone()).unwrap(),
        QuestItemLocations::new(transforms.clone()).unwrap(),
        BondLocations::new(transforms.clone()).unwrap(),
    )
    .unwrap()
}

#[test]
fn card_swap_icon_uses_explicit_0_70_similarity_for_is_present_and_0_01_for_score() {
    let transforms: Transforms = Arc::new(TestTransforms);
    let attack = AttackScreenLocations::new(transforms.clone());
    let region_a = attack.swap_icon_region(Face::A).unwrap();
    let region_b = attack.swap_icon_region(Face::B).unwrap();
    let api = ScriptedApi {
        answers: vec![
            (
                (region_a, card_swap_icon::SIMILARITY),
                vec![Match::new(region_a, 0.92)],
            ),
            ((region_b, card_swap_icon::SIMILARITY), vec![]),
            (
                (region_a, 0.01),
                vec![Match::new(region_a, 0.92), Match::new(region_a, 0.45)],
            ),
            ((region_b, 0.01), vec![]),
        ],
        calls: RefCell::new(Vec::new()),
    };
    let images = OnlyCardSwap(Rc::new(VisionPattern::blank().unwrap()));
    let prefs = Preferences::new(
        PrefsCore::from_store(&PrefStore::new()),
        GameServer::Jp(Jp::Original),
        PerServerConfigPrefs::default(),
    );
    let locations = locations(&transforms);
    let fgo = FgoAutomataApi::new(&api, &prefs, &images, &locations, &Silent);

    let detector = CardSwapIcon::new();
    assert_eq!(card_swap_icon::SIMILARITY, 0.70);
    assert!(detector.is_present(&fgo, Face::A).unwrap());
    assert!(!detector.is_present(&fgo, Face::B).unwrap());
    assert_eq!(detector.score(&fgo, Face::A).unwrap(), 0.92);
    assert_eq!(detector.score(&fgo, Face::B).unwrap(), 0.0);
}
