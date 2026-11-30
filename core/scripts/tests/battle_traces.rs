#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/battle.rs"]
mod battle;
#[path = "common/clock.rs"]
mod clock;

mod priority_index {
    use super::{battle, clock, face_name, trace};
    use scripts::enums::brave_chain_enum::BraveChainEnum;
    use scripts::enums::card_affinity_enum::CardAffinityEnum;
    use scripts::enums::card_priority_split::CardPrioritySplit;
    use scripts::enums::card_priority_style::CardPriorityStyle;
    use scripts::enums::card_type_enum::CardTypeEnum;
    use scripts::kotlin::LinkedSet;
    use scripts::models::battle::battle_state::BattleState;
    use scripts::models::card_priority_per_wave::CardPriorityPerWave;
    use scripts::models::command_card::{Face, NP};
    use scripts::models::field_slot::FieldSlot;
    use scripts::models::np_usage::NPUsage;
    use scripts::models::parsed_card::ParsedCard;
    use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
    use scripts::models::servant_priority_per_wave::ServantPriorityPerWave;
    use scripts::models::team_slot::TeamSlot;
    use scripts::modules::apply_brave_chains::ApplyBraveChains;
    use scripts::modules::battle_execution::Profile;
    use scripts::modules::command_start_gate::CommandStartGate;
    use scripts::prefs::execution_profile::ExecutionProfile;

    fn profile(split: CardPrioritySplit) -> Profile {
        let source = ExecutionProfile {
            skill_command: String::new(),
            card_priority: CardPriorityPerWave::of(
                "WB, WA, WQ, B, A, Q, RB, RA, RQ\nQ, WQ, RQ, A, WA, RA, B, WB, RB\nRA, WA, A, B, WB, RB, Q, WQ, RQ",
            ),
            card_priority_split: split,
            card_priority_style: CardPriorityStyle::Affinity,
            card_priority_styles: vec![
                CardPriorityStyle::Affinity,
                CardPriorityStyle::Affinity,
                CardPriorityStyle::Servant,
                CardPriorityStyle::Affinity,
            ],
            servant_card_priority: ServantCardPriorityPerWave::of("3Q,3A,3B,2Q,2A,2B,1Q,1A,1B")
                .unwrap(),
            use_servant_priority: false,
            use_servant_priorities: vec![false, true, false, true],
            servant_priority: ServantPriorityPerWave::of("2,1,3,4,5,6\n3,1,2,4,5,6").unwrap(),
            rearrange_cards: vec![true, false, true, false, true],
            brave_chains: vec![
                BraveChainEnum::None,
                BraveChainEnum::WithNP,
                BraveChainEnum::Avoid,
                BraveChainEnum::WithNP,
                BraveChainEnum::None,
            ],
        };
        Profile::new(&source).unwrap()
    }

    fn hand() -> Vec<ParsedCard> {
        vec![
            battle::card(
                Face::A,
                TeamSlot::B,
                Some(FieldSlot::B),
                CardTypeEnum::Buster,
                CardAffinityEnum::Weak,
            ),
            battle::card(
                Face::B,
                TeamSlot::A,
                Some(FieldSlot::A),
                CardTypeEnum::Quick,
                CardAffinityEnum::Normal,
            ),
            battle::card(
                Face::C,
                TeamSlot::C,
                Some(FieldSlot::C),
                CardTypeEnum::Arts,
                CardAffinityEnum::Resist,
            ),
            battle::card(
                Face::D,
                TeamSlot::A,
                Some(FieldSlot::A),
                CardTypeEnum::Arts,
                CardAffinityEnum::Normal,
            ),
            battle::card(
                Face::E,
                TeamSlot::B,
                Some(FieldSlot::B),
                CardTypeEnum::Quick,
                CardAffinityEnum::Weak,
            ),
        ]
    }

