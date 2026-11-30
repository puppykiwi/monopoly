use crate::board::{ColorGroup, SpaceKind, BOARD, BOARD_SIZE, TRANSIT_SPACES, UTILITY_SPACES};
use crate::engine::GameState;
use crate::types::{
    AuctionState, DebtState, Difficulty, GameAction, GameError, GameEvent, PlayerId, SeatKind,
    TradeOffer, TurnPhase, JAIL_BAIL,
};

const ALL_GROUPS: [ColorGroup; 8] = [
    ColorGroup::Orange,
    ColorGroup::Red,
    ColorGroup::Pink,
    ColorGroup::LightBlue,
    ColorGroup::Yellow,
    ColorGroup::Green,
    ColorGroup::DarkBlue,
    ColorGroup::Brown,
];

/// Runs a single AI decision step if the active decision maker is an AI seat.
pub fn step_ai_once(
    state: &mut GameState,
) -> Result<Option<(PlayerId, GameAction, Vec<GameEvent>)>, GameError> {
    let Some(actor) = state.active_decision_maker() else {
        return Ok(None);
    };
    let difficulty = match state.players[actor.0].seat {
        SeatKind::Human => return Ok(None),
        SeatKind::Ai(d) => d,
    };

    let action = choose_action(state, actor, difficulty);
    let events = state.apply_action(action.clone())?;
    Ok(Some((actor, action, events)))
}

/// Pure read-only decision policy for an AI opponent.
/// Inspects only public board/player state—never peeks shuffled decks or RNG.
pub fn choose_action(state: &GameState, actor: PlayerId, difficulty: Difficulty) -> GameAction {
    match &state.phase {
        TurnPhase::AwaitingRoll => choose_pre_roll(state, actor, difficulty),
        TurnPhase::AwaitingBuyOrAuction { space_idx } => {
            choose_buy_or_decline(state, actor, *space_idx, difficulty)
        }
        TurnPhase::Auction(auction) => choose_auction_action(state, actor, auction, difficulty),
        TurnPhase::AwaitingDebtResolution(debt) => choose_debt_action(state, debt, difficulty),
        TurnPhase::AwaitingTradeResponse { offer, .. } => {
            choose_trade_response(state, actor, offer, difficulty)
        }
        TurnPhase::TurnComplete => choose_post_roll(state, actor, difficulty),
        TurnPhase::GameOver { .. } => GameAction::EndTurn,
    }
}

fn choose_pre_roll(state: &GameState, actor: PlayerId, difficulty: Difficulty) -> GameAction {
    let player = &state.players[actor.0];

    if player.in_jail {
        let should_stay = should_stay_in_jail(state, actor, difficulty);
        if !should_stay {
            if !player.jail_cards.is_empty() {
                return GameAction::UseJailCard;
            }
            if player.cash >= JAIL_BAIL + min_jail_bail_buffer(difficulty) {
                return GameAction::PayJailBail;
            }
        }
        return GameAction::RollDice;
    }

    if let Some(mgmt) = choose_asset_management(state, actor, difficulty) {
        return mgmt;
    }

    GameAction::RollDice
}

fn choose_post_roll(state: &GameState, actor: PlayerId, difficulty: Difficulty) -> GameAction {
    if state.players[actor.0].bankrupt {
        return GameAction::EndTurn;
    }

    if let Some(mgmt) = choose_asset_management(state, actor, difficulty) {
        return mgmt;
    }

    if state.trades_attempted_this_turn < 2 {
        if let Some(offer) = consider_trade_proposal(state, actor, difficulty) {
            return GameAction::ProposeTrade(offer);
        }
    }

    GameAction::EndTurn
}

fn min_jail_bail_buffer(difficulty: Difficulty) -> u32 {
    match difficulty {
        Difficulty::Easy => 100,
        Difficulty::Medium => 40,
        Difficulty::Hard => 0,
    }
}

fn should_stay_in_jail(state: &GameState, actor: PlayerId, difficulty: Difficulty) -> bool {
    match difficulty {
        Difficulty::Easy => false,
        Difficulty::Medium => count_developed_opponent_streets(state, actor) >= 5,
        Difficulty::Hard => {
            let developed_groups = count_developed_opponent_groups(state, actor);
            let unowned_left = count_unowned_properties(state);
            developed_groups >= 2 && unowned_left <= 6
        }
    }
}

