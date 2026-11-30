use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use automata::{Location, Match, RealScale, Region, Size};
use scripts::enums::game_server_enum::{GameServer, GameServers};
use scripts::fgo_game_area_manager::FgoGameAreaManager;
use scripts::locations::attack_screen_locations::AttackScreenLocations;
use scripts::locations::battle_screen_locations::BattleScreenLocations;
use scripts::locations::bond_locations::BondLocations;
use scripts::locations::ce_enhance_locations::CEEnhanceLocations;
use scripts::locations::fp_locations::FPLocations;
use scripts::locations::fp_sell_locations::FpSellLocations;
use scripts::locations::location_error::{LocationError, LocationResult};
use scripts::locations::locations::Locations;
use scripts::locations::lottery_locations::LotteryLocations;
use scripts::locations::master_locations::{BattleMenuFinder, MasterLocations};
use scripts::locations::quest_item_locations::QuestItemLocations;
use scripts::locations::quest_panel_locations::QuestPanelLocations;
use scripts::locations::script_area_transforms::{
    IScriptAreaTransforms, ScriptAreaTransforms, Transforms,
};
use scripts::locations::servant_level_locations::ServantLevelLocations;
use scripts::locations::skill_level_locations::SkillLevelLocations;
use scripts::locations::support_np_layout::SupportNpLayout;
use scripts::locations::support_score_layout::SupportScoreLayout;
use scripts::locations::support_screen_locations::SupportScreenLocations;
use scripts::locations::support_skill_layout::SupportSkillLayout;
use scripts::locations::weekly_route_locations::WeeklyRouteLocations;
use scripts::models::skill::Master;
use scripts::modules::skill_level_flow::SkillLevelMode;
use scripts::script_log::ScriptLog;
use serde_json::{Value as Json, json};

fn gaps_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/golden/gaps")
}

fn load(relative: &str) -> Result<Json, String> {
    let path = gaps_dir().join(relative);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn field<'a>(value: &'a Json, name: &str) -> Result<&'a Json, String> {
    value
        .get(name)
        .ok_or_else(|| format!("missing {name} in {value}"))
}

fn int_of(value: &Json) -> Result<i32, String> {
    value
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| format!("not an int: {value}"))
}

fn text_of(value: &Json) -> Result<&str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("not a string: {value}"))
}

fn bool_of(value: &Json) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| format!("not a bool: {value}"))
}

fn array_of(value: &Json) -> Result<&Vec<Json>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("not an array: {value}"))
}

fn region_of(value: &Json) -> Result<Region, String> {
    Region::new(
        int_of(field(value, "x")?)?,
        int_of(field(value, "y")?)?,
        int_of(field(value, "width")?)?,
        int_of(field(value, "height")?)?,
    )
    .map_err(|e| format!("{value}: {e}"))
}

fn location_json(location: Location) -> Json {
    json!({"x": location.x, "y": location.y})
}

fn region_json(region: Region) -> Json {
    json!({
        "x": region.x(),
        "y": region.y(),
        "width": region.width(),
        "height": region.height(),
    })
}

fn server_of(name: &str) -> Result<GameServer, String> {
    GameServers::deserialize(&name.replace('_', " "))
        .ok_or_else(|| format!("unknown server {name}"))
}

fn screen_of(name: &str) -> Result<(i32, i32), String> {
    let (width, height) = name
        .rsplit('_')
        .next()
        .and_then(|size| size.split_once('x'))
        .ok_or_else(|| format!("no screen size in {name}"))?;
    Ok((
        width.parse().map_err(|_| format!("bad width in {name}"))?,
        height
            .parse()
            .map_err(|_| format!("bad height in {name}"))?,
    ))
}

fn transforms(
    server: GameServer,
    width: i32,
    height: i32,
    can_long_swipe: bool,
) -> Result<Transforms, String> {
    let size = Size::new(width, height).map_err(|e| e.to_string())?;
    let manager = FgoGameAreaManager::new(size, Location::default).map_err(|e| e.to_string())?;
    let scale = RealScale::new(&manager);
    let built = ScriptAreaTransforms::new(&scale, &manager, server, can_long_swipe)
        .map_err(|e| e.to_string())?;
    Ok(Arc::new(built))
}

