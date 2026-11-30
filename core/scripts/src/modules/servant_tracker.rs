use std::time::Duration;

use automata::{AutomataApi, AutomataError, Pattern};

use super::face_card_check_policy::{self, FaceCardCheckDecision};
use super::face_card_grouping;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::{FaceCardReading, ScriptLog};
use crate::images::Images;
use crate::models::command_card::Face;
use crate::models::field_slot::FieldSlot;
use crate::models::order_change_member::{Starting, Sub};
use crate::models::team_slot::TeamSlot;
use crate::prefs::battle_config::BattleConfig;
use crate::script_error::{ScriptError, ScriptResult};

#[derive(Debug, Clone, PartialEq)]
pub struct LinkedMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K: PartialEq + Copy, V> LinkedMap<K, V> {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn get(&self, key: K) -> Option<&V> {
        self.entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        self.entries
            .iter_mut()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    }

    pub fn contains_key(&self, key: K) -> bool {
        self.get(key).is_some()
    }

    pub fn put(&mut self, key: K, value: V) {
        match self.get_mut(key) {
            Some(existing) => *existing = value,
            None => self.entries.push((key, value)),
        }
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        let index = self.entries.iter().position(|(k, _)| *k == key)?;
        Some(self.entries.remove(index).1)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (K, &V)> {
        self.entries.iter().map(|(k, v)| (*k, v))
    }

    pub fn keys(&self) -> impl Iterator<Item = K> + '_ {
        self.entries.iter().map(|(k, _)| *k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.entries.iter().map(|(_, v)| v)
    }
}

impl<K: PartialEq + Copy, V> Default for LinkedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TeamSlotData<P> {
    pub check_image: Vec<P>,
    pub skills: Vec<P>,
}

pub struct ServantTracker<P> {
    servant_queue: Vec<TeamSlot>,
    deployed: LinkedMap<FieldSlot, TeamSlot>,
    pub face_card_check: FaceCardCheckDecision,
    pub check_images: LinkedMap<TeamSlot, TeamSlotData<P>>,
    support_slot: Option<TeamSlot>,
    face_card_images: LinkedMap<TeamSlot, Vec<P>>,
    support_face_usable: bool,
    last_logged_support_face_decision: Option<bool>,
}

fn kotlin_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        b
    } else if a >= b {
        a
    } else {
        b
    }
}

fn quarter_second() -> Duration {
    Duration::from_millis(250)
}

impl<P: Pattern> ServantTracker<P> {
    pub fn new<A: AutomataApi<Pattern = P>>(
        fgo: &FgoAutomataApi<'_, A>,
        battle_config: &BattleConfig,
    ) -> ScriptResult<Self> {
        let face_card_check = face_card_check_policy::decide_config(battle_config)?;
        let mut tracker = Self {
            servant_queue: Vec::new(),
            deployed: LinkedMap::new(),
            face_card_check,
            check_images: LinkedMap::new(),
            support_slot: None,
            face_card_images: LinkedMap::new(),
            support_face_usable: false,
            last_logged_support_face_decision: None,
        };
        tracker.next_run();
        fgo.messages.log(ScriptLog::FaceCardCheck(
            tracker.face_card_check.to_log_text(),
        ));
        Ok(tracker)
    }

    pub fn deployed(&self) -> &LinkedMap<FieldSlot, TeamSlot> {
        &self.deployed
    }

    pub fn face_card_check_enabled(&self) -> bool {
        self.face_card_check.enabled
    }

    pub fn next_run(&mut self) {
        self.servant_queue.clear();
        self.servant_queue
            .extend([TeamSlot::D, TeamSlot::E, TeamSlot::F]);

        self.deployed.clear();
        self.deployed.put(FieldSlot::A, TeamSlot::A);
        self.deployed.put(FieldSlot::B, TeamSlot::B);
        self.deployed.put(FieldSlot::C, TeamSlot::C);
    }