fn count_developed_opponent_streets(state: &GameState, actor: PlayerId) -> usize {
    state
        .properties
        .iter()
        .filter(|p| matches!(p.owner, Some(o) if o != actor) && p.buildings > 0)
        .count()
}

fn count_developed_opponent_groups(state: &GameState, actor: PlayerId) -> usize {
    ALL_GROUPS
        .iter()
        .filter(|&&group| {
            let first_owner = state.properties[group.members()[0]].owner;
            match first_owner {
                Some(owner) if owner != actor => {
                    state.owns_full_group(owner, group)
                        && group
                            .members()
                            .iter()
                            .any(|&idx| state.properties[idx].buildings > 0)
                }
                _ => false,
            }
        })
        .count()
}

fn count_unowned_properties(state: &GameState) -> usize {
    BOARD
        .iter()
        .enumerate()
        .filter(|(idx, s)| s.purchase_price().is_some() && state.properties[*idx].owner.is_none())
        .count()
}

fn choose_buy_or_decline(
    state: &GameState,
    actor: PlayerId,
    space_idx: usize,
    difficulty: Difficulty,
) -> GameAction {
    let price = BOARD[space_idx].purchase_price().unwrap_or(u32::MAX);
    let cash = state.players[actor.0].cash;
    if cash < price {
        return GameAction::DeclineProperty;
    }

    let completes_own = would_complete_group(state, actor, space_idx);
    let blocks_opponent = would_block_opponent_group(state, actor, space_idx);

    let buy = match difficulty {
        Difficulty::Easy => {
            if price >= 260 {
                cash >= price + 550
            } else {
                cash >= price + 350
            }
        }
        Difficulty::Medium => {
            if completes_own || blocks_opponent {
                cash >= price + 40
            } else {
                cash >= price + 140
            }
        }
        Difficulty::Hard => {
            if completes_own || blocks_opponent {
                true
            } else {
                cash >= price + 30
            }
        }
    };

    if buy {
        GameAction::BuyProperty
    } else {
        GameAction::DeclineProperty
    }
}

fn choose_auction_action(
    state: &GameState,
    actor: PlayerId,
    auction: &AuctionState,
    difficulty: Difficulty,
) -> GameAction {
    let cash = state.players[actor.0].cash;
    let min_bid = if auction.highest_bidder.is_some() {
        auction.current_bid + 1
    } else {
        1
    };

    if cash < min_bid {
        return GameAction::PassAuction { bidder: actor };
    }

    let max_willing = auction_valuation(state, actor, auction.space_idx, difficulty);
    let step = match difficulty {
        Difficulty::Easy => 5,
        Difficulty::Medium => 10,
        Difficulty::Hard => 15,
    };

    if min_bid <= max_willing {
        let desired = if auction.highest_bidder.is_none() {
            (max_willing / 3).max(1).min(cash)
        } else {
            (auction.current_bid + step).min(max_willing).min(cash)
        };
        let bid = desired.max(min_bid);
        if bid <= max_willing && bid <= cash {
            return GameAction::PlaceBid {
                bidder: actor,
                amount: bid,
            };
        }
    }

    GameAction::PassAuction { bidder: actor }
}

fn auction_valuation(
    state: &GameState,
    actor: PlayerId,
    space_idx: usize,
    difficulty: Difficulty,
) -> u32 {
    let price = BOARD[space_idx].purchase_price().unwrap_or(0);
    let cash = state.players[actor.0].cash;
    let completes = would_complete_group(state, actor, space_idx);
    let blocks = would_block_opponent_group(state, actor, space_idx);

    match difficulty {
        Difficulty::Easy => {
            let cap = (price * 75) / 100;
            cap.min(cash.saturating_sub(350))
        }
        Difficulty::Medium => {
            let mult = if completes {
                140
            } else if blocks {
                125
            } else {
                105
            };
            let cap = (price * mult) / 100;
            let reserve = if completes { 40 } else { 140 };
            cap.min(cash.saturating_sub(reserve))
        }
        Difficulty::Hard => {
            let roi_bonus = match BOARD[space_idx].kind {
                SpaceKind::Street(s) => match s.group {
                    ColorGroup::Orange | ColorGroup::Red => 20,
                    ColorGroup::Pink | ColorGroup::LightBlue | ColorGroup::Yellow => 10,
                    _ => 0,
                },
                SpaceKind::Transit { .. } => {
                    let owned = TRANSIT_SPACES
                        .iter()
                        .filter(|&&i| state.properties[i].owner == Some(actor))
                        .count() as u32;
                    owned * 15
                }
                _ => 0,
            };
            let mut mult = 100 + roi_bonus;
            if completes {
                mult += 55;
            } else if blocks {
                mult += 35;
            }
            let cap = (price * mult) / 100;
            let reserve = if completes { 20 } else { 60 };
            cap.min(cash.saturating_sub(reserve))
        }
    }
}

