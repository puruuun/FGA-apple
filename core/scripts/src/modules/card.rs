use std::cell::RefCell;

use automata::{AutomataApi, Pattern};

use super::apply_brave_chains::ApplyBraveChains;
use super::battle_execution::BattleExecution;
use super::card_parser::CardParser;
use super::caster::CasterOps;
use super::servant_tracker::{LinkedMap, ServantTracker};
use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptLog;
use crate::kotlin::LinkedSet;
use crate::models::battle::battle_state::BattleState;
use crate::models::command_card::{CommandCard, Face, NP};
use crate::models::field_slot::FieldSlot;
use crate::models::model_error::ModelError;
use crate::models::np_usage::NPUsage;
use crate::models::parsed_card::ParsedCard;
use crate::models::team_slot::TeamSlot;
use crate::prefs::battle_config::BattleConfig;
use crate::script_error::{ScriptError, ScriptResult};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Card {
    parser: CardParser,
    brave_chains: ApplyBraveChains,
}

pub struct CardContext<'c, P> {
    pub deployed: &'c LinkedMap<FieldSlot, TeamSlot>,
    pub state: &'c BattleState<P>,
    pub execution: &'c BattleExecution,
}

impl Card {
    pub fn new(parser: CardParser, brave_chains: ApplyBraveChains) -> Self {
        Self {
            parser,
            brave_chains,
        }
    }

    pub fn read_command_cards<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        tracker: &ServantTracker<A::Pattern>,
        config: &BattleConfig,
    ) -> ScriptResult<Vec<ParsedCard>>
    where
        A::Pattern: Pattern,
    {
        fgo.api
            .use_same_snap_in(|| self.parser.parse(fgo, tracker, config))
    }

    fn spam_nps<A: AutomataApi>(
        &self,
        context: &CardContext<'_, A::Pattern>,
        caster: &impl CasterOps<A>,
    ) -> LinkedSet<NP> {
        let mut nps = LinkedSet::new();
        for (servant_slot, np) in FieldSlot::LIST.iter().zip(NP::LIST) {
            let Some(team_slot) = context.deployed.get(*servant_slot).copied() else {
                continue;
            };
            let np_spam_config = context.execution.spam.get(team_slot).np;

            if caster.can_spam(np_spam_config.spam, context.state)
                && np_spam_config
                    .waves
                    .contains(&context.state.command_stage().wrapping_add(1))
            {
                nps.insert(np);
            }
        }
        nps
    }

    fn priority_index<P>(&self, context: &CardContext<'_, P>) -> i32 {
        context.execution.active().priority_index(
            context.state.command_stage(),
            context.state.command_total_turn(),
        )
    }

    fn pick_cards<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        context: &CardContext<'_, A::Pattern>,
        cards: &[ParsedCard],
        np_usage: &NPUsage,
    ) -> ScriptResult<Vec<Face>> {
        let index = self.priority_index(context);
        let active = context.execution.active();
        let cards_ordered_by_priority = active.priority.sort(cards, index)?;

        let picked: Vec<Face> = self
            .brave_chains
            .pick(
                &cards_ordered_by_priority,
                active.brave_chain_at(index),
                active.rearrange_at(index),
                np_usage,
            )?
            .iter()
            .map(|card| card.card)
            .collect();

        self.log_decision(
            fgo,
            context,
            cards,
            index,
            cards_ordered_by_priority
                .iter()
                .map(|card| card.card)
                .collect(),
            picked
                .iter()
                .take(3)
                .map(|face| CommandCard::Face(*face))
                .collect(),
            None,
        );
        Ok(picked)
    }

    #[allow(clippy::too_many_arguments)]
    fn log_decision<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        context: &CardContext<'_, A::Pattern>,
        cards: &[ParsedCard],
        index: i32,
        sorted: Vec<Face>,
        picked: Vec<CommandCard>,
        direct: Option<String>,
    ) {
        let state = context.state;
        let active = context.execution.active();
        fgo.messages.log(ScriptLog::CardDecision {
            stage: state.stage(),
            turn: state.turn(),
            command_stage: state.command_stage(),
            command_turn: state.command_turn(),
            profile: context.execution.selected_index().unwrap_or(0),
            entry: index,
            style: active.priority.style_at(index).name().to_string(),
            servant_priority: active.priority.use_servant_priority_at(index),
            cards: cards.to_vec(),
            sorted,
            picked,
            direct,
        });
    }

    fn use_card<A: AutomataApi>(
        fgo: &FgoAutomataApi<'_, A>,
        caster: &impl CasterOps<A>,
        card: CommandCard,
    ) -> ScriptResult<()> {
        match card {
            CommandCard::NP(np) => caster.use_np(fgo, np),
            CommandCard::Face(face) => caster.use_face(fgo, face),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn click_command_cards<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        context: &CardContext<'_, A::Pattern>,
        caster: &impl CasterOps<A>,
        cards: &[ParsedCard],
        np_usage: &NPUsage,
        allow_np_spam: bool,
    ) -> ScriptResult<()> {
        if let Some(sequence) = &np_usage.direct_cards {
            let index = self.priority_index(context);
            let sort_error: RefCell<Option<ModelError>> = RefCell::new(None);
            let resolution = sequence.resolve_detailed_with(cards, |remaining| {
                if sort_error.borrow().is_some() {
                    return remaining;
                }
                match context.execution.active().priority.sort(&remaining, index) {
                    Ok(sorted) => sorted,
                    Err(error) => {
                        *sort_error.borrow_mut() = Some(error);
                        remaining
                    }
                }
            });
            if let Some(error) = sort_error.into_inner() {
                return Err(ScriptError::from(error));
            }
            let unavailable = sequence
                .nps()
                .iter()
                .any(|np| !context.deployed.contains_key(np.to_field_slot()));
            let Some(resolution) = resolution.filter(|_| !unavailable) else {
                return Err(ExitReason::DirectCardsUnavailable(sequence.to_string()).into());
            };
            if resolution.used_priority {
                fgo.messages.log(ScriptLog::DirectCardsFallback {
                    requested: sequence.to_string(),
                    cards: resolution.cards.clone(),
                });
            }
            for card in &resolution.cards {
                Self::use_card(fgo, caster, *card)?;
            }
            return Ok(());
        }
        let picked_cards: Vec<Face> = self
            .pick_cards(fgo, context, cards, np_usage)?
            .into_iter()
            .take(3)
            .collect();
        let before = usize::try_from(np_usage.cards_before_np).unwrap_or(0);

        if np_usage.cards_before_np > 0 {
            let first: Vec<Face> = picked_cards.iter().take(before).copied().collect();
            fgo.messages.log(ScriptLog::ClickingCards(first.clone()));
            for card in first {
                caster.use_face(fgo, card)?;
            }
        }

        let spam = if allow_np_spam {
            self.spam_nps(context, caster)
        } else {
            LinkedSet::new()
        };
        let nps = np_usage.nps.plus(&spam);

        if !nps.is_empty() {
            let list: Vec<NP> = nps.iter().copied().collect();
            fgo.messages.log(ScriptLog::ClickingNPs(list.clone()));
            for np in list {
                caster.use_np(fgo, np)?;
            }
        }

        let rest: Vec<Face> = picked_cards.iter().skip(before).copied().collect();
        fgo.messages.log(ScriptLog::ClickingCards(rest.clone()));
        for card in rest {
            caster.use_face(fgo, card)?;
        }
        Ok(())
    }
}
