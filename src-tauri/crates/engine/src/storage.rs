use std::collections::{BTreeMap, VecDeque};

use crate::board::BOARD_SIZE;
use crate::cards::{DeckKind, DeckState};
use crate::engine::GameState;
use crate::rng::Rng;
use crate::types::{
    AuctionState, BankSupply, Creditor, DebtState, Difficulty, PlayerId, PlayerState,
    PropertyState, ResumePhase, SeatKind, TradeOffer, TradeReturnPhase, TurnPhase, PLAYER_COUNT,
};

pub const SAVE_SCHEMA_VERSION: u32 = 1;

/// Animation speed preset stored in local user settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationSpeed {
    Instant,
    Normal,
    Relaxed,
}

/// Configurable AI opponent slot preset stored in local settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiSlotConfig {
    pub name: String,
    pub difficulty: Difficulty,
}

/// Persistent offline user settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSettings {
    pub player_name: String,
    pub audio_volume: u8,
    pub animation_speed: AnimationSpeed,
    pub auto_save: bool,
    pub opponents: [AiSlotConfig; 3],
}

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            player_name: "Player".to_string(),
            audio_volume: 70,
            animation_speed: AnimationSpeed::Normal,
            auto_save: true,
            opponents: [
                AiSlotConfig {
                    name: "Ava (Easy)".to_string(),
                    difficulty: Difficulty::Easy,
                },
                AiSlotConfig {
                    name: "Marcus (Standard)".to_string(),
                    difficulty: Difficulty::Medium,
                },
                AiSlotConfig {
                    name: "Elena (Cutthroat)".to_string(),
                    difficulty: Difficulty::Hard,
                },
            ],
        }
    }
}

/// Summary metadata for a local save slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveMetadata {
    pub slot_id: String,
    pub label: String,
    pub turn_number: u32,
    pub human_cash: u32,
    pub active_players: usize,
    pub saved_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageError(pub String);

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for StorageError {}

impl LocalSettings {
    pub fn to_json(&self) -> String {
        let speed = match self.animation_speed {
            AnimationSpeed::Instant => "instant",
            AnimationSpeed::Normal => "normal",
            AnimationSpeed::Relaxed => "relaxed",
        };
        let opps: Vec<String> = self
            .opponents
            .iter()
            .map(|o| {
                format!(
                    "{{\"name\":{},\"difficulty\":{}}}",
                    json_str(&o.name),
                    json_str(difficulty_to_str(o.difficulty))
                )
            })
            .collect();
        format!(
            "{{\"version\":{},\"player_name\":{},\"audio_volume\":{},\"animation_speed\":{},\"auto_save\":{},\"opponents\":[{}]}}",
            SAVE_SCHEMA_VERSION,
            json_str(&self.player_name),
            self.audio_volume,
            json_str(speed),
            self.auto_save,
            opps.join(",")
        )
    }

    pub fn from_json(input: &str) -> Result<Self, StorageError> {
        let root = parse_json(input)?.into_obj()?;
        let player_name = root.str("player_name")?.to_string();
        let audio_volume = root.u64("audio_volume")?.min(100) as u8;
        let animation_speed = match root.str("animation_speed")? {
            "instant" => AnimationSpeed::Instant,
            "normal" => AnimationSpeed::Normal,
            "relaxed" => AnimationSpeed::Relaxed,
            other => {
                return Err(StorageError(format!("unknown animation_speed: {other}")));
            }
        };
        let auto_save = root.bool("auto_save")?;
        let arr = root.arr("opponents")?;
        if arr.len() != 3 {
            return Err(StorageError("expected 3 AI opponent configs".into()));
        }
        let mut opponents = Vec::with_capacity(3);
        for item in arr {
            let obj = item.as_obj()?;
            opponents.push(AiSlotConfig {
                name: obj.str("name")?.to_string(),
                difficulty: str_to_difficulty(obj.str("difficulty")?)?,
            });
        }
        Ok(Self {
            player_name,
            audio_volume,
            animation_speed,
            auto_save,
            opponents: opponents
                .try_into()
                .map_err(|_| StorageError("opponent array conversion failed".into()))?,
        })
    }
}