fn choose_asset_management(
    state: &GameState,
    actor: PlayerId,
    difficulty: Difficulty,
) -> Option<GameAction> {
    let cash = state.players[actor.0].cash;
    let reserve = match difficulty {
        Difficulty::Easy => 480,
        Difficulty::Medium => 180,
        Difficulty::Hard => 80,
    };

    // 1. Unmortgage properties in completed groups first (never ping-pong: requires reserve + 150).
    for group in ALL_GROUPS {
        if !state.owns_full_group(actor, group) {
            continue;
        }
        for &idx in group.members() {
            if state.properties[idx].mortgaged {
                if let Some(cost) = BOARD[idx].unmortgage_cost() {
                    if cash >= cost + reserve + 120 {
                        return Some(GameAction::UnmortgageProperty { space_idx: idx });
                    }
                }
            }
        }
    }

    // 2. Build houses/hotels evenly across completed unmortgaged groups.
    let max_level = match difficulty {
        Difficulty::Easy => 1,
        Difficulty::Medium => {
            if cash >= 900 {
                5
            } else {
                3
            }
        }
        Difficulty::Hard => {
            // Housing-shortage awareness: prefer holding 4 houses if bank houses are running low.
            if state.bank.houses <= 8 && cash < 1100 {
                4
            } else {
                5
            }
        }
    };

    for group in ALL_GROUPS {
        if !state.owns_full_group(actor, group) {
            continue;
        }
        if group
            .members()
            .iter()
            .any(|&idx| state.properties[idx].mortgaged)
        {
            continue;
        }
        let cost = group.house_cost();
        let min_b = group
            .members()
            .iter()
            .map(|&idx| state.properties[idx].buildings)
            .min()
            .unwrap();
        if min_b >= max_level {
            continue;
        }
        let needed_reserve = if min_b < 3 { reserve } else { reserve + 100 };
        if cash >= cost + needed_reserve {
            if let Some(&target) = group
                .members()
                .iter()
                .find(|&&idx| state.properties[idx].buildings == min_b)
            {
                let bank_ok = if min_b == 4 {
                    state.bank.hotels > 0
                } else {
                    state.bank.houses > 0
                };
                if bank_ok {
                    return Some(GameAction::BuildHouse { space_idx: target });
                }
            }
        } else if difficulty == Difficulty::Hard && min_b < 3 {
            // Hard AI mortgages isolated low-yield properties to fund 3-house monopoly power.
            if let Some(mortgage_idx) = find_expendable_property_to_mortgage(state, actor) {
                if let Some(val) = BOARD[mortgage_idx].mortgage_value() {
                    if cash + val >= cost {
                        return Some(GameAction::MortgageProperty {
                            space_idx: mortgage_idx,
                        });
                    }
                }
            }
        }
    }

    // 3. Unmortgage other properties only with healthy surplus.
    if difficulty != Difficulty::Easy {
        for idx in 0..BOARD_SIZE {
            let prop = state.properties[idx];
            if prop.owner == Some(actor) && prop.mortgaged {
                if let Some(cost) = BOARD[idx].unmortgage_cost() {
                    if cash >= cost + reserve + 260 {
                        return Some(GameAction::UnmortgageProperty { space_idx: idx });
                    }
                }
            }
        }
    }

    None
}

