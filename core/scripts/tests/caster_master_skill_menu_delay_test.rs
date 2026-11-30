#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;
#[path = "common/fakes.rs"]
mod fakes;

use std::time::Duration;

use fakes::{Event, FakeApi, World};
use scripts::models::auto_skill_action::OrderChange;
use scripts::models::order_change_member::{Starting, Sub};
use scripts::models::skill::{CommandSpell, Master};
use scripts::modules::caster::{Caster, CasterOps};
use scripts::modules::servant_tracker::ServantTracker;

fn world(menu_delay_ms: i32) -> World {
    World::new(
        2560,
        FakeApi::default(),
        fakes::prefs(|core| core.master_skill_menu_delay = menu_delay_ms),
    )
}

fn run(world: &World, act: impl FnOnce(&Caster, &mut ServantTracker<automata::VisionPattern>)) {
    let fgo = world.fgo();
    let config = battle::battle_config(battle::test_execution_profile());
    let mut tracker = ServantTracker::new(&fgo, &config).unwrap();
    act(&Caster::new(), &mut tracker);
}

fn in_order(events: &[Event], wanted: &[Event]) -> bool {
    let mut rest = events.iter();
    wanted.iter().all(|w| rest.any(|e| e == w))
}

fn waits_of(events: &[Event], duration: Duration) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Wait(d, _) if *d == duration))
        .count()
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

#[test]
fn master_skill_waits_the_default_1500_ms_after_the_open_tap() {
    let world = world(1500);
    run(&world, |caster, tracker| {
        caster
            .cast_master_skill(&world.fgo(), tracker, Master::A, None)
            .unwrap();
    });

    let open = world
        .locations
        .battle
        .master
        .master_skill_open_click()
        .unwrap();
    assert!(in_order(
        &world.api.events.borrow(),
        &[Event::Click(open), Event::Wait(ms(1500), true)]
    ));
}

#[test]
fn master_skill_waits_the_configured_300_ms_after_the_open_tap() {
    let world = world(300);
    run(&world, |caster, tracker| {
        caster
            .cast_master_skill(&world.fgo(), tracker, Master::A, None)
            .unwrap();
    });

    let open = world
        .locations
        .battle
        .master
        .master_skill_open_click()
        .unwrap();
    let events = world.api.events.borrow();
    assert!(in_order(
        &events,
        &[Event::Click(open), Event::Wait(ms(300), true)]
    ));
    assert_eq!(waits_of(&events, ms(1500)), 0);
}

#[test]
fn order_change_waits_the_configured_300_ms_after_the_open_tap() {
    let world = world(300);
    run(&world, |caster, tracker| {
        caster
            .order_change(
                &world.fgo(),
                tracker,
                &OrderChange {
                    starting: Starting::A,
                    sub: Sub::A,
                },
            )
            .unwrap();
    });

    let master = &world.locations.battle.master;
    let events = world.api.events.borrow();
    assert!(in_order(
        &events,
        &[
            Event::Click(master.master_skill_open_click().unwrap()),
            Event::Wait(ms(300), true),
            Event::Click(master.locate_master(Master::C).unwrap()),
        ]
    ));
    assert_eq!(waits_of(&events, ms(1500)), 0);
}

#[test]
fn command_spell_menu_keeps_its_own_0_5_s_wait_whatever_the_master_skill_delay_is() {
    let world = world(300);
    run(&world, |caster, tracker| {
        let _ = caster.cast_command_spell(&world.fgo(), tracker, CommandSpell::NpCharge, None);
    });

    let events = world.api.events.borrow();
    assert!(in_order(
        &events,
        &[
            Event::Click(world.locations.battle.master.command_spell_click),
            Event::Wait(ms(500), true),
        ]
    ));
    assert_eq!(waits_of(&events, ms(300)), 0);
}
