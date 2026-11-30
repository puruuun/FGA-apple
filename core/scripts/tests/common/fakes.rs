#![allow(dead_code, clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use automata::{
    AutomataApi, AutomataError, AutomataResult, Location, Match, Pattern, Region, Size,
    VisionPattern,
};
use scripts::enums::game_server_enum::{GameServer, GameServers};
use scripts::enums::spam_enum::SpamEnum;
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::fgo_game_area_manager::is_wide;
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
use scripts::models::auto_skill_action::OrderChange;
use scripts::models::battle::battle_state::BattleState;
use scripts::models::command_card::{CommandCard, Face, NP};
use scripts::models::enemy_target::EnemyTarget;
use scripts::models::servant_target::ServantTarget;
use scripts::models::skill::{CommandSpell, Master, Servant};
use scripts::modules::caster::CasterOps;
use scripts::modules::servant_tracker::ServantTracker;
use scripts::prefs::per_server_config_prefs::PerServerConfigPrefs;
use scripts::prefs::pref_maker::PrefStore;
use scripts::prefs::preferences::{Preferences, PrefsCore};
use scripts::script_error::ScriptResult;

pub struct TestTransforms {
    width: i32,
}

impl TestTransforms {
    pub fn of_width(width: i32) -> Transforms {
        Arc::new(TestTransforms { width })
    }

    fn area(&self) -> Region {
        Region::new(0, 0, self.width, 1440).unwrap()
    }
}

impl IScriptAreaTransforms for TestTransforms {
    fn script_area(&self) -> Region {
        self.area()
    }
    fn is_wide(&self) -> bool {
        is_wide(Size::new(self.width, 1440).unwrap())
    }
    fn game_server(&self) -> GameServer {
        GameServers::DEFAULT
    }
    fn can_long_swipe(&self) -> bool {
        false
    }
    fn x_from_center_location(&self, location: Location) -> Location {
        location + Location::new(self.area().center().x, 0)
    }
    fn x_from_center_region(&self, region: Region) -> Region {
        region + Location::new(self.area().center().x, 0)
    }
    fn x_from_right_location(&self, location: Location) -> Location {
        location + Location::new(self.area().right(), 0)
    }
    fn x_from_right_region(&self, region: Region) -> Region {
        region + Location::new(self.area().right(), 0)
    }
    fn y_from_bottom_location(&self, location: Location) -> Location {
        location + Location::new(0, self.area().bottom())
    }
    fn y_from_bottom_region(&self, region: Region) -> Region {
        region + Location::new(0, self.area().bottom())
    }
}

pub struct CountingFinder {
    pub searches: Rc<Cell<u32>>,
}

impl BattleMenuFinder for CountingFinder {
    fn find_battle_menu(&self, _search: Region) -> Option<Match> {
        self.searches.set(self.searches.get() + 1);
        None
    }
}

pub fn locations(transforms: &Transforms, finder: Box<dyn BattleMenuFinder>) -> Locations<'static> {
    let master = MasterLocations::new(transforms.clone(), finder).unwrap();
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

pub fn prefs(edit: impl FnOnce(&mut PrefsCore)) -> Preferences {
    let mut core = PrefsCore::from_store(&PrefStore::new());
    edit(&mut core);
    Preferences::new(core, GameServers::DEFAULT, PerServerConfigPrefs::default())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Click(Location),
    Wait(Duration, bool),
    Exists(Region, String, Duration),
    WaitVanish(Region, String, Duration),
    FindAll(Region, String),
}

type ExistsAnswer = Box<dyn Fn(Region, &str, Duration) -> bool>;
type FindAnswer = Box<dyn Fn(Region, &str) -> Vec<Match>>;

pub struct FakeApi {
    pub events: RefCell<Vec<Event>>,
    pub exists: ExistsAnswer,
    pub find_all: FindAnswer,
    pub on_click: Box<dyn Fn(Location)>,
    pub on_wait: Box<dyn Fn(Duration)>,
}