    fn init<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
        team_slot: TeamSlot,
        slot: FieldSlot,
    ) -> ScriptResult<()> {
        fgo.messages.log(ScriptLog::ServantEnteredSlot {
            servant: team_slot,
            slot,
        });

        let is_support = fgo.api.use_same_snap_in(|| -> ScriptResult<bool> {
            let is_support = self.is_support(fgo, slot)?;

            if !self.check_images.contains_key(team_slot) || is_support {
                let check_image = fgo.api.get_pattern(
                    fgo.locations.battle.servant_change_check_region(slot)?,
                    &format!("Servant {team_slot}"),
                )?;
                let mut skills = Vec::new();
                for (index, skill) in slot.skills().iter().enumerate() {
                    skills.push(fgo.api.get_pattern(
                        fgo.locations.battle.image_region(*skill)?,
                        &format!("Servant {team_slot} S{}", index + 1),
                    )?);
                }
                self.check_images.put(
                    team_slot,
                    TeamSlotData {
                        check_image: vec![check_image],
                        skills,
                    },
                );
            }
            Ok(is_support)
        })?;

        if self.support_slot.is_none() && is_support {
            self.support_slot = Some(team_slot);
        }

        if is_support {
            if Some(team_slot) == self.support_slot {
                self.face_card_images.remove(team_slot);
                self.support_face_usable = false;
                self.last_logged_support_face_decision = None;
                self.init_face_card(fgo, team_slot, slot, false)?;
            }
        } else {
            self.init_face_card(fgo, team_slot, slot, false)?;
        }
        Ok(())
    }

    fn match_score(a: &P, b: &P) -> Result<f64, AutomataError> {
        let mut scores = Vec::new();
        if let Some(first) = a.find_matches(b, 0.0)?.next() {
            scores.push(first?.score);
        }
        Ok(face_card_grouping::best_score(scores.into_iter()))
    }

    fn refresh_support_face_decision<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        let Some(support) = self.support_slot else {
            return Ok(());
        };
        let Some(support_images) = self.face_card_images.get(support) else {
            return Ok(());
        };
        if support_images.is_empty() {
            return Ok(());
        }

        let mut owned_scores: Vec<(TeamSlot, f64)> = Vec::new();
        for (owner, images) in self.face_card_images.iter() {
            if owner == support {
                continue;
            }
            for owned in images {
                let mut best: Option<f64> = None;
                for image in support_images {
                    let score = Self::match_score(image, owned)?;
                    best = Some(best.map_or(score, |top| kotlin_max(top, score)));
                }
                owned_scores.push((owner, best.unwrap_or(0.0)));
            }
        }

        let scores: Vec<f64> = owned_scores.iter().map(|(_, s)| *s).collect();
        self.support_face_usable = face_card_grouping::support_face_usable(&scores);

        if self.last_logged_support_face_decision != Some(self.support_face_usable) {
            self.last_logged_support_face_decision = Some(self.support_face_usable);
            let mut best: Option<(TeamSlot, f64)> = None;
            for (owner, score) in &owned_scores {
                if best.is_none_or(|(_, top)| *score > top) {
                    best = Some((*owner, *score));
                }
            }
            fgo.messages.log(ScriptLog::SupportFaceDecision {
                support,
                usable: self.support_face_usable,
                same_face_servant: best.map(|(owner, _)| owner),
                best_owned_score: best.map(|(_, score)| score),
                owned_scores,
            });
        }
        Ok(())
    }

    fn init_face_card<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
        team_slot: TeamSlot,
        slot: FieldSlot,
        add_another_image: bool,
    ) -> ScriptResult<()> {
        if !self.face_card_check_enabled()
            || (!add_another_image && self.face_card_images.contains_key(team_slot))
        {
            return Ok(());
        }

        let battle = &fgo.locations.battle;
        fgo.api.click(battle.servant_open_details_click(slot), 1)?;
        fgo.api.click(battle.servant_details_info_click, 1)?;

        fgo.api.wait(quarter_second(), true)?;

        let image = fgo.api.get_pattern(
            battle.servant_details_face_card_region,
            &format!("Face {team_slot}"),
        )?;

        fgo.api.click(battle.extra_info_window_close_click, 1)?;

        match self.face_card_images.get_mut(team_slot) {
            Some(images) => images.push(image),
            None => self.face_card_images.put(team_slot, vec![image]),
        }

        fgo.api.wait(quarter_second(), true)?;

        self.refresh_support_face_decision(fgo)
    }

    fn check<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
        slot: FieldSlot,
    ) -> ScriptResult<()> {
        let battle = &fgo.locations.battle;
        if !fgo.api.exists(
            battle.servant_present_region(slot)?,
            &*fgo.images.get(Images::ServantExist, None)?,
            Duration::ZERO,
            Some(0.70),
        )? {
            self.deployed.remove(slot);
            self.servant_queue.clear();
            return Ok(());
        }

        let Some(team_slot) = self.deployed.get(slot).copied() else {
            return Ok(());
        };
        if team_slot == TeamSlot::Unknown {
            return Ok(());
        }

        let Some(data) = self.check_images.get(team_slot) else {
            return self.init(fgo, team_slot, slot);
        };

        let region = battle.servant_change_check_region(slot)?;
        let mut is_different_servant = true;
        for image in &data.check_image {
            if fgo.api.contains(region, image)? {
                is_different_servant = false;
                break;
            }
        }
        let is_support = self.is_support(fgo, slot)?;
        let was_support = self.support_slot == Some(team_slot);

        if was_support && is_support && is_different_servant {
            self.init(fgo, team_slot, slot)?;
        } else if is_different_servant || (was_support != is_support) {
            let new_team_slot = if self.servant_queue.is_empty() {
                None
            } else {
                Some(self.servant_queue.remove(0))
            };

            match new_team_slot {
                Some(new_team_slot) => {
                    self.deployed.put(slot, new_team_slot);
                    self.init(fgo, new_team_slot, slot)?;
                }
                None => {
                    self.deployed.put(slot, TeamSlot::Unknown);

                    fgo.messages.log(ScriptLog::ServantEnteredSlot {
                        servant: TeamSlot::Unknown,
                        slot,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn begin_turn<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        for slot in FieldSlot::LIST {
            self.check(fgo, slot)?;
        }
        Ok(())
    }

    pub fn order_changed<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
        starting: Starting,
        sub: Sub,
    ) -> ScriptResult<()> {
        let starting_slot = match starting {
            Starting::A => FieldSlot::A,
            Starting::B => FieldSlot::B,
            Starting::C => FieldSlot::C,
        };
        let sub_index =
            i32::from(sub.auto_skill_code() as u8) - i32::from(Sub::A.auto_skill_code() as u8);

        if let Ok(index) = usize::try_from(sub_index)
            && index < self.servant_queue.len()
            && let Some(swap_out) = self.deployed.get(starting_slot).copied()
        {
            self.deployed.put(starting_slot, self.servant_queue[index]);
            self.servant_queue[index] = swap_out;

            self.check(fgo, starting_slot)?;
        }
        Ok(())
    }

    pub fn face_cards_grouped_by_servant<A: AutomataApi<Pattern = P>>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<face_card_grouping::Grouping> {
        if !self.face_card_check_enabled() {
            return Ok(Vec::new());
        }

        let cards = Face::LIST;
        let on_field_support = self
            .support_slot
            .filter(|support| self.deployed.values().any(|team| team == support));

        let mut tag_scores: Vec<(Face, Option<f64>)> = Vec::new();
        if on_field_support.is_some() {
            let support_image = fgo.images.get(Images::Support, None)?;
            for card in cards {
                let found = fgo.api.find(
                    fgo.locations.attack.support_check_region(card)?,
                    &support_image,
                    Some(face_card_grouping::LOG_SCORE_FLOOR),
                )?;
                tag_scores.push((card, found.map(|m| m.score)));
            }
        }

        let support_tagged: Vec<Face> = tag_scores
            .iter()
            .filter(|(_, score)| {
                score.is_some_and(|s| s >= face_card_grouping::SUPPORT_TAG_SIMILARITY)
            })
            .map(|(card, _)| *card)
            .collect();

        let owned_on_field: Vec<TeamSlot> = self
            .face_card_images
            .keys()
            .filter(|team| {
                Some(*team) != self.support_slot && self.deployed.values().any(|t| t == team)
            })
            .collect();

        let mut face_scores: Vec<(Face, Vec<(TeamSlot, f64)>)> = Vec::new();
        let mut failure: Option<ScriptError> = None;

        let support_face_usable = self.support_face_usable
            && on_field_support.is_some()
            && on_field_support.is_some_and(|s| self.face_card_images.contains_key(s));

        let result = face_card_grouping::group(
            &cards,
            on_field_support,
            &support_tagged,
            &owned_on_field,
            support_face_usable,
            |card, servant| {
                if failure.is_some() {
                    return 0.0;
                }
                let score = match self.servant_face_score(fgo, card, servant) {
                    Ok(score) => score,
                    Err(error) => {
                        failure = Some(error);
                        0.0
                    }
                };
                match face_scores.iter_mut().find(|(c, _)| *c == card) {
                    Some((_, scores)) => match scores.iter_mut().find(|(t, _)| *t == servant) {
                        Some(entry) => entry.1 = score,
                        None => scores.push((servant, score)),
                    },
                    None => face_scores.push((card, vec![(servant, score)])),
                }
                score
            },
        );
        if let Some(error) = failure {
            return Err(error);
        }

        let readings = cards
            .iter()
            .map(|card| FaceCardReading {
                card: *card,
                tag_score: tag_scores
                    .iter()
                    .find(|(c, _)| c == card)
                    .and_then(|(_, s)| *s),
                face_scores: face_scores
                    .iter()
                    .find(|(c, _)| c == card)
                    .map(|(_, s)| s.clone())
                    .unwrap_or_default(),
                servant: result
                    .iter()
                    .find(|(_, faces)| faces.contains(card))
                    .map(|(servant, _)| *servant),
            })
            .collect();
        fgo.messages.log(ScriptLog::FaceCardReadings {
            readings,
            support: on_field_support,
        });

        for (servant, faces) in &result {
            fgo.messages.log(ScriptLog::CardsBelongToServant {
                cards: faces.clone(),
                servant: *servant,
                is_support: Some(*servant) == self.support_slot,
            });
        }

        Ok(result)
    }

    fn servant_face_score<A: AutomataApi<Pattern = P>>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        card: Face,
        servant: TeamSlot,
    ) -> ScriptResult<f64> {
        let Some(images) = self.face_card_images.get(servant) else {
            return Ok(0.0);
        };
        let region = fgo.locations.attack.servant_match_region(card)?;
        let mut best: Option<f64> = None;
        for image in images {
            let score = fgo
                .api
                .find(region, image, Some(face_card_grouping::LOG_SCORE_FLOOR))?
                .map_or(0.0, |m| m.score);
            best = Some(best.map_or(score, |top| kotlin_max(top, score)));
        }
        Ok(best.unwrap_or(0.0))
    }

    pub fn melusine_changed_ascension<A: AutomataApi<Pattern = P>>(
        &mut self,
        fgo: &FgoAutomataApi<'_, A>,
        field_slot: FieldSlot,
    ) -> ScriptResult<()> {
        let Some(team_slot) = self.deployed.get(field_slot).copied() else {
            return Err(ScriptError::Model(
                crate::models::model_error::ModelError::NoSuchElement(
                    "NullPointerException".to_string(),
                ),
            ));
        };
        let needs_second = self
            .check_images
            .get(team_slot)
            .is_some_and(|data| data.check_image.len() == 1);
        if needs_second {
            let image = fgo.api.get_pattern(
                fgo.locations
                    .battle
                    .servant_change_check_region(field_slot)?,
                "Melusine Asc3",
            )?;
            if let Some(data) = self.check_images.get_mut(team_slot) {
                data.check_image.push(image);
            }

            self.init_face_card(fgo, team_slot, field_slot, true)?;
        }
        Ok(())
    }

    fn is_support<A: AutomataApi<Pattern = P>>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        slot: FieldSlot,
    ) -> ScriptResult<bool> {
        Ok(fgo.api.contains(
            fgo.locations
                .battle
                .servant_change_support_check_region(slot)?,
            &*fgo.images.get(Images::ServantCheckSupport, None)?,
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::kotlin_max;

    #[test]
    fn kotlin_max_follows_kotlin_max_of() {
        assert!(kotlin_max(f64::NAN, 1.0).is_nan());
        assert!(kotlin_max(1.0, f64::NAN).is_nan());
        assert!(kotlin_max(f64::NAN, f64::NAN).is_nan());
        for (a, b) in [(-0.0, 0.0), (0.0, -0.0)] {
            let max = kotlin_max(a, b);
            assert!(max == 0.0 && max.is_sign_positive(), "{a} {b} {max}");
        }
        let both_negative = kotlin_max(-0.0, -0.0);
        assert!(both_negative == 0.0 && both_negative.is_sign_negative());
        assert_eq!(kotlin_max(1.0, 2.0), 2.0);
        assert_eq!(kotlin_max(2.0, 1.0), 2.0);
    }
}
