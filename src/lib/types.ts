export type Difficulty = "easy" | "medium" | "hard";

export type SeatKind =
  | { type: "human" }
  | { type: "ai"; difficulty: Difficulty };

export type ColorGroup =
  | "brown"
  | "lightBlue"
  | "pink"
  | "orange"
  | "red"
  | "yellow"
  | "green"
  | "darkBlue";

export type AnimationSpeed = "instant" | "normal" | "relaxed";

export interface PlayerConfig {
  name: string;
  seat: SeatKind;
}

export interface PlayerSummary {
  id: number;
  name: string;
  seat: SeatKind;
  cash: number;
  position: number;
  inJail: boolean;
  jailTurns: number;
  consecutiveDoubles: number;
  bankrupt: boolean;
  jailCards: number;
  netWorth: number;
}

export interface BoardSpace {
  index: number;
  name: string;
  kind: string;
  colorGroup: ColorGroup | null;
  price: number | null;
  mortgageValue: number | null;
  unmortgageCost: number | null;
  houseCost: number | null;
  rents: number[] | null;
  taxAmount: number | null;
  ownerId: number | null;
  buildings: number;
  mortgaged: boolean;
}

export interface TradeOffer {
  from: number;
  to: number;
  offerProperties: number[];
  requestProperties: number[];
  offerCash: number;
  requestCash: number;
  offerJailCards: number;
  requestJailCards: number;
}

export type GamePhase =
  | { type: "awaitingRoll" }
  | { type: "awaitingBuyOrAuction"; spaceIdx: number }
  | {
      type: "auction";
      spaceIdx: number;
      currentBid: number;
      highestBidder: number | null;
      currentBidder: number;
      passed: boolean[];
    }
  | {
      type: "awaitingDebtResolution";
      debtor: number;
      creditorPlayer: number | null;
      amountOwed: number;
      canCoverWithAssets: boolean;
    }
  | { type: "awaitingTradeResponse"; offer: TradeOffer }
  | { type: "turnComplete" }
  | { type: "gameOver"; winner: number };

export interface GameSnapshot {
  turnNumber: number;
  currentPlayer: number;
  activeDecisionMaker: number | null;
  phase: GamePhase;
  lastRoll: [number, number] | null;
  bankHouses: number;
  bankHotels: number;
  players: PlayerSummary[];
  spaces: BoardSpace[];
}

export interface ActionResult {
  actor: number;
  snapshot: GameSnapshot;
  events: string[];
}

export type GameAction =
  | { type: "rollDice" }
  | { type: "payJailBail" }
  | { type: "useJailCard" }
  | { type: "buyProperty" }
  | { type: "declineProperty" }
  | { type: "placeBid"; bidder: number; amount: number }
  | { type: "passAuction"; bidder: number }
  | { type: "buildHouse"; spaceIdx: number }
  | { type: "sellBuilding"; spaceIdx: number }
  | { type: "liquidateGroupBuildings"; group: ColorGroup }
  | { type: "mortgageProperty"; spaceIdx: number }
  | { type: "unmortgageProperty"; spaceIdx: number }
  | { type: "proposeTrade"; offer: TradeOffer }
  | { type: "acceptTrade" }
  | { type: "rejectTrade" }
  | { type: "payDebt" }
  | { type: "declareBankruptcy" }
  | { type: "endTurn" };

export interface AiSlotConfig {
  name: string;
  difficulty: Difficulty;
}

export interface LocalSettings {
  playerName: string;
  audioVolume: number;
  animationSpeed: AnimationSpeed;
  autoSave: boolean;
  opponents: [AiSlotConfig, AiSlotConfig, AiSlotConfig];
}

export interface SaveMetadata {
  slotId: string;
  label: string;
  turnNumber: number;
  humanCash: number;
  activePlayers: number;
  savedAtUnix: number;
}
