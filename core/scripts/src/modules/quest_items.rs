use automata::{AutomataApi, Location};

use crate::entrypoints::auto_battle::ExitReason;
use crate::fgo_automata_api::FgoAutomataApi;
use crate::modules::quest_item_reader::{Button, Kind, QuestItemReader, View};
use crate::modules::unsupported_settings::QuestItemsPlan;
use crate::prefs::i_added_feature_tuning::QuestTuning;
use crate::script_error::{ScriptError, ScriptResult};

const READS: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub struct QuestItems {
    plan: QuestItemsPlan,
    reader: QuestItemReader,
    tuning: QuestTuning,
}

fn fail() -> ScriptError {
    ExitReason::QuestItemSettingFailed.into()
}

impl QuestItems {
    pub fn new(plan: QuestItemsPlan, tuning: QuestTuning) -> Self {
        Self {
            plan,
            reader: QuestItemReader::new(tuning.quest),
            tuning,
        }
    }

    pub fn reader(&self) -> QuestItemReader {
        self.reader
    }

    pub(crate) fn tuning(&self) -> QuestTuning {
        self.tuning
    }

    pub fn prepare<A: AutomataApi>(&self, fgo: &FgoAutomataApi<'_, A>) -> ScriptResult<()> {
        if !self.plan.keeps_items_off() {
            return Ok(());
        }
        let wanted_storm = false;
        let wanted_tea = false;
        let initial = self.await_view(fgo, true, |view| *view != View::Unknown)?;
        match initial {
            View::Unavailable => Ok(()),
            View::Dialog {
                storm_pod,
                teapot,
                close,
            } => self.configure_dialog(fgo, storm_pod, teapot, close, wanted_storm, wanted_tea),
            View::Single { kind, button } => {
                self.tap_control(fgo, button.click)?;
                let changed = self.await_view(fgo, false, |view| match view {
                    View::Dialog { .. } => true,
                    View::Single {
                        kind: changed_kind,
                        button: changed_button,
                    } => *changed_kind == kind && changed_button.on != button.on,
                    _ => false,
                })?;
                match changed {
                    View::Dialog {
                        storm_pod,
                        teapot,
                        close,
                    } => self.configure_dialog(
                        fgo,
                        storm_pod,
                        teapot,
                        close,
                        wanted_storm,
                        wanted_tea,
                    ),
                    View::Single {
                        kind: changed_kind,
                        button: changed_button,
                    } => {
                        let wanted = if changed_kind == Kind::StormPod {
                            wanted_storm
                        } else {
                            wanted_tea
                        };
                        if changed_button.on != wanted {
                            self.tap_control(fgo, changed_button.click)?;
                            self.await_view(fgo, false, |view| {
                                matches!(view, View::Single { kind: k, button: b } if *k == kind && b.on == wanted)
                            })?;
                        }
                        Ok(())
                    }
                    _ => Err(fail()),
                }
            }
            View::Unknown => Err(ExitReason::QuestItemStateUnknown.into()),
        }
    }

    fn configure_dialog<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        storm_pod: Button,
        teapot: Button,
        close: Location,
        storm: bool,
        tea: bool,
    ) -> ScriptResult<()> {
        let (mut storm_button, mut tea_button, mut close_click) = (storm_pod, teapot, close);
        if storm_button.on != storm {
            self.tap_control(fgo, storm_button.click)?;
            let tea_on = tea_button.on;
            let view = self.await_view(fgo, false, |view| {
                matches!(view, View::Dialog { storm_pod, teapot, .. } if storm_pod.on == storm && teapot.on == tea_on)
            })?;
            if let View::Dialog {
                storm_pod,
                teapot,
                close,
            } = view
            {
                (storm_button, tea_button, close_click) = (storm_pod, teapot, close);
            }
        }
        if tea_button.on != tea {
            self.tap_control(fgo, tea_button.click)?;
            let view = self.await_view(fgo, false, |view| {
                matches!(view, View::Dialog { storm_pod, teapot, .. } if storm_pod.on == storm && teapot.on == tea)
            })?;
            if let View::Dialog {
                storm_pod,
                teapot,
                close,
            } = view
            {
                (storm_button, tea_button, close_click) = (storm_pod, teapot, close);
            }
        }
        if storm_button.on != storm || tea_button.on != tea {
            return Err(fail());
        }
        self.tap_control(fgo, close_click)?;
        self.await_view(fgo, false, |view| {
            matches!(view, View::Single { kind, button } if button.on == (if *kind == Kind::StormPod { storm } else { tea }))
        })?;
        Ok(())
    }

    fn tap_control<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        location: Location,
    ) -> ScriptResult<()> {
        fgo.api.click(location, 1)?;
        fgo.api
            .wait(self.tuning.quest.delay(self.tuning.tap_settle)?, false)?;
        Ok(())
    }

    fn await_view<A: AutomataApi>(
        &self,
        fgo: &FgoAutomataApi<'_, A>,
        initial: bool,
        accept: impl Fn(&View) -> bool,
    ) -> ScriptResult<View> {
        for _ in 0..READS {
            fgo.api
                .wait(self.tuning.quest.delay(self.tuning.poll_interval)?, true)?;
            let view = self.reader.read(fgo)?;
            if accept(&view) {
                return Ok(view);
            }
        }
        if initial {
            return Ok(View::Unknown);
        }
        Err(fail())
    }
}