impl Default for FakeApi {
    fn default() -> Self {
        FakeApi {
            events: RefCell::new(Vec::new()),
            exists: Box::new(|_, _, _| false),
            find_all: Box::new(|_, _| Vec::new()),
            on_click: Box::new(|_| {}),
            on_wait: Box::new(|_| {}),
        }
    }
}

impl FakeApi {
    pub fn clicks(&self) -> Vec<Location> {
        self.events
            .borrow()
            .iter()
            .filter_map(|e| match e {
                Event::Click(l) => Some(*l),
                _ => None,
            })
            .collect()
    }

    pub fn waits(&self) -> Vec<Duration> {
        self.events
            .borrow()
            .iter()
            .filter_map(|e| match e {
                Event::Wait(d, _) => Some(*d),
                _ => None,
            })
            .collect()
    }
}

impl AutomataApi for FakeApi {
    type Pattern = VisionPattern;

    fn get_pattern(&self, _region: Region, tag: &str) -> AutomataResult<VisionPattern> {
        let mut pattern = VisionPattern::blank()?;
        pattern.set_tag(tag);
        Ok(pattern)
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
    fn wait(&self, duration: Duration, apply_multiplier: bool) -> AutomataResult<()> {
        self.events
            .borrow_mut()
            .push(Event::Wait(duration, apply_multiplier));
        (self.on_wait)(duration);
        Ok(())
    }
    fn click(&self, location: Location, _times: i32) -> AutomataResult<()> {
        self.events.borrow_mut().push(Event::Click(location));
        (self.on_click)(location);
        Ok(())
    }
    fn exists(
        &self,
        region: Region,
        image: &VisionPattern,
        timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.events
            .borrow_mut()
            .push(Event::Exists(region, image.tag().to_string(), timeout));
        Ok((self.exists)(region, image.tag(), timeout))
    }
    fn wait_vanish(
        &self,
        region: Region,
        image: &VisionPattern,
        timeout: Duration,
        _similarity: Option<f64>,
    ) -> AutomataResult<bool> {
        self.events
            .borrow_mut()
            .push(Event::WaitVanish(region, image.tag().to_string(), timeout));
        Ok(true)
    }
    fn find_all(
        &self,
        region: Region,
        pattern: &VisionPattern,
        _similarity: Option<f64>,
    ) -> AutomataResult<Vec<Match>> {
        self.events
            .borrow_mut()
            .push(Event::FindAll(region, pattern.tag().to_string()));
        Ok((self.find_all)(region, pattern.tag()))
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

#[derive(Default)]
pub struct NamedImages {
    pub requested: RefCell<Vec<Images>>,
}

impl IImageLoader for NamedImages {
    type Pattern = VisionPattern;

    fn get(
        &self,
        img: Images,
        _game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<VisionPattern>> {
        self.requested.borrow_mut().push(img);
        let mut pattern = VisionPattern::blank()?;
        pattern.set_tag(&format!("{img:?}"));
        Ok(Rc::new(pattern))
    }

    fn clear_image_cache(&self) {}

    fn load_support_pattern(
        &self,
        _kind: scripts::support_image_kind::SupportImageKind,
        _name: &str,
    ) -> AutomataResult<Vec<Rc<VisionPattern>>> {
        Err(automata::AutomataError::Unsupported("support images"))
    }

    fn clear_support_cache(&self) {}
}

#[derive(Default)]
pub struct Logs {
    pub logged: RefCell<Vec<ScriptLog>>,
    pub notified: RefCell<Vec<ScriptNotify>>,
}

impl IScriptMessages for Logs {
    fn notify(&self, action: ScriptNotify) {
        self.notified.borrow_mut().push(action);
    }
    fn log(&self, item: ScriptLog) {
        self.logged.borrow_mut().push(item);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    CanSpam(SpamEnum),
    Animation(Duration),
    ServantSkill(Servant, Vec<ServantTarget>),
    MasterSkill(Master, Option<ServantTarget>),
    CommandSpell(CommandSpell, Option<ServantTarget>),
    OrderChange(OrderChange),
    Enemy(EnemyTarget),
    Use(CommandCard),
    Shuffle,
}

pub struct FakeCaster {
    pub calls: Rc<RefCell<Vec<Call>>>,
    pub spam: Box<dyn Fn(SpamEnum) -> bool>,
}

impl FakeCaster {
    pub fn new() -> Self {
        FakeCaster {
            calls: Rc::new(RefCell::new(Vec::new())),
            spam: Box::new(|_| false),
        }
    }

    pub fn spamming(spam: SpamEnum) -> Self {
        FakeCaster {
            spam: Box::new(move |s| s == spam),
            ..FakeCaster::new()
        }
    }

    pub fn taps(&self) -> Vec<CommandCard> {
        self.calls
            .borrow()
            .iter()
            .filter_map(|c| match c {
                Call::Use(card) => Some(*card),
                _ => None,
            })
            .collect()
    }

    pub fn count(&self, wanted: impl Fn(&Call) -> bool) -> usize {
        self.calls.borrow().iter().filter(|c| wanted(c)).count()
    }

    fn push(&self, call: Call) -> ScriptResult<()> {
        self.calls.borrow_mut().push(call);
        Ok(())
    }
}

impl<A: AutomataApi> CasterOps<A> for FakeCaster {
    fn can_spam(&self, spam: SpamEnum, _state: &BattleState<A::Pattern>) -> bool {
        self.calls.borrow_mut().push(Call::CanSpam(spam));
        (self.spam)(spam)
    }
    fn wait_for_animation_to_finish(
        &self,
        _fgo: &FgoAutomataApi<'_, A>,
        timeout: Duration,
    ) -> ScriptResult<()> {
        self.push(Call::Animation(timeout))
    }
    fn cast_servant_skill(
        &self,
        _fgo: &FgoAutomataApi<'_, A>,
        _tracker: &mut ServantTracker<A::Pattern>,
        skill: Servant,
        targets: &[ServantTarget],
    ) -> ScriptResult<()> {
        self.push(Call::ServantSkill(skill, targets.to_vec()))
    }
    fn cast_master_skill(
        &self,
        _fgo: &FgoAutomataApi<'_, A>,
        _tracker: &mut ServantTracker<A::Pattern>,
        skill: Master,
        target: Option<ServantTarget>,
    ) -> ScriptResult<()> {
        self.push(Call::MasterSkill(skill, target))
    }
    fn cast_command_spell(
        &self,
        _fgo: &FgoAutomataApi<'_, A>,
        _tracker: &mut ServantTracker<A::Pattern>,
        skill: CommandSpell,
        target: Option<ServantTarget>,
    ) -> ScriptResult<()> {
        self.push(Call::CommandSpell(skill, target))
    }
    fn order_change(
        &self,
        _fgo: &FgoAutomataApi<'_, A>,
        _tracker: &mut ServantTracker<A::Pattern>,
        action: &OrderChange,
    ) -> ScriptResult<()> {
        self.push(Call::OrderChange(action.clone()))
    }
    fn select_enemy_target(
        &self,
        _fgo: &FgoAutomataApi<'_, A>,
        enemy: EnemyTarget,
    ) -> ScriptResult<()> {
        self.push(Call::Enemy(enemy))
    }
    fn use_np(&self, _fgo: &FgoAutomataApi<'_, A>, np: NP) -> ScriptResult<()> {
        self.push(Call::Use(CommandCard::NP(np)))
    }
    fn use_face(&self, _fgo: &FgoAutomataApi<'_, A>, card: Face) -> ScriptResult<()> {
        self.push(Call::Use(CommandCard::Face(card)))
    }
}

pub struct World {
    pub api: FakeApi,
    pub prefs: Preferences,
    pub images: NamedImages,
    pub locations: Locations<'static>,
    pub messages: Logs,
    pub searches: Rc<Cell<u32>>,
}

impl World {
    pub fn new(width: i32, api: FakeApi, prefs: Preferences) -> World {
        let transforms = TestTransforms::of_width(width);
        let searches = Rc::new(Cell::new(0));
        World {
            api,
            prefs,
            images: NamedImages::default(),
            locations: locations(
                &transforms,
                Box::new(CountingFinder {
                    searches: Rc::clone(&searches),
                }),
            ),
            messages: Logs::default(),
            searches,
        }
    }

    pub fn basic() -> World {
        World::new(2560, FakeApi::default(), prefs(|_| {}))
    }

    pub fn fgo(&self) -> FgoAutomataApi<'_, FakeApi> {
        FgoAutomataApi::new(
            &self.api,
            &self.prefs,
            &self.images,
            &self.locations,
            &self.messages,
        )
    }
}

pub struct ZeroClock;

impl automata::Clock for ZeroClock {
    fn now(&self) -> Duration {
        Duration::ZERO
    }

    fn sleep(&self, _duration: Duration) -> AutomataResult<automata::Sleep> {
        Ok(automata::Sleep::Elapsed)
    }
}

pub fn state() -> BattleState<VisionPattern> {
    BattleState::new(Rc::new(ZeroClock))
}

pub fn deployed(
    pairs: &[(
        scripts::models::field_slot::FieldSlot,
        scripts::models::team_slot::TeamSlot,
    )],
) -> scripts::modules::servant_tracker::LinkedMap<
    scripts::models::field_slot::FieldSlot,
    scripts::models::team_slot::TeamSlot,
> {
    let mut map = scripts::modules::servant_tracker::LinkedMap::new();
    for (field, team) in pairs {
        map.put(*field, *team);
    }
    map
}

#[allow(clippy::too_many_arguments)]
pub fn click_cards(
    world: &World,
    execution: &scripts::modules::battle_execution::BattleExecution,
    deployed: &scripts::modules::servant_tracker::LinkedMap<
        scripts::models::field_slot::FieldSlot,
        scripts::models::team_slot::TeamSlot,
    >,
    state: &BattleState<VisionPattern>,
    caster: &FakeCaster,
    cards: &[scripts::models::parsed_card::ParsedCard],
    usage: &scripts::models::np_usage::NPUsage,
    allow_np_spam: bool,
) -> ScriptResult<()> {
    use scripts::modules::apply_brave_chains::ApplyBraveChains;
    use scripts::modules::card::{Card, CardContext};
    use scripts::modules::card_parser::CardParser;
    use scripts::modules::card_swap_icon::CardSwapIcon;
    let context = CardContext {
        deployed,
        state,
        execution,
    };
    Card::new(
        CardParser::new(CardSwapIcon::new()),
        ApplyBraveChains::new(),
    )
    .click_command_cards(&world.fgo(), &context, caster, cards, usage, allow_np_spam)
}

pub fn auto_skill(
    world: &World,
    config: &scripts::prefs::battle_config::BattleConfig,
    execution: &scripts::modules::battle_execution::BattleExecution,
    caster: &FakeCaster,
    stage: i32,
    turn: i32,
) -> ScriptResult<scripts::models::np_usage::NPUsage> {
    let fgo = world.fgo();
    let mut tracker = ServantTracker::new(&fgo, config)?;
    let calls = Rc::clone(&caster.calls);
    let mut shuffle =
        move |_tracker: &mut ServantTracker<VisionPattern>,
              _action: &scripts::models::auto_skill_action::ShuffleUntil| {
            calls.borrow_mut().push(Call::Shuffle);
            Ok(())
        };
    scripts::modules::auto_skill::AutoSkill::new().execute(
        &fgo,
        execution,
        caster,
        &mut tracker,
        &mut shuffle,
        stage,
        turn,
    )
}
