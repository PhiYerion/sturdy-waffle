use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Copy)]
pub enum Action {
    Seed([u8; 32]),
    Check,
    Call,
    Fold,
    Raise(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub player_id: u32,
    pub seq: u64,
    pub action: Action,
}