fn lift<T>(result: LocationResult<T>) -> Result<T, String> {
    result.map_err(|e| e.to_string())
}

struct Never;

impl BattleMenuFinder for Never {
    fn find_battle_menu(&self, _search: Region) -> Option<Match> {
        None
    }
}

struct Env {
    locations: Locations<'static>,
    ce_enhance: CEEnhanceLocations,
    fp_sell: FpSellLocations,
    quest_panel: QuestPanelLocations,
    skill_level: SkillLevelLocations,
    weekly: WeeklyRouteLocations,
}

fn env(transforms: &Transforms) -> Result<Env, String> {
    let master = lift(MasterLocations::new(transforms.clone(), Box::new(Never)))?;
    let locations = lift(Locations::new(
        transforms.clone(),
        lift(FPLocations::new(transforms.clone()))?,
        lift(LotteryLocations::new(transforms.clone()))?,
        lift(SupportScreenLocations::new(transforms.clone()))?,
        AttackScreenLocations::new(transforms.clone()),
        lift(BattleScreenLocations::new(transforms.clone(), master))?,
        lift(ServantLevelLocations::new(transforms.clone()))?,
        lift(QuestItemLocations::new(transforms.clone()))?,
        lift(BondLocations::new(transforms.clone()))?,
    ))?;
    Ok(Env {
        locations,
        ce_enhance: lift(CEEnhanceLocations::new(transforms.clone()))?,
        fp_sell: lift(FpSellLocations::new(transforms.clone()))?,
        quest_panel: lift(QuestPanelLocations::new(transforms.clone()))?,
        skill_level: lift(SkillLevelLocations::new(transforms.clone()))?,
        weekly: lift(WeeklyRouteLocations::new(transforms.clone()))?,
    })
}

