#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use automata::{Location, Match, Region};
use fakes::{FakeApi, World};
use scripts::entrypoints::auto_battle::ExitReason;
use scripts::enums::card_type_enum::CardTypeEnum;
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::i_script_messages::ScriptLog;
use scripts::models::auto_skill_action::{
    AutoSkillAction, ShuffleCondition, ShuffleUntil as Action,
};
use scripts::models::auto_skill_command::AutoSkillCommand;
use scripts::models::command_card::Face;
use scripts::models::field_slot::FieldSlot;
use scripts::models::parsed_card::ParsedCard;
use scripts::models::skill::Servant;
use scripts::models::team_slot::TeamSlot;
use scripts::modules::command_hand::CommandHand;
use scripts::modules::servant_tracker::LinkedMap;
use scripts::modules::shuffle_until::{self, ShuffleEndReason, ShuffleHand, ShuffleUntil};
use scripts::script_error::{ScriptError, ScriptResult};

fn hand(count: usize) -> Vec<ParsedCard> {
    Face::LIST
        .iter()
        .enumerate()
        .map(|(index, card)| {
            ParsedCard::new(
                *card,
                if index < count {
                    TeamSlot::A
                } else {
                    TeamSlot::B
                },
                None,
                CardTypeEnum::Buster,
            )
        })
        .collect()
}

type Cards = Rc<RefCell<Option<Vec<ParsedCard>>>>;

struct FakeHand {
    log: Rc<RefCell<Vec<&'static str>>>,
    presses: Rc<Cell<i32>>,
    meet_after: i32,
    reads_at: Rc<RefCell<Vec<i32>>>,
    opened: Cards,
    read: Cards,
    reads: Rc<Cell<u32>>,
    backs: Rc<Cell<u32>>,
    back_answer: bool,
    battle_answer: bool,
}

impl ShuffleHand<FakeApi> for FakeHand {
    fn open(&mut self, _fgo: &FgoAutomataApi<'_, FakeApi>) -> ScriptResult<Vec<ParsedCard>> {
        self.log.borrow_mut().push("open");
        self.reads_at.borrow_mut().push(self.presses.get());
        Ok(self.opened.borrow().clone().unwrap_or_else(|| {
            hand(if self.presses.get() >= self.meet_after {
                3
            } else {
                1
            })
        }))
    }

    fn read_command_cards(
        &mut self,
        _fgo: &FgoAutomataApi<'_, FakeApi>,
    ) -> ScriptResult<Vec<ParsedCard>> {
        self.reads.set(self.reads.get() + 1);
        Ok(self.read.borrow().clone().unwrap_or_default())
    }

    fn back(&mut self, _fgo: &FgoAutomataApi<'_, FakeApi>) -> ScriptResult<bool> {
        self.log.borrow_mut().push("back");
        self.backs.set(self.backs.get() + 1);
        Ok(self.back_answer)
    }

    fn battle_visible(&mut self, _fgo: &FgoAutomataApi<'_, FakeApi>) -> ScriptResult<bool> {
        self.log.borrow_mut().push("battle");
        Ok(self.battle_answer)
    }

    fn wait_for_animation_to_finish(
        &mut self,
        _fgo: &FgoAutomataApi<'_, FakeApi>,
    ) -> ScriptResult<()> {
        self.log.borrow_mut().push("animation");
        self.presses.set(self.presses.get() + 1);
        Ok(())
    }

    fn deployed(&self) -> LinkedMap<FieldSlot, TeamSlot> {
        fakes::deployed(&[(FieldSlot::A, TeamSlot::A), (FieldSlot::B, TeamSlot::B)])
    }
}

const KOTLIN_EVENTS: [&str; 7] = [
    "skill",
    "check",
    "wait",
    "close",
    "battle",
    "skip",
    "animation",
];

