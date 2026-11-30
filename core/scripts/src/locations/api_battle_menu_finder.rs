use automata::{AutomataApi, AutomataResult, Match, Region};

use super::master_locations::BattleMenuFinder;
use crate::i_image_loader::IImageLoader;
use crate::i_script_messages::{IScriptMessages, ScriptLog};
use crate::images::Images;

pub struct ApiBattleMenuFinder<'a, A: AutomataApi> {
    api: &'a A,
    images: &'a dyn IImageLoader<Pattern = A::Pattern>,
    messages: &'a dyn IScriptMessages,
}

impl<'a, A: AutomataApi> ApiBattleMenuFinder<'a, A> {
    pub fn new(
        api: &'a A,
        images: &'a dyn IImageLoader<Pattern = A::Pattern>,
        messages: &'a dyn IScriptMessages,
    ) -> Self {
        Self {
            api,
            images,
            messages,
        }
    }
}

impl<A: AutomataApi> BattleMenuFinder for ApiBattleMenuFinder<'_, A> {
    fn find_battle_menu(&self, search: Region) -> Option<Match> {
        self.try_find_battle_menu(search).ok().flatten()
    }

    fn try_find_battle_menu(&self, search: Region) -> AutomataResult<Option<Match>> {
        let image = self.images.get(Images::BattleMenu, None)?;
        self.api.find(search, &image, None)
    }

    fn default_offset_used(&self) {
        self.messages.log(ScriptLog::DefaultMasterOffset);
    }
}