fn assert_clean(what: &str, checked: usize, failures: &[String]) {
    assert!(checked > 0, "{what}: nothing was checked");
    assert!(
        failures.is_empty(),
        "{what}: {} mismatches in {checked} checks, first 20:\n{}",
        failures.len(),
        failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn every_location_holder_forwards_game_server_and_long_swipe() {
    let doc = load("delegation.json").expect("delegation.json");
    let configs = array_of(field(&doc, "configs").expect("configs")).expect("configs array");
    let mut failures = Vec::new();
    let mut checked = 0usize;
    let mut holder_names = std::collections::BTreeSet::new();
    let mut long_values = std::collections::BTreeSet::new();
    let mut servers = std::collections::BTreeSet::new();

    for config in configs {
        let outcome = (|| -> Result<(), String> {
            let server_name = text_of(field(config, "server")?)?;
            let server = GameServers::deserialize(server_name)
                .ok_or_else(|| format!("unknown server {server_name}"))?;
            let screen = field(config, "screen")?;
            let width = int_of(field(screen, "width")?)?;
            let height = int_of(field(screen, "height")?)?;
            let long = bool_of(field(config, "canLongSwipe")?)?;
            let label = format!("{server_name} {width}x{height} long={long}");
            long_values.insert(long);
            servers.insert(server_name.to_owned());

            let built = env(&transforms(server, width, height, long)?)?;
            let e = &built;
            let l = &e.locations;
            let holders: Vec<(&str, &dyn IScriptAreaTransforms)> = vec![
                ("Locations", l),
                ("FPLocations", &l.fp),
                ("LotteryLocations", &l.lottery),
                ("SupportScreenLocations", &l.support),
                ("AttackScreenLocations", &l.attack),
                ("BattleScreenLocations", &l.battle),
                ("MasterLocations", &l.battle.master),
                ("ServantLevelLocations", &l.servant),
                ("QuestItemLocations", &l.quest_items),
                ("BondLocations", &l.bond),
                ("CEEnhanceLocations", &e.ce_enhance),
                ("FpSellLocations", &e.fp_sell),
                ("QuestPanelLocations", &e.quest_panel),
                ("SkillLevelLocations", &e.skill_level),
                ("WeeklyRouteLocations", &e.weekly),
            ];
            let expected = field(config, "holders")?;
            let expected_count = expected.as_object().map_or(0, |o| o.len());
            if expected_count != holders.len() {
                failures.push(format!(
                    "{label}: {expected_count} holders in the data, {} here",
                    holders.len()
                ));
            }
            for (name, holder) in holders {
                holder_names.insert(name.to_owned());
                let want = field(expected, name)?;
                let at = format!("{label} {name}");
                checked += 1;
                let want_server = text_of(field(want, "gameServer")?)?;
                if holder.game_server().serialize() != want_server {
                    failures.push(format!(
                        "{at}: gameServer expected {want_server}, got {}",
                        holder.game_server()
                    ));
                }
                let want_long = bool_of(field(want, "canLongSwipe")?)?;
                if holder.can_long_swipe() != want_long {
                    failures.push(format!(
                        "{at}: canLongSwipe expected {want_long}, got {}",
                        holder.can_long_swipe()
                    ));
                }
                let want_wide = bool_of(field(want, "isWide")?)?;
                if holder.is_wide() != want_wide {
                    failures.push(format!("{at}: isWide expected {want_wide}"));
                }
                let want_inset = int_of(field(want, "edgeInset")?)?;
                if holder.edge_inset() != want_inset {
                    failures.push(format!("{at}: edgeInset expected {want_inset}"));
                }
                let want_area = region_of(field(want, "scriptArea")?)?;
                if holder.script_area() != want_area {
                    failures.push(format!("{at}: scriptArea expected {want_area:?}"));
                }
            }
            Ok(())
        })();
        if let Err(message) = outcome {
            failures.push(message);
        }
    }

    assert_eq!(holder_names.len(), 15, "holder types covered");
    assert_eq!(long_values.len(), 2, "both long swipe values covered");
    assert_eq!(servers.len(), GameServers::VALUES.len(), "servers covered");
    assert_clean("delegation", checked, &failures);
}

struct ScriptedFinder {
    answers: Mutex<VecDeque<Option<Match>>>,
    last: Mutex<Option<Match>>,
    calls: Arc<AtomicUsize>,
    searches: Arc<Mutex<Vec<Region>>>,
}

impl ScriptedFinder {
    fn new(
        answers: Vec<Option<Match>>,
        calls: Arc<AtomicUsize>,
        searches: Arc<Mutex<Vec<Region>>>,
    ) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            last: Mutex::new(None),
            calls,
            searches,
        }
    }
}

impl BattleMenuFinder for ScriptedFinder {
    fn find_battle_menu(&self, search: Region) -> Option<Match> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut searches) = self.searches.lock() {
            searches.push(search);
        }
        let mut answers = self.answers.lock().ok()?;
        let mut last = self.last.lock().ok()?;
        if let Some(next) = answers.pop_front() {
            *last = next;
        }
        *last
    }
}

fn master_values(master: &MasterLocations) -> Result<Vec<(&'static str, Json)>, String> {
    Ok(vec![
        (
            "locateA",
            location_json(lift(master.locate_master(Master::A))?),
        ),
        (
            "locateB",
            location_json(lift(master.locate_master(Master::B))?),
        ),
        (
            "locateC",
            location_json(lift(master.locate_master(Master::C))?),
        ),
        (
            "masterSkillOpenClick",
            location_json(lift(master.master_skill_open_click())?),
        ),
        (
            "stageCountRegion",
            region_json(lift(master.stage_count_region())?),
        ),
    ])
}

fn logged_defaults(master: &MasterLocations) -> usize {
    master
        .logged()
        .iter()
        .filter(|item| **item == ScriptLog::DefaultMasterOffset)
        .count()
}

fn match_at(x: i32) -> Result<Match, String> {
    let region = Region::new(x - 1, 0, 2, 2).map_err(|e| e.to_string())?;
    Ok(Match::new(region, 1.0))
}

fn offset_x(scenario: &Json) -> Result<i32, String> {
    let results = array_of(field(scenario, "results")?)?;
    let open = results
        .iter()
        .find(|r| r.get("call").and_then(Json::as_str) == Some("masterSkillOpenClick"))
        .ok_or("no masterSkillOpenClick result")?;
    int_of(field(field(open, "value")?, "x")?)
}

