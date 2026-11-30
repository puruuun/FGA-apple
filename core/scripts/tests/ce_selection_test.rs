#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, AutomataResult, Location, Match, Pattern, Region, VisionPattern,
};
use scripts::enums::game_server_enum::GameServer;
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::i_image_loader::IImageLoader;
use scripts::images::Images;
use scripts::locations::locations::Locations;
use scripts::prefs::battle_config::BattleConfig;
use scripts::prefs::battle_config_file::BattleConfigFile;
use scripts::prefs::preferences::Preferences;
use scripts::support_image_kind::SupportImageKind;
use scripts::support_selection::ce_selection::CESelection;
use scripts::support_selection::support_bounds_finder::SupportBounds;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Effect {
    NP,
    Default,
    Ignore,
}

struct Fixture {
    effect: Cell<Effect>,
    grand_servant: Cell<bool>,
    grand_on_screen: Cell<bool>,
    require_both: Cell<bool>,
    np_score: Cell<f64>,
    default_score: Cell<f64>,
    ce_score: Cell<f64>,
    mlb: Cell<bool>,
    first_missing: Cell<bool>,
    finds: RefCell<Vec<(String, Option<f64>)>>,
    normal: Region,
    reward: Region,
}

struct Api(Rc<Fixture>);

fn tagged(tag: &str) -> AutomataResult<VisionPattern> {
    let mut pattern = VisionPattern::blank()?;
    pattern.set_tag(tag);
    Ok(pattern)
}

impl AutomataApi for Api {
    type Pattern = VisionPattern;

    fn get_pattern(&self, _region: Region, _tag: &str) -> AutomataResult<VisionPattern> {
        panic!("get_pattern")
    }
    fn use_same_snap_in<T, E: From<AutomataError>>(
        &self,
        block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        block()
    }
    fn use_color<T, E: From<AutomataError>>(
        &self,
        _block: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        panic!("use_color")
    }
    fn wait(&self, _duration: Duration, _apply_multiplier: bool) -> AutomataResult<()> {
        panic!("wait")
    }
    fn click(&self, _location: Location, _times: i32) -> AutomataResult<()> {
        panic!("click")
    }
    fn exists(
        &self,
        _region: Region,
        image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        Ok(match image.tag() {
            "GrandCeLabel" => self.0.grand_on_screen.get(),
            "LimitBroken" => self.0.mlb.get(),
            other => panic!("exists {other}"),
        })
    }
    fn wait_vanish(
        &self,
        _region: Region,
        _image: &VisionPattern,
        _timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        panic!("wait_vanish")
    }
    fn find_all(
        &self,
        region: Region,
        pattern: &VisionPattern,
        similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        let f = &self.0;
        let tag = pattern.tag().to_string();
        f.finds.borrow_mut().push((tag.clone(), similarity));
        if tag == "first" && f.first_missing.get() {
            return Ok(Vec::new());
        }
        let score = match tag.as_str() {
            "BondCeEffectNP" => f.np_score.get(),
            "BondCeEffectDefault" => f.default_score.get(),
            _ => f.ce_score.get(),
        };
        let matched = match tag.as_str() {
            "first" => f.normal,
            "third" => f.reward,
            _ => region,
        };
        Ok(if score >= similarity.unwrap_or(0.80) {
            vec![Match::new(matched, score)]
        } else {
            Vec::new()
        })
    }
    fn is_white(&self, _region: Region) -> AutomataResult<bool> {
        panic!("is_white")
    }
    fn is_black(&self, _region: Region) -> AutomataResult<bool> {
        panic!("is_black")
    }
    fn detect_text(&self, _region: Region, _outlined_text: bool) -> AutomataResult<String> {
        panic!("detect_text")
    }
    fn exists_map(
        &self,
        _items: &[(&VisionPattern, Region)],
        _timeout: Duration,
        _similarity: Option<f64>,
        _require_all: bool,
    ) -> AutomataResult<bool> {
        panic!("exists_map")
    }
}

struct Images_;

impl IImageLoader for Images_ {
    type Pattern = VisionPattern;

    fn get(
        &self,
        img: Images,
        _game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<VisionPattern>> {
        Ok(Rc::new(tagged(&format!("{img:?}"))?))
    }

    fn load_support_pattern(
        &self,
        kind: SupportImageKind,
        name: &str,
    ) -> AutomataResult<Vec<Rc<VisionPattern>>> {
        assert_eq!(kind, SupportImageKind::CE);
        let tag = match name {
            "Foreign God" => "first",
            "Chaldea Teatime" => "third",
            other => panic!("{other}"),
        };
        Ok(vec![Rc::new(tagged(tag)?)])
    }

    fn clear_image_cache(&self) {}

    fn clear_support_cache(&self) {}
}

struct Harness {
    f: Rc<Fixture>,
    api: Api,
    prefs: Preferences,
    images: Images_,
    locations: Locations<'static>,
    messages: fakes::Logs,
    bounds: SupportBounds,
}

fn fixture() -> Harness {
    let transforms = fakes::TestTransforms::of_width(2560);
    let locations = fakes::locations(
        &transforms,
        Box::new(fakes::CountingFinder {
            searches: Rc::new(Cell::new(0)),
        }),
    );
    let loc = &locations.support;
    let at = |r: Region| Region::new(r.x(), 358 + r.y(), r.width(), r.height()).unwrap();
    let f = Rc::new(Fixture {
        effect: Cell::new(Effect::NP),
        grand_servant: Cell::new(true),
        grand_on_screen: Cell::new(true),
        require_both: Cell::new(true),
        np_score: Cell::new(0.90),
        default_score: Cell::new(0.20),
        ce_score: Cell::new(0.90),
        mlb: Cell::new(true),
        first_missing: Cell::new(false),
        finds: RefCell::new(Vec::new()),
        normal: at(loc.grand_ce_region1),
        reward: at(loc.grand_ce_region3),
    });
    let bounds = SupportBounds {
        region: Region::new(
            loc.default_bounds.x(),
            358,
            loc.default_bounds.width(),
            loc.default_bounds.height(),
        )
        .unwrap(),
    };
    Harness {
        api: Api(Rc::clone(&f)),
        f,
        prefs: fakes::prefs(|_| {}),
        images: Images_,
        locations,
        messages: fakes::Logs::default(),
        bounds,
    }
}

impl Harness {
    fn check(&self) -> bool {
        let f = &self.f;
        let json = format!(
            r#"{{"support_pref_ce_mlb": true, "support_require_both_normal_and_reward_match": {}, "support_grand_servant": {}, "support_bond_ce_effect": "{:?}"}}"#,
            f.require_both.get(),
            f.grand_servant.get(),
            f.effect.get()
        );
        let config = BattleConfig::from_store("", &BattleConfigFile::decode(&json).unwrap());
        let fgo = FgoAutomataApi::new(
            &self.api,
            &self.prefs,
            &self.images,
            &self.locations,
            &self.messages,
        );
        CESelection::new()
            .check(
                &fgo,
                &config.support,
                &["Foreign God".to_string(), "Chaldea Teatime".to_string()],
                self.bounds,
            )
            .unwrap()
    }