struct Fixture {
    world: World,
    log: Rc<RefCell<Vec<&'static str>>>,
    presses: Rc<Cell<i32>>,
    reads_at: Rc<RefCell<Vec<i32>>>,
    opened: Cards,
    read: Cards,
    reads: Rc<Cell<u32>>,
    backs: Rc<Cell<u32>>,
    meet_after: i32,
    back_answer: bool,
    battle_answer: bool,
    close: Region,
    icon: Location,
    state: scripts::models::battle::battle_state::BattleState<automata::VisionPattern>,
}

impl Fixture {
    fn new(meet_after: i32, shortage_at: Option<i32>) -> Fixture {
        let probe = World::basic();
        let battle = &probe.locations.battle;
        let popup = battle.shuffle_np_shortage_region;
        let close = Region::new(popup.x() + 10, popup.y() + 10, 100, 50).unwrap();
        let skip = battle.extra_info_window_close_click;
        let log: Rc<RefCell<Vec<&'static str>>> = Rc::new(RefCell::new(Vec::new()));
        let presses = Rc::new(Cell::new(0));
        let icons: Vec<Location> = Servant::LIST
            .iter()
            .map(|s| battle.locate_skill(*s))
            .collect();
        let (l1, l2, l3, l4) = (
            Rc::clone(&log),
            Rc::clone(&log),
            Rc::clone(&log),
            Rc::clone(&presses),
        );
        let api = FakeApi {
            exists: Box::new(move |region, tag, timeout| {
                if region == popup && tag == "Close" && timeout == Duration::from_secs(1) {
                    l1.borrow_mut().push("check");
                    Some(l4.get()) == shortage_at
                } else {
                    false
                }
            }),
            find_all: Box::new(move |region, tag| {
                if region == popup && tag == "Close" {
                    vec![Match::new(close, 0.99)]
                } else {
                    Vec::new()
                }
            }),
            on_click: Box::new(move |at| {
                if icons.contains(&at) {
                    l2.borrow_mut().push("skill");
                } else if at == close.center() {
                    l2.borrow_mut().push("close");
                } else if at == skip {
                    l2.borrow_mut().push("skip");
                }
            }),
            on_wait: Box::new(move |duration| {
                if duration == Duration::from_millis(500) {
                    l3.borrow_mut().push("wait");
                }
            }),
            ..FakeApi::default()
        };
        let world = World::new(2560, api, fakes::prefs(|_| {}));
        let icon = world.locations.battle.locate_skill(Servant::A1);
        Fixture {
            world,
            log,
            presses,
            reads_at: Rc::new(RefCell::new(Vec::new())),
            opened: Rc::new(RefCell::new(None)),
            read: Rc::new(RefCell::new(None)),
            reads: Rc::new(Cell::new(0)),
            backs: Rc::new(Cell::new(0)),
            meet_after,
            back_answer: true,
            battle_answer: true,
            close,
            icon,
            state: fakes::state(),
        }
    }

    fn plain() -> Fixture {
        Fixture::new(i32::MAX, None)
    }

    fn execute(&mut self, action: &Action) -> ScriptResult<()> {
        let mut hand = FakeHand {
            log: Rc::clone(&self.log),
            presses: Rc::clone(&self.presses),
            meet_after: self.meet_after,
            reads_at: Rc::clone(&self.reads_at),
            opened: Rc::clone(&self.opened),
            read: Rc::clone(&self.read),
            reads: Rc::clone(&self.reads),
            backs: Rc::clone(&self.backs),
            back_answer: self.back_answer,
            battle_answer: self.battle_answer,
        };
        let fgo = self.world.fgo();
        ShuffleUntil::new().execute(&fgo, &mut hand, &mut self.state, action)
    }

    fn run(&mut self, min: i32, max: i32, stop: bool) -> ScriptResult<()> {
        let action = Action::new(
            Servant::A1,
            min,
            max,
            vec![ShuffleCondition::new(FieldSlot::A, 3, None).unwrap()],
            stop,
        )
        .unwrap();
        self.execute(&action)
    }