#[test]
fn master_offset_is_decided_once_per_instance() {
    let doc = load("master_once.json").expect("master_once.json");
    let files = field(&doc, "files")
        .expect("files")
        .as_object()
        .expect("files object");
    let mut failures = Vec::new();
    let mut checked = 0usize;

    for (key, scenarios) in files {
        let outcome = (|| -> Result<(), String> {
            let server = server_of(key.rsplit_once('_').map_or(key.as_str(), |(s, _)| s))?;
            let (width, height) = screen_of(key)?;
            let shared = transforms(server, width, height, true)?;
            let found_x = offset_x(field(scenarios, "found")?)?;

            let script: [(&str, Vec<Option<Match>>); 4] = [
                ("notFound", vec![None]),
                ("found", vec![Some(match_at(found_x)?)]),
                ("foundThenGone", vec![Some(match_at(found_x)?), None]),
                ("goneThenFound", vec![None, Some(match_at(found_x)?)]),
            ];
            for (name, answers) in script {
                checked += 1;
                let want = field(scenarios, name)?;
                let at = format!("{key} {name}");
                let calls = Arc::new(AtomicUsize::new(0));
                let searches = Arc::new(Mutex::new(Vec::new()));
                let master = lift(MasterLocations::new(
                    shared.clone(),
                    Box::new(ScriptedFinder::new(
                        answers,
                        calls.clone(),
                        searches.clone(),
                    )),
                ))?;
                let first = master_values(&master)?;
                let again = master_values(&master)?;
                for (round, got, expected_key) in
                    [("first", &first, "results"), ("again", &again, "again")]
                {
                    let expected = array_of(field(want, expected_key)?)?;
                    if expected.len() != got.len() {
                        failures.push(format!("{at} {round}: result count"));
                    }
                    for ((call, value), want_entry) in got.iter().zip(expected) {
                        let want_call = text_of(field(want_entry, "call")?)?;
                        let want_value = field(want_entry, "value")?;
                        if *call != want_call || value != want_value {
                            failures.push(format!(
                                "{at} {round} {call}: expected {want_value}, got {value}"
                            ));
                        }
                    }
                }
                let want_calls = usize::try_from(int_of(field(want, "finderCalls")?)?)
                    .map_err(|e| e.to_string())?;
                let got_calls = calls.load(Ordering::SeqCst);
                if got_calls != want_calls {
                    failures.push(format!(
                        "{at}: finder calls expected {want_calls}, got {got_calls}"
                    ));
                }
                let want_logged = usize::try_from(int_of(field(want, "defaultOffsetLogged")?)?)
                    .map_err(|e| e.to_string())?;
                let got_logged = logged_defaults(&master);
                if got_logged != want_logged {
                    failures.push(format!(
                        "{at}: default offset logged expected {want_logged}, got {got_logged}"
                    ));
                }
                let want_search = region_of(field(want, "search")?)?;
                let got_search = lift(master.battle_menu_search_region())?;
                if got_search != want_search {
                    failures.push(format!("{at}: search region expected {want_search:?}"));
                }
                let seen = searches.lock().map_err(|e| e.to_string())?;
                if seen.iter().any(|s| *s != want_search) {
                    failures.push(format!("{at}: finder was given {seen:?}"));
                }
            }

            checked += 1;
            let want = field(scenarios, "twoInstancesNotFound")?;
            let at = format!("{key} twoInstancesNotFound");
            let calls = Arc::new(AtomicUsize::new(0));
            let searches = Arc::new(Mutex::new(Vec::new()));
            let make = || {
                lift(MasterLocations::new(
                    shared.clone(),
                    Box::new(ScriptedFinder::new(
                        vec![None],
                        calls.clone(),
                        searches.clone(),
                    )),
                ))
            };
            let a = make()?;
            let b = make()?;
            let first = location_json(lift(a.master_skill_open_click())?);
            let second = location_json(lift(b.master_skill_open_click())?);
            lift(a.master_skill_open_click())?;
            lift(b.master_skill_open_click())?;
            if &first != field(want, "first")? || &second != field(want, "second")? {
                failures.push(format!("{at}: values expected {want}"));
            }
            let want_calls =
                usize::try_from(int_of(field(want, "finderCalls")?)?).map_err(|e| e.to_string())?;
            if calls.load(Ordering::SeqCst) != want_calls {
                failures.push(format!(
                    "{at}: finder calls expected {want_calls}, got {}",
                    calls.load(Ordering::SeqCst)
                ));
            }
            let want_logged = usize::try_from(int_of(field(want, "defaultOffsetLogged")?)?)
                .map_err(|e| e.to_string())?;
            let got_logged = logged_defaults(&a) + logged_defaults(&b);
            if got_logged != want_logged {
                failures.push(format!(
                    "{at}: default offset logged expected {want_logged}, got {got_logged}"
                ));
            }
            Ok(())
        })();
        if let Err(message) = outcome {
            failures.push(format!("{key}: {message}"));
        }
    }
    assert_clean("master offset", checked, &failures);
}