fn find_expendable_property_to_mortgage(state: &GameState, actor: PlayerId) -> Option<usize> {
    // Prefer single utility, then ungrouped street, never a completed color group.
    for &idx in &UTILITY_SPACES {
        if state.properties[idx].owner == Some(actor)
            && !state.properties[idx].mortgaged
            && state.owned_unmortgaged_utilities(actor) == 1
        {
            return Some(idx);
        }
    }

    for idx in 0..BOARD_SIZE {
        if state.properties[idx].owner != Some(actor) || state.properties[idx].mortgaged {
            continue;
        }
        if let Some(street) = BOARD[idx].as_street() {
            if !state.owns_full_group(actor, street.group) {
                return Some(idx);
            }
        }
    }
    None
}

fn choose_debt_action(state: &GameState, debt: &DebtState, difficulty: Difficulty) -> GameAction {
    let actor = debt.debtor;
    if state.players[actor.0].cash >= debt.amount_owed {
        return GameAction::PayDebt;
    }

    if state.max_recoverable_cash(actor) < debt.amount_owed {
        return GameAction::DeclareBankruptcy;
    }

    // 1. Mortgage unimproved properties outside completed monopolies first (for Medium/Hard).
    if difficulty != Difficulty::Easy {
        if let Some(idx) = find_expendable_property_to_mortgage(state, actor) {
            return GameAction::MortgageProperty { space_idx: idx };
        }
    }

    // 2. Mortgage any unmortgaged property with zero buildings in its group.
    for idx in 0..BOARD_SIZE {
        let prop = state.properties[idx];
        if prop.owner != Some(actor) || prop.mortgaged {
            continue;
        }
        let group_has_buildings = BOARD[idx]
            .as_street()
            .map(|s| {
                s.group
                    .members()
                    .iter()
                    .any(|&m| state.properties[m].buildings > 0)
            })
            .unwrap_or(false);
        if !group_has_buildings {
            return GameAction::MortgageProperty { space_idx: idx };
        }
    }

    // 3. Sell buildings evenly from highest-built property.
    for group in ALL_GROUPS.iter().rev() {
        let max_b = group
            .members()
            .iter()
            .filter(|&&i| state.properties[i].owner == Some(actor))
            .map(|&i| state.properties[i].buildings)
            .max()
            .unwrap_or(0);
        if max_b == 0 {
            continue;
        }
        if let Some(&idx) = group.members().iter().find(|&&i| {
            state.properties[i].owner == Some(actor) && state.properties[i].buildings == max_b
        }) {
            if max_b == 5 && state.bank.houses < 4 {
                return GameAction::LiquidateGroupBuildings { group: *group };
            }
            return GameAction::SellBuilding { space_idx: idx };
        }
    }

    GameAction::DeclareBankruptcy
}

fn consider_trade_proposal(
    state: &GameState,
    actor: PlayerId,
    difficulty: Difficulty,
) -> Option<TradeOffer> {
    if difficulty == Difficulty::Easy {
        return None;
    }

    let actor_cash = state.players[actor.0].cash;

    // Look for a color group where actor owns all but 1 street, held by a single opponent.
    for group in ALL_GROUPS {
        if state.owns_full_group(actor, group) {
            continue;
        }
        let members = group.members();
        let owned_by_actor = members
            .iter()
            .filter(|&&i| state.properties[i].owner == Some(actor))
            .count();
        if owned_by_actor + 1 != members.len() {
            continue;
        }
        let missing_idx = *members
            .iter()
            .find(|&&i| state.properties[i].owner != Some(actor))?;
        let Some(target_owner) = state.properties[missing_idx].owner else {
            continue;
        };
        if target_owner == actor || state.players[target_owner.0].bankrupt {
            continue;
        }

        // Check if we can offer a property that doesn't give target_owner an absurdly stronger group,
        // or offer cash premium for the missing deed.
        let missing_price = BOARD[missing_idx].purchase_price().unwrap_or(100);
        let offer_prop = find_tradable_spare(state, actor, target_owner);

        if let Some(give_idx) = offer_prop {
            let give_price = BOARD[give_idx].purchase_price().unwrap_or(100);
            let cash_sweetener = if missing_price + 40 > give_price {
                (missing_price + 40 - give_price).min(actor_cash.saturating_sub(120))
            } else {
                0
            };
            let request_cash = if give_price > missing_price + 40 {
                (give_price - missing_price).min(state.players[target_owner.0].cash)
            } else {
                0
            };
            if actor_cash >= cash_sweetener + 80 {
                return Some(TradeOffer {
                    from: actor,
                    to: target_owner,
                    offer_properties: vec![give_idx],
                    request_properties: vec![missing_idx],
                    offer_cash: cash_sweetener,
                    request_cash,
                    offer_jail_cards: 0,
                    request_jail_cards: 0,
                });
            }
        } else {
            let premium = match difficulty {
                Difficulty::Hard => (missing_price * 17) / 10,
                _ => (missing_price * 15) / 10,
            };
            if actor_cash >= premium + 120 {
                return Some(TradeOffer {
                    from: actor,
                    to: target_owner,
                    offer_properties: vec![],
                    request_properties: vec![missing_idx],
                    offer_cash: premium,
                    request_cash: 0,
                    offer_jail_cards: 0,
                    request_jail_cards: 0,
                });
            }
        }
    }

    None
}