impl GameState {
    /// Serializes full deterministic match state to versioned local JSON.
    pub fn to_json(&self) -> String {
        let players_json: Vec<String> = self
            .players
            .iter()
            .map(|p| {
                let seat = match p.seat {
                    SeatKind::Human => "{\"type\":\"human\"}".to_string(),
                    SeatKind::Ai(d) => format!(
                        "{{\"type\":\"ai\",\"difficulty\":{}}}",
                        json_str(difficulty_to_str(d))
                    ),
                };
                let cards: Vec<String> = p
                    .jail_cards
                    .iter()
                    .map(|k| json_str(deck_to_str(*k)))
                    .collect();
                format!(
                    "{{\"id\":{},\"name\":{},\"seat\":{},\"cash\":{},\"position\":{},\"in_jail\":{},\"jail_turns\":{},\"consecutive_doubles\":{},\"jail_cards\":[{}],\"bankrupt\":{}}}",
                    p.id.0,
                    json_str(&p.name),
                    seat,
                    p.cash,
                    p.position,
                    p.in_jail,
                    p.jail_turns,
                    p.consecutive_doubles,
                    cards.join(","),
                    p.bankrupt
                )
            })
            .collect();

        let props_json: Vec<String> = self
            .properties
            .iter()
            .map(|p| {
                let owner = match p.owner {
                    Some(id) => id.0.to_string(),
                    None => "null".to_string(),
                };
                format!(
                    "{{\"owner\":{},\"buildings\":{},\"mortgaged\":{}}}",
                    owner, p.buildings, p.mortgaged
                )
            })
            .collect();

        let chance_ids: Vec<String> = self
            .chance_deck
            .card_ids()
            .into_iter()
            .map(|id| id.to_string())
            .collect();
        let cc_ids: Vec<String> = self
            .community_chest_deck
            .card_ids()
            .into_iter()
            .map(|id| id.to_string())
            .collect();
        let pending_debts: Vec<String> = self.pending_debts.iter().map(debt_to_json).collect();
        let pending_auctions: Vec<String> = self
            .pending_auctions
            .iter()
            .map(|idx| idx.to_string())
            .collect();
        let last_roll = match self.last_roll {
            Some((a, b)) => format!("[{a},{b}]"),
            None => "null".to_string(),
        };

        format!(
            "{{\"version\":{},\"turn_number\":{},\"current_player\":{},\"players\":[{}],\"properties\":[{}],\"bank\":{{\"houses\":{},\"hotels\":{}}},\"chance_deck\":[{}],\"community_chest_deck\":[{}],\"phase\":{},\"last_roll\":{},\"pending_debts\":[{}],\"pending_auctions\":[{}],\"trades_attempted_this_turn\":{},\"rng_state\":{}}}",
            SAVE_SCHEMA_VERSION,
            self.turn_number,
            self.current_player.0,
            players_json.join(","),
            props_json.join(","),
            self.bank.houses,
            self.bank.hotels,
            chance_ids.join(","),
            cc_ids.join(","),
            phase_to_json(&self.phase),
            last_roll,
            pending_debts.join(","),
            pending_auctions.join(","),
            self.trades_attempted_this_turn,
            self.rng.raw_state()
        )
    }

