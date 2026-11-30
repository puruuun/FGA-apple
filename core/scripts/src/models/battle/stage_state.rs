use crate::models::enemy_target::EnemyTarget;

pub struct StageState<P> {
    pub stage_count_snapshot: Option<P>,

    pub chosen_target: Option<EnemyTarget>,
}

impl<P> StageState<P> {
    pub fn new() -> Self {
        Self {
            stage_count_snapshot: None,
            chosen_target: None,
        }
    }
}

impl<P> Default for StageState<P> {
    fn default() -> Self {
        Self::new()
    }
}
