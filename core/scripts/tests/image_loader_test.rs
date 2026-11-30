#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use automata::{AutomataError, AutomataResult};
use scripts::enums::game_server_enum::{En, GameServer, Jp};
use scripts::i_image_loader::IImageLoader;
use scripts::image_loader::{ImageLoader, TemplateAssets};
use scripts::images::Images;
use scripts::support_image_kind::SupportImageKind;

#[derive(Debug, Clone, PartialEq)]
struct Opened {
    path: String,
    is_color: bool,
    tag: String,
    masked: bool,
}

struct AssetDir {
    root: PathBuf,
    opened: Rc<RefCell<Vec<Opened>>>,
    support: Rc<RefCell<HashMap<String, Vec<String>>>>,
}

impl TemplateAssets for AssetDir {
    type Pattern = Opened;

    fn list(&self, dir: &str) -> Option<Vec<String>> {
        let entries = fs::read_dir(self.root.join(dir)).ok()?;
        Some(
            entries
                .filter_map(|entry| entry.ok())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect(),
        )
    }

    fn open(&self, path: &str, is_color: bool, tag: &str, masked: bool) -> AutomataResult<Opened> {
        if !self.root.join(path).is_file() {
            return Err(AutomataError::Platform(format!("no asset {path}")));
        }
        let opened = Opened {
            path: path.to_string(),
            is_color,
            tag: tag.to_string(),
            masked,
        };
        self.opened.borrow_mut().push(opened.clone());
        Ok(opened)
    }

    fn support_files(&self, kind: SupportImageKind, name: &str) -> AutomataResult<Vec<String>> {
        let listed = self
            .support
            .borrow()
            .get(&format!("{kind}:{name}"))
            .cloned();
        listed.ok_or_else(|| AutomataError::Platform(format!("no support file {kind} {name}")))
    }

    fn open_support(&self, path: &str, is_color: bool, tag: &str) -> AutomataResult<Opened> {
        let opened = Opened {
            path: path.to_string(),
            is_color,
            tag: tag.to_string(),
            masked: false,
        };
        self.opened.borrow_mut().push(opened.clone());
        Ok(opened)
    }
}

fn assets_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fga/app/src/main/assets")
}

struct Fixture {
    loader: ImageLoader<AssetDir>,
    opened: Rc<RefCell<Vec<Opened>>>,
    server: Rc<Cell<GameServer>>,
    color: Rc<Cell<bool>>,
    support: Rc<RefCell<HashMap<String, Vec<String>>>>,
}

fn fixture(server: GameServer) -> Fixture {
    let opened = Rc::new(RefCell::new(Vec::new()));
    let server = Rc::new(Cell::new(server));
    let color = Rc::new(Cell::new(false));
    let (s, c) = (Rc::clone(&server), Rc::clone(&color));
    let support = Rc::new(RefCell::new(HashMap::new()));
    let loader = ImageLoader::new(
        AssetDir {
            root: assets_root(),
            opened: Rc::clone(&opened),
            support: Rc::clone(&support),
        },
        move || s.get(),
        move || c.get(),
    );
    Fixture {
        loader,
        opened,
        server,
        color,
        support,
    }
}

fn has(server: &str, file: &str) -> bool {
    assets_root().join(server).join(file).is_file()
}

#[test]
fn a_server_without_its_own_image_falls_back_to_en_and_keeps_its_own_tag() {
    let file = Images::BattleScreen.path();
    let missing = ["Kr", "Jp", "Cn", "Tw"]
        .into_iter()
        .find(|server| !has(server, file));
    let own = ["Kr", "Jp", "Cn", "Tw"]
        .into_iter()
        .find(|server| has(server, file));
    for (dir, expected_dir) in [(missing, "En"), (own, "")] {
        let Some(dir) = dir else { continue };
        let server = match dir {
            "Kr" => GameServer::Kr,
            "Jp" => GameServer::Jp(Jp::Original),
            "Cn" => GameServer::Cn,
            _ => GameServer::Tw,
        };
        let f = fixture(server);
        f.loader.get(Images::BattleScreen, None).unwrap();
        let expected_dir = if expected_dir.is_empty() {
            dir
        } else {
            expected_dir
        };
        assert_eq!(
            f.opened.borrow().last().unwrap(),
            &Opened {
                path: format!("{expected_dir}/{file}"),
                is_color: false,
                tag: format!("{dir}/{file}"),
                masked: false,
            }
        );
    }
    assert!(missing.is_some() || own.is_some());
}