    /// Restores full deterministic match state from versioned local JSON.
    pub fn from_json(input: &str) -> Result<Self, StorageError> {
        let root = parse_json(input)?.into_obj()?;
        let version = root.u64("version")? as u32;
        if version != SAVE_SCHEMA_VERSION {
            return Err(StorageError(format!("unsupported save version: {version}")));
        }

        let turn_number = root.u64("turn_number")? as u32;
        let current_player = PlayerId(root.u64("current_player")? as usize);
        if current_player.0 >= PLAYER_COUNT {
            return Err(StorageError("invalid current_player index".into()));
        }

        let players_arr = root.arr("players")?;
        if players_arr.len() != PLAYER_COUNT {
            return Err(StorageError("expected 4 players in save".into()));
        }
        let mut players = Vec::with_capacity(PLAYER_COUNT);
        for item in players_arr {
            let obj = item.as_obj()?;
            let seat_obj = obj.obj("seat")?;
            let seat = match seat_obj.str("type")? {
                "human" => SeatKind::Human,
                "ai" => SeatKind::Ai(str_to_difficulty(seat_obj.str("difficulty")?)?),
                other => return Err(StorageError(format!("unknown seat type: {other}"))),
            };
            let mut jail_cards = Vec::new();
            for c in obj.arr("jail_cards")? {
                jail_cards.push(str_to_deck(c.as_str()?)?);
            }
            players.push(PlayerState {
                id: PlayerId(obj.u64("id")? as usize),
                name: obj.str("name")?.to_string(),
                seat,
                cash: obj.u64("cash")? as u32,
                position: obj.u64("position")? as usize,
                in_jail: obj.bool("in_jail")?,
                jail_turns: obj.u64("jail_turns")? as u8,
                consecutive_doubles: obj.u64("consecutive_doubles")? as u8,
                jail_cards,
                bankrupt: obj.bool("bankrupt")?,
            });
        }

        let props_arr = root.arr("properties")?;
        if props_arr.len() != BOARD_SIZE {
            return Err(StorageError("expected 40 properties in save".into()));
        }
        let mut properties = [PropertyState::default(); BOARD_SIZE];
        for (idx, item) in props_arr.iter().enumerate() {
            let obj = item.as_obj()?;
            let owner = match obj.get("owner")? {
                JsonVal::Null => None,
                JsonVal::Num(n) => Some(PlayerId(*n as usize)),
                _ => return Err(StorageError("invalid property owner".into())),
            };
            properties[idx] = PropertyState {
                owner,
                buildings: obj.u64("buildings")? as u8,
                mortgaged: obj.bool("mortgaged")?,
            };
        }

        let bank_obj = root.obj("bank")?;
        let bank = BankSupply {
            houses: bank_obj.u64("houses")? as u8,
            hotels: bank_obj.u64("hotels")? as u8,
        };

        let chance_ids: Vec<u16> = root
            .arr("chance_deck")?
            .iter()
            .map(|v| v.as_u64().map(|n| n as u16))
            .collect::<Result<_, _>>()?;
        let cc_ids: Vec<u16> = root
            .arr("community_chest_deck")?
            .iter()
            .map(|v| v.as_u64().map(|n| n as u16))
            .collect::<Result<_, _>>()?;
        let chance_deck = DeckState::from_card_ids(DeckKind::Chance, &chance_ids)
            .map_err(|e| StorageError(e.to_string()))?;
        let community_chest_deck = DeckState::from_card_ids(DeckKind::CommunityChest, &cc_ids)
            .map_err(|e| StorageError(e.to_string()))?;

        let phase = json_to_phase(root.obj("phase")?)?;
        let last_roll = match root.get("last_roll")? {
            JsonVal::Null => None,
            JsonVal::Arr(arr) if arr.len() == 2 => {
                Some((arr[0].as_u64()? as u8, arr[1].as_u64()? as u8))
            }
            _ => return Err(StorageError("invalid last_roll".into())),
        };

        let mut pending_debts = VecDeque::new();
        for d in root.arr("pending_debts")? {
            pending_debts.push_back(json_to_debt(d.as_obj()?)?);
        }
        let mut pending_auctions = VecDeque::new();
        for a in root.arr("pending_auctions")? {
            pending_auctions.push_back(a.as_u64()? as usize);
        }

        let trades_attempted_this_turn = root.u64("trades_attempted_this_turn")? as u8;
        let rng = Rng::from_raw_state(root.u64("rng_state")?);

        Ok(Self {
            turn_number,
            current_player,
            players,
            properties,
            bank,
            chance_deck,
            community_chest_deck,
            phase,
            last_roll,
            pending_debts,
            pending_auctions,
            trades_attempted_this_turn,
            rng,
        })
    }
}

fn difficulty_to_str(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
    }
}

fn str_to_difficulty(s: &str) -> Result<Difficulty, StorageError> {
    match s {
        "easy" => Ok(Difficulty::Easy),
        "medium" => Ok(Difficulty::Medium),
        "hard" => Ok(Difficulty::Hard),
        other => Err(StorageError(format!("unknown difficulty: {other}"))),
    }
}

fn deck_to_str(k: DeckKind) -> &'static str {
    match k {
        DeckKind::Chance => "chance",
        DeckKind::CommunityChest => "community_chest",
    }
}

fn str_to_deck(s: &str) -> Result<DeckKind, StorageError> {
    match s {
        "chance" => Ok(DeckKind::Chance),
        "community_chest" => Ok(DeckKind::CommunityChest),
        other => Err(StorageError(format!("unknown deck kind: {other}"))),
    }
}

