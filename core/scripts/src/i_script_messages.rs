use std::time::Duration;

use crate::models::command_card::{CommandCard, Face, NP};
use crate::models::field_slot::FieldSlot;
use crate::models::parsed_card::ParsedCard;
use crate::models::team_slot::TeamSlot;

#[derive(Debug, Clone, PartialEq)]
pub enum ScriptNotify {
    GrandScoreNotSupported,
    SupportListUpdatingIn(Duration),
    WaitForAPRegen {
        minutes: i32,
    },
    CEDropped,
    CEGet,
    BetweenRuns {
        refills: i32,
        runs: i32,
        ce_drops: i32,
    },
    FailedToDetermineCards {
        cards: Vec<Face>,
        unknown_card_types: bool,
        unknown_servants: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaceCardReading {
    pub card: Face,
    pub tag_score: Option<f64>,
    pub face_scores: Vec<(TeamSlot, f64)>,
    pub servant: Option<TeamSlot>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScriptLog {
    CaptureMode(bool),
    FriendRequest {
        sent: bool,
        fallback_reject: bool,
    },
    CurrentParty(Option<i32>),
    GrandScoreIgnored {
        server: String,
    },
    MaxSkills {
        need_maxed_skills: Vec<bool>,
        is_skill_maxed: Vec<bool>,
    },
    ShuffleUntil(String),
    FaceCardCheck(String),
    DefaultMasterOffset,
    ClickingNPs(Vec<NP>),
    DirectCardsFallback {
        requested: String,
        cards: Vec<CommandCard>,
    },
    ClickingCards(Vec<Face>),
    ServantEnteredSlot {
        servant: TeamSlot,
        slot: FieldSlot,
    },
    SupportFaceDecision {
        support: TeamSlot,
        usable: bool,
        same_face_servant: Option<TeamSlot>,
        best_owned_score: Option<f64>,
        owned_scores: Vec<(TeamSlot, f64)>,
    },
    CardDecision {
        stage: i32,
        turn: i32,
        command_stage: i32,
        command_turn: i32,
        profile: i32,
        entry: i32,
        style: String,
        servant_priority: bool,
        cards: Vec<ParsedCard>,
        sorted: Vec<Face>,
        picked: Vec<CommandCard>,
        direct: Option<String>,
    },
    FaceCardReadings {
        readings: Vec<FaceCardReading>,
        support: Option<TeamSlot>,
    },
    CardsBelongToServant {
        cards: Vec<Face>,
        servant: TeamSlot,
        is_support: bool,
    },
}

pub trait IScriptMessages {
    fn notify(&self, action: ScriptNotify);

    fn log(&self, item: ScriptLog);
}
