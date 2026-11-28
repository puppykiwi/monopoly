pub mod board;
pub mod cards;
pub mod engine;
pub mod rng;
pub mod types;

#[cfg(test)]
mod tests;

pub use board::{
    nearest_transit, nearest_utility, ColorGroup, SpaceDef, SpaceKind, StreetDef, BOARD,
    BOARD_SIZE, FREE_PARKING_SPACE, GO_SPACE, GO_TO_JAIL_SPACE, JAIL_SPACE, TRANSIT_SPACES,
    UTILITY_SPACES,
};
pub use cards::{CardDef, CardEffect, DeckKind, DeckState, NearestKind};
pub use engine::GameState;
pub use rng::Rng;
pub use types::{
    AuctionState, BankSupply, Creditor, DebtState, Difficulty, GameAction, GameError, GameEvent,
    PlayerConfig, PlayerId, PlayerState, PropertyState, ResumePhase, SeatKind, TurnPhase,
    GO_SALARY, INITIAL_BANK_HOTELS, INITIAL_BANK_HOUSES, JAIL_BAIL, PLAYER_COUNT, STARTING_CASH,
};
