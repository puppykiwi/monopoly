use capital_street_engine::{
    AiSlotConfig, AnimationSpeed, ColorGroup, Creditor, Difficulty, GameAction, GameEvent,
    GameState, LocalSettings, PlayerConfig, PlayerId, SaveMetadata, SeatKind, SpaceKind,
    TradeOffer, TurnPhase, BOARD,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerConfigDto {
    pub name: String,
    pub seat: SeatKindDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SeatKindDto {
    Human,
    Ai { difficulty: DifficultyDto },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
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

impl From<Difficulty> for DifficultyDto {
    fn from(value: Difficulty) -> Self {
        match value {
            Difficulty::Easy => DifficultyDto::Easy,
            Difficulty::Medium => DifficultyDto::Medium,
            Difficulty::Hard => DifficultyDto::Hard,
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

impl From<SeatKind> for SeatKindDto {
    fn from(value: SeatKind) -> Self {
        match value {
            SeatKind::Human => SeatKindDto::Human,
            SeatKind::Ai(d) => SeatKindDto::Ai {
                difficulty: d.into(),
            },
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

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum GameActionDto {
    RollDice,
    PayJailBail,
    UseJailCard,
    BuyProperty,
    DeclineProperty,
    #[serde(rename_all = "camelCase")]
    PlaceBid {
        bidder: usize,
        amount: u32,
    },
    #[serde(rename_all = "camelCase")]
    PassAuction {
        bidder: usize,
    },
    #[serde(rename_all = "camelCase")]
    BuildHouse {
        space_idx: usize,
    },
    #[serde(rename_all = "camelCase")]
    SellBuilding {
        space_idx: usize,
    },
    #[serde(rename_all = "camelCase")]
    LiquidateGroupBuildings {
        group: ColorGroupDto,
    },
    #[serde(rename_all = "camelCase")]
    MortgageProperty {
        space_idx: usize,
    },
    #[serde(rename_all = "camelCase")]
    UnmortgageProperty {
        space_idx: usize,
    },
    #[serde(rename_all = "camelCase")]
    ProposeTrade {
        offer: TradeOfferDto,
    },
    AcceptTrade,
    RejectTrade,
    PayDebt,
    DeclareBankruptcy,
    EndTurn,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorGroupDto {
    Brown,
    LightBlue,
    Pink,
    Orange,
    Red,
    Yellow,
    Green,
    DarkBlue,
}

impl From<ColorGroupDto> for ColorGroup {
    fn from(value: ColorGroupDto) -> Self {
        match value {
            ColorGroupDto::Brown => ColorGroup::Brown,
            ColorGroupDto::LightBlue => ColorGroup::LightBlue,
            ColorGroupDto::Pink => ColorGroup::Pink,
            ColorGroupDto::Orange => ColorGroup::Orange,
            ColorGroupDto::Red => ColorGroup::Red,
            ColorGroupDto::Yellow => ColorGroup::Yellow,
            ColorGroupDto::Green => ColorGroup::Green,
            ColorGroupDto::DarkBlue => ColorGroup::DarkBlue,
        }
    }
}

impl From<ColorGroup> for ColorGroupDto {
    fn from(value: ColorGroup) -> Self {
        match value {
            ColorGroup::Brown => ColorGroupDto::Brown,
            ColorGroup::LightBlue => ColorGroupDto::LightBlue,
            ColorGroup::Pink => ColorGroupDto::Pink,
            ColorGroup::Orange => ColorGroupDto::Orange,
            ColorGroup::Red => ColorGroupDto::Red,
            ColorGroup::Yellow => ColorGroupDto::Yellow,
            ColorGroup::Green => ColorGroupDto::Green,
            ColorGroup::DarkBlue => ColorGroupDto::DarkBlue,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeOfferDto {
    pub from: usize,
    pub to: usize,
    pub offer_properties: Vec<usize>,
    pub request_properties: Vec<usize>,
    pub offer_cash: u32,
    pub request_cash: u32,
    pub offer_jail_cards: u8,
    pub request_jail_cards: u8,
}

impl From<TradeOfferDto> for TradeOffer {
    fn from(value: TradeOfferDto) -> Self {
        Self {
            from: PlayerId(value.from),
            to: PlayerId(value.to),
            offer_properties: value.offer_properties,
            request_properties: value.request_properties,
            offer_cash: value.offer_cash,
            request_cash: value.request_cash,
            offer_jail_cards: value.offer_jail_cards,
            request_jail_cards: value.request_jail_cards,
        }
    }
}

impl From<&TradeOffer> for TradeOfferDto {
    fn from(value: &TradeOffer) -> Self {
        Self {
            from: value.from.0,
            to: value.to.0,
            offer_properties: value.offer_properties.clone(),
            request_properties: value.request_properties.clone(),
            offer_cash: value.offer_cash,
            request_cash: value.request_cash,
            offer_jail_cards: value.offer_jail_cards,
            request_jail_cards: value.request_jail_cards,
        }
    }
}

impl From<GameActionDto> for GameAction {
    fn from(value: GameActionDto) -> Self {
        match value {
            GameActionDto::RollDice => GameAction::RollDice,
            GameActionDto::PayJailBail => GameAction::PayJailBail,
            GameActionDto::UseJailCard => GameAction::UseJailCard,
            GameActionDto::BuyProperty => GameAction::BuyProperty,
            GameActionDto::DeclineProperty => GameAction::DeclineProperty,
            GameActionDto::PlaceBid { bidder, amount } => GameAction::PlaceBid {
                bidder: PlayerId(bidder),
                amount,
            },
            GameActionDto::PassAuction { bidder } => GameAction::PassAuction {
                bidder: PlayerId(bidder),
            },
            GameActionDto::BuildHouse { space_idx } => GameAction::BuildHouse { space_idx },
            GameActionDto::SellBuilding { space_idx } => GameAction::SellBuilding { space_idx },
            GameActionDto::LiquidateGroupBuildings { group } => {
                GameAction::LiquidateGroupBuildings {
                    group: group.into(),
                }
            }
            GameActionDto::MortgageProperty { space_idx } => {
                GameAction::MortgageProperty { space_idx }
            }
            GameActionDto::UnmortgageProperty { space_idx } => {
                GameAction::UnmortgageProperty { space_idx }
            }
            GameActionDto::ProposeTrade { offer } => GameAction::ProposeTrade(offer.into()),
            GameActionDto::AcceptTrade => GameAction::AcceptTrade,
            GameActionDto::RejectTrade => GameAction::RejectTrade,
            GameActionDto::PayDebt => GameAction::PayDebt,
            GameActionDto::DeclareBankruptcy => GameAction::DeclareBankruptcy,
            GameActionDto::EndTurn => GameAction::EndTurn,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PhaseDto {
    AwaitingRoll,
    #[serde(rename_all = "camelCase")]
    AwaitingBuyOrAuction {
        space_idx: usize,
    },
    #[serde(rename_all = "camelCase")]
    Auction {
        space_idx: usize,
        current_bid: u32,
        highest_bidder: Option<usize>,
        current_bidder: usize,
        passed: Vec<bool>,
    },
    #[serde(rename_all = "camelCase")]
    AwaitingDebtResolution {
        debtor: usize,
        creditor_player: Option<usize>,
        amount_owed: u32,
        can_cover_with_assets: bool,
    },
    #[serde(rename_all = "camelCase")]
    AwaitingTradeResponse {
        offer: TradeOfferDto,
    },
    TurnComplete,
    #[serde(rename_all = "camelCase")]
    GameOver {
        winner: usize,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSnapshot {
    pub turn_number: u32,
    pub current_player: usize,
    pub active_decision_maker: Option<usize>,
    pub phase: PhaseDto,
    pub last_roll: Option<[u8; 2]>,
    pub bank_houses: u8,
    pub bank_hotels: u8,
    pub players: Vec<PlayerSummaryDto>,
    pub spaces: Vec<BoardSpaceDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummaryDto {
    pub id: usize,
    pub name: String,
    pub seat: SeatKindDto,
    pub cash: u32,
    pub position: usize,
    pub in_jail: bool,
    pub jail_turns: u8,
    pub consecutive_doubles: u8,
    pub bankrupt: bool,
    pub jail_cards: usize,
    pub net_worth: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardSpaceDto {
    pub index: usize,
    pub name: String,
    pub kind: String,
    pub color_group: Option<ColorGroupDto>,
    pub price: Option<u32>,
    pub mortgage_value: Option<u32>,
    pub unmortgage_cost: Option<u32>,
    pub house_cost: Option<u32>,
    pub rents: Option<[u32; 6]>,
    pub tax_amount: Option<u32>,
    pub owner_id: Option<usize>,
    pub buildings: u8,
    pub mortgaged: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResultDto {
    pub actor: usize,
    pub snapshot: GameSnapshot,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AnimationSpeedDto {
    Instant,
    Normal,
    Relaxed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSlotConfigDto {
    pub name: String,
    pub difficulty: DifficultyDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSettingsDto {
    pub player_name: String,
    pub audio_volume: u8,
    pub animation_speed: AnimationSpeedDto,
    pub auto_save: bool,
    pub opponents: [AiSlotConfigDto; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMetadataDto {
    pub slot_id: String,
    pub label: String,
    pub turn_number: u32,
    pub human_cash: u32,
    pub active_players: usize,
    pub saved_at_unix: u64,
}

impl From<&LocalSettings> for LocalSettingsDto {
    fn from(s: &LocalSettings) -> Self {
        Self {
            player_name: s.player_name.clone(),
            audio_volume: s.audio_volume,
            animation_speed: match s.animation_speed {
                AnimationSpeed::Instant => AnimationSpeedDto::Instant,
                AnimationSpeed::Normal => AnimationSpeedDto::Normal,
                AnimationSpeed::Relaxed => AnimationSpeedDto::Relaxed,
            },
            auto_save: s.auto_save,
            opponents: [
                AiSlotConfigDto {
                    name: s.opponents[0].name.clone(),
                    difficulty: s.opponents[0].difficulty.into(),
                },
                AiSlotConfigDto {
                    name: s.opponents[1].name.clone(),
                    difficulty: s.opponents[1].difficulty.into(),
                },
                AiSlotConfigDto {
                    name: s.opponents[2].name.clone(),
                    difficulty: s.opponents[2].difficulty.into(),
                },
            ],
        }
    }
}

impl From<LocalSettingsDto> for LocalSettings {
    fn from(s: LocalSettingsDto) -> Self {
        Self {
            player_name: s.player_name,
            audio_volume: s.audio_volume.min(100),
            animation_speed: match s.animation_speed {
                AnimationSpeedDto::Instant => AnimationSpeed::Instant,
                AnimationSpeedDto::Normal => AnimationSpeed::Normal,
                AnimationSpeedDto::Relaxed => AnimationSpeed::Relaxed,
            },
            auto_save: s.auto_save,
            opponents: [
                AiSlotConfig {
                    name: s.opponents[0].name.clone(),
                    difficulty: s.opponents[0].difficulty.into(),
                },
                AiSlotConfig {
                    name: s.opponents[1].name.clone(),
                    difficulty: s.opponents[1].difficulty.into(),
                },
                AiSlotConfig {
                    name: s.opponents[2].name.clone(),
                    difficulty: s.opponents[2].difficulty.into(),
                },
            ],
        }
    }
}

impl From<SaveMetadata> for SaveMetadataDto {
    fn from(m: SaveMetadata) -> Self {
        Self {
            slot_id: m.slot_id,
            label: m.label,
            turn_number: m.turn_number,
            human_cash: m.human_cash,
            active_players: m.active_players,
            saved_at_unix: m.saved_at_unix,
        }
    }
}

impl From<&GameState> for GameSnapshot {
    fn from(game: &GameState) -> Self {
        let phase = match &game.phase {
            TurnPhase::AwaitingRoll => PhaseDto::AwaitingRoll,
            TurnPhase::AwaitingBuyOrAuction { space_idx } => PhaseDto::AwaitingBuyOrAuction {
                space_idx: *space_idx,
            },
            TurnPhase::Auction(a) => PhaseDto::Auction {
                space_idx: a.space_idx,
                current_bid: a.current_bid,
                highest_bidder: a.highest_bidder.map(|p| p.0),
                current_bidder: a.current_bidder.0,
                passed: a.passed.to_vec(),
            },
            TurnPhase::AwaitingDebtResolution(d) => PhaseDto::AwaitingDebtResolution {
                debtor: d.debtor.0,
                creditor_player: match d.creditor {
                    Creditor::Bank => None,
                    Creditor::Player(p) => Some(p.0),
                },
                amount_owed: d.amount_owed,
                can_cover_with_assets: game.max_recoverable_cash(d.debtor) >= d.amount_owed,
            },
            TurnPhase::AwaitingTradeResponse { offer, .. } => PhaseDto::AwaitingTradeResponse {
                offer: offer.into(),
            },
            TurnPhase::TurnComplete => PhaseDto::TurnComplete,
            TurnPhase::GameOver { winner } => PhaseDto::GameOver { winner: winner.0 },
        };

        let spaces = BOARD
            .iter()
            .enumerate()
            .map(|(idx, def)| {
                let state = game.properties[idx];
                let (kind, color_group, house_cost, rents, tax_amount) = match def.kind {
                    SpaceKind::Go => ("go", None, None, None, None),
                    SpaceKind::Street(s) => (
                        "street",
                        Some(s.group.into()),
                        Some(s.group.house_cost()),
                        Some(s.rents),
                        None,
                    ),
                    SpaceKind::Transit { .. } => ("transit", None, None, None, None),
                    SpaceKind::Utility { .. } => ("utility", None, None, None, None),
                    SpaceKind::Tax { amount } => ("tax", None, None, None, Some(amount)),
                    SpaceKind::CardDraw(_) => ("card", None, None, None, None),
                    SpaceKind::Jail => ("jail", None, None, None, None),
                    SpaceKind::FreeParking => ("freeParking", None, None, None, None),
                    SpaceKind::GoToJail => ("goToJail", None, None, None, None),
                };

                BoardSpaceDto {
                    index: idx,
                    name: def.name.to_string(),
                    kind: kind.to_string(),
                    color_group,
                    price: def.purchase_price(),
                    mortgage_value: def.mortgage_value(),
                    unmortgage_cost: def.unmortgage_cost(),
                    house_cost,
                    rents,
                    tax_amount,
                    owner_id: state.owner.map(|o| o.0),
                    buildings: state.buildings,
                    mortgaged: state.mortgaged,
                }
            })
            .collect();

        let players = game
            .players
            .iter()
            .map(|p| PlayerSummaryDto {
                id: p.id.0,
                name: p.name.clone(),
                seat: p.seat.into(),
                cash: p.cash,
                position: p.position,
                in_jail: p.in_jail,
                jail_turns: p.jail_turns,
                consecutive_doubles: p.consecutive_doubles,
                bankrupt: p.bankrupt,
                jail_cards: p.jail_cards.len(),
                net_worth: if p.bankrupt {
                    0
                } else {
                    game.max_recoverable_cash(p.id)
                },
            })
            .collect();

        Self {
            turn_number: game.turn_number,
            current_player: game.current_player.0,
            active_decision_maker: game.active_decision_maker().map(|p| p.0),
            phase,
            last_roll: game.last_roll.map(|(a, b)| [a, b]),
            bank_houses: game.bank.houses,
            bank_hotels: game.bank.hotels,
            players,
            spaces,
        }
    }
}

pub fn format_event(game: &GameState, event: &GameEvent) -> String {
    let pname = |id: PlayerId| game.players[id.0].name.as_str();
    let sname = |idx: usize| BOARD[idx].name;
    match event {
        GameEvent::DiceRolled { player, die1, die2 } => {
            format!(
                "{} rolled {} + {} ({}).",
                pname(*player),
                die1,
                die2,
                die1 + die2
            )
        }
        GameEvent::PassedGo { player, amount } => {
            format!("{} passed GO and collected ${}.", pname(*player), amount)
        }
        GameEvent::PlayerMoved { player, to, .. } => {
            format!("{} moved to {}.", pname(*player), sname(*to))
        }
        GameEvent::SentToJail { player } => format!("{} was sent to Jail!", pname(*player)),
        GameEvent::ExitedJail { player, reason } => {
            format!("{} exited Jail ({}).", pname(*player), reason)
        }
        GameEvent::CardDrawn {
            player,
            description,
            ..
        } => format!("{} drew card: {}", pname(*player), description),
        GameEvent::PropertyBought {
            player,
            space_idx,
            price,
        } => format!(
            "{} bought {} for ${}.",
            pname(*player),
            sname(*space_idx),
            price
        ),
        GameEvent::AuctionStarted { space_idx } => {
            format!("Auction started for {}.", sname(*space_idx))
        }
        GameEvent::AuctionBid {
            player,
            space_idx,
            amount,
        } => format!(
            "{} bid ${} on {}.",
            pname(*player),
            amount,
            sname(*space_idx)
        ),
        GameEvent::AuctionPassed { player, space_idx } => {
            format!("{} passed on {}.", pname(*player), sname(*space_idx))
        }
        GameEvent::AuctionWon {
            winner: Some(w),
            space_idx,
            price,
        } => format!(
            "{} won {} at auction for ${}.",
            pname(*w),
            sname(*space_idx),
            price
        ),
        GameEvent::AuctionWon {
            winner: None,
            space_idx,
            ..
        } => format!("No bids placed for {}; remains unowned.", sname(*space_idx)),
        GameEvent::RentPaid {
            from,
            to,
            space_idx,
            amount,
        } => format!(
            "{} paid ${} rent to {} for {}.",
            pname(*from),
            amount,
            pname(*to),
            sname(*space_idx)
        ),
        GameEvent::TaxPaid { player, amount } => {
            format!("{} paid ${} to the Bank.", pname(*player), amount)
        }
        GameEvent::BuildingChanged {
            player,
            space_idx,
            new_level,
        } => {
            let label = match new_level {
                0 => "unimproved".to_string(),
                5 => "hotel".to_string(),
                n => format!("{n} house(s)"),
            };
            format!(
                "{} updated {} to {}.",
                pname(*player),
                sname(*space_idx),
                label
            )
        }
        GameEvent::PropertyMortgaged {
            player,
            space_idx,
            cash_received,
        } => format!(
            "{} mortgaged {} for ${}.",
            pname(*player),
            sname(*space_idx),
            cash_received
        ),
        GameEvent::PropertyUnmortgaged {
            player,
            space_idx,
            cost,
        } => format!(
            "{} unmortgaged {} for ${}.",
            pname(*player),
            sname(*space_idx),
            cost
        ),
        GameEvent::DebtRaised {
            debtor,
            creditor,
            amount,
        } => {
            let target = match creditor {
                Creditor::Bank => "the Bank",
                Creditor::Player(p) => pname(*p),
            };
            format!("{} owes ${} to {}!", pname(*debtor), amount, target)
        }
        GameEvent::DebtSettled {
            debtor,
            creditor,
            amount,
        } => {
            let target = match creditor {
                Creditor::Bank => "the Bank",
                Creditor::Player(p) => pname(*p),
            };
            format!("{} settled ${} debt to {}.", pname(*debtor), amount, target)
        }
        GameEvent::PlayerBankrupt { player, .. } => {
            format!("{} declared bankruptcy!", pname(*player))
        }
        GameEvent::TradeAccepted { from, to } => {
            format!("{} accepted {}'s trade offer.", pname(*to), pname(*from))
        }
        GameEvent::TradeRejected { from, to } => {
            format!("{} declined {}'s trade offer.", pname(*to), pname(*from))
        }
        GameEvent::GameWon { winner } => format!("{} won the match!", pname(*winner)),
    }
}
