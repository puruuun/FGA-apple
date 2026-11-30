use std::rc::Rc;

use automata::AutomataResult;

use crate::enums::game_server_enum::GameServer;
use crate::images::Images;
use crate::support_image_kind::SupportImageKind;

pub trait IImageLoader {
    type Pattern;

    fn get(
        &self,
        img: Images,
        game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<Self::Pattern>>;

    fn load_support_pattern(
        &self,
        kind: SupportImageKind,
        name: &str,
    ) -> AutomataResult<Vec<Rc<Self::Pattern>>>;

    fn clear_image_cache(&self);

    fn clear_support_cache(&self);
}
