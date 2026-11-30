#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "common/fakes.rs"]
mod fakes;

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use automata::{AutomataError, AutomataResult, Pattern, VisionPattern};
use fakes::{FakeApi, World};
use scripts::enums::game_server_enum::GameServer;
use scripts::fgo_automata_api::FgoAutomataApi;
use scripts::i_image_loader::IImageLoader;
use scripts::images::Images;
use scripts::support_image_kind::SupportImageKind;
use scripts::support_selection::support_friend_checker::SupportFriendChecker;

struct Recording {
    out: Rc<RefCell<Vec<String>>>,
    failing: Option<Images>,
}

impl IImageLoader for Recording {
    type Pattern = VisionPattern;

    fn get(
        &self,
        img: Images,
        _game_server: Option<GameServer>,
    ) -> AutomataResult<Rc<VisionPattern>> {
        self.out.borrow_mut().push(format!("load {img:?}"));
        if self.failing == Some(img) {
            return Err(AutomataError::Platform("load failed".to_string()));
        }
        let mut pattern = VisionPattern::blank()?;
        pattern.set_tag(&format!("{img:?}"));
        Ok(Rc::new(pattern))
    }

    fn load_support_pattern(
        &self,
        _kind: SupportImageKind,
        _name: &str,
    ) -> AutomataResult<Vec<Rc<VisionPattern>>> {
        Err(AutomataError::Unsupported("support images"))
    }

    fn clear_image_cache(&self) {}

    fn clear_support_cache(&self) {}
}

fn kotlin_cases() -> Vec<(String, Vec<String>)> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/traces/support_friend_checker.txt");
    let text = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let mut cases = Vec::new();
    let mut lines = text.lines();
    while let Some(header) = lines.next() {
        let name = header.strip_prefix("case ").unwrap().to_string();
        let body: Vec<String> = lines
            .by_ref()
            .take_while(|line| *line != "end")
            .map(str::to_string)
            .collect();
        cases.push((name, body));
    }
    cases
}

fn run(case: &str) -> Vec<String> {
    let out = Rc::new(RefCell::new(Vec::new()));
    let answers: Vec<bool> = case.chars().map(|c| c == 'T').collect();
    let seen = Rc::clone(&out);
    let world = World::new(
        2560,
        FakeApi {
            exists: Box::new(move |region, tag, _| {
                let index = ["Friend", "Guest", "Follow"]
                    .iter()
                    .position(|name| *name == tag)
                    .unwrap();
                let answer = answers[index];
                seen.borrow_mut().push(format!(
                    "contains {},{},{},{} {tag} {answer}",
                    region.x(),
                    region.y(),
                    region.width(),
                    region.height()
                ));
                answer
            }),
            ..FakeApi::default()
        },
        fakes::prefs(|_| {}),
    );
    let images = Recording {
        out: Rc::clone(&out),
        failing: case.strip_prefix("Load").map(|name| {
            if name == "Guest" {
                Images::Guest
            } else {
                Images::Follow
            }
        }),
    };
    let fgo = FgoAutomataApi::new(
        &world.api,
        &world.prefs,
        &images,
        &world.locations,
        &world.messages,
    );
    let result = match SupportFriendChecker::new().is_friend(&fgo, None) {
        Ok(found) => format!("= {found}"),
        Err(_) => "= error IllegalStateException".to_string(),
    };
    out.borrow_mut().push(result);
    out.borrow().clone()
}

#[test]
fn the_marks_are_loaded_before_matching_in_kotlins_order() {
    let cases = kotlin_cases();
    assert_eq!(cases.len(), 6);
    for (case, expected) in &cases {
        assert_eq!(&run(case), expected, "{case}");
    }
}