    fn events(&self) -> Vec<&'static str> {
        self.log
            .borrow()
            .iter()
            .copied()
            .filter(|e| KOTLIN_EVENTS.contains(e))
            .collect()
    }

    fn shuffle_logs(&self) -> Vec<String> {
        self.world
            .messages
            .logged
            .borrow()
            .iter()
            .filter_map(|item| match item {
                ScriptLog::ShuffleUntil(message) => Some(message.clone()),
                _ => None,
            })
            .collect()
    }

    fn single_log(&self) -> String {
        let logs = self.shuffle_logs();
        assert_eq!(logs.len(), 1, "{logs:?}");
        logs[0].clone()
    }

    fn waits_500(&self) -> usize {
        self.events().iter().filter(|e| **e == "wait").count()
    }

    fn icon_clicks(&self) -> usize {
        self.world
            .api
            .clicks()
            .iter()
            .filter(|at| **at == self.icon)
            .count()
    }

    fn in_order(&self, wanted: &[&str]) -> bool {
        let log = self.log.borrow();
        let mut rest = log.iter();
        wanted.iter().all(|w| rest.any(|e| e == w))
    }
}

fn unmet(reason: ShuffleEndReason, presses: i32) -> ScriptError {
    ScriptError::BattleExit(ExitReason::ShuffleUntilUnmet { reason, presses })
}

#[test]
fn skill_tap_checks_shortage_immediately_and_waits_only_before_close() {
    let mut f = Fixture::new(i32::MAX, Some(0));
    f.run(1, 3, false).unwrap();
    assert_eq!(
        f.events(),
        vec!["skill", "check", "wait", "close", "battle", "wait"]
    );
    assert_eq!(f.presses.get(), 0);
}

#[test]
fn no_shortage_immediately_skips_skill_motion_before_waiting_for_animation() {
    let mut f = Fixture::plain();
    f.run(1, 1, false).unwrap();
    assert_eq!(f.events()[..4], ["skill", "check", "skip", "animation"]);
}

#[test]
fn shortage_close_checks_battle_then_settles_before_finishing_under_either_stop_policy() {
    for stop in [false, true] {
        let mut f = Fixture::new(i32::MAX, Some(0));
        f.log.borrow_mut().clear();
        let result = f.run(1, 3, stop);
        if stop {
            assert_eq!(result.unwrap_err(), unmet(ShuffleEndReason::NPShortage, 0));
        } else {
            result.unwrap();
        }
        assert!(f.in_order(&["wait", "close", "battle", "wait"]));
        assert_eq!(f.shuffle_logs().len(), 1);
        assert_eq!(f.waits_500(), 2);
    }
}

#[test]
fn hand_back_settles_before_the_next_skill_tap_without_changing_press_counts() {
    let mut f = Fixture::new(1, None);
    f.run(0, 1, false).unwrap();
    assert!(f.in_order(&["open", "back", "wait", "skill"]));
    assert_eq!(f.icon_clicks(), 1);
    assert_eq!(f.waits_500(), 2);
    assert_eq!(*f.reads_at.borrow(), vec![0, 1]);
    assert_eq!(f.presses.get(), 1);
    assert!(f.single_log().contains("reason=Met"));
}

#[test]
fn first_hand_can_meet_with_zero_presses() {
    let mut f = Fixture::new(0, None);
    f.run(0, 3, false).unwrap();
    assert_eq!(*f.reads_at.borrow(), vec![0]);
    assert_eq!(f.presses.get(), 0);
    assert!(f.single_log().contains("reason=Met"));
    assert!(!f.log.borrow().contains(&"animation"));
}

#[test]
fn met_after_k_presses_and_min_prevents_every_earlier_read() {
    for (min, meet, expected) in [(0, 2, vec![0, 1, 2]), (2, 0, vec![2])] {
        let mut f = Fixture::new(meet, None);
        f.run(min, 3, true).unwrap();
        assert_eq!(*f.reads_at.borrow(), expected);
        assert_eq!(f.presses.get(), 2);
        assert!(f.state.hakuno_shuffled_this_turn);
    }
}

