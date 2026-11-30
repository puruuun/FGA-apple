use crate::models::command_card::Face;
use crate::models::team_slot::TeamSlot;

pub const MIN_FACE_SCORE: f64 = 0.5;

pub const SAME_FACE_SCORE: f64 = 0.99;

pub const SUPPORT_TAG_SIMILARITY: f64 = 0.7;

pub const LOG_SCORE_FLOOR: f64 = 0.3;

pub fn best_score(mut scores: impl Iterator<Item = f64>) -> f64 {
    scores.next().unwrap_or(0.0)
}

pub fn support_face_usable(scores_against_owned: &[f64]) -> bool {
    !scores_against_owned
        .iter()
        .any(|score| *score >= SAME_FACE_SCORE)
}

pub type Grouping = Vec<(TeamSlot, Vec<Face>)>;

fn put(result: &mut Grouping, servant: TeamSlot, faces: Vec<Face>) {
    match result.iter_mut().find(|(slot, _)| *slot == servant) {
        Some((_, existing)) => {
            for face in faces {
                if !existing.contains(&face) {
                    existing.push(face);
                }
            }
        }
        None => result.push((servant, faces)),
    }
}

pub fn group(
    cards: &[Face],
    support_slot: Option<TeamSlot>,
    support_tagged: &[Face],
    owned_on_field: &[TeamSlot],
    support_face_usable: bool,
    mut score: impl FnMut(Face, TeamSlot) -> f64,
) -> Grouping {
    let mut result: Grouping = Vec::new();

    let mut tagged: Vec<Face> = Vec::new();
    if support_slot.is_some() {
        for card in cards {
            if support_tagged.contains(card) && !tagged.contains(card) {
                tagged.push(*card);
            }
        }
    }
    if let Some(support) = support_slot {
        result.push((support, tagged.clone()));
    }

    let mut candidates: Vec<TeamSlot> = owned_on_field
        .iter()
        .copied()
        .filter(|slot| Some(*slot) != support_slot)
        .collect();
    if let Some(support) = support_slot.filter(|_| support_face_usable) {
        candidates.push(support);
    }

    let mut remaining: Vec<Face> = Vec::new();
    for card in cards {
        if !tagged.contains(card) && !remaining.contains(card) {
            remaining.push(*card);
        }
    }

    let mut groups: Vec<(Option<TeamSlot>, Vec<Face>)> = Vec::new();
    for card in remaining {
        let mut best: Option<(TeamSlot, f64)> = None;
        for candidate in &candidates {
            let value = score(card, *candidate);
            if value >= MIN_FACE_SCORE && best.is_none_or(|(_, top)| value > top) {
                best = Some((*candidate, value));
            }
        }
        let servant = best.map(|(slot, _)| slot);
        match groups.iter_mut().find(|(key, _)| *key == servant) {
            Some((_, faces)) => faces.push(card),
            None => groups.push((servant, vec![card])),
        }
    }

    for (servant, group) in groups {
        if let Some(servant) = servant {
            put(&mut result, servant, group);
        }
    }

    result
}