fn debt_to_json(d: &DebtState) -> String {
    let creditor = match d.creditor {
        Creditor::Bank => "{\"type\":\"bank\"}".to_string(),
        Creditor::Player(p) => format!("{{\"type\":\"player\",\"id\":{}}}", p.0),
    };
    let resume = match d.resume {
        ResumePhase::AfterLanding => "{\"type\":\"after_landing\"}".to_string(),
        ResumePhase::MoveAfterForcedBail { steps } => {
            format!("{{\"type\":\"move_after_forced_bail\",\"steps\":{steps}}}")
        }
    };
    format!(
        "{{\"debtor\":{},\"creditor\":{},\"amount_owed\":{},\"resume\":{}}}",
        d.debtor.0, creditor, d.amount_owed, resume
    )
}

fn json_to_debt(obj: &JsonObj) -> Result<DebtState, StorageError> {
    let debtor = PlayerId(obj.u64("debtor")? as usize);
    let c_obj = obj.obj("creditor")?;
    let creditor = match c_obj.str("type")? {
        "bank" => Creditor::Bank,
        "player" => Creditor::Player(PlayerId(c_obj.u64("id")? as usize)),
        other => return Err(StorageError(format!("unknown creditor: {other}"))),
    };
    let amount_owed = obj.u64("amount_owed")? as u32;
    let r_obj = obj.obj("resume")?;
    let resume = match r_obj.str("type")? {
        "after_landing" => ResumePhase::AfterLanding,
        "move_after_forced_bail" => ResumePhase::MoveAfterForcedBail {
            steps: r_obj.u64("steps")? as u8,
        },
        other => return Err(StorageError(format!("unknown resume phase: {other}"))),
    };
    Ok(DebtState {
        debtor,
        creditor,
        amount_owed,
        resume,
    })
}

fn phase_to_json(phase: &TurnPhase) -> String {
    match phase {
        TurnPhase::AwaitingRoll => "{\"type\":\"awaiting_roll\"}".to_string(),
        TurnPhase::AwaitingBuyOrAuction { space_idx } => {
            format!("{{\"type\":\"awaiting_buy\",\"space_idx\":{space_idx}}}")
        }
        TurnPhase::Auction(a) => {
            let highest = match a.highest_bidder {
                Some(p) => p.0.to_string(),
                None => "null".to_string(),
            };
            let passed: Vec<String> = a.passed.iter().map(|b| b.to_string()).collect();
            format!(
                "{{\"type\":\"auction\",\"space_idx\":{},\"current_bid\":{},\"highest_bidder\":{},\"current_bidder\":{},\"passed\":[{}]}}",
                a.space_idx,
                a.current_bid,
                highest,
                a.current_bidder.0,
                passed.join(",")
            )
        }
        TurnPhase::AwaitingDebtResolution(d) => {
            format!("{{\"type\":\"debt\",\"debt\":{}}}", debt_to_json(d))
        }
        TurnPhase::AwaitingTradeResponse { offer, return_to } => {
            let ret = match return_to {
                TradeReturnPhase::AwaitingRoll => "awaiting_roll",
                TradeReturnPhase::TurnComplete => "turn_complete",
            };
            let offer_p: Vec<String> = offer
                .offer_properties
                .iter()
                .map(|i| i.to_string())
                .collect();
            let req_p: Vec<String> = offer
                .request_properties
                .iter()
                .map(|i| i.to_string())
                .collect();
            format!(
                "{{\"type\":\"trade\",\"return_to\":{},\"offer\":{{\"from\":{},\"to\":{},\"offer_properties\":[{}],\"request_properties\":[{}],\"offer_cash\":{},\"request_cash\":{},\"offer_jail_cards\":{},\"request_jail_cards\":{}}}}}",
                json_str(ret),
                offer.from.0,
                offer.to.0,
                offer_p.join(","),
                req_p.join(","),
                offer.offer_cash,
                offer.request_cash,
                offer.offer_jail_cards,
                offer.request_jail_cards
            )
        }
        TurnPhase::TurnComplete => "{\"type\":\"turn_complete\"}".to_string(),
        TurnPhase::GameOver { winner } => {
            format!("{{\"type\":\"game_over\",\"winner\":{}}}", winner.0)
        }
    }
}

