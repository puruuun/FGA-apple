use automata::{AutomataApi, AutomataResult, Match, Region};

use super::master_locations::BattleMenuFinder;
use crate::i_image_loader::IImageLoader;
use crate::i_script_messages::{IScriptMessages, ScriptLog};
use crate::images::Images;

pub struct ApiBattleMenuFinder<A: AutomataApi + 'static> {
    api: &'static A,
    images: &'static dyn IImageLoader<Pattern = A::Pattern>,
    messages: &'static dyn IScriptMessages,
}

impl<A: AutomataApi + 'static> ApiBattleMenuFinder<A> {
    pub fn new(
        api: &'static A,
        images: &'static dyn IImageLoader<Pattern = A::Pattern>,
        messages: &'static dyn IScriptMessages,
    ) -> Self {
        Self {
            api,
            images,
            messages,
        }
    }
}

impl<A: AutomataApi + 'static> BattleMenuFinder for ApiBattleMenuFinder<A> {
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
