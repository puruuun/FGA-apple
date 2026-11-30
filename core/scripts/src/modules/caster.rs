use std::cell::Cell;
use std::time::Duration;

use automata::{AutomataApi, Location, Pattern};

use super::servant_tracker::ServantTracker;
use crate::entrypoints::auto_battle::ExitReason;
use crate::enums::spam_enum::SpamEnum;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::models::auto_skill_action::OrderChange;
use crate::models::battle::battle_state::BattleState;
use crate::models::command_card::{CommandCard, Face, NP};
use crate::models::enemy_target::EnemyTarget;
use crate::models::field_slot::FieldSlot;
use crate::models::order_change_member::OrderChangeMember;
use crate::models::servant_target::ServantTarget;
use crate::models::skill::{CommandSpell, Master, Servant, Skill};
use crate::script_error::ScriptResult;

pub const DEFAULT_ANIMATION_TIMEOUT: Duration = Duration::from_secs(5);
const LONG_ANIMATION_TIMEOUT: Duration = Duration::from_secs(15);

fn half_second() -> Duration {
    Duration::from_millis(500)
}

fn short_wait() -> Duration {
    Duration::from_millis(300)
}

pub trait CasterOps<A: AutomataApi> {
    fn can_spam(&self, spam: SpamEnum, state: &BattleState<A::Pattern>) -> bool;

    fn wait_for_animation_to_finish(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        timeout: Duration,
    ) -> ScriptResult<()>;

    fn cast_servant_skill(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: Servant,
        targets: &[ServantTarget],
    ) -> ScriptResult<()>;

    fn cast_master_skill(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: Master,
        target: Option<ServantTarget>,
    ) -> ScriptResult<()>;

    fn cast_command_spell(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: CommandSpell,
        target: Option<ServantTarget>,
    ) -> ScriptResult<()>;

    fn order_change(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        action: &OrderChange,
    ) -> ScriptResult<()>;

    fn select_enemy_target(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        enemy: EnemyTarget,
    ) -> ScriptResult<()>;

    fn use_np(&self, fgo: &FgoAutomataApi<'_, A>, np: NP) -> ScriptResult<()>;

    fn use_face(&self, fgo: &FgoAutomataApi<'_, A>, card: Face) -> ScriptResult<()>;
}

#[derive(Debug, Default)]
pub struct Caster {
    skill_confirmation: Cell<Option<bool>>,
}

impl Caster {
    pub fn new() -> Self {
        Self::default()
    }

    fn confirm_command_spell<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<bool> {
        Ok(fgo.api.exists(
            fgo.locations.battle.master.cancel_command_spell_region,
            &*fgo.images.get(Images::Cancel, None)?,
            Duration::from_secs(2),
            None,
        )?)
    }

    fn confirm_skill_use<A: AutomataApi>(&self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        if self.skill_confirmation.get().is_none() {
            let found = fgo.api.exists(
                fgo.locations.battle.skill_use_region,
                &*fgo.images.get(Images::SkillUse, None)?,
                half_second(),
                None,
            )?;
            self.skill_confirmation.set(Some(found));
        }
        if self.skill_confirmation.get() == Some(true) {
            fgo.api.click(fgo.locations.battle.skill_ok_click, 1)?;
        }
        Ok(())
    }

    fn cast_skill<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: Skill,
        targets: &[ServantTarget],
    ) -> ScriptResult<()>
    where
        A::Pattern: Pattern,
    {
        let location = match skill {
            Skill::Master(master) => fgo.locations.battle.master.locate_master(master)?,
            Skill::Servant(servant) => fgo.locations.battle.locate_skill(servant),
            Skill::CommandSpell(spell) => fgo.locations.battle.master.locate_command_spell(spell),
        };
        fgo.api.click(location, 1)?;

        if let Skill::CommandSpell(_) = skill {
            fgo.api.wait(half_second(), true)?;
            if self.confirm_command_spell(fgo)? {
                fgo.api.click(fgo.locations.battle.skill_ok_click, 1)?;
            } else {
                return Err(ExitReason::OutOfCommandSpells.into());
            }

            fgo.api.wait(half_second(), true)?;
        } else {
            self.confirm_skill_use(fgo)?;
        }

        for target in targets {
            fgo.api.wait(fgo.prefs.skill_delay(), true)?;

            self.select_skill_target(fgo, tracker, *target)?;
        }

        fgo.api
            .click(fgo.locations.battle.extra_info_window_close_click, 1)?;

        if targets.contains(&ServantTarget::Transform) {
            self.wait_for_animation(fgo, LONG_ANIMATION_TIMEOUT)?;
            let slot = match skill {
                Skill::Servant(Servant::B3) => FieldSlot::B,
                Skill::Servant(Servant::C3) => FieldSlot::C,
                _ => FieldSlot::A,
            };
            tracker.melusine_changed_ascension(fgo, slot)?;
        } else {
            self.wait_for_animation(fgo, DEFAULT_ANIMATION_TIMEOUT)?;
        }
        Ok(())
    }

    fn wait_for_animation<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        timeout: Duration,
    ) -> ScriptResult<()> {
        let image = fgo.images.get(Images::BattleScreen, None)?;
        let region = fgo.locations.battle.screen_check_region;
        fgo.api
            .wait_vanish(region, &image, Duration::from_secs(2), None)?;
        fgo.api.exists(region, &image, timeout, None)?;
        Ok(())
    }

