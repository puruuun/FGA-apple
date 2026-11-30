use std::rc::Rc;

use automata::AutomataResult;

use crate::enums::game_server_enum::GameServer;
use crate::images::Images;

pub trait IImageLoader {
    type Pattern;

    fn get(
        &self,
        img: Images,
        game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<Self::Pattern>>;

    fn clear_image_cache(&self);
}