#[test]
fn np_shortage_before_and_after_min_closes_popup_and_honors_stop_flag() {
    for stop in [false, true] {
        for (min, shortage) in [(3, 1), (1, 2)] {
            let mut f = Fixture::new(i32::MAX, Some(shortage));
            let result = f.run(min, 3, stop);
            if stop {
                assert_eq!(
                    result.unwrap_err(),
                    unmet(ShuffleEndReason::NPShortage, shortage)
                );
            } else {
                result.unwrap();
            }
            assert!(f.world.api.clicks().contains(&f.close.center()));
            assert!(f.log.borrow().contains(&"battle"));
            assert!(f.single_log().contains("reason=NPShortage"));
            if shortage < min {
                assert!(f.reads_at.borrow().is_empty());
            }
        }
    }
}

#[test]
fn max_reached_honors_stop_flag_and_reads_the_final_hand() {
    for stop in [false, true] {
        let mut f = Fixture::plain();
        let result = f.run(0, 2, stop);
        if stop {
            assert_eq!(result.unwrap_err(), unmet(ShuffleEndReason::MaxReached, 2));
        } else {
            result.unwrap();
        }
        assert_eq!(*f.reads_at.borrow(), vec![0, 1, 2]);
        assert_eq!(f.presses.get(), 2);
    }
}

#[test]
fn failed_hand_retries_twice_then_returns_before_ending_with_either_stop_policy() {
    for stop in [false, true] {
        let mut f = Fixture::plain();
        let invalid: Vec<ParsedCard> = hand(1)
            .into_iter()
            .map(|card| ParsedCard {
                r#type: CardTypeEnum::Unknown,
                ..card
            })
            .collect();
        *f.opened.borrow_mut() = Some(invalid.clone());
        *f.read.borrow_mut() = Some(invalid);
        let result = f.run(0, 3, stop);
        if stop {
            assert_eq!(result.unwrap_err(), unmet(ShuffleEndReason::ReadFailed, 0));
        } else {
            result.unwrap();
        }
        assert_eq!(f.reads.get(), 2);
        assert_eq!(f.backs.get(), 1);
        assert_eq!(f.presses.get(), 0);
    }
}

#[test]
fn same_hand_retry_can_recover_without_a_skill_press() {
    let mut f = Fixture::plain();
    let mut short = hand(3);
    short.pop();
    *f.opened.borrow_mut() = Some(short);
    *f.read.borrow_mut() = Some(hand(3));
    f.run(0, 3, false).unwrap();
    assert_eq!(f.reads.get(), 1);
    assert_eq!(f.presses.get(), 0);
}

#[test]
fn return_failure_after_hand_or_popup_always_stops() {
    for popup in [false, true] {
        let mut f = Fixture::new(
            if popup { i32::MAX } else { 0 },
            if popup { Some(0) } else { None },
        );
        f.back_answer = popup;
        f.battle_answer = !popup;
        assert_eq!(
            f.run(0, 3, false).unwrap_err(),
            ScriptError::BattleExit(ExitReason::ShuffleUntilReturnFailed)
        );
    }
}

#[test]
fn counts_follow_current_field_occupants_including_support_and_ignore_stunned_cards_and_empty_slots()
 {
    let cards: Vec<ParsedCard> = hand(3)
        .into_iter()
        .enumerate()
        .map(|(i, card)| ParsedCard {
            servant: TeamSlot::F,
            is_stunned: i == 0,
            ..card
        })
        .collect();
    assert_eq!(
        shuffle_until::counts(
            &cards,
            &fakes::deployed(&[(FieldSlot::B, TeamSlot::F)]),
            &shuffle_until::default_conditions()
        ),
        vec![0, 4, 0]
    );
    assert!(!CommandHand::valid(&cards[..cards.len() - 1]));
    let unknown: Vec<ParsedCard> = cards
        .iter()
        .map(|c| ParsedCard {
            servant: TeamSlot::Unknown,
            ..*c
        })
        .collect();
    assert!(!CommandHand::valid(&unknown));
    let stunned: Vec<ParsedCard> = cards
        .iter()
        .map(|c| ParsedCard {
            is_stunned: true,
            r#type: CardTypeEnum::Unknown,
            servant: TeamSlot::Unknown,
            ..*c
        })
        .collect();
    assert!(CommandHand::valid(&stunned));
}