enum Arg {
    Int(i32),
    Bool(bool),
    Reg(Region),
    Mode(SkillLevelMode),
}

fn arg_of(value: &Json) -> Result<Arg, String> {
    match value {
        Json::Number(_) => Ok(Arg::Int(int_of(value)?)),
        Json::Bool(flag) => Ok(Arg::Bool(*flag)),
        Json::Object(_) => Ok(Arg::Reg(region_of(value)?)),
        Json::String(name) => match name.as_str() {
            "Skill" => Ok(Arg::Mode(SkillLevelMode::Skill)),
            "Append" => Ok(Arg::Mode(SkillLevelMode::Append)),
            other => Err(format!("unknown mode {other}")),
        },
        other => Err(format!("unsupported argument {other}")),
    }
}

fn int_arg(args: &[Arg], at: usize) -> Result<i32, String> {
    match args.get(at) {
        Some(Arg::Int(v)) => Ok(*v),
        _ => Err(format!("argument {at} is not an int")),
    }
}

fn bool_arg(args: &[Arg], at: usize) -> Result<bool, String> {
    match args.get(at) {
        Some(Arg::Bool(v)) => Ok(*v),
        _ => Err(format!("argument {at} is not a bool")),
    }
}

fn region_arg(args: &[Arg], at: usize) -> Result<Region, String> {
    match args.get(at) {
        Some(Arg::Reg(v)) => Ok(*v),
        _ => Err(format!("argument {at} is not a region")),
    }
}

fn mode_arg(args: &[Arg], at: usize) -> Result<SkillLevelMode, String> {
    match args.get(at) {
        Some(Arg::Mode(v)) => Ok(*v),
        _ => Err(format!("argument {at} is not a mode")),
    }
}

fn regions_json(regions: Vec<Region>) -> Json {
    Json::Array(regions.into_iter().map(region_json).collect())
}

