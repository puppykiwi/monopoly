use crate::board::ColorGroup;
use crate::cards::DeckKind;

pub const PLAYER_COUNT: usize = 4;
pub const STARTING_CASH: u32 = 1500;
pub const GO_SALARY: u32 = 200;
pub const JAIL_BAIL: u32 = 50;
pub const INITIAL_BANK_HOUSES: u8 = 32;
pub const INITIAL_BANK_HOTELS: u8 = 12;

/// Seat index `0..4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerId(pub usize);

/// Configurable AI difficulty levels. Difficulty affects opponent decision-making only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

/// Distinguishes the single human player from the three AI opponents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatKind {
    Human,
    Ai(Difficulty),
}

/// Pre-match configuration for one seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerConfig {
    pub name: String,
    pub seat: SeatKind,
}

/// Runtime state of a player seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerState {
    pub id: PlayerId,
    pub name: String,
    pub seat: SeatKind,
    pub cash: u32,
    pub position: usize,
    pub in_jail: bool,
    pub jail_turns: u8,
    pub consecutive_doubles: u8,
    pub jail_cards: Vec<DeckKind>,
    pub bankrupt: bool,
}

/// Runtime ownership and development state for a board space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PropertyState {
    pub owner: Option<PlayerId>,
    /// `0` = unimproved, `1..=4` = houses, `5` = hotel.
    pub buildings: u8,
    pub mortgaged: bool,
}

/// Finite bank building inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankSupply {
    pub houses: u8,
    pub hotels: u8,
}

impl Default for BankSupply {
    fn default() -> Self {
        Self {
            houses: INITIAL_BANK_HOUSES,
            hotels: INITIAL_BANK_HOTELS,
        }
    }
}

/// Who a pending debt is owed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creditor {
    Bank,
    Player(PlayerId),
}

/// Where control flows once a player resolves a debt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumePhase {
    /// Normal turn continuation (may roll again if doubles were active, else `TurnComplete`).
    AfterLanding,
    /// Player paid forced 3rd-turn Jail bail and now moves `steps` from space 10.
    MoveAfterForcedBail { steps: u8 },
}

/// Mandatory debt that must be paid or resolved via bankruptcy before the game continues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebtState {
    pub debtor: PlayerId,
    pub creditor: Creditor,
    pub amount_owed: u32,
    pub resume: ResumePhase,
}

/// Active open auction state for a single property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuctionState {
    pub space_idx: usize,
    pub current_bid: u32,
    pub highest_bidder: Option<PlayerId>,
    pub current_bidder: PlayerId,
    pub passed: [bool; PLAYER_COUNT],
}

/// Proposed player-to-player asset trade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeOffer {
    pub from: PlayerId,
    pub to: PlayerId,
    pub offer_properties: Vec<usize>,
    pub request_properties: Vec<usize>,
    pub offer_cash: u32,
    pub request_cash: u32,
    pub offer_jail_cards: u8,
    pub request_jail_cards: u8,
}

/// Phase to resume after a trade proposal is accepted or rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeReturnPhase {
    AwaitingRoll,
    TurnComplete,
}

/// Current phase of the turn state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnPhase {
    AwaitingRoll,
    AwaitingBuyOrAuction {
        space_idx: usize,
    },
    Auction(AuctionState),
    AwaitingDebtResolution(DebtState),
    AwaitingTradeResponse {
        offer: TradeOffer,
        return_to: TradeReturnPhase,
    },
    TurnComplete,
    GameOver {
        winner: PlayerId,
    },
}

/// Typed player/AI commands accepted by [`crate::GameState::apply_action`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameAction {
    RollDice,
    PayJailBail,
    UseJailCard,
    BuyProperty,
    DeclineProperty,
    PlaceBid { bidder: PlayerId, amount: u32 },
    PassAuction { bidder: PlayerId },
    BuildHouse { space_idx: usize },
    SellBuilding { space_idx: usize },
    LiquidateGroupBuildings { group: ColorGroup },
    MortgageProperty { space_idx: usize },
    UnmortgageProperty { space_idx: usize },
    ProposeTrade(TradeOffer),
    AcceptTrade,
    RejectTrade,
    PayDebt,
    DeclareBankruptcy,
    EndTurn,
}

/// Structured events emitted while resolving an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameEvent {
    DiceRolled {
        player: PlayerId,
        die1: u8,
        die2: u8,
    },
    PassedGo {
        player: PlayerId,
        amount: u32,
    },
    PlayerMoved {
        player: PlayerId,
        from: usize,
        to: usize,
    },
    SentToJail {
        player: PlayerId,
    },
    ExitedJail {
        player: PlayerId,
        reason: &'static str,
    },
    CardDrawn {
        player: PlayerId,
        deck: DeckKind,
        card_id: u16,
        description: &'static str,
    },
    PropertyBought {
        player: PlayerId,
        space_idx: usize,
        price: u32,
    },
    AuctionStarted {
        space_idx: usize,
    },
    AuctionBid {
        player: PlayerId,
        space_idx: usize,
        amount: u32,
    },
    AuctionPassed {
        player: PlayerId,
        space_idx: usize,
    },
    AuctionWon {
        winner: Option<PlayerId>,
        space_idx: usize,
        price: u32,
    },
    RentPaid {
        from: PlayerId,
        to: PlayerId,
        space_idx: usize,
        amount: u32,
    },
    TaxPaid {
        player: PlayerId,
        amount: u32,
    },
    BuildingChanged {
        player: PlayerId,
        space_idx: usize,
        new_level: u8,
    },
    PropertyMortgaged {
        player: PlayerId,
        space_idx: usize,
        cash_received: u32,
    },
    PropertyUnmortgaged {
        player: PlayerId,
        space_idx: usize,
        cost: u32,
    },
    DebtRaised {
        debtor: PlayerId,
        creditor: Creditor,
        amount: u32,
    },
    DebtSettled {
        debtor: PlayerId,
        creditor: Creditor,
        amount: u32,
    },
    PlayerBankrupt {
        player: PlayerId,
        creditor: Creditor,
    },
    TradeAccepted {
        from: PlayerId,
        to: PlayerId,
    },
    TradeRejected {
        from: PlayerId,
        to: PlayerId,
    },
    GameWon {
        winner: PlayerId,
    },
}

/// Errors returned for illegal commands or invalid match setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameError {
    InvalidPlayerCount,
    InvalidSeatLayout,
    InvalidPhase,
    NotYourTurn,
    NotInJail,
    NoJailCard,
    AlreadyInJail,
    NotPurchasable,
    AlreadyOwned,
    NotOwner,
    PropertyMortgaged,
    PropertyNotMortgaged,
    IncompleteColorGroup,
    GroupHasMortgagedProperty,
    GroupHasBuildings,
    UnevenBuilding,
    MaxDevelopmentReached,
    NoBuildingsToSell,
    InsufficientBankHouses,
    InsufficientBankHotels,
    InsufficientFunds,
    InvalidBid,
    BidderAlreadyPassed,
    BidderBankrupt,
    InvalidTrade,
    CanCoverDebt,
    GameAlreadyOver,
}
