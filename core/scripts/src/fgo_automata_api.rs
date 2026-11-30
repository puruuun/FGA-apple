use automata::AutomataApi;

use crate::i_image_loader::IImageLoader;
use crate::i_script_messages::IScriptMessages;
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
}