fn json_to_phase(obj: &JsonObj) -> Result<TurnPhase, StorageError> {
    match obj.str("type")? {
        "awaiting_roll" => Ok(TurnPhase::AwaitingRoll),
        "awaiting_buy" => Ok(TurnPhase::AwaitingBuyOrAuction {
            space_idx: obj.u64("space_idx")? as usize,
        }),
        "auction" => {
            let highest_bidder = match obj.get("highest_bidder")? {
                JsonVal::Null => None,
                JsonVal::Num(n) => Some(PlayerId(*n as usize)),
                _ => return Err(StorageError("invalid highest_bidder".into())),
            };
            let passed_arr = obj.arr("passed")?;
            if passed_arr.len() != PLAYER_COUNT {
                return Err(StorageError("invalid auction passed array".into()));
            }
            let mut passed = [false; PLAYER_COUNT];
            for (i, v) in passed_arr.iter().enumerate() {
                passed[i] = v.as_bool()?;
            }
            Ok(TurnPhase::Auction(AuctionState {
                space_idx: obj.u64("space_idx")? as usize,
                current_bid: obj.u64("current_bid")? as u32,
                highest_bidder,
                current_bidder: PlayerId(obj.u64("current_bidder")? as usize),
                passed,
            }))
        }
        "debt" => Ok(TurnPhase::AwaitingDebtResolution(json_to_debt(
            obj.obj("debt")?,
        )?)),
        "trade" => {
            let return_to = match obj.str("return_to")? {
                "awaiting_roll" => TradeReturnPhase::AwaitingRoll,
                "turn_complete" => TradeReturnPhase::TurnComplete,
                other => return Err(StorageError(format!("unknown return_to: {other}"))),
            };
            let o = obj.obj("offer")?;
            let offer_properties = o
                .arr("offer_properties")?
                .iter()
                .map(|v| v.as_u64().map(|n| n as usize))
                .collect::<Result<Vec<_>, _>>()?;
            let request_properties = o
                .arr("request_properties")?
                .iter()
                .map(|v| v.as_u64().map(|n| n as usize))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(TurnPhase::AwaitingTradeResponse {
                offer: TradeOffer {
                    from: PlayerId(o.u64("from")? as usize),
                    to: PlayerId(o.u64("to")? as usize),
                    offer_properties,
                    request_properties,
                    offer_cash: o.u64("offer_cash")? as u32,
                    request_cash: o.u64("request_cash")? as u32,
                    offer_jail_cards: o.u64("offer_jail_cards")? as u8,
                    request_jail_cards: o.u64("request_jail_cards")? as u8,
                },
                return_to,
            })
        }
        "turn_complete" => Ok(TurnPhase::TurnComplete),
        "game_over" => Ok(TurnPhase::GameOver {
            winner: PlayerId(obj.u64("winner")? as usize),
        }),
        other => Err(StorageError(format!("unknown phase: {other}"))),
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug)]
enum JsonVal {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(JsonObj),
}

#[derive(Debug)]
struct JsonObj(BTreeMap<String, JsonVal>);

impl JsonVal {
    fn into_obj(self) -> Result<JsonObj, StorageError> {
        match self {
            JsonVal::Obj(o) => Ok(o),
            _ => Err(StorageError("expected JSON object".into())),
        }
    }
    fn as_obj(&self) -> Result<&JsonObj, StorageError> {
        match self {
            JsonVal::Obj(o) => Ok(o),
            _ => Err(StorageError("expected JSON object".into())),
        }
    }
    fn as_str(&self) -> Result<&str, StorageError> {
        match self {
            JsonVal::Str(s) => Ok(s),
            _ => Err(StorageError("expected JSON string".into())),
        }
    }
    fn as_u64(&self) -> Result<u64, StorageError> {
        match self {
            JsonVal::Num(n) => Ok(*n),
            _ => Err(StorageError("expected JSON unsigned integer".into())),
        }
    }
    fn as_bool(&self) -> Result<bool, StorageError> {
        match self {
            JsonVal::Bool(b) => Ok(*b),
            _ => Err(StorageError("expected JSON boolean".into())),
        }
    }
}

impl JsonObj {
    fn get(&self, key: &str) -> Result<&JsonVal, StorageError> {
        self.0
            .get(key)
            .ok_or_else(|| StorageError(format!("missing JSON field '{key}'")))
    }
    fn str(&self, key: &str) -> Result<&str, StorageError> {
        self.get(key)?.as_str()
    }
    fn u64(&self, key: &str) -> Result<u64, StorageError> {
        self.get(key)?.as_u64()
    }
    fn bool(&self, key: &str) -> Result<bool, StorageError> {
        self.get(key)?.as_bool()
    }
    fn obj(&self, key: &str) -> Result<&JsonObj, StorageError> {
        self.get(key)?.as_obj()
    }
    fn arr(&self, key: &str) -> Result<&[JsonVal], StorageError> {
        match self.get(key)? {
            JsonVal::Arr(a) => Ok(a),
            _ => Err(StorageError(format!("expected JSON array '{key}'"))),
        }
    }
}

