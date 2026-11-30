use std::time::Duration;

use automata::{AutomataApi, Match, Region};

use super::support_bounds_finder::SupportBounds;
use super::support_selection_grand_checker::SupportSelectionGrandChecker;
use super::support_selection_star_checker::SupportSelectionStarChecker;
use crate::enums::bond_ce_effect_enum::BondCEEffectEnum;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::prefs::support_preferences::SupportPreferences;
use crate::script_error::ScriptResult;
use crate::support_image_kind::SupportImageKind;

pub const BOND_EFFECT_SIMILARITY: f64 = 0.6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CESelection {
    star_checker: SupportSelectionStarChecker,
    grand_checker: SupportSelectionGrandChecker,
}

fn at_y(region: Region, y: i32) -> ScriptResult<Region> {
    Ok(Region::new(region.x(), y, region.width(), region.height())?)
}

impl CESelection {
    pub fn new() -> Self {
        Self::default()
    }

    fn bond_ce_effect(support_prefs: &SupportPreferences) -> BondCEEffectEnum {
        if support_prefs.grand_servant {
            support_prefs.bond_ce_effect
        } else {
            BondCEEffectEnum::Ignore
        }
    }

    fn require_both_normal_and_reward_match(support_prefs: &SupportPreferences) -> bool {
        support_prefs.grand_servant && support_prefs.require_both_normal_and_reward_match
    }

    pub fn check<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        support_prefs: &SupportPreferences,
        ces: &[String],
        bounds: SupportBounds,
    ) -> ScriptResult<bool> {
        let support = &fgo.locations.support;
        let search_region = bounds.region.clip(&support.list_region)?;
        let grand_search_region = bounds.region.clip(&support.grand_ce_list_region)?;

        if ces.is_empty() {
            let blank = fgo.images.get(Images::SupportBlankCE, None)?;
            return Ok(!fgo
                .api
                .exists(search_region, &blank, Duration::ZERO, None)?);
        }

        if self.is_grand_servant(fgo, grand_search_region)? {
            let mut matched: Vec<Match> = Vec::new();
            for pattern in load(fgo, ces)? {
                if let Some(found) = fgo.api.find(grand_search_region, &pattern, None)? {
                    matched.push(found);
                }
            }
            if support_prefs.mlb {
                let mut kept = Vec::new();
                for found in matched {
                    if self.is_grand_limit_broken(fgo, found.region)? {
                        kept.push(found);
                    }
                }
                matched = kept;
            }

            let grand_ce_region1 = at_y(
                support.grand_ce_region1,
                search_region.y().wrapping_add(support.grand_ce_region1.y()),
            )?;
            let grand_ce_region3 = at_y(
                support.grand_ce_region3,
                search_region.y().wrapping_add(support.grand_ce_region3.y()),
            )?;
            let bond_region = at_y(
                support.bond_ce_region,
                search_region.y().wrapping_add(support.bond_ce_region.y()),
            )?;

            let normal_match = matched
                .iter()
                .any(|found| grand_ce_region1.contains(&found.region));
            let reward_match = matched
                .iter()
                .any(|found| grand_ce_region3.contains(&found.region));

            let ce_slot_match = if Self::require_both_normal_and_reward_match(support_prefs) {
                normal_match && reward_match
            } else {
                normal_match || reward_match
            };

            let bond_effect_match = match Self::bond_ce_effect(support_prefs) {
                BondCEEffectEnum::Default => {
                    let image = fgo.images.get(Images::BondCeEffectDefault, None)?;
                    fgo.api
                        .find(bond_region, &image, Some(BOND_EFFECT_SIMILARITY))?
                        .is_some()
                }
                BondCEEffectEnum::NP => {
                    let image = fgo.images.get(Images::BondCeEffectNP, None)?;
                    fgo.api
                        .find(bond_region, &image, Some(BOND_EFFECT_SIMILARITY))?
                        .is_some()
                }
                BondCEEffectEnum::Ignore => true,
            };

            Ok(ce_slot_match && bond_effect_match)
        } else {
            let mut matched: Vec<Match> = Vec::new();
            for pattern in load(fgo, ces)? {
                if let Some(found) = fgo.api.find(search_region, &pattern, None)? {
                    matched.push(found);
                }
            }
            if support_prefs.mlb {
                let mut kept = Vec::new();
                for found in matched {
                    if self.is_limit_broken(fgo, found.region)? {
                        kept.push(found);
                    }
                }
                matched = kept;
            }
            Ok(!matched.is_empty()
                && !Self::require_both_normal_and_reward_match(support_prefs)
                && Self::bond_ce_effect(support_prefs) == BondCEEffectEnum::Ignore)
        }
    }

    fn is_limit_broken<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        craft_essence: Region,
    ) -> ScriptResult<bool> {
        let region = at_y(fgo.locations.support.limit_break_region, craft_essence.y())?;
        self.star_checker.is_star_present(fgo, region)
    }

    fn is_grand_servant<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        ces: Region,
    ) -> ScriptResult<bool> {
        let region = at_y(
            fgo.locations.support.grand_ce_label_region,
            ces.y().wrapping_add(40),
        )?;
        self.grand_checker.is_grand_present(fgo, region)
    }

    fn is_grand_limit_broken<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        craft_essence: Region,
    ) -> ScriptResult<bool> {
        let region = at_y(
            fgo.locations.support.grand_limit_break_region,
            craft_essence.y(),
        )?;
        self.star_checker.is_star_present(fgo, region)
    }
}

fn load<A: AutomataApi>(
    fgo: &FgoAutomataApi<'_, A>,
    ces: &[String],
) -> ScriptResult<Vec<std::rc::Rc<A::Pattern>>> {
    let mut patterns = Vec::new();
    for entry in ces {
        patterns.extend(
            fgo.images
                .load_support_pattern(SupportImageKind::CE, entry)?,
        );
    }
    Ok(patterns)
}
