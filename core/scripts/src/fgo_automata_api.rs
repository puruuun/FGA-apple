use automata::{AutomataApi, AutomataResult, Region};

use crate::enums::game_server_enum::{GameServer, GameServers};

use crate::i_image_loader::IImageLoader;
use crate::i_script_messages::IScriptMessages;
use crate::images::Images;
use crate::locations::locations::Locations;
use crate::prefs::i_preferences::IPreferences;

pub struct FgoAutomataApi<'a, A: AutomataApi> {
    pub api: &'a A,
    pub prefs: &'a dyn IPreferences,
    pub images: &'a dyn IImageLoader<Pattern = A::Pattern>,
    pub locations: &'a Locations<'a>,
    pub messages: &'a dyn IScriptMessages,
}

impl<'a, A: AutomataApi> FgoAutomataApi<'a, A> {
    pub fn new(
        api: &'a A,
        prefs: &'a dyn IPreferences,
        images: &'a dyn IImageLoader<Pattern = A::Pattern>,
        locations: &'a Locations<'a>,
        messages: &'a dyn IScriptMessages,
    ) -> Self {
        Self {
            api,
            prefs,
            images,
            locations,
            messages,
        }
    }

    pub fn find_image(&self, region: Region, image: Images) -> AutomataResult<bool> {
        if self.api.contains(region, &*self.images.get(image, None)?)? {
            return Ok(true);
        }
        Ok(matches!(self.prefs.game_server(), GameServer::Jp(_))
            && self.api.contains(
                region,
                &*self.images.get(image, Some(GameServers::DEFAULT))?,
            )?)
    }
}