    fn found(&self, tag: &str, similarity: Option<f64>) -> bool {
        self.f
            .finds
            .borrow()
            .iter()
            .any(|(t, s)| t == tag && *s == similarity)
    }

    fn found_tag(&self, tag: &str) -> bool {
        self.f.finds.borrow().iter().any(|(t, _)| t == tag)
    }
}

#[test]
fn np_and_default_match_at_the_bond_effect_similarity() {
    for (np, default) in [
        (0.844, 0.20),
        (0.987, 0.362),
        (0.60, 0.59),
        (0.59, 0.60),
        (0.55, 0.20),
        (0.20, 0.20),
    ] {
        let h = fixture();
        h.f.np_score.set(np);
        h.f.default_score.set(default);
        h.f.effect.set(Effect::NP);
        assert_eq!(np >= 0.60, h.check(), "NP={np} Default={default}");
        h.f.effect.set(Effect::Default);
        assert_eq!(default >= 0.60, h.check(), "NP={np} Default={default}");
        h.f.effect.set(Effect::Ignore);
        assert!(h.check());
    }
}

#[test]
fn a_selected_icon_is_not_compared_with_the_opposite_icon() {
    let h = fixture();
    h.f.np_score.set(0.85);
    h.f.default_score.set(0.95);
    h.f.effect.set(Effect::NP);
    assert!(h.check());
    h.f.effect.set(Effect::Default);
    assert!(h.check());
}

#[test]
fn bond_find_uses_the_bond_effect_similarity() {
    let h = fixture();
    assert!(h.check());
    assert!(h.found("BondCeEffectNP", Some(0.6)));
    h.f.effect.set(Effect::Default);
    h.check();
    assert!(h.found("BondCeEffectDefault", Some(0.6)));
}

#[test]
fn ce_similarity_and_mlb_gates_remain_unchanged() {
    let h = fixture();
    h.f.ce_score.set(0.79);
    assert!(!h.check());
    h.f.ce_score.set(0.80);
    assert!(h.check());
    h.f.mlb.set(false);
    assert!(!h.check());
    assert!(h.found("first", None));
    assert!(h.found("third", None));
}

#[test]
fn ignore_skips_bond_matching_and_non_beta_builds_skip_diagnostic_scans() {
    let h = fixture();
    h.f.effect.set(Effect::Ignore);
    assert!(h.check());
    assert!(!h.found_tag("BondCeEffectNP"));
    assert!(!h.found_tag("BondCeEffectDefault"));
    assert!(h.messages.logged.borrow().is_empty());
    h.f.effect.set(Effect::NP);
    assert!(h.check());
    assert!(h.messages.logged.borrow().is_empty());
}

#[test]
fn non_grand_support_ignores_leftover_bond_settings() {
    let h = fixture();
    h.f.grand_on_screen.set(false);
    h.f.grand_servant.set(false);
    h.f.effect.set(Effect::NP);
    h.f.require_both.set(true);
    assert!(h.check());
    h.f.effect.set(Effect::Default);
    assert!(h.check());
    h.f.ce_score.set(0.79);
    assert!(!h.check());
}

#[test]
fn non_grand_support_with_grand_servant_on_keeps_the_old_grand_only_behaviour() {
    let h = fixture();
    h.f.grand_on_screen.set(false);
    h.f.grand_servant.set(true);
    h.f.effect.set(Effect::Ignore);
    h.f.require_both.set(false);
    assert!(h.check());
    h.f.effect.set(Effect::NP);
    assert!(!h.check());
    h.f.effect.set(Effect::Ignore);
    h.f.require_both.set(true);
    assert!(!h.check());
}

#[test]
fn grand_support_with_grand_servant_off_treats_bond_effect_as_ignore_and_one_slot_as_enough() {
    let h = fixture();
    h.f.grand_servant.set(false);
    h.f.effect.set(Effect::Default);
    h.f.require_both.set(true);
    assert!(h.check());
    h.f.first_missing.set(true);
    assert!(h.check());
}

#[test]
fn grand_support_with_grand_servant_on_still_honours_the_bond_effect_and_both_slots() {
    let h = fixture();
    h.f.effect.set(Effect::Default);
    assert!(!h.check());
    h.f.effect.set(Effect::NP);
    assert!(h.check());
    h.f.first_missing.set(true);
    assert!(!h.check());
}