#[test]
fn patterns_are_cached_per_colour_and_cleared_on_a_server_change() {
    let f = fixture(GameServer::Kr);
    let first = f.loader.get(Images::Buster, None).unwrap();
    let again = f.loader.get(Images::Buster, None).unwrap();
    assert!(Rc::ptr_eq(&first, &again));
    assert_eq!(f.opened.borrow().len(), 1);

    f.color.set(true);
    let coloured = f.loader.get(Images::Buster, None).unwrap();
    assert!(coloured.is_color);
    assert_eq!(f.opened.borrow().len(), 2);

    f.color.set(false);
    f.server.set(GameServer::En(En::BetterFgo));
    let other = f.loader.get(Images::Buster, None).unwrap();
    assert!(!Rc::ptr_eq(&first, &other));
    assert_eq!(f.opened.borrow().len(), 3);
    assert_eq!(other.tag, format!("En/{}", Images::Buster.path()));
}

#[test]
fn an_explicit_server_and_the_mask_flag_reach_the_asset() {
    let f = fixture(GameServer::Kr);
    let en = f
        .loader
        .get(Images::BattleScreen, Some(GameServer::En(En::Original)))
        .unwrap();
    assert_eq!(en.path, format!("En/{}", Images::BattleScreen.path()));
    let swap = f.loader.get(Images::CardSwap, None).unwrap();
    assert!(swap.masked);
}

#[test]
fn an_image_missing_everywhere_is_an_error() {
    struct Empty;
    impl TemplateAssets for Empty {
        type Pattern = ();
        fn list(&self, _dir: &str) -> Option<Vec<String>> {
            None
        }
        fn open(&self, path: &str, _: bool, _: &str, _: bool) -> AutomataResult<()> {
            Err(AutomataError::Platform(format!("no asset {path}")))
        }
        fn support_files(&self, _: SupportImageKind, _: &str) -> AutomataResult<Vec<String>> {
            Ok(Vec::new())
        }
        fn open_support(&self, path: &str, _: bool, _: &str) -> AutomataResult<()> {
            Err(AutomataError::Platform(format!("no asset {path}")))
        }
    }
    let loader = ImageLoader::new(Empty, || GameServer::Kr, || false);
    assert!(loader.get(Images::BattleScreen, None).is_err());
}

fn with_support(f: &Fixture, key: &str, files: &[&str]) {
    f.support.borrow_mut().insert(
        key.to_string(),
        files.iter().map(|n| n.to_string()).collect(),
    );
}

#[test]
fn support_patterns_are_tagged_by_name_and_index_in_storage_order() {
    let f = fixture(GameServer::Kr);
    with_support(
        &f,
        "Servant:Merlin",
        &["servant/Merlin/b.png", "servant/Merlin/a.png"],
    );
    let patterns = f
        .loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    let seen: Vec<(String, String)> = patterns
        .iter()
        .map(|p| (p.path.clone(), p.tag.clone()))
        .collect();
    assert_eq!(
        seen,
        vec![
            ("servant/Merlin/b.png".to_string(), "Merlin:0".to_string()),
            ("servant/Merlin/a.png".to_string(), "Merlin:1".to_string()),
        ]
    );
}

#[test]
fn support_patterns_are_cached_per_kind_and_name_and_cleared_with_the_image_cache() {
    let f = fixture(GameServer::Kr);
    with_support(&f, "Servant:Merlin", &["s.png"]);
    with_support(&f, "CE:Merlin", &["c.png"]);
    let first = f
        .loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    let again = f
        .loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    assert!(Rc::ptr_eq(&first[0], &again[0]));
    let ce = f
        .loader
        .load_support_pattern(SupportImageKind::CE, "Merlin")
        .unwrap();
    assert_eq!(ce[0].path, "c.png");
    assert_eq!(f.opened.borrow().len(), 2);
    f.loader.clear_support_cache();
    f.loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    assert_eq!(f.opened.borrow().len(), 3);
    f.loader.clear_image_cache();
    f.loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    assert_eq!(f.opened.borrow().len(), 4);
    f.server.set(GameServer::Tw);
    f.loader.get(Images::BattleScreen, None).unwrap();
    f.loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    assert_eq!(f.opened.borrow().len(), 6);
    f.color.set(true);
    let colored = f
        .loader
        .load_support_pattern(SupportImageKind::Servant, "Merlin")
        .unwrap();
    assert!(colored[0].is_color);
}

#[test]
fn an_empty_or_missing_support_image_is_an_error() {
    let f = fixture(GameServer::Kr);
    with_support(&f, "Friend:Nobody", &[]);
    let empty = f
        .loader
        .load_support_pattern(SupportImageKind::Friend, "Nobody")
        .unwrap_err();
    assert_eq!(
        empty.to_string(),
        AutomataError::Platform(
            "Support image not found for kind: Friend, name: Nobody".to_string()
        )
        .to_string()
    );
    assert!(
        f.loader
            .load_support_pattern(SupportImageKind::CE, "Missing")
            .is_err()
    );
}