    #[test]
    fn the_priority_entry_follows_waves_or_run_turns_like_kotlin() {
        let gate = CommandStartGate::new(&battle::battle_config(battle::test_execution_profile()))
            .unwrap();
        let mut nps = LinkedSet::new();
        nps.insert(NP::A);
        let usage = NPUsage::new(nps, 0);
        let mut lines = Vec::new();
        for split in [CardPrioritySplit::Wave, CardPrioritySplit::Turn] {
            let profile = profile(split);
            let mut state: BattleState<()> = BattleState::new(clock::clock());
            for turns in [3, 2, 4, 1, 3] {
                state.next_stage();
                for _ in 0..turns {
                    state.next_turn();
                    state.command_position =
                        Some(gate.position(state.stage(), state.turn(), state.run_total_turns()));
                    let index =
                        profile.priority_index(state.command_stage(), state.command_total_turn());
                    let sorted = profile.priority.sort(&hand(), index).unwrap();
                    let picked = ApplyBraveChains::new()
                        .pick(
                            &sorted,
                            profile.brave_chain_at(index),
                            profile.rearrange_at(index),
                            &usage,
                        )
                        .unwrap();
                    lines.push(format!(
                        "{} stage={} turn={} total={} commandTotalTurn={} index={index} style={} chain={} rearrange={} picked={}",
                        split.name(),
                        state.stage(),
                        state.turn(),
                        state.run_total_turns(),
                        state.command_total_turn(),
                        profile.style_at(index).name(),
                        profile.brave_chain_at(index).name(),
                        profile.rearrange_at(index),
                        picked.iter().map(|c| face_name(c.card)).collect::<String>()
                    ));
                }
            }
        }
        let expected: Vec<String> = trace("priority_index.txt")
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(lines, expected);
    }
}

use std::fs;
use std::path::{Path, PathBuf};

use scripts::enums::brave_chain_enum::BraveChainEnum;
use scripts::enums::card_affinity_enum::CardAffinityEnum;
use scripts::enums::card_priority_style::CardPriorityStyle;
use scripts::enums::card_type_enum::CardTypeEnum;
use scripts::enums::shuffle_cards_enum::ShuffleCardsEnum;
use scripts::images::Images;
use scripts::kotlin::LinkedSet;
use scripts::models::battle::battle_state::BattleState;
use scripts::models::battle::command_position::CommandPosition;
use scripts::models::card_priority_per_wave::CardPriorityPerWave;
use scripts::models::command_card::{Face, NP};
use scripts::models::enemy_target::EnemyTarget;
use scripts::models::field_slot::FieldSlot;
use scripts::models::np_usage::NPUsage;
use scripts::models::parsed_card::ParsedCard;
use scripts::models::servant_card_priority_per_wave::ServantCardPriorityPerWave;
use scripts::models::servant_priority_per_wave::ServantPriorityPerWave;
use scripts::models::team_slot::TeamSlot;
use scripts::modules::apply_brave_chains::ApplyBraveChains;
use scripts::modules::face_card_grouping;
use scripts::modules::face_card_priority::FaceCardPriority;
use scripts::modules::shuffle_checker::ShuffleChecker;

fn trace(name: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../testdata/traces")
        .join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

fn face(c: char) -> Face {
    match c {
        'A' => Face::A,
        'B' => Face::B,
        'C' => Face::C,
        'D' => Face::D,
        'E' => Face::E,
        other => panic!("face {other}"),
    }
}

fn face_name(face: Face) -> char {
    match face {
        Face::A => 'A',
        Face::B => 'B',
        Face::C => 'C',
        Face::D => 'D',
        Face::E => 'E',
    }
}

fn team(c: &str) -> TeamSlot {
    match c {
        "A" => TeamSlot::A,
        "B" => TeamSlot::B,
        "C" => TeamSlot::C,
        "D" => TeamSlot::D,
        "E" => TeamSlot::E,
        "F" => TeamSlot::F,
        "U" => TeamSlot::Unknown,
        other => panic!("team {other}"),
    }
}

fn team_name(slot: TeamSlot) -> &'static str {
    match slot {
        TeamSlot::A => "A",
        TeamSlot::B => "B",
        TeamSlot::C => "C",
        TeamSlot::D => "D",
        TeamSlot::E => "E",
        TeamSlot::F => "F",
        TeamSlot::Unknown => "U",
    }
}

fn field(c: &str) -> Option<FieldSlot> {
    match c {
        "A" => Some(FieldSlot::A),
        "B" => Some(FieldSlot::B),
        "C" => Some(FieldSlot::C),
        "-" => None,
        other => panic!("field {other}"),
    }
}

fn card_type(name: &str) -> CardTypeEnum {
    match name {
        "Buster" => CardTypeEnum::Buster,
        "Arts" => CardTypeEnum::Arts,
        "Quick" => CardTypeEnum::Quick,
        "Unknown" => CardTypeEnum::Unknown,
        other => panic!("type {other}"),
    }
}

fn affinity(name: &str) -> CardAffinityEnum {
    match name {
        "Weak" => CardAffinityEnum::Weak,
        "Normal" => CardAffinityEnum::Normal,
        "Resist" => CardAffinityEnum::Resist,
        other => panic!("affinity {other}"),
    }
}

