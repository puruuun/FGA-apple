use automata::{AutomataApi, Match, Pattern, Region};

use super::support_bounds_finder::SupportBounds;
use super::support_selection_grand_checker::SupportSelectionGrandChecker;
use super::support_selection_star_checker::SupportSelectionStarChecker;
use super::support_skill_level_reader::SupportSkillLevelReader;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::i_script_messages::ScriptLog;
use crate::prefs::support_preferences::SupportPreferences;
use crate::script_error::ScriptResult;
use crate::support_image_kind::SupportImageKind;

const LOCK_CROP_LEFT: i32 = 15;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ServantSelection {
    star_checker: SupportSelectionStarChecker,
    grand_checker: SupportSelectionGrandChecker,
    skill_reader: SupportSkillLevelReader,
}

impl ServantSelection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        support_prefs: &SupportPreferences,
        servants: &[String],
        bounds: SupportBounds,
    ) -> ScriptResult<bool> {
        let search_region = bounds.region.clip(&fgo.locations.support.list_region)?;

        if servants.is_empty() {
            return Ok(true);
        }

        let mut patterns = Vec::new();
        for entry in servants {
            patterns.extend(
                fgo.images
                    .load_support_pattern(SupportImageKind::Servant, entry)?,
            );
        }

        let mut matched: Vec<Match> = Vec::new();
        for pattern in &patterns {
            let cropped = crop_friend_lock(&**pattern)?;
            if let Some(found) = fgo.api.find(search_region, &cropped, None)? {
                matched.push(found);
            }
        }

        if support_prefs.max_ascended {
            let mut kept = Vec::new();
            for found in matched {
                if self.is_max_ascended(fgo, found.region)? {
                    kept.push(found);
                }
            }
            matched = kept;
        }

        if support_prefs.grand_servant {
            let mut kept = Vec::new();
            for found in matched {
                if self.is_grand_servant(fgo, found.region)? {
                    kept.push(found);
                }
            }
            matched = kept;
        }

        let need_maxed_skills = [
            support_prefs.skill1_max,
            support_prefs.skill2_max,
            support_prefs.skill3_max,
        ];
        let skill_check_needed = need_maxed_skills.iter().any(|need| *need);
        if skill_check_needed {
            let mut kept = Vec::new();
            for found in matched {
                let actual = self.skill_reader.read(fgo, bounds, false)?;
                if check_maxed_skills(fgo, &need_maxed_skills, &actual) {
                    kept.push(found);
                }
            }
            matched = kept;
        }

        Ok(!matched.is_empty())
    }

    fn is_max_ascended<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        servant: Region,
    ) -> ScriptResult<bool> {
        let region = fgo.locations.support.max_ascended_region;
        let max_ascended_region =
            Region::new(region.x(), servant.y(), region.width(), region.height())?;

        self.star_checker.is_star_present(fgo, max_ascended_region)
    }

    fn is_grand_servant<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        servant: Region,
    ) -> ScriptResult<bool> {
        let region = fgo.locations.support.grand_ce_label_region;
        let grand_ce_label_region = Region::new(
            region.x(),
            servant.y().wrapping_sub(98),
            region.width(),
            region.height(),
        )?;

        self.grand_checker
            .is_grand_present(fgo, grand_ce_label_region)
    }
}

fn crop_friend_lock<P: Pattern>(servant: &P) -> ScriptResult<P> {
    let lock_crop_region = Region::new(
        LOCK_CROP_LEFT,
        0,
        servant.width().wrapping_sub(LOCK_CROP_LEFT),
        servant.height(),
    )?;
    Ok(servant.crop(lock_crop_region)?)
}

fn check_maxed_skills<A: AutomataApi>(
    fgo: &FgoAutomataApi<'_, A>,
    expected_skills: &[bool],
    actual_skills: &[bool],
) -> bool {
    let result = expected_skills
        .iter()
        .zip(actual_skills)
        .map(|(expected, actual)| !expected || *actual)
        .collect();

    fgo.messages.log(ScriptLog::MaxSkills {
        need_maxed_skills: expected_skills.to_vec(),
        is_skill_maxed: result,
    });

    SupportSkillLevelReader::matches(expected_skills, actual_skills)
}
