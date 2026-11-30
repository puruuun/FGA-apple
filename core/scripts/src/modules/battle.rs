use std::rc::Rc;
use std::time::Duration;

use automata::{AutomataApi, Clock, Pattern};

use super::apply_brave_chains::ApplyBraveChains;
use super::auto_choose_target::AutoChooseTarget;
use super::auto_skill::AutoSkill;
use super::battle_execution::BattleExecution;
use super::card::{Card, CardContext};
use super::card_parser::CardParser;
use super::card_swap_icon::CardSwapIcon;
use super::caster::{Caster, CasterOps};
use super::command_hand::CommandHand;
use super::command_start_gate::CommandStartGate;
use super::servant_tracker::ServantTracker;
use super::shuffle_checker::ShuffleChecker;
use super::shuffle_until::{BattleHand, ShuffleUntil};
use super::skill_spam::SkillSpam;
use super::stage_tracker::StageTracker;
use super::turn_limit_retreat::TurnLimitRetreat;
use super::unsupported_settings::{SupportedConfig, refuse_unsupported};
use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::models::auto_skill_action::ShuffleUntil as ShuffleUntilAction;
use crate::models::battle::battle_state::BattleState;
use crate::models::np_usage::NPUsage;
use crate::models::parsed_card::ParsedCard;
use crate::models::skill::Master;
use crate::prefs::battle_config::BattleConfig;
use crate::script_error::ScriptResult;

const TURN_END_WAIT: Duration = Duration::from_millis(500);

fn card() -> Card {
    Card::new(
        CardParser::new(CardSwapIcon::new()),
        ApplyBraveChains::new(),
    )
}

pub struct Battle<'a, A: AutomataApi> {
    fgo: &'a FgoAutomataApi<'a, A>,
    config: &'a BattleConfig,
    tracker: ServantTracker<A::Pattern>,
    state: BattleState<A::Pattern>,
    caster: Caster,
    card: Card,
    hand: CommandHand,
    command_start: CommandStartGate,
    execution: BattleExecution,
    turn_limit_retreat: TurnLimitRetreat,
}