fn dispatch(env: &Env, call: &str, args: &[Arg]) -> Result<Result<Json, LocationError>, String> {
    let bond = &env.locations.bond;
    let fp = &env.fp_sell;
    let quest = &env.quest_panel;
    let skill = &env.skill_level;
    let outcome = match call {
        "bond.reachedLevel" => bond.reached_level(region_arg(args, 0)?).map(region_json),
        "bond.gain" => bond.gain(int_arg(args, 0)?).map(region_json),
        "bond.gainText" => bond.gain_text(int_arg(args, 0)?).map(region_json),
        "bond.levelUpMarker" => bond.level_up_marker(int_arg(args, 0)?).map(region_json),
        "questPanel.slot" => Ok(region_json(
            quest.slot(region_arg(args, 0)?, int_arg(args, 1)?),
        )),
        "questPanel.tap" => quest.tap(int_arg(args, 0)?).map(location_json),
        "questPanel.freeSearchBand" => quest.free_search_band().map(region_json),
        "fpSell.layoutPitch" => Ok(json!(fp.layout_pitch(int_arg(args, 0)?))),
        "fpSell.layoutCardHeight" => Ok(json!(fp.layout_card_height(int_arg(args, 0)?))),
        "fpSell.presence" => fp.presence(region_arg(args, 0)?).map(region_json),
        "fpSell.lock" => fp.lock(region_arg(args, 0)?).map(region_json),
        "fpSell.frameStrip" => fp
            .frame_strip(region_arg(args, 0)?, int_arg(args, 1)?, int_arg(args, 2)?)
            .map(region_json),
        "fpSell.swipeEnd" => Ok(location_json(fp.swipe_end(int_arg(args, 0)?))),
        "fpSell.columnX" => Ok(json!(fp.column_x(int_arg(args, 0)?))),
        "fpSell.layoutColumns" => Ok(json!(fp.layout_columns(int_arg(args, 0)?))),
        "fpSell.card" => fp
            .card(int_arg(args, 0)?, int_arg(args, 1)?)
            .map(region_json),
        "skillLevel.slotClick" => skill
            .slot_click(mode_arg(args, 0)?, int_arg(args, 1)?)
            .map(location_json),
        "skillLevel.slotGlowSides" => skill
            .slot_glow_sides(mode_arg(args, 0)?, int_arg(args, 1)?)
            .map(regions_json),
        "skillLevel.slotLock" => skill
            .slot_lock(mode_arg(args, 0)?, int_arg(args, 1)?)
            .map(region_json),
        "skillLevel.panelLevel" => skill
            .panel_level(mode_arg(args, 0)?, int_arg(args, 1)?)
            .map(region_json),
        "SupportNpLayout.nameRegion" => {
            SupportNpLayout::name_region(region_arg(args, 0)?).map(region_json)
        }
        "SupportNpLayout.noblePhantasmBand" => {
            SupportNpLayout::noble_phantasm_band(region_arg(args, 0)?).map(region_json)
        }
        "SupportNpLayout.noblePhantasmCrop" => SupportNpLayout::noble_phantasm_crop(
            region_arg(args, 0)?,
            bool_arg(args, 1)?,
            region_arg(args, 2)?,
        )
        .map(region_json),
        "SupportNpLayout.suffixRegion" => {
            let digit_width = if args.len() > 1 {
                int_arg(args, 1)?
            } else {
                SupportNpLayout::DIGIT_WIDTH
            };
            SupportNpLayout::suffix_region(region_arg(args, 0)?, digit_width).map(region_json)
        }
        "SupportScoreLayout.numberRegion" => {
            SupportScoreLayout::number_region(region_arg(args, 0)?).map(region_json)
        }
        "SupportScoreLayout.grandLastDigit" => {
            SupportScoreLayout::grand_last_digit(int_arg(args, 0)?, int_arg(args, 1)?)
                .map(region_json)
        }
        "SupportScoreLayout.matchedPixels" => SupportScoreLayout::matched_pixels(
            region_arg(args, 0)?,
            int_arg(args, 1)?,
            int_arg(args, 2)?,
            region_arg(args, 3)?,
        )
        .map(region_json),
        "SupportSkillLayout.levelRegions" => {
            SupportSkillLayout::level_regions(region_arg(args, 0)?, bool_arg(args, 1)?)
                .map(regions_json)
        }
        other => return Err(format!("unknown call {other}")),
    };
    Ok(outcome)
}

fn kotlin_kind(class: &str) -> Result<&'static str, String> {
    match class {
        "java.lang.IllegalArgumentException" => Ok("illegal-argument"),
        "java.lang.ArrayIndexOutOfBoundsException" | "java.lang.IndexOutOfBoundsException" => {
            Ok("index-out-of-bounds")
        }
        "java.lang.ArithmeticException" => Ok("arithmetic"),
        other => Err(format!("unmapped Kotlin exception {other}")),
    }
}

fn rust_kind(error: &LocationError) -> &'static str {
    match error {
        LocationError::Geometry(_) | LocationError::IllegalArgument(_) => "illegal-argument",
        LocationError::IndexOutOfBounds(_) => "index-out-of-bounds",
        LocationError::Arithmetic(_) => "arithmetic",
        LocationError::Automata(_) => "automata",
    }
}