fn value<'a>(line: &'a str, prefix: &str) -> &'a str {
    line.strip_prefix(prefix)
        .unwrap_or_else(|| panic!("{line:?} does not start with {prefix:?}"))
}

fn faces_text(cards: &[ParsedCard]) -> String {
    cards.iter().map(|card| face_name(card.card)).collect()
}

#[test]
fn images_equal_the_kotlin_enum() {
    let expected = trace("images.txt");
    let actual: String = Images::ENTRIES
        .iter()
        .map(|image| format!("{image:?} {} {}\n", image.path(), image.masked()))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn card_selection_equals_kotlin() {
    let text = trace("card_selection.txt");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len() % 13, 0);
    let mut cases = 0;
    for chunk in lines.chunks(13) {
        let name = chunk[0];
        let hand: Vec<ParsedCard> = value(chunk[1], "hand ")
            .split(' ')
            .map(|item| {
                let parts: Vec<&str> = item.split(':').collect();
                ParsedCard {
                    affinity: affinity(parts[4]),
                    is_stunned: parts[5] == "true",
                    ..ParsedCard::new(
                        face(parts[0].chars().next().unwrap()),
                        team(parts[1]),
                        field(parts[2]),
                        card_type(parts[3]),
                    )
                }
            })
            .collect();
        let priority =
            CardPriorityPerWave::of(&value(chunk[2], "priority ").replace('|', "\n")).unwrap();
        let servant =
            ServantPriorityPerWave::of(&value(chunk[3], "servant ").replace('|', "\n")).unwrap();
        let styles: Vec<CardPriorityStyle> = value(chunk[4], "styles ")
            .split(',')
            .filter(|part| !part.is_empty())
            .map(|part| CardPriorityStyle::from_name(part).unwrap())
            .collect();
        let flags: Vec<bool> = value(chunk[5], "flags ")
            .split(',')
            .filter(|part| !part.is_empty())
            .map(|part| part == "true")
            .collect();
        let keys =
            ServantCardPriorityPerWave::of(&value(chunk[6], "keys ").replace('|', "\n")).unwrap();
        let stage: i32 = value(chunk[7], "stage ").parse().unwrap();
        let words: Vec<&str> = chunk[8].split(' ').collect();
        let chain = BraveChainEnum::from_name(words[1]).unwrap();
        let rearrange = words[3] == "true";
        let nps: LinkedSet<NP> = words[5]
            .chars()
            .map(|c| match c {
                '4' => NP::A,
                '5' => NP::B,
                '6' => NP::C,
                other => panic!("np {other}"),
            })
            .collect();
        let before: i32 = words[7].parse().unwrap();
        let usage = NPUsage::new(nps, before);

        let sorter = FaceCardPriority::new(priority, servant, styles, flags, keys);
        let sorted = sorter.sort(&hand, stage).unwrap();
        let picked = ApplyBraveChains::new()
            .pick(&sorted, chain, rearrange, &usage)
            .unwrap();
        let checker = ShuffleChecker::new();
        let shuffle: Vec<String> = ShuffleCardsEnum::ENTRIES
            .iter()
            .map(|mode| {
                format!(
                    "{}:{}",
                    mode.name(),
                    checker.should_shuffle(*mode, &hand, &usage)
                )
            })
            .collect();

        let actual = [
            format!(
                "= style {} servantPriority {}",
                sorter.style_at(stage).name(),
                sorter.use_servant_priority_at(stage)
            ),
            format!("= sorted {}", faces_text(&sorted)),
            format!("= picked {}", faces_text(&picked)),
            format!("= shuffle {}", shuffle.join(" ")),
        ];
        assert_eq!(actual.as_slice(), &chunk[9..13], "{name}");
        cases += 1;
    }
    assert_eq!(cases, 600);
}

