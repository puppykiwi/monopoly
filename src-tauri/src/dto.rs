use capital_street_engine::{Difficulty, GameState, PlayerConfig, SeatKind, TurnPhase};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerConfigDto {
    pub name: String,
    pub seat: SeatKindDto,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SeatKindDto {
    Human,
    Ai { difficulty: DifficultyDto },
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DifficultyDto {
    Easy,
    Medium,
    Hard,
}

impl From<DifficultyDto> for Difficulty {
    fn from(value: DifficultyDto) -> Self {
        match value {
            DifficultyDto::Easy => Difficulty::Easy,
            DifficultyDto::Medium => Difficulty::Medium,
            DifficultyDto::Hard => Difficulty::Hard,
        }
    }
}

impl From<SeatKindDto> for SeatKind {
    fn from(value: SeatKindDto) -> Self {
        match value {
            SeatKindDto::Human => SeatKind::Human,
            SeatKindDto::Ai { difficulty } => SeatKind::Ai(difficulty.into()),
        }
    }
}

impl From<PlayerConfigDto> for PlayerConfig {
    fn from(value: PlayerConfigDto) -> Self {
        PlayerConfig {
            name: value.name,
            seat: value.seat.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSnapshot {
    pub turn_number: u32,
    pub current_player: usize,
    pub phase: String,
    pub bank_houses: u8,
    pub bank_hotels: u8,
    pub players: Vec<PlayerSummaryDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummaryDto {
    pub id: usize,
    pub name: String,
    pub cash: u32,
    pub position: usize,
    pub in_jail: bool,
    pub bankrupt: bool,
    pub jail_cards: usize,
}

impl From<&GameState> for GameSnapshot {
    fn from(game: &GameState) -> Self {
        let phase = match &game.phase {
            TurnPhase::AwaitingRoll => "awaitingRoll".to_string(),
            TurnPhase::AwaitingBuyOrAuction { .. } => "awaitingBuyOrAuction".to_string(),
            TurnPhase::Auction(_) => "auction".to_string(),
            TurnPhase::AwaitingDebtResolution(_) => "awaitingDebtResolution".to_string(),
            TurnPhase::TurnComplete => "turnComplete".to_string(),
            TurnPhase::GameOver { .. } => "gameOver".to_string(),
        };

        Self {
            turn_number: game.turn_number,
            current_player: game.current_player.0,
            phase,
            bank_houses: game.bank.houses,
            bank_hotels: game.bank.hotels,
            players: game
                .players
                .iter()
                .map(|p| PlayerSummaryDto {
                    id: p.id.0,
                    name: p.name.clone(),
                    cash: p.cash,
                    position: p.position,
                    in_jail: p.in_jail,
                    bankrupt: p.bankrupt,
                    jail_cards: p.jail_cards.len(),
                })
                .collect(),
        }
    }
}