    pub fn select_skill_target<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &ServantTracker<A::Pattern>,
        target: ServantTarget,
    ) -> ScriptResult<()>
    where
        A::Pattern: Pattern,
    {
        let actual_target = match target {
            ServantTarget::A | ServantTarget::B | ServantTarget::C => {
                let deployed = tracker.deployed();
                match deployed.len() {
                    1 => ServantTarget::B,
                    2 => match target {
                        ServantTarget::A => ServantTarget::Left,
                        ServantTarget::C => ServantTarget::Right,
                        _ => {
                            if !deployed.contains_key(FieldSlot::A) {
                                ServantTarget::Left
                            } else if !deployed.contains_key(FieldSlot::C) {
                                ServantTarget::Right
                            } else {
                                ServantTarget::Left
                            }
                        }
                    },
                    _ => target,
                }
            }
            other => other,
        };

        if let Some(location) = fgo.locations.battle.locate_servant_target(actual_target) {
            fgo.api.click(location, 1)?;
        }
        Ok(())
    }

    fn open_command_spell_menu<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        fgo.api
            .click(fgo.locations.battle.master.command_spell_click, 1)?;

        fgo.api.wait(half_second(), true)?;
        Ok(())
    }

    fn open_master_skill_menu<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
    ) -> ScriptResult<()> {
        fgo.api
            .click(fgo.locations.battle.master.master_skill_open_click()?, 1)?;

        fgo.api.wait(fgo.prefs.master_skill_menu_delay(), true)?;
        Ok(())
    }
}

impl<A: AutomataApi> CasterOps<A> for Caster
where
    A::Pattern: Pattern,
{
    fn can_spam(&self, spam: SpamEnum, state: &BattleState<A::Pattern>) -> bool {
        let we_can_spam = spam == SpamEnum::Spam;
        let we_are_in_danger = spam == SpamEnum::Danger && state.chosen_target().is_some();

        we_can_spam || we_are_in_danger
    }

    fn wait_for_animation_to_finish(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        timeout: Duration,
    ) -> ScriptResult<()> {
        self.wait_for_animation(fgo, timeout)
    }

    fn cast_servant_skill(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: Servant,
        targets: &[ServantTarget],
    ) -> ScriptResult<()> {
        self.cast_skill(fgo, tracker, Skill::Servant(skill), targets)
    }

    fn cast_master_skill(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: Master,
        target: Option<ServantTarget>,
    ) -> ScriptResult<()> {
        self.open_master_skill_menu(fgo)?;

        let targets: Vec<ServantTarget> = target.into_iter().collect();
        self.cast_skill(fgo, tracker, Skill::Master(skill), &targets)
    }

    fn cast_command_spell(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        skill: CommandSpell,
        target: Option<ServantTarget>,
    ) -> ScriptResult<()> {
        self.open_command_spell_menu(fgo)?;

        let targets: Vec<ServantTarget> = target.into_iter().collect();
        self.cast_skill(fgo, tracker, Skill::CommandSpell(skill), &targets)
    }

    fn order_change(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &mut ServantTracker<A::Pattern>,
        action: &OrderChange,
    ) -> ScriptResult<()> {
        self.open_master_skill_menu(fgo)?;

        fgo.api
            .click(fgo.locations.battle.master.locate_master(Master::C)?, 1)?;

        self.confirm_skill_use(fgo)?;

        fgo.api.wait(short_wait(), true)?;

        let battle = &fgo.locations.battle;
        fgo.api.click(
            battle.locate_order_change_member(OrderChangeMember::Starting(action.starting)),
            1,
        )?;
        fgo.api.click(
            battle.locate_order_change_member(OrderChangeMember::Sub(action.sub)),
            1,
        )?;

        fgo.api.wait(short_wait(), true)?;

        fgo.api.click(battle.order_change_ok_click, 1)?;

        fgo.api.wait(short_wait(), true)?;
        fgo.api.click(battle.extra_info_window_close_click, 1)?;

        self.wait_for_animation(fgo, LONG_ANIMATION_TIMEOUT)?;

        fgo.api.wait(Duration::from_secs(1), true)?;

        tracker.order_changed(fgo, action.starting, action.sub)
    }

    fn select_enemy_target(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        enemy: EnemyTarget,
    ) -> ScriptResult<()> {
        fgo.api.click(fgo.locations.battle.locate_enemy(enemy), 1)?;

        fgo.api.wait(half_second(), true)?;

        fgo.api
            .click(fgo.locations.battle.extra_info_window_close_click, 1)?;
        Ok(())
    }

    fn use_np(&self, fgo: &FgoAutomataApi<'_, A>, np: NP) -> ScriptResult<()> {
        fgo.api
            .click(fgo.locations.attack.click_location(CommandCard::NP(np)), 1)?;

        fgo.api.click(
            fgo.locations.battle.extra_info_window_close_click - Location::new(0, 400),
            1,
        )?;
        Ok(())
    }

    fn use_face(&self, fgo: &FgoAutomataApi<'_, A>, card: Face) -> ScriptResult<()> {
        fgo.api.click(
            fgo.locations.attack.click_location(CommandCard::Face(card)),
            1,
        )?;
        Ok(())
    }
}
