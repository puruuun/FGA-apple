#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use automata::{
    AutomataError, AutomataResult, Location, Match, RealScale, Region, ScriptAbortException, Size,
};
use scripts::enums::game_server_enum::GameServer;
use scripts::fgo_game_area_manager::FgoGameAreaManager;
use scripts::locations::location_error::LocationError;
use scripts::locations::master_locations::{BattleMenuFinder, MasterLocations};
use scripts::locations::script_area_transforms::{ScriptAreaTransforms, Transforms};
use scripts::models::skill::Master;
use scripts::script_error::ScriptError;
use scripts::script_log::ScriptLog;

fn transforms() -> Transforms {
    let size = Size::new(1565, 720).unwrap();
    let manager = FgoGameAreaManager::new(size, Location::default).unwrap();
    let scale = RealScale::new(&manager);
    Arc::new(ScriptAreaTransforms::new(&scale, &manager, GameServer::Kr, true).unwrap())
}

struct Scripted {
    answers: Mutex<VecDeque<AutomataResult<Option<Match>>>>,
    calls: Arc<AtomicUsize>,
}

impl BattleMenuFinder for Scripted {
    fn find_battle_menu(&self, search: Region) -> Option<Match> {
        self.try_find_battle_menu(search).ok().flatten()
    }

    fn try_find_battle_menu(&self, _search: Region) -> AutomataResult<Option<Match>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answers.lock().unwrap().pop_front().unwrap_or(Ok(None))
    }
}

struct Never;

impl BattleMenuFinder for Never {
    fn find_battle_menu(&self, _search: Region) -> Option<Match> {
        None
    }
}

fn abort() -> AutomataError {
    AutomataError::ScriptAbort(ScriptAbortException)
}

#[test]
fn an_exit_during_the_battle_menu_search_aborts_and_the_next_access_searches_again() {
    let calls = Arc::new(AtomicUsize::new(0));
    let master = MasterLocations::new(
        transforms(),
        Box::new(Scripted {
            answers: Mutex::new(VecDeque::from([Err(abort())])),
            calls: Arc::clone(&calls),
        }),
    )
    .unwrap();
    let reference = MasterLocations::new(transforms(), Box::new(Never)).unwrap();

    let first = master.locate_master(Master::A);
    assert_eq!(first, Err(LocationError::Automata(abort())));
    assert!(ScriptError::from(first.unwrap_err()).is_script_abort());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(master.logged().is_empty());

    assert_eq!(
        master.locate_master(Master::A),
        reference.locate_master(Master::A)
    );
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(master.logged(), vec![ScriptLog::DefaultMasterOffset]);

    assert_eq!(master.stage_count_region(), reference.stage_count_region());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn a_failed_screenshot_during_the_search_reaches_the_caller() {
    let calls = Arc::new(AtomicUsize::new(0));
    let failure = AutomataError::Platform("screenshot".to_string());
    let master = MasterLocations::new(
        transforms(),
        Box::new(Scripted {
            answers: Mutex::new(VecDeque::from([Err(failure.clone())])),
            calls: Arc::clone(&calls),
        }),
    )
    .unwrap();

    assert_eq!(
        master.master_skill_open_click(),
        Err(LocationError::Automata(failure.clone()))
    );
    assert_eq!(
        ScriptError::from(LocationError::Automata(failure.clone())),
        ScriptError::Automata(failure)
    );
    assert!(master.master_skill_open_click().is_ok());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}
