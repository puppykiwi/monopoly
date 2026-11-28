export type Difficulty = "easy" | "medium" | "hard";

export type SeatKind =
  | { type: "human" }
  | { type: "ai"; difficulty: Difficulty };

export interface PlayerSummary {
  id: number;
  name: string;
  seat: SeatKind;
  cash: number;
  position: number;
  inJail: boolean;
  bankrupt: boolean;
  jailCards: number;
}

export interface BoardSpaceSummary {
  index: number;
  name: string;
  kind: string;
  ownerId: number | null;
  buildings: number;
  mortgaged: boolean;
}