#[derive(Default)]
struct ArgumentCounts {
    cases: usize,
    values: usize,
    illegal_argument: usize,
    index_out_of_bounds: usize,
    arithmetic: usize,
}

fn check_cases(
    label: &str,
    env: &Env,
    cases: &[Json],
    counts: &mut ArgumentCounts,
    failures: &mut Vec<String>,
) -> Result<(), String> {
    for case in cases {
        counts.cases += 1;
        let call = text_of(field(case, "call")?)?;
        let args = array_of(field(case, "args")?)?
            .iter()
            .map(arg_of)
            .collect::<Result<Vec<_>, _>>()?;
        let at = format!("{label} {call}({})", field(case, "args")?);
        let actual = dispatch(env, call, &args)?;
        if let Some(want) = case.get("value") {
            counts.values += 1;
            match actual {
                Ok(got) if &got == want => {}
                Ok(got) => failures.push(format!("{at}: expected {want}, got {got}")),
                Err(error) => failures.push(format!("{at}: expected {want}, got error {error}")),
            }
            continue;
        }
        let want = field(case, "error")?;
        let want_class = text_of(field(want, "class")?)?;
        let want_kind = kotlin_kind(want_class)?;
        let want_message = text_of(field(want, "message")?)?;
        match want_kind {
            "illegal-argument" => counts.illegal_argument += 1,
            "index-out-of-bounds" => counts.index_out_of_bounds += 1,
            _ => counts.arithmetic += 1,
        }
        match actual {
            Ok(got) => failures.push(format!("{at}: expected {want_class}, got {got}")),
            Err(error) => {
                if rust_kind(&error) != want_kind {
                    failures.push(format!("{at}: expected {want_class}, got {error:?}"));
                } else if error.to_string() != want_message {
                    failures.push(format!(
                        "{at}: expected message {want_message:?}, got {:?}",
                        error.to_string()
                    ));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn functions_with_arguments_match_kotlin_for_valid_and_invalid_input() {
    let mut counts = ArgumentCounts::default();
    let mut failures = Vec::new();
    let mut servers = std::collections::BTreeSet::new();
    let mut screens = std::collections::BTreeSet::new();

    let static_doc = load("arguments/static.json").expect("static.json");
    let static_env =
        env(&transforms(GameServers::DEFAULT, 1920, 1080, true).expect("transforms")).expect("env");
    check_cases(
        "static",
        &static_env,
        array_of(field(&static_doc, "cases").expect("cases")).expect("cases array"),
        &mut counts,
        &mut failures,
    )
    .expect("static cases");

    let entries = fs::read_dir(gaps_dir().join("arguments")).expect("arguments dir");
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json") && name != "static.json")
        .collect();
    names.sort();
    for name in &names {
        let doc = load(&format!("arguments/{name}")).expect("argument file");
        let outcome = (|| -> Result<(), String> {
            let server_name = text_of(field(&doc, "server")?)?;
            let server = server_of(server_name)?;
            let screen = field(&doc, "screen")?;
            let width = int_of(field(screen, "width")?)?;
            let height = int_of(field(screen, "height")?)?;
            servers.insert(server_name.to_owned());
            screens.insert((width, height));
            let built = env(&transforms(server, width, height, true)?)?;
            check_cases(
                name,
                &built,
                array_of(field(&doc, "cases")?)?,
                &mut counts,
                &mut failures,
            )
        })();
        if let Err(message) = outcome {
            failures.push(format!("{name}: {message}"));
        }
    }

    println!(
        "argument cases: {}, values: {}, illegal argument: {}, index out of bounds: {}, arithmetic: {}",
        counts.cases,
        counts.values,
        counts.illegal_argument,
        counts.index_out_of_bounds,
        counts.arithmetic
    );
    assert!(servers.len() >= 3, "servers covered: {servers:?}");
    assert!(screens.len() >= 3, "screens covered: {screens:?}");
    assert!(counts.illegal_argument > 0, "no illegal argument case");
    assert!(
        counts.index_out_of_bounds > 0,
        "no index out of bounds case"
    );
    assert!(counts.arithmetic > 0, "no arithmetic case");
    assert_clean("arguments", counts.cases, &failures);
}
