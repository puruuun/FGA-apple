#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::cell::Cell;
use std::rc::Rc;

use fakes::{Event, FakeApi, World};
use scripts::enums::game_server_enum::{GameServer, Jp};
use scripts::images::Images;

fn searches(server: GameServer, found: bool) -> (bool, usize) {
    let calls = Rc::new(Cell::new(0));
    let seen = Rc::clone(&calls);
    let world = World::new(
        2560,
        FakeApi {
            exists: Box::new(move |_, tag, _| {
                assert_eq!(tag, "SupportNotFound");
                seen.set(seen.get() + 1);
                found
            }),
            ..FakeApi::default()
        },
        fakes::prefs(|_| {}),
    );
    world.prefs.set_game_server(server);
    let region = world.locations.support.not_found_region;
    let result = world
        .fgo()
        .find_image(region, Images::SupportNotFound)
        .unwrap();
    for event in world.api.events.borrow().iter() {
        assert!(matches!(event, Event::Exists(r, _, _) if *r == region));
    }
    (result, calls.get())
}

#[test]
fn only_japanese_servers_look_for_the_english_image_after_their_own() {
    assert_eq!(searches(GameServer::Kr, false), (false, 1));
    assert_eq!(searches(GameServer::Jp(Jp::Original), false), (false, 2));
    assert_eq!(searches(GameServer::Jp(Jp::Original), true), (true, 1));
    assert_eq!(searches(GameServer::Kr, true), (true, 1));
}
