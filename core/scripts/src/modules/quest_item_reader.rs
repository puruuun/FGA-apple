use std::time::Duration;

use automata::{AutomataApi, Location, Match, Region};

use crate::enums::game_server_enum::GameServer;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::images::Images;
use crate::prefs::i_added_feature_tuning::FeatureTuning;
use crate::script_error::ScriptResult;

pub const STATE_SIMILARITY: f64 = 0.88;
pub const ICON_SIMILARITY: f64 = 0.88;
pub const SCREEN_SIMILARITY: f64 = 0.90;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    StormPod,
    Teapot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    pub on: bool,
    pub click: Location,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Single {
        kind: Kind,
        button: Button,
    },
    Dialog {
        storm_pod: Button,
        teapot: Button,
        close: Location,
    },
    Unavailable,
    Unknown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuestItemReader {
    tuning: FeatureTuning,
}

impl QuestItemReader {
    pub fn new(tuning: FeatureTuning) -> Self {
        Self { tuning }
    }

    pub fn read<A: AutomataApi>(&self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<View> {
        fgo.api.use_same_snap_in(|| self.read_snapshot(fgo))
    }

    fn exists<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        region: Region,
        image: Images,
        base: f64,
    ) -> ScriptResult<bool> {
        let pattern = fgo.images.get(image, None)?;
        Ok(fgo.api.exists(
            region,
            &pattern,
            Duration::ZERO,
            Some(self.tuning.similarity(base)),
        )?)
    }

    fn find_all<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        region: Region,
        image: Images,
        base: f64,
    ) -> ScriptResult<Vec<Match>> {
        let pattern = fgo.images.get(image, None)?;
        Ok(fgo
            .api
            .find_all(region, &pattern, Some(self.tuning.similarity(base)))?)
    }

    fn read_snapshot<A: AutomataApi>(&self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<View> {
        let loc = &fgo.locations.quest_items;
        let dialog = self.exists(
            fgo,
            loc.dialog_heading,
            Images::QuestItemDialog,
            SCREEN_SIMILARITY,
        )? || (fgo.prefs.game_server() == GameServer::Kr
            && self.exists(
                fgo,
                loc.dialog_heading,
                Images::QuestItemDialogKrNative,
                SCREEN_SIMILARITY,
            )?);
        let close = best(self.find_all(
            fgo,
            loc.dialog_close,
            Images::QuestItemDialogClose,
            SCREEN_SIMILARITY,
        )?);
        if dialog || close.is_some() {
            let storm = self.button(fgo, loc.storm_pod_control)?;
            let tea = self.button(fgo, loc.teapot_control)?;
            return Ok(match (dialog, close, storm, tea) {
                (true, Some(close), Some(storm_pod), Some(teapot)) => View::Dialog {
                    storm_pod,
                    teapot,
                    close: close.region.center(),
                },
                _ => View::Unknown,
            });
        }
        let tea = self.exists(
            fgo,
            loc.main_control,
            Images::QuestItemTeapot,
            ICON_SIMILARITY,
        )?;
        let storm = self.exists(
            fgo,
            loc.main_control,
            Images::QuestItemStormPod,
            ICON_SIMILARITY,
        )?;
        let button = self.button(fgo, loc.main_control)?;
        if let Some(button) = button {
            if tea && !storm {
                return Ok(View::Single {
                    kind: Kind::Teapot,
                    button,
                });
            }
            if storm && !tea {
                return Ok(View::Single {
                    kind: Kind::StormPod,
                    button,
                });
            }
        }
        if !tea && !storm && self.state_matches(fgo, loc.main_control)?.is_empty() {
            return Ok(View::Unavailable);
        }
        Ok(View::Unknown)
    }

    fn state_matches<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        region: Region,
    ) -> ScriptResult<Vec<(bool, Match)>> {
        let mut matches = Vec::new();
        for (on, image) in [
            (true, Images::QuestItemOn),
            (true, Images::QuestItemOnMain),
            (false, Images::QuestItemOff),
            (false, Images::QuestItemOffMain),
        ] {
            for found in self.find_all(fgo, region, image, STATE_SIMILARITY)? {
                matches.push((on, found));
            }
        }
        Ok(matches)
    }

    fn button<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        region: Region,
    ) -> ScriptResult<Option<Button>> {
        let matches = self.state_matches(fgo, region)?;
        let mut best: Option<&(bool, Match)> = None;
        for candidate in &matches {
            if best.is_none_or(|b| candidate.1.score > b.1.score) {
                best = Some(candidate);
            }
        }
        let Some((best_on, best_match)) = best else {
            return Ok(None);
        };
        let center = best_match.region.center();
        if matches.iter().any(|(on, found)| {
            let c = found.region.center();
            on != best_on || (c.x - center.x).abs() > 20 || (c.y - center.y).abs() > 20
        }) {
            return Ok(None);
        }
        Ok(Some(Button {
            on: *best_on,
            click: center,
        }))
    }
}

fn best(matches: Vec<Match>) -> Option<Match> {
    let mut best: Option<Match> = None;
    for candidate in matches {
        if best.is_none_or(|b| candidate.score > b.score) {
            best = Some(candidate);
        }
    }
    best
}