impl<'a, A: AutomataApi> Battle<'a, A>
where
    A::Pattern: Pattern,
{
    pub fn new(
        fgo: &'a FgoAutomataApi<'a, A>,
        supported: SupportedConfig<'a>,
        clock: Rc<dyn Clock>,
    ) -> ScriptResult<Self> {
        let config = supported.config();
        refuse_unsupported(config, fgo.prefs.game_server())?;
        let tracker = ServantTracker::new(fgo, config)?;
        let state = BattleState::new(clock);
        let command_start = CommandStartGate::new(config)?;
        let execution = BattleExecution::new(config)?;
        let turn_limit_retreat = TurnLimitRetreat::new(config, fgo.prefs.game_server());
        let mut battle = Self {
            fgo,
            config,
            tracker,
            state,
            caster: Caster::new(),
            card: card(),
            hand: CommandHand::new(card()),
            command_start,
            execution,
            turn_limit_retreat,
        };
        fgo.prefs.set_stop_after_this_run(false);
        battle.state.mark_start_time();
        battle.reset_state()?;
        Ok(battle)
    }

    pub fn state(&self) -> &BattleState<A::Pattern> {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut BattleState<A::Pattern> {
        &mut self.state
    }

    pub fn tracker(&self) -> &ServantTracker<A::Pattern> {
        &self.tracker
    }

    pub fn execution(&self) -> &BattleExecution {
        &self.execution
    }

    pub fn command_start(&self) -> &CommandStartGate {
        &self.command_start
    }

    pub fn turn_limit_retreat(&self) -> &TurnLimitRetreat {
        &self.turn_limit_retreat
    }

    pub fn turn_limit_retreat_mut(&mut self) -> &mut TurnLimitRetreat {
        &mut self.turn_limit_retreat
    }

    pub fn reset_state(&mut self) -> ScriptResult<()> {
        let prefs = self.fgo.prefs;
        if self.state.stage() != -1 {
            self.state.next_run();
            self.command_start.next_run();
            self.execution.next_run();

            self.tracker.next_run();

            prefs.update_completed_runs(self.state.runs());
            self.turn_limit_retreat.on_run_cleared();
        }

        if prefs.stop_after_this_run() {
            prefs.set_stop_after_this_run(false);
            return Err(ExitReason::StopAfterThisRun.into());
        }

        let per_server = prefs.selected_server_config_pref();
        if per_server.should_limit_runs && self.state.runs() >= per_server.limit_runs {
            return Err(ExitReason::LimitRuns(self.state.runs()).into());
        }
        Ok(())
    }

    pub fn abandon_run(&mut self) {
        self.state.abandon_run();
        self.command_start.next_run();
        self.execution.next_run();
        self.tracker.next_run();
    }

    pub fn is_idle(&self) -> ScriptResult<bool> {
        Ok(self.fgo.api.contains(
            self.fgo.locations.battle.screen_check_region,
            &*self.fgo.images.get(Images::BattleScreen, None)?,
        )?)
    }

    pub fn click_attack(&self) -> ScriptResult<Vec<ParsedCard>> {
        self.hand.open(self.fgo, &self.tracker, self.config)
    }

    pub fn perform_battle(&mut self) -> ScriptResult<()> {
        let fgo = self.fgo;
        fgo.api.wait(fgo.prefs.wait_before_turn(), true)?;

        self.on_turn_started()?;

        if self.turn_limit_retreat.should_retreat(
            self.state
                .run_total_turns()
                .wrapping_sub(self.command_start.waiting_turns()),
        ) {
            return Ok(());
        }

        if self.config.add_raid_turn_delay {
            let seconds = u64::try_from(self.config.raid_turn_delay_seconds).unwrap_or(0);
            fgo.api.wait(Duration::from_secs(seconds), true)?;
        }

        self.tracker.begin_turn(fgo)?;

        self.state.command_position = Some(self.command_start.position(
            self.state.stage(),
            self.state.turn(),
            self.state.run_total_turns(),
        ));

        let np_usage = self.execute_auto_skill()?;
        SkillSpam::new().spam_skills(
            fgo,
            &mut self.tracker,
            &self.state,
            &self.execution,
            &self.caster,
        )?;

        let opened = self.click_attack()?;
        let cards = if self.should_shuffle(&opened, &np_usage) {
            self.shuffle_cards()?
        } else {
            opened
        };

        let context = CardContext {
            deployed: self.tracker.deployed(),
            state: &self.state,
            execution: &self.execution,
        };
        self.card
            .click_command_cards(fgo, &context, &self.caster, &cards, &np_usage, true)?;

        fgo.api.wait(TURN_END_WAIT, true)?;
        Ok(())
    }

    fn execute_auto_skill(&mut self) -> ScriptResult<NPUsage> {
        let fgo = self.fgo;
        let stage = self.state.command_stage();
        let turn = self.state.command_turn();
        let Self {
            config,
            tracker,
            state,
            caster,
            card,
            hand,
            execution,
            ..
        } = self;
        let config: &BattleConfig = config;
        let caster: &Caster = caster;
        let mut shuffle = |tracker: &mut ServantTracker<A::Pattern>,
                           action: &ShuffleUntilAction| {
            ShuffleUntil::new().execute(
                fgo,
                &mut BattleHand {
                    hand,
                    card,
                    caster,
                    tracker,
                    config,
                },
                &mut *state,
                action,
            )
        };
        AutoSkill::new().execute(fgo, execution, caster, tracker, &mut shuffle, stage, turn)
    }

    fn should_shuffle(&self, cards: &[ParsedCard], np_usage: &NPUsage) -> bool {
        if self.state.hakuno_shuffled_this_turn {
            return false;
        }
        if self.state.command_stage() != self.execution.shuffle_cards_wave.wrapping_sub(1) {
            return false;
        }

        if self.state.shuffled() {
            return false;
        }

        ShuffleChecker::new().should_shuffle(self.execution.shuffle_cards, cards, np_usage)
    }

    fn shuffle_cards(&mut self) -> ScriptResult<Vec<ParsedCard>> {
        let fgo = self.fgo;
        fgo.api.click(fgo.locations.attack.back_click, 1)?;

        CasterOps::<A>::cast_master_skill(&self.caster, fgo, &mut self.tracker, Master::C, None)?;
        self.state.set_shuffled(true);

        self.click_attack()
    }

    fn on_turn_started(&mut self) -> ScriptResult<()> {
        let fgo = self.fgo;
        let state = &mut self.state;
        let choose = self.config.auto_choose_target;
        fgo.api.use_same_snap_in(|| -> ScriptResult<()> {
            StageTracker::new().check_current_stage(fgo, state)?;

            state.next_turn();

            if choose {
                AutoChooseTarget::new().choose(fgo, state)?;
            }
            Ok(())
        })
    }
}