fn find_tradable_spare(state: &GameState, actor: PlayerId, recipient: PlayerId) -> Option<usize> {
    // Prefer trading an isolated unmortgaged street that helps recipient or at least isn't our own monopoly.
    let mut fallback = None;
    for idx in 0..BOARD_SIZE {
        if state.properties[idx].owner != Some(actor) {
            continue;
        }
        if let Some(street) = BOARD[idx].as_street() {
            if state.owns_full_group(actor, street.group) {
                continue;
            }
            if street
                .group
                .members()
                .iter()
                .any(|&m| state.properties[m].buildings > 0)
            {
                continue;
            }
            if would_complete_group(state, recipient, idx) {
                return Some(idx);
            }
            if fallback.is_none() {
                fallback = Some(idx);
            }
        }
    }
    fallback
}

fn choose_trade_response(
    state: &GameState,
    actor: PlayerId,
    offer: &TradeOffer,
    difficulty: Difficulty,
) -> GameAction {
    let mut gain: i64 = offer.offer_cash as i64 - offer.request_cash as i64;
    gain += (offer.offer_jail_cards as i64 - offer.request_jail_cards as i64) * 40;

    let mut actor_completes = false;
    let mut proposer_completes = false;

    for &idx in &offer.offer_properties {
        let val = BOARD[idx].purchase_price().unwrap_or(0) as i64;
        gain += if state.properties[idx].mortgaged {
            val / 2
        } else {
            val
        };
        if would_complete_group(state, actor, idx) {
            actor_completes = true;
        }
    }
    for &idx in &offer.request_properties {
        let val = BOARD[idx].purchase_price().unwrap_or(0) as i64;
        gain -= if state.properties[idx].mortgaged {
            val / 2
        } else {
            val
        };
        if would_complete_group(state, offer.from, idx) {
            proposer_completes = true;
        }
    }

    let accept = match difficulty {
        Difficulty::Easy => gain >= -20,
        Difficulty::Medium => {
            if proposer_completes && !actor_completes {
                gain >= 140
            } else {
                gain >= 0 || actor_completes
            }
        }
        Difficulty::Hard => {
            if actor_completes && !proposer_completes {
                gain >= -60
            } else if proposer_completes && !actor_completes {
                false
            } else if actor_completes && proposer_completes {
                gain >= 20
            } else {
                gain >= 40
            }
        }
    };

    if accept {
        GameAction::AcceptTrade
    } else {
        GameAction::RejectTrade
    }
}

fn would_complete_group(state: &GameState, player: PlayerId, space_idx: usize) -> bool {
    let Some(street) = BOARD[space_idx].as_street() else {
        return false;
    };
    street
        .group
        .members()
        .iter()
        .all(|&idx| idx == space_idx || state.properties[idx].owner == Some(player))
}

fn would_block_opponent_group(state: &GameState, player: PlayerId, space_idx: usize) -> bool {
    let Some(street) = BOARD[space_idx].as_street() else {
        return false;
    };
    for seat in 0..state.players.len() {
        let opp = PlayerId(seat);
        if opp == player || state.players[seat].bankrupt {
            continue;
        }
        let all_others_owned_by_opp = street
            .group
            .members()
            .iter()
            .all(|&idx| idx == space_idx || state.properties[idx].owner == Some(opp));
        if all_others_owned_by_opp {
            return true;
        }
    }
    false
}