#[test]
fn face_card_grouping_equals_kotlin() {
    let text = trace("face_card_grouping.txt");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len() % 5, 0);
    let slots = [TeamSlot::A, TeamSlot::B, TeamSlot::C, TeamSlot::D];
    let mut cases = 0;
    for chunk in lines.chunks(5) {
        let words: Vec<&str> = chunk[1].split(' ').collect();
        let cards: Vec<Face> = words[1].chars().map(face).collect();
        let support = match words[3] {
            "-" => None,
            other => Some(team(other)),
        };
        let tagged: Vec<Face> = match words[5] {
            "-" => Vec::new(),
            other => other.chars().map(face).collect(),
        };
        let owned: Vec<TeamSlot> = match words[7] {
            "-" => Vec::new(),
            other => other.chars().map(|c| team(&c.to_string())).collect(),
        };
        let usable = words[9] == "true";
        let table: Vec<(Face, Vec<f64>)> = value(chunk[2], "scores ")
            .split(' ')
            .map(|item| {
                let (card, scores) = item.split_once(':').unwrap();
                (
                    face(card.chars().next().unwrap()),
                    scores.split(',').map(|s| s.parse().unwrap()).collect(),
                )
            })
            .collect();

        let mut calls: Vec<String> = Vec::new();
        let result =
            face_card_grouping::group(&cards, support, &tagged, &owned, usable, |card, servant| {
                calls.push(format!("{}{}", face_name(card), team_name(servant)));
                let row = &table.iter().find(|(c, _)| *c == card).unwrap().1;
                row[slots.iter().position(|s| *s == servant).unwrap()]
            });

        let calls_text = if calls.is_empty() {
            "-".to_string()
        } else {
            calls.join(" ")
        };
        let groups: Vec<String> = result
            .iter()
            .map(|(servant, faces)| {
                format!(
                    "{}:{}",
                    team_name(*servant),
                    faces.iter().map(|f| face_name(*f)).collect::<String>()
                )
            })
            .collect();
        let groups_text = if groups.is_empty() {
            "-".to_string()
        } else {
            groups.join(" ")
        };
        assert_eq!(
            [
                format!("= calls {calls_text}"),
                format!("= groups {groups_text}")
            ]
            .as_slice(),
            &chunk[3..5],
            "{}",
            chunk[0]
        );
        cases += 1;
    }
    assert_eq!(cases, 400);
}

fn state_line(step: &str, state: &BattleState<()>) -> String {
    let chosen = state.chosen_target().map_or("-".to_string(), |target| {
        target.auto_skill_code().to_string()
    });
    format!(
        "{step} runs={} stage={} turn={} runTotalTurns={} commandStage={} commandTurn={} commandTotalTurn={} shuffled={} hakuno={} chosen={chosen} maxTurns={} minTurns={} averageTurns={}",
        state.runs(),
        state.stage(),
        state.turn(),
        state.run_total_turns(),
        state.command_stage(),
        state.command_turn(),
        state.command_total_turn(),
        state.shuffled(),
        state.hakuno_shuffled_this_turn,
        state.max_turns_per_run(),
        state.min_turns_per_run(),
        state.average_turns_per_run(),
    )
}

fn normalize(line: &str) -> String {
    line.split(' ')
        .map(|word| match word.strip_prefix("averageTurns=") {
            Some(number) => format!("averageTurns={}", number.parse::<f64>().unwrap()),
            None => word.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn battle_state_equals_kotlin() {
    let mut state: BattleState<()> = BattleState::new(clock::clock());
    let mut lines = Vec::new();
    lines.push(state_line("new", &state));
    state.next_stage();
    lines.push(state_line("nextStage", &state));
    state.next_turn();
    lines.push(state_line("nextTurn", &state));
    state.hakuno_shuffled_this_turn = true;
    state.set_shuffled(true);
    lines.push(state_line("flags", &state));
    state.command_position = Some(CommandPosition::new(0, 0, 0));
    lines.push(state_line("position", &state));
    state.next_turn();
    lines.push(state_line("nextTurn", &state));
    state.set_chosen_target(Some(EnemyTarget::B));
    lines.push(state_line("target", &state));
    state.next_stage();
    lines.push(state_line("nextStage", &state));
    state.command_position = Some(CommandPosition::new(1, 0, 2));
    lines.push(state_line("position", &state));
    state.next_turn();
    lines.push(state_line("nextTurn", &state));
    state.next_run();
    lines.push(state_line("nextRun", &state));
    state.next_stage();
    lines.push(state_line("nextStage", &state));
    state.next_turn();
    lines.push(state_line("nextTurn", &state));
    state.abandon_run();
    lines.push(state_line("abandonRun", &state));
    state.next_stage();
    lines.push(state_line("nextStage", &state));
    for _ in 0..4 {
        state.next_turn();
        lines.push(state_line("nextTurn", &state));
    }
    state.next_run();
    lines.push(state_line("nextRun", &state));
    state.next_stage();
    lines.push(state_line("nextStage", &state));
    state.next_turn();
    lines.push(state_line("nextTurn", &state));
    state.next_run();
    lines.push(state_line("nextRun", &state));
    state.next_run();
    lines.push(state_line("nextRun", &state));

    let expected: Vec<String> = trace("battle_state.txt").lines().map(normalize).collect();
    let actual: Vec<String> = lines.iter().map(|line| normalize(line)).collect();
    assert_eq!(actual, expected);
}
