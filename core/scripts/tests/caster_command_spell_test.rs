#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;
#[path = "common/fakes.rs"]
mod fakes;

use std::time::Duration;

use automata::Location;
use fakes::{FakeApi, World};
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::images::Images;
use scripts::models::servant_target::ServantTarget;
use scripts::models::skill::CommandSpell;
use scripts::modules::caster::{Caster, CasterOps};
use scripts::modules::servant_tracker::ServantTracker;
use scripts::script_error::ScriptError;

fn is_subsequence(wanted: &[Location], clicks: &[Location]) -> bool {
    let mut rest = clicks.iter();
    wanted.iter().all(|w| rest.any(|c| c == w))
}

fn cast(world: &World) -> Result<(), ScriptError> {
    let fgo = world.fgo();
    let config = battle::battle_config(battle::test_execution_profile());
    let mut tracker = ServantTracker::new(&fgo, &config).unwrap();
    Caster::new().cast_command_spell(
        &fgo,
        &mut tracker,
        CommandSpell::NpCharge,
        Some(ServantTarget::A),
    )
}

fn no_label_or_menu_search(world: &World) {
    let requested = world.images.requested.borrow();
    assert!(!requested.contains(&Images::CommandSpell));
    assert!(!requested.contains(&Images::BattleMenu));
    assert_eq!(world.searches.get(), 0);
}

#[test]
fn casting_command_spell_taps_diamond_then_np_charge_without_searching_label_or_battle_menu_and_throws_out_of_command_spells_when_dialog_is_missing()
 {
    for width in [2560, 3360] {
        let world = World::new(width, FakeApi::default(), fakes::prefs(|_| {}));

        let error = cast(&world).unwrap_err();
        assert_eq!(
            error,
            ScriptError::BattleExit(ExitReason::OutOfCommandSpells)
        );

        no_label_or_menu_search(&world);
        let master = &world.locations.battle.master;
        let clicks = world.api.clicks();
        assert!(is_subsequence(
            &[
                master.command_spell_click,
                master.locate_command_spell(CommandSpell::NpCharge)
            ],
            &clicks
        ));
        assert!(!clicks.contains(&world.locations.battle.skill_ok_click));
    }
}

#[test]
fn casting_command_spell_confirms_ok_after_diamond_and_np_charge_clicks_when_cancel_button_appears()
{
    for width in [2560, 3360] {
        let probe = World::new(width, FakeApi::default(), fakes::prefs(|_| {}));
        let cancel = probe.locations.battle.master.cancel_command_spell_region;
        let api = FakeApi {
            exists: Box::new(move |region, tag, timeout| {
                region == cancel && tag == "Cancel" && timeout == Duration::from_secs(2)
            }),
            ..FakeApi::default()
        };
        let world = World::new(width, api, fakes::prefs(|_| {}));

        cast(&world).unwrap();

        no_label_or_menu_search(&world);
        let master = &world.locations.battle.master;
        assert!(is_subsequence(
            &[
                master.command_spell_click,
                master.locate_command_spell(CommandSpell::NpCharge),
                world.locations.battle.skill_ok_click
            ],
            &world.api.clicks()
        ));
    }
}
