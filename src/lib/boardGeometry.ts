import type { ColorGroup } from "./types";

export interface SpaceRect {
  x: number;
  y: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
  side: "bottom" | "left" | "top" | "right" | "corner";
}

export const BOARD_VIEWBOX = 900;
const CORNER = 117;
const EDGE = 74; // 117 + 9 * 74 + 117 = 900

export const GROUP_COLORS: Record<ColorGroup, string> = {
  brown: "#7c4a2d",
  lightBlue: "#56b4e9",
  pink: "#d95f9c",
  orange: "#ea7317",
  red: "#d62828",
  yellow: "#eab308",
  green: "#16a34a",
  darkBlue: "#1d4ed8",
};

export const PLAYER_COLORS = ["#38bdf8", "#f59e0b", "#a855f7", "#ef4444"];
export const PLAYER_TOKENS = ["H", "E", "M", "C"];

/** Computes exact SVG geometry for space indices 0..39 clockwise starting at bottom-right GO. */
export function spaceRect(index: number): SpaceRect {
  if (index === 0) {
    const x = BOARD_VIEWBOX - CORNER;
    const y = BOARD_VIEWBOX - CORNER;
    return { x, y, w: CORNER, h: CORNER, cx: x + CORNER / 2, cy: y + CORNER / 2, side: "corner" };
  }
  if (index > 0 && index < 10) {
    const step = index;
    const x = BOARD_VIEWBOX - CORNER - step * EDGE;
    const y = BOARD_VIEWBOX - CORNER;
    return { x, y, w: EDGE, h: CORNER, cx: x + EDGE / 2, cy: y + CORNER / 2, side: "bottom" };
  }
  if (index === 10) {
    const x = 0;
    const y = BOARD_VIEWBOX - CORNER;
    return { x, y, w: CORNER, h: CORNER, cx: x + CORNER / 2, cy: y + CORNER / 2, side: "corner" };
  }
  if (index > 10 && index < 20) {
    const step = index - 10;
    const x = 0;
    const y = BOARD_VIEWBOX - CORNER - step * EDGE;
    return { x, y, w: CORNER, h: EDGE, cx: x + CORNER / 2, cy: y + EDGE / 2, side: "left" };
  }
  if (index === 20) {
    return { x: 0, y: 0, w: CORNER, h: CORNER, cx: CORNER / 2, cy: CORNER / 2, side: "corner" };
  }
  if (index > 20 && index < 30) {
    const step = index - 20;
    const x = CORNER + (step - 1) * EDGE;
    const y = 0;
    return { x, y, w: EDGE, h: CORNER, cx: x + EDGE / 2, cy: y + CORNER / 2, side: "top" };
  }
  if (index === 30) {
    const x = BOARD_VIEWBOX - CORNER;
    return { x, y: 0, w: CORNER, h: CORNER, cx: x + CORNER / 2, cy: CORNER / 2, side: "corner" };
  }
  const step = index - 30;
  const x = BOARD_VIEWBOX - CORNER;
  const y = CORNER + (step - 1) * EDGE;
  return { x, y, w: CORNER, h: EDGE, cx: x + CORNER / 2, cy: y + EDGE / 2, side: "right" };
}

export function tokenOffset(seatIndex: number): { dx: number; dy: number } {
  switch (seatIndex) {
    case 0:
      return { dx: -14, dy: -12 };
    case 1:
      return { dx: 14, dy: -12 };
    case 2:
      return { dx: -14, dy: 14 };
    default:
      return { dx: 14, dy: 14 };
  }
}
