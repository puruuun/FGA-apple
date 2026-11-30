use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use automata::{AutomataError, AutomataResult};

use crate::enums::game_server_enum::{GameServer, GameServers};
use crate::i_image_loader::IImageLoader;
use crate::images::Images;
use crate::support_image_kind::SupportImageKind;

pub trait TemplateAssets {
    type Pattern;

    fn list(&self, dir: &str) -> Option<Vec<String>>;

    fn open(
        &self,
        path: &str,
        is_color: bool,
        tag: &str,
        masked: bool,
    ) -> AutomataResult<Self::Pattern>;

    fn support_files(&self, kind: SupportImageKind, name: &str) -> AutomataResult<Vec<String>>;

    fn open_support(&self, path: &str, is_color: bool, tag: &str) -> AutomataResult<Self::Pattern>;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    name: String,
    game_server: Option<GameServer>,
    is_color: bool,
}

pub struct ImageLoader<A: TemplateAssets> {
    assets: A,
    game_server: Box<dyn Fn() -> GameServer>,
    is_color: Box<dyn Fn() -> bool>,
    current_game_server: Cell<GameServer>,
    region_cached_patterns: RefCell<HashMap<CacheKey, Rc<A::Pattern>>>,
    support_cached_patterns: RefCell<HashMap<CacheKey, Vec<Rc<A::Pattern>>>>,
}

impl<A: TemplateAssets> ImageLoader<A> {
    pub fn new(
        assets: A,
        game_server: impl Fn() -> GameServer + 'static,
        is_color: impl Fn() -> bool + 'static,
    ) -> Self {
        Self {
            assets,
            game_server: Box::new(game_server),
            is_color: Box::new(is_color),
            current_game_server: Cell::new(GameServers::DEFAULT),
            region_cached_patterns: RefCell::new(HashMap::new()),
            support_cached_patterns: RefCell::new(HashMap::new()),
        }
    }

    fn create_pattern(
        &self,
        game_server: GameServer,
        file_name: &str,
        masked: bool,
    ) -> AutomataResult<A::Pattern> {
        let game_server_path = game_server.simple();
        let file_path = format!("{game_server_path}/{file_name}");

        let has_own = self
            .assets
            .list(game_server_path)
            .is_some_and(|files| files.iter().any(|name| name == file_name));
        let game_server_with_image = if has_own {
            game_server_path
        } else {
            GameServers::DEFAULT.simple()
        };

        self.assets.open(
            &format!("{game_server_with_image}/{file_name}"),
            (self.is_color)(),
            &file_path,
            masked,
        )
    }

    fn key(&self, name: &str, game_server: Option<GameServer>) -> CacheKey {
        CacheKey {
            name: name.to_string(),
            game_server,
            is_color: (self.is_color)(),
        }
    }
}

impl<A: TemplateAssets> IImageLoader for ImageLoader<A> {
    type Pattern = A::Pattern;

    fn get(&self, img: Images, game_server: Option<GameServer>) -> AutomataResult<Rc<A::Pattern>> {
        let path = img.path();

        let server = (self.game_server)();

        if self.current_game_server.get() != server {
            self.clear_image_cache();

            self.current_game_server.set(server);
        }

        let key = self.key(path, game_server);
        if let Some(found) = self.region_cached_patterns.borrow().get(&key) {
            return Ok(Rc::clone(found));
        }
        let pattern = Rc::new(self.create_pattern(
            game_server.unwrap_or(self.current_game_server.get()),
            path,
            img.masked(),
        )?);
        self.region_cached_patterns
            .borrow_mut()
            .insert(key, Rc::clone(&pattern));
        Ok(pattern)
    }

    fn clear_image_cache(&self) {
        self.region_cached_patterns.borrow_mut().clear();

        self.clear_support_cache();
    }

    fn clear_support_cache(&self) {
        self.support_cached_patterns.borrow_mut().clear();
    }

    fn load_support_pattern(
        &self,
        kind: SupportImageKind,
        name: &str,
    ) -> AutomataResult<Vec<Rc<A::Pattern>>> {
        let key = self.key(&format!("{kind}:{name}"), None);
        if let Some(found) = self.support_cached_patterns.borrow().get(&key) {
            return Ok(found.clone());
        }
        let files = self.assets.support_files(kind, name)?;
        if files.is_empty() {
            return Err(AutomataError::Platform(format!(
                "Support image not found for kind: {kind}, name: {name}"
            )));
        }
        let is_color = (self.is_color)();
        let patterns = files
            .iter()
            .enumerate()
            .map(|(i, path)| {
                Ok(Rc::new(self.assets.open_support(
                    path,
                    is_color,
                    &format!("{name}:{i}"),
                )?))
            })
            .collect::<AutomataResult<Vec<_>>>()?;
        self.support_cached_patterns
            .borrow_mut()
            .insert(key, patterns.clone());
        Ok(patterns)
    }
}