#[test]
fn or_accepts_a_later_slot_with_at_least_the_requested_count() {
    let mut f = Fixture::plain();
    let action = Action::new(
        Servant::B1,
        0,
        3,
        vec![
            ShuffleCondition::new(FieldSlot::A, 3, None).unwrap(),
            ShuffleCondition::new(FieldSlot::B, 3, None).unwrap(),
        ],
        false,
    )
    .unwrap();
    f.execute(&action).unwrap();
    assert_eq!(f.presses.get(), 0);
    assert!(f.single_log().contains("reason=Met"));
}

fn coloured_hand() -> Vec<ParsedCard> {
    hand(3)
        .into_iter()
        .enumerate()
        .map(|(index, card)| ParsedCard {
            r#type: match index {
                0 => CardTypeEnum::Buster,
                1 | 2 => CardTypeEnum::Quick,
                _ => CardTypeEnum::Arts,
            },
            ..card
        })
        .collect()
}

fn parsed_shuffle(code: &str) -> Action {
    let command = AutoSkillCommand::parse(code).unwrap();
    let actions = command.get(0, 0).unwrap();
    assert_eq!(actions.len(), 1);
    match &actions[0] {
        AutoSkillAction::ShuffleUntil(action) => action.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn or_across_colours_stops_when_quick_meets_even_if_buster_does_not_and_logs_both_counts() {
    let mut f = Fixture::plain();
    *f.opened.borrow_mut() = Some(coloured_hand());
    f.execute(&parsed_shuffle("aH{1:1b2|1q2}")).unwrap();
    assert_eq!(f.presses.get(), 0);
    assert_eq!(f.single_log(), "presses=0 reason=Met counts=1b:1,1q:2");
    assert_eq!(f.backs.get(), 1);
}

#[test]
fn stunned_coloured_card_does_not_satisfy_a_condition() {
    let mut f = Fixture::plain();
    let cards: Vec<ParsedCard> = coloured_hand()
        .into_iter()
        .map(|card| {
            if card.card == Face::C {
                ParsedCard {
                    is_stunned: true,
                    ..card
                }
            } else {
                card
            }
        })
        .collect();
    *f.opened.borrow_mut() = Some(cards);
    let action = Action::new(
        Servant::A1,
        0,
        1,
        vec![ShuffleCondition::new(FieldSlot::A, 2, Some(CardTypeEnum::Quick)).unwrap()],
        false,
    )
    .unwrap();
    f.execute(&action).unwrap();
    assert_eq!(f.presses.get(), 1);
    assert_eq!(f.single_log(), "presses=1 reason=MaxReached counts=1q:1");
}

#[test]
fn old_13_condition_still_meets_across_mixed_card_colours() {
    let mut f = Fixture::plain();
    *f.opened.borrow_mut() = Some(coloured_hand());
    f.execute(&parsed_shuffle("aH{1:13}")).unwrap();
    assert_eq!(f.presses.get(), 0);
    assert_eq!(f.single_log(), "presses=0 reason=Met counts=1:3");
}

#[test]
fn turn_and_run_boundaries_clear_the_shuffle_flag() {
    let mut state = fakes::state();
    state.hakuno_shuffled_this_turn = true;
    state.next_stage();
    state.next_turn();
    assert!(!state.hakuno_shuffled_this_turn);
    state.hakuno_shuffled_this_turn = true;
    state.next_run();
    assert!(!state.hakuno_shuffled_this_turn);
}