fn parse_json(input: &str) -> Result<JsonVal, StorageError> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_val()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(StorageError("trailing characters in JSON".into()));
    }
    Ok(val)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Result<u8, StorageError> {
        self.skip_ws();
        self.bytes
            .get(self.pos)
            .copied()
            .ok_or_else(|| StorageError("unexpected end of JSON".into()))
    }

    fn expect(&mut self, expected: u8) -> Result<(), StorageError> {
        let ch = self.peek()?;
        if ch != expected {
            return Err(StorageError(format!(
                "expected '{}' at byte {}",
                expected as char, self.pos
            )));
        }
        self.pos += 1;
        Ok(())
    }

    fn parse_val(&mut self) -> Result<JsonVal, StorageError> {
        match self.peek()? {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => self.parse_str().map(JsonVal::Str),
            b't' => self.consume_literal(b"true").map(|_| JsonVal::Bool(true)),
            b'f' => self.consume_literal(b"false").map(|_| JsonVal::Bool(false)),
            b'n' => self.consume_literal(b"null").map(|_| JsonVal::Null),
            b'0'..=b'9' => self.parse_u64().map(JsonVal::Num),
            other => Err(StorageError(format!(
                "unexpected char '{}' at byte {}",
                other as char, self.pos
            ))),
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> Result<(), StorageError> {
        self.skip_ws();
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(StorageError(format!(
                "invalid literal at byte {}",
                self.pos
            )))
        }
    }

    fn parse_u64(&mut self) -> Result<u64, StorageError> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| StorageError("invalid number bytes".into()))?;
        s.parse::<u64>()
            .map_err(|_| StorageError(format!("invalid integer '{s}'")))
    }

    fn parse_str(&mut self) -> Result<String, StorageError> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *self
                        .bytes
                        .get(self.pos)
                        .ok_or_else(|| StorageError("unterminated escape".into()))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self
                                .bytes
                                .get(self.pos..self.pos + 4)
                                .ok_or_else(|| StorageError("short unicode escape".into()))?;
                            self.pos += 4;
                            let code = u32::from_str_radix(
                                std::str::from_utf8(hex)
                                    .map_err(|_| StorageError("bad unicode escape".into()))?,
                                16,
                            )
                            .map_err(|_| StorageError("bad unicode hex".into()))?;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| StorageError("invalid codepoint".into()))?;
                            out.push(ch);
                        }
                        _ => return Err(StorageError("unsupported JSON escape".into())),
                    }
                }
                _ => {
                    if b < 0x80 {
                        out.push(b as char);
                    } else {
                        // Decode UTF-8 sequence starting at self.pos - 1.
                        let start = self.pos - 1;
                        let mut end = start + 1;
                        while end < self.bytes.len()
                            && (self.bytes[end] & 0b1100_0000) == 0b1000_0000
                        {
                            end += 1;
                        }
                        let ch_str = std::str::from_utf8(&self.bytes[start..end])
                            .map_err(|_| StorageError("invalid UTF-8 in JSON string".into()))?;
                        out.push_str(ch_str);
                        self.pos = end;
                    }
                }
            }
        }
        Err(StorageError("unterminated JSON string".into()))
    }

    fn parse_arr(&mut self) -> Result<JsonVal, StorageError> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        if self.peek()? == b']' {
            self.pos += 1;
            return Ok(JsonVal::Arr(items));
        }
        loop {
            items.push(self.parse_val()?);
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Ok(JsonVal::Arr(items));
                }
                _ => return Err(StorageError("expected ',' or ']' in array".into())),
            }
        }
    }

    fn parse_obj(&mut self) -> Result<JsonVal, StorageError> {
        self.expect(b'{')?;
        let mut map = BTreeMap::new();
        if self.peek()? == b'}' {
            self.pos += 1;
            return Ok(JsonVal::Obj(JsonObj(map)));
        }
        loop {
            let key = self.parse_str()?;
            self.expect(b':')?;
            let val = self.parse_val()?;
            map.insert(key, val);
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Ok(JsonVal::Obj(JsonObj(map)));
                }
                _ => return Err(StorageError("expected ',' or '}' in object".into())),
            }
        }
    }
}
